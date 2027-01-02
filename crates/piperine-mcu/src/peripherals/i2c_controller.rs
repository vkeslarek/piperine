//! The I2C controller: one transaction at a time on two open-drain pads, bit by bit.
//!
//! A transaction is a script of slots, made when it starts: a start condition, one slot per bit (the address, the data and
//! the acknowledges) and a stop. Every slot but the start pulls SCL low at its start, sets SDA half way through the low time
//! and releases SCL after it. What follows counts from the instant SCL reads high, which a target, or another controller,
//! may put off. A bit reads the lines a high time later and gives the next slot SCL to pull low; a repeated start lets SDA
//! fall a low time later and holds it for the high time; a stop releases SDA a high time later, and the bus is free a low time
//! after that. A start holds SDA low for the high time before SCL falls.
//!
//! Others may drive the bus. SCL that falls before the high time is over is another controller's, and ends the high time (the
//! clocks run together, at the pace of the fastest high and the slowest low). SDA that reads low where this controller
//! released it is a lost arbitration: nothing is driven from that instant on.

use std::collections::VecDeque;

use piperine_abi::seconds::Seconds;
use piperine_embedded::bus::I2cConfig;
use piperine_embedded::description::BusId;
use piperine_embedded::hal::i2c::{ErrorKind, NoAcknowledgeSource};
use piperine_embedded::interrupt::InterruptSource;

use crate::peripheral::{Attention, DriveCode, PadIndex, PadLevel, PadMask, Peripheral, PeripheralBus};
use crate::tick::{Tick, TickLength, TimeUnit};

/// The address of a target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum I2cAddress {
    /// Seven bits.
    SevenBit(u8),
    /// Ten bits.
    TenBit(u16),
}

impl I2cAddress {
    /// The bytes that address the target to be written to, or to be read from with no write phase of this transaction
    /// before it (`read`). An address over its width is a panic of the firmware naming it.
    fn bytes(self) -> (u8, Option<u8>) {
        match self {
            I2cAddress::SevenBit(address) => {
                assert!(address <= 0x7F, "an I2C address of seven bits is at most 0x7F, not {address:#X}");
                (address << 1, None)
            }
            I2cAddress::TenBit(address) => {
                assert!(address <= 0x3FF, "an I2C address of ten bits is at most 0x3FF, not {address:#X}");
                let [low, high] = address.to_le_bytes();
                (0xF0 | (high << 1), Some(low))
            }
        }
    }
}

/// One operation of a transaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum I2cOperation {
    /// Reads this many bytes.
    Read(usize),
    /// Writes these bytes.
    Write(Vec<u8>),
}

/// The ticks of one period of a bus clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BusPeriod {
    /// The whole period.
    ticks: u64,
}

impl BusPeriod {
    /// The period of `hertz` in ticks of `resolution`, rounded up, so the bus is never faster than asked. A period under
    /// two ticks is a panic of the firmware naming `peripheral`, the value and the resolution.
    pub(crate) fn of(peripheral: &str, index: u8, hertz: u32, resolution: TickLength) -> BusPeriod {
        let second = resolution.units_up(1_000, TimeUnit::Millisecond).map_or(u64::MAX, |ticks| ticks.0);
        assert!(
            hertz > 0 && u64::from(hertz) <= second / 2,
            "{peripheral} {index} cannot clock {hertz} Hz: a period under two ticks of the resolution of {}",
            Seconds(resolution.seconds_per_tick())
        );
        BusPeriod { ticks: second.div_ceil(u64::from(hertz)) }
    }

    /// The first half, rounded down.
    pub(crate) fn first_half(self) -> Tick {
        Tick(self.ticks / 2)
    }

    /// The second half: the rest of the period.
    pub(crate) fn second_half(self) -> Tick {
        Tick(self.ticks - self.ticks / 2)
    }

    /// The period.
    pub(crate) fn whole(self) -> Tick {
        Tick(self.ticks)
    }
}

