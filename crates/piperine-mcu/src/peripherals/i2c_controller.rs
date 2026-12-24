//! The I2C controller: one transaction at a time on two open-drain pads, bit by bit.
//!
//! A transaction is a script of slots, made when it starts: a start condition, one slot per bit (the address, the data and
//! the acknowledges) and a stop. A bit slot of a period `low + high` pulls SCL low at its start, sets SDA half way through
//! the low time, releases SCL after it and, at the slot's end, reads the lines and pulls SCL low for the next one. A
//! start holds SDA low for the high time before SCL falls; a repeated start releases SDA in the low time and waits a low
//! time with SCL high before SDA falls; a stop releases SDA a high time after SCL, and the bus is free a low time later.

use std::collections::VecDeque;

use piperine_embedded::bus::I2cConfig;
use piperine_embedded::description::BusId;
use piperine_embedded::hal::i2c::{ErrorKind, NoAcknowledgeSource};
use piperine_embedded::interrupt::InterruptSource;

use crate::peripheral::{Attention, DriveCode, PadIndex, PadLevel, Peripheral, PeripheralBus};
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
    /// two ticks is a panic of the firmware naming `peripheral`, the value and the resolution (HAL-02).
    pub(crate) fn of(peripheral: &str, index: u8, hertz: u32, resolution: TickLength) -> BusPeriod {
        let second = resolution.units_up(1_000, TimeUnit::Millisecond).map_or(u64::MAX, |ticks| ticks.0);
        assert!(
            hertz > 0 && u64::from(hertz) <= second / 2,
            "{peripheral} {index} cannot clock {hertz} Hz: a period under two ticks of the resolution of {:e} s",
            resolution.seconds_per_tick()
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

    /// The instant of the last drive not committed.
    pub(crate) fn last(&self) -> Option<Tick> {
        self.drives.back().map(|(at, _, _)| *at)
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
enum Slot {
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
struct Script {
    /// The slots not yet begun.
    slots: VecDeque<Slot>,
}

impl Script {
    /// The script of `operations` with the target at `address`: adjacent operations of one direction share one address,
    /// and the last byte read before a change of direction or the stop is not acknowledged.
    fn of(address: I2cAddress, operations: &[I2cOperation]) -> Script {
        let mut script = Script::default();
        let (first, second) = address.bytes();
        let mut previous_was_write = None;
        let mut at = 0;
        while at < operations.len() {
            let write = matches!(operations[at], I2cOperation::Write(_));
            let run = operations[at..].iter().take_while(|operation| matches!(operation, I2cOperation::Write(_)) == write).count();
            let group = &operations[at..at + run];
            script.slots.push_back(if at == 0 { Slot::Start } else { Slot::Restart });
            match (write, second) {
                (true, _) => script.address(first, second),
                (false, None) => script.address(first | 1, None),
                // A ten-bit target is read after it was written to: the whole address first, unless a write already gave it.
                (false, Some(_)) => {
                    if previous_was_write != Some(true) {
                        script.address(first, second);
                        script.slots.push_back(Slot::Restart);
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
            script.slots.push_back(Slot::Stop);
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
            self.slots.push_back(Slot::Bit { drive, read: BitRead::Nothing });
        }
        self.slots.push_back(Slot::Bit { drive: DriveCode::Released, read: BitRead::Acknowledge(source) });
    }

    /// Eight bits read, and this controller's acknowledge when `acknowledge`.
    fn read(&mut self, acknowledge: bool) {
        for _ in 0..8 {
            self.slots.push_back(Slot::Bit { drive: DriveCode::Released, read: BitRead::Data });
        }
        let drive = if acknowledge { DriveCode::Low } else { DriveCode::Released };
        self.slots.push_back(Slot::Bit { drive, read: BitRead::Nothing });
    }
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
    script: Script,
    /// The slot under way; `None` before the first.
    current: Option<Slot>,
    /// Whether a transaction is under way.
    running: bool,
    /// The end of the slot under way, or the start of the first; `None` until the first run after `start`.
    boundary: Option<Tick>,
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
            script: Script::default(),
            current: None,
            running: false,
            boundary: None,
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
        assert!(!self.running, "an I2C transaction was started while one is under way");
        self.script = Script::of(address, &operations);
        self.reads = operations.iter().filter_map(|operation| if let I2cOperation::Read(length) = operation { Some(*length) } else { None }).collect();
        self.bytes.clear();
        self.failure = None;
        self.current = None;
        self.boundary = None;
        self.shift = (0, 0);
        self.running = !self.script.slots.is_empty();
    }

    /// Whether no transaction is under way.
    pub fn is_done(&self) -> bool {
        !self.running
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
        self.boundary = None;
        self.running = false;
    }

    /// Ends the transaction at once on a bus that cannot be read: both lines are released, with no stop.
    fn give_up(&mut self, bus: &mut PeripheralBus<'_>, failure: ErrorKind) {
        self.end();
        self.failure = Some(failure);
        bus.drive(self.sda, DriveCode::Released, bus.now());
        bus.drive(self.scl, DriveCode::Released, bus.now());
        bus.raise(self.source);
    }

    /// Reads what the slot that ends now reads. `false` when the transaction ended with it.
    fn sample(&mut self, bus: &mut PeripheralBus<'_>) -> bool {
        let Some(Slot::Bit { read, .. }) = self.current else { return true };
        match bus.level(self.scl) {
            PadLevel::High => {}
            PadLevel::Low => panic!("not built yet (mcu-toolkit T36): an I2C clock held low by a target"),
            PadLevel::Unknown => {
                self.give_up(bus, ErrorKind::Bus);
                return false;
            }
        }
        if read == BitRead::Nothing {
            return true;
        }
        let level = match bus.level(self.sda) {
            PadLevel::High => true,
            PadLevel::Low => false,
            PadLevel::Unknown => {
                self.give_up(bus, ErrorKind::Bus);
                return false;
            }
        };
        match read {
            BitRead::Acknowledge(source) if level => {
                self.failure = Some(ErrorKind::NoAcknowledge(source));
                self.script.slots.clear();
                self.script.slots.push_back(Slot::Stop);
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
        true
    }

    /// Schedules the drives of `slot`, which starts now, and gives its end.
    fn begin(&mut self, slot: Slot, now: Tick) -> Tick {
        let low = self.period.second_half();
        let high = self.period.first_half();
        let half_low = Tick(low.0 / 2);
        match slot {
            Slot::Start => {
                self.schedule.push(now, self.sda, DriveCode::Low);
                now.after(high)
            }
            Slot::Restart => {
                self.schedule.push(now, self.scl, DriveCode::Low);
                self.schedule.push(now.after(half_low), self.sda, DriveCode::Released);
                self.schedule.push(now.after(low), self.scl, DriveCode::Released);
                self.schedule.push(now.after(low).after(low), self.sda, DriveCode::Low);
                now.after(low).after(low).after(high)
            }
            Slot::Bit { drive, .. } => {
                self.schedule.push(now, self.scl, DriveCode::Low);
                self.schedule.push(now.after(half_low), self.sda, drive);
                self.schedule.push(now.after(low), self.scl, DriveCode::Released);
                now.after(low).after(high)
            }
            Slot::Stop => {
                self.schedule.push(now, self.scl, DriveCode::Low);
                self.schedule.push(now.after(half_low), self.sda, DriveCode::Low);
                self.schedule.push(now.after(low), self.scl, DriveCode::Released);
                self.schedule.push(now.after(low).after(high), self.sda, DriveCode::Released);
                now.after(low).after(high)
            }
        }
    }

    /// Ends the slot under way and begins the next; with none left, the transaction is done.
    fn turn(&mut self, bus: &mut PeripheralBus<'_>) {
        if !self.sample(bus) {
            return;
        }
        let now = bus.now();
        match self.script.slots.pop_front() {
            Some(slot) => {
                self.current = Some(slot);
                self.boundary = Some(self.begin(slot, now));
            }
            None => {
                self.schedule.commit(bus);
                self.free_at = now.after(self.period.second_half());
                self.end();
                bus.raise(self.source);
            }
        }
    }
}

impl Peripheral for I2cController {
    /// Drives and samples the lines at the bits' instants.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        if std::mem::take(&mut self.release) {
            bus.drive(self.sda, DriveCode::Released, bus.now());
            bus.drive(self.scl, DriveCode::Released, bus.now());
        }
        if self.running && self.boundary.is_none() {
            self.boundary = Some(self.free_at.max(bus.now()));
        }
        if self.boundary.is_some_and(|boundary| bus.now() >= boundary) {
            self.turn(bus);
        }
        self.schedule.commit(bus);
        let next = self.schedule.next();
        let at = match (next, self.boundary) {
            (Some(drive), Some(boundary)) => Some(drive.min(boundary)),
            (one, other) => one.or(other),
        };
        Attention { at, ..Attention::IDLE }
    }
}