/// The drives a controller knows ahead of their instants, in the order of those instants.
#[derive(Debug, Default)]
pub(crate) struct PadSchedule {
    /// The instant, the pad and what it is driven with.
    drives: VecDeque<(Tick, PadIndex, DriveCode)>,
}

impl PadSchedule {
    /// Drives `pad` with `code` at `at`, which is not before the last one pushed.
    pub(crate) fn push(&mut self, at: Tick, pad: PadIndex, code: DriveCode) {
        self.drives.push_back((at, pad, code));
    }

    /// Commits every drive that is inside the window of `bus`.
    pub(crate) fn commit(&mut self, bus: &mut PeripheralBus<'_>) {
        while let Some(&(at, pad, code)) = self.drives.front() {
            if at > bus.window() {
                break;
            }
            bus.drive(pad, code, at);
            self.drives.pop_front();
        }
    }

    /// The instant of the first drive not committed.
    pub(crate) fn next(&self) -> Option<Tick> {
        self.drives.front().map(|(at, _, _)| *at)
    }

    /// Drops what was not committed.
    pub(crate) fn clear(&mut self) {
        self.drives.clear();
    }
}

/// What a bit slot reads at its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BitRead {
    /// Nothing: a bit this controller sends.
    Nothing,
    /// The acknowledge of the target, of the address or of a data byte.
    Acknowledge(NoAcknowledgeSource),
    /// A bit of a byte read, the most significant first.
    Data,
}

/// One slot of a transaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum I2cSlot {
    /// The start condition, from a bus that is free.
    Start,
    /// A repeated start condition.
    Restart,
    /// One bit: what SDA is driven with, and what is read.
    Bit {
        /// Low, or released.
        drive: DriveCode,
        /// What is read at the end.
        read: BitRead,
    },
    /// The stop condition.
    Stop,
}

/// The slots of one transaction, in order.
#[derive(Debug, Default)]
struct I2cScript {
    /// The slots not yet begun.
    slots: VecDeque<I2cSlot>,
}

impl I2cScript {
    /// The script of `operations` with the target at `address`: adjacent operations of one direction share one address,
    /// and the last byte read before a change of direction or the stop is not acknowledged.
    fn of(address: I2cAddress, operations: &[I2cOperation]) -> I2cScript {
        let mut script = I2cScript::default();
        let (first, second) = address.bytes();
        let mut previous_was_write = None;
        let mut at = 0;
        while at < operations.len() {
            let write = matches!(operations[at], I2cOperation::Write(_));
            let run = operations[at..].iter().take_while(|operation| matches!(operation, I2cOperation::Write(_)) == write).count();
            let group = &operations[at..at + run];
            script.slots.push_back(if at == 0 { I2cSlot::Start } else { I2cSlot::Restart });
            match (write, second) {
                (true, _) => script.address(first, second),
                (false, None) => script.address(first | 1, None),
                // A ten-bit target is read after it was written to: the whole address first, unless a write already gave it.
                (false, Some(_)) => {
                    if previous_was_write != Some(true) {
                        script.address(first, second);
                        script.slots.push_back(I2cSlot::Restart);
                    }
                    script.address(first | 1, None);
                }
            }
            let total: usize = group.iter().map(|operation| if let I2cOperation::Read(length) = operation { *length } else { 0 }).sum();
            let mut read = 0;
            for operation in group {
                match operation {
                    I2cOperation::Write(bytes) => {
                        for byte in bytes {
                            script.write(*byte, NoAcknowledgeSource::Data);
                        }
                    }
                    I2cOperation::Read(length) => {
                        for _ in 0..*length {
                            read += 1;
                            script.read(read < total);
                        }
                    }
                }
            }
            previous_was_write = Some(write);
            at += run;
        }
        if !operations.is_empty() {
            script.slots.push_back(I2cSlot::Stop);
        }
        script
    }

    /// The bytes of an address.
    fn address(&mut self, first: u8, second: Option<u8>) {
        self.write(first, NoAcknowledgeSource::Address);
        if let Some(byte) = second {
            self.write(byte, NoAcknowledgeSource::Address);
        }
    }

    /// Eight bits sent, the most significant first, and the target's acknowledge.
    fn write(&mut self, byte: u8, source: NoAcknowledgeSource) {
        for bit in (0..8).rev() {
            let drive = if byte >> bit & 1 == 1 { DriveCode::Released } else { DriveCode::Low };
            self.slots.push_back(I2cSlot::Bit { drive, read: BitRead::Nothing });
        }
        self.slots.push_back(I2cSlot::Bit { drive: DriveCode::Released, read: BitRead::Acknowledge(source) });
    }

    /// Eight bits read, and this controller's acknowledge when `acknowledge`.
    fn read(&mut self, acknowledge: bool) {
        for _ in 0..8 {
            self.slots.push_back(I2cSlot::Bit { drive: DriveCode::Released, read: BitRead::Data });
        }
        let drive = if acknowledge { DriveCode::Low } else { DriveCode::Released };
        self.slots.push_back(I2cSlot::Bit { drive, read: BitRead::Nothing });
    }
}

/// Where the controller is in its transaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum I2cPhase {
    /// No transaction.
    Idle,
    /// A transaction was given; it starts once the bus is free. `None` until the first run after it.
    Begin(Option<Tick>),
    /// Another has the bus: both lines must be high for a period before the start.
    Waiting {
        /// The instant from which both were high; `None` while one is low.
        quiet: Option<Tick>,
        /// Whether SDA and SCL were low at the last run.
        low: [bool; 2],
        /// The last instant a line may stay as it is while one is low.
        limit: Tick,
    },
    /// SCL is low until this controller releases it.
    Low {
        /// The instant it does.
        until: Tick,
    },
    /// SCL is released and has not read high.
    Rising {
        /// The last instant it may be low.
        limit: Tick,
    },
    /// SCL is high in a repeated start, before SDA falls.
    Setup {
        /// The instant it does.
        until: Tick,
    },
    /// SCL is high to the end of the slot.
    High {
        /// The end.
        until: Tick,
    },
}

/// The controller of one bus.
pub struct I2cController {
    /// The data pad.
    sda: PadIndex,
    /// The clock pad.
    scl: PadIndex,
    /// The interrupt of the bus.
    source: InterruptSource,
    /// The clock's period.
    period: BusPeriod,
    /// What is left of the transaction.
    script: I2cScript,
    /// The slot under way; `None` before the first.
    current: Option<I2cSlot>,
    /// Where the transaction is.
    phase: I2cPhase,
    /// How long a line may be held low.
    timeout: Tick,
    /// Whether another controller has won the bus and was not seen to leave it.
    is_contested: bool,
    /// The drives of the slot under way.
    schedule: PadSchedule,
    /// Whether both lines must be released now.
    release: bool,
    /// The first instant the bus is free for a start.
    free_at: Tick,
    /// The bits of the byte being read, and how many.
    shift: (u8, u8),
    /// The bytes read, in order.
    bytes: Vec<u8>,
    /// How many bytes each read of the transaction takes.
    reads: Vec<usize>,
    /// Why the transaction failed.
    failure: Option<ErrorKind>,
}

impl I2cController {
    /// The controller of `bus` on the pads `sda` and `scl`, both released.
    pub fn new(bus: BusId, sda: PadIndex, scl: PadIndex, config: &I2cConfig, resolution: TickLength) -> I2cController {
        I2cController {
            sda,
            scl,
            source: InterruptSource::Bus(bus),
            period: BusPeriod::of("the I2C controller of bus", bus.index(), config.frequency.0, resolution),
            script: I2cScript::default(),
            current: None,
            phase: I2cPhase::Idle,
            timeout: resolution.units_up(u64::from(config.timeout_us), TimeUnit::Microsecond).unwrap_or(Tick(u64::MAX)),
            is_contested: false,
            schedule: PadSchedule::default(),
            release: false,
            free_at: Tick::ZERO,
            shift: (0, 0),
            bytes: Vec::new(),
            reads: Vec::new(),
            failure: None,
        }
    }

    /// Starts a transaction, by the contract of `embedded_hal::i2c::I2c::transaction`. One under way is a panic.
    pub fn start(&mut self, address: I2cAddress, operations: Vec<I2cOperation>) {
        assert!(self.is_done(), "an I2C transaction was started while one is under way");
        self.script = I2cScript::of(address, &operations);
        self.reads = operations.iter().filter_map(|operation| if let I2cOperation::Read(length) = operation { Some(*length) } else { None }).collect();
        self.bytes.clear();
        self.failure = None;
        self.current = None;
        self.shift = (0, 0);
        self.phase = if self.script.slots.is_empty() { I2cPhase::Idle } else { I2cPhase::Begin(None) };
    }

    /// Whether no transaction is under way.
    pub fn is_done(&self) -> bool {
        self.phase == I2cPhase::Idle
    }

    /// Takes the result of the last transaction: the bytes of each read, in order, or why it failed.
    pub fn take(&mut self) -> Result<Vec<Vec<u8>>, ErrorKind> {
        if let Some(failure) = self.failure.take() {
            return Err(failure);
        }
        let mut bytes = std::mem::take(&mut self.bytes).into_iter();
        Ok(std::mem::take(&mut self.reads).into_iter().map(|length| bytes.by_ref().take(length).collect()).collect())
    }

    /// Drops the transaction under way and lets the bus go.
    pub fn abort(&mut self) {
        self.end();
        self.release = true;
        self.failure = Some(ErrorKind::Other);
    }

    /// The interrupt raised at the end of a transaction.
    pub fn source(&self) -> InterruptSource {
        self.source
    }

    /// Forgets the transaction.
    fn end(&mut self) {
        self.script.slots.clear();
        self.schedule.clear();
        self.current = None;
        self.phase = I2cPhase::Idle;
    }

    /// Ends the transaction at once, with no stop: both lines are released.
    fn give_up(&mut self, bus: &mut PeripheralBus<'_>, failure: ErrorKind) {
        self.end();
        self.is_contested = failure == ErrorKind::ArbitrationLoss;
        self.failure = Some(failure);
        bus.drive(self.sda, DriveCode::Released, bus.now());
        bus.drive(self.scl, DriveCode::Released, bus.now());
        bus.raise(self.source);
    }

    /// The last instant a line low since `from` may stay so.
    fn limit(&self, from: Tick) -> Tick {
        Tick(from.0.saturating_add(self.timeout.0))
    }

    /// Reads what the bit that ends now reads: `None` when the transaction goes on, or why it cannot. A bit this controller
    /// left high must read high.
    fn sample(&mut self, bus: &PeripheralBus<'_>, drive: DriveCode, read: BitRead) -> Option<ErrorKind> {
        if read == BitRead::Nothing && drive == DriveCode::Low {
            return None;
        }
        let level = match bus.level(self.sda) {
            PadLevel::High => true,
            PadLevel::Low => false,
            PadLevel::Unknown => return Some(ErrorKind::Bus),
        };
        match read {
            BitRead::Nothing if !level => return Some(ErrorKind::ArbitrationLoss),
            BitRead::Acknowledge(source) if level => {
                self.failure = Some(ErrorKind::NoAcknowledge(source));
                self.script.slots.clear();
                self.script.slots.push_back(I2cSlot::Stop);
            }
            BitRead::Data => {
                let (byte, count) = self.shift;
                self.shift = (byte << 1 | u8::from(level), count + 1);
                if self.shift.1 == 8 {
                    self.bytes.push(self.shift.0);
                    self.shift = (0, 0);
                }
            }
            BitRead::Acknowledge(_) | BitRead::Nothing => {}
        }
        None
    }

    /// Begins the start condition of the transaction.
    fn begin_start(&mut self, bus: &mut PeripheralBus<'_>) {
        self.is_contested = false;
        self.current = self.script.slots.pop_front();
        self.schedule.push(bus.now(), self.sda, DriveCode::Low);
        self.phase = I2cPhase::High { until: bus.now().after(self.period.first_half()) };
    }

    /// Begins the slot after the one that ends now: the low time of SCL, and SDA half way into it. The script of a transaction
    /// ends with a stop, which has none after it.
    fn begin_next(&mut self, bus: &mut PeripheralBus<'_>) {
        let Some(slot) = self.script.slots.pop_front() else { panic!("an I2C transaction has no slot after {:?}", self.current) };
        let sda = match slot {
            I2cSlot::Bit { drive, .. } => drive,
            I2cSlot::Stop => DriveCode::Low,
            I2cSlot::Start | I2cSlot::Restart => DriveCode::Released,
        };
        let low = self.period.second_half();
        let until = bus.now().after(low);
        self.current = Some(slot);
        self.schedule.push(bus.now(), self.scl, DriveCode::Low);
        self.schedule.push(bus.now().after(Tick(low.0 / 2)), self.sda, sda);
        self.schedule.push(until, self.scl, DriveCode::Released);
        self.phase = I2cPhase::Low { until };
    }

    /// Starts when the bus is free: at once when its lines are high now, once both were high for a period when another
    /// controller won it before or one is low.
    fn try_start(&mut self, bus: &mut PeripheralBus<'_>) -> bool {
        let low = [self.sda, self.scl].map(|pad| bus.level(pad) == PadLevel::Low);
        if !self.is_contested && low == [false, false] {
            self.begin_start(bus);
        } else {
            self.phase = I2cPhase::Waiting { quiet: None, low, limit: self.limit(bus.now()) };
        }
        true
    }

    /// Waits for the lines to be high for a period; whether they were, or one was low past the timeout.
    fn wait_for_quiet(&mut self, bus: &mut PeripheralBus<'_>, quiet: Option<Tick>, before: [bool; 2], limit: Tick) -> bool {
        let now = bus.now();
        let low = [self.sda, self.scl].map(|pad| bus.level(pad) == PadLevel::Low);
        if low == [false, false] {
            let from = quiet.unwrap_or(now);
            if now >= from.after(self.period.whole()) {
                self.begin_start(bus);
                return true;
            }
            self.phase = I2cPhase::Waiting { quiet: Some(from), low, limit };
            return false;
        }
        let limit = if low == before { limit } else { self.limit(now) };
        if now > limit {
            self.give_up(bus, ErrorKind::Bus);
            return true;
        }
        self.phase = I2cPhase::Waiting { quiet: None, low, limit };
        false
    }

    /// Ends the slot under way, whose SCL was high for its time or was pulled low by another (`fell`).
    fn end_slot(&mut self, bus: &mut PeripheralBus<'_>, fell: bool) {
        match self.current {
            Some(I2cSlot::Stop) if fell => self.give_up(bus, ErrorKind::ArbitrationLoss),
            Some(I2cSlot::Stop) => {
                bus.drive(self.sda, DriveCode::Released, bus.now());
                self.free_at = bus.now().after(self.period.second_half());
                self.end();
                bus.raise(self.source);
            }
            Some(I2cSlot::Bit { drive, read }) => match self.sample(bus, drive, read) {
                Some(failure) => self.give_up(bus, failure),
                None => self.begin_next(bus),
            },
            _ => self.begin_next(bus),
        }
    }

    /// Lets SDA fall in a repeated start, unless another holds a line.
    fn fall(&mut self, bus: &mut PeripheralBus<'_>, fell: bool) {
        match bus.level(self.sda) {
            PadLevel::High if !fell => {
                self.schedule.push(bus.now(), self.sda, DriveCode::Low);
                self.phase = I2cPhase::High { until: bus.now().after(self.period.first_half()) };
            }
            PadLevel::Unknown => self.give_up(bus, ErrorKind::Bus),
            _ => self.give_up(bus, ErrorKind::ArbitrationLoss),
        }
    }

    /// Does what is due now; whether something was, and so the next thing may be due too.
    fn step(&mut self, bus: &mut PeripheralBus<'_>) -> bool {
        let now = bus.now();
        let scl = bus.level(self.scl);
        let fell = scl == PadLevel::Low;
        match self.phase {
            I2cPhase::Idle => false,
            I2cPhase::Begin(None) => {
                self.phase = I2cPhase::Begin(Some(self.free_at.max(now)));
                true
            }
            I2cPhase::Begin(Some(from)) => now >= from && self.try_start(bus),
            I2cPhase::Waiting { quiet, low, limit } => self.wait_for_quiet(bus, quiet, low, limit),
            I2cPhase::Low { until } if now >= until => {
                self.phase = I2cPhase::Rising { limit: self.limit(until) };
                true
            }
            I2cPhase::Rising { limit } if fell => {
                if now > limit {
                    self.give_up(bus, ErrorKind::Bus);
                }
                now > limit
            }
            // A clock line that never had a level is a bus with no pull-up.
            I2cPhase::Rising { .. } if scl == PadLevel::Unknown => {
                self.give_up(bus, ErrorKind::Bus);
                true
            }
            I2cPhase::Rising { .. } => {
                self.phase = if self.current == Some(I2cSlot::Restart) {
                    I2cPhase::Setup { until: now.after(self.period.second_half()) }
                } else {
                    I2cPhase::High { until: now.after(self.period.first_half()) }
                };
                true
            }
            I2cPhase::Setup { until } if fell || now >= until => {
                self.fall(bus, fell);
                true
            }
            I2cPhase::High { until } if fell || now >= until => {
                self.end_slot(bus, fell);
                true
            }
            I2cPhase::Low { .. } | I2cPhase::Setup { .. } | I2cPhase::High { .. } => false,
        }
    }

    /// When the phase goes on: at an instant, and at the crossings of the lines another may move.
    fn attention(&self) -> Attention {
        let (at, pads) = match self.phase {
            I2cPhase::Idle | I2cPhase::Begin(None) => (None, PadMask::NONE),
            I2cPhase::Begin(Some(from)) => (Some(from), PadMask::NONE),
            I2cPhase::Low { until } => (Some(until), PadMask::NONE),
            I2cPhase::Waiting { quiet, limit, .. } => {
                let both = PadMask::of(self.sda).union(PadMask::of(self.scl));
                (Some(quiet.map_or_else(|| Tick(limit.0.saturating_add(1)), |from| from.after(self.period.whole()))), both)
            }
            I2cPhase::Rising { limit } => (Some(Tick(limit.0.saturating_add(1))), PadMask::of(self.scl)),
            I2cPhase::Setup { until } | I2cPhase::High { until } => (Some(until), PadMask::of(self.scl)),
        };
        // Latency 0: a line another device moves changes what the next instant drives.
        Attention { at, pads, ..Attention::IDLE }
    }
}

impl Peripheral for I2cController {
    /// Drives and samples the lines at the bits' instants.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        if std::mem::take(&mut self.release) {
            bus.drive(self.sda, DriveCode::Released, bus.now());
            bus.drive(self.scl, DriveCode::Released, bus.now());
        }
        while self.step(bus) {}
        self.schedule.commit(bus);
        let drives = self.schedule.next().map_or(Attention::IDLE, Attention::at);
        drives.union(self.attention())
    }
}
