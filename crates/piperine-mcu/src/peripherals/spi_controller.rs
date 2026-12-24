//! The SPI controller: one transfer at a time, a write alone committed ahead.
//!
//! Bit `k` of a transfer that starts at `o` takes the period from `o + k·P`: the leading edge of the clock is half a
//! period in (the first half, rounded down) and the trailing edge at its end, whatever the mode. The data changes at the
//! start of the bit and is sampled at the leading edge when the phase captures on the first transition, and changes at the
//! leading edge and is sampled at the trailing one when it captures on the second. The transfer is done half a first half
//! after the last bit, so a chip select let go at its end is let go after the last edge.

use piperine_embedded::bus::{BitOrder, SpiConfig};
use piperine_embedded::description::BusId;
use piperine_embedded::hal::spi::{ErrorKind, Phase, Polarity};
use piperine_embedded::interrupt::InterruptSource;

use crate::peripheral::{Attention, DriveCode, PadIndex, PadLevel, Peripheral, PeripheralBus};
use crate::peripherals::i2c_controller::{BusPeriod, PadSchedule};
use crate::tick::{Tick, TickLength};

/// The pads of a bus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpiPads {
    /// The clock.
    pub sck: PadIndex,
    /// The data from the controller.
    pub mosi: Option<PadIndex>,
    /// The data to the controller.
    pub miso: Option<PadIndex>,
}

/// One transfer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpiTransfer {
    /// The words sent, one for each word received.
    pub words: Vec<u16>,
    /// The bits of a word, 8 or 16.
    pub bits: u8,
    /// Whether the words received matter: when not, nothing is sampled and the edges are committed ahead.
    pub receive: bool,
}

/// How the clock and the data of a bus lie against each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SpiShape {
    /// Whether the clock is high between transfers.
    pub(crate) idle_high: bool,
    /// Whether data is captured on the second transition of a bit.
    pub(crate) second_captures: bool,
    /// Whether the least significant bit goes first.
    pub(crate) least_first: bool,
}

impl SpiShape {
    /// The shape of `config`.
    pub(crate) fn of(config: &SpiConfig) -> SpiShape {
        SpiShape {
            idle_high: config.mode.polarity == Polarity::IdleHigh,
            second_captures: config.mode.phase == Phase::CaptureOnSecondTransition,
            least_first: config.bit_order == BitOrder::LeastSignificantFirst,
        }
    }

    /// The position in a word of `bits` bits of its `index`-th bit on the wire.
    pub(crate) fn position(self, index: u8, bits: u8) -> u8 {
        if self.least_first { index } else { bits - 1 - index }
    }

    /// What a pad is driven with for a level.
    pub(crate) fn code(level: bool) -> DriveCode {
        if level { DriveCode::High } else { DriveCode::Low }
    }
}

/// The transfer under way.
#[derive(Debug)]
struct SpiRunning {
    /// What was asked.
    transfer: SpiTransfer,
    /// The instant of bit 0; `None` until the first run after the start.
    origin: Option<Tick>,
    /// The bits whose edges are scheduled.
    scheduled: usize,
    /// The bits sampled.
    sampled: usize,
    /// The word being received.
    word: u16,
    /// Whether the end is an instant the clock stops at; not when the driver waits for it by the clock.
    ask_end: bool,
}

impl SpiRunning {
    /// The bits of the whole transfer.
    fn count(&self) -> usize {
        self.transfer.words.len() * usize::from(self.transfer.bits)
    }

    /// The bits that are sampled.
    fn samples(&self) -> usize {
        if self.transfer.receive { self.count() } else { 0 }
    }
}

/// The controller of one bus. The chip select is not its own.
pub struct SpiController {
    /// The pads.
    pads: SpiPads,
    /// The interrupt of the bus.
    source: InterruptSource,
    /// The clock's period.
    period: BusPeriod,
    /// The mode and the bit order.
    shape: SpiShape,
    /// Whether the idle levels are still to be driven.
    set_up: bool,
    /// The transfer under way.
    running: Option<SpiRunning>,
    /// The edges not yet committed.
    schedule: PadSchedule,
    /// The words received in the last transfer.
    received: Vec<u16>,
    /// Why it failed.
    failure: Option<ErrorKind>,
}

impl SpiController {
    /// The controller of `bus` on `pads`, its clock idle.
    pub fn new(bus: BusId, pads: SpiPads, config: &SpiConfig, resolution: TickLength) -> SpiController {
        SpiController {
            pads,
            source: InterruptSource::Bus(bus),
            period: BusPeriod::of("the SPI controller of bus", bus.index(), config.frequency.0, resolution),
            shape: SpiShape::of(config),
            set_up: true,
            running: None,
            schedule: PadSchedule::default(),
            received: Vec::new(),
            failure: None,
        }
    }

    /// Starts a transfer, whose end the clock stops at. One under way, a read on a bus with no MISO pin and a word that is
    /// not zero on a bus with no MOSI pin are panics.
    pub fn start(&mut self, transfer: SpiTransfer) {
        self.begin(transfer, true);
    }

    /// Starts a transfer whose end (`ends_at`) the caller waits for by the clock: the end is then no instant the solver
    /// meets the firmware at, and a transfer that samples nothing and fits the window wakes for nothing.
    pub fn start_timed(&mut self, transfer: SpiTransfer) {
        self.begin(transfer, false);
    }

    /// The end of the transfer under way, once it has run; `None` with none.
    pub fn ends_at(&self) -> Option<Tick> {
        let running = self.running.as_ref()?;
        let bits = running.count() as u64;
        Some(running.origin?.after(Tick(bits * self.period.whole().0)).after(self.period.first_half()))
    }

    /// Whether the bus is idle.
    pub fn is_done(&self) -> bool {
        self.running.is_none()
    }

    /// Takes the words received in the last transfer; empty when they did not matter.
    pub fn take(&mut self) -> Result<Vec<u16>, ErrorKind> {
        match self.failure.take() {
            Some(failure) => Err(failure),
            None => Ok(std::mem::take(&mut self.received)),
        }
    }

    /// Drops the transfer under way and leaves the clock idle.
    pub fn abort(&mut self) {
        self.running = None;
        self.schedule.clear();
        self.received.clear();
        self.failure = Some(ErrorKind::Other);
        self.set_up = true;
    }

    /// The interrupt raised at the end of a transfer.
    pub fn source(&self) -> InterruptSource {
        self.source
    }

    /// Takes `transfer` to be run.
    fn begin(&mut self, transfer: SpiTransfer, ask_end: bool) {
        assert!(self.running.is_none(), "an SPI transfer was started while one is under way");
        assert!(!transfer.receive || self.pads.miso.is_some(), "an SPI bus with no MISO pin cannot read");
        assert!(self.pads.mosi.is_some() || transfer.words.iter().all(|word| *word == 0), "an SPI bus with no MOSI pin cannot send");
        self.received.clear();
        self.failure = None;
        self.running = Some(SpiRunning { transfer, origin: None, scheduled: 0, sampled: 0, word: 0, ask_end });
    }

    /// Drives the clock to its idle level and MOSI low, now.
    fn park(&self, bus: &mut PeripheralBus<'_>) {
        bus.drive(self.pads.sck, SpiShape::code(self.shape.idle_high), bus.now());
        if let Some(mosi) = self.pads.mosi {
            bus.drive(mosi, DriveCode::Low, bus.now());
        }
    }

    /// Schedules the edges of every bit that starts inside the window.
    fn schedule_bits(&mut self, window: Tick) {
        let Some(running) = self.running.as_mut() else { return };
        let Some(origin) = running.origin else { return };
        let bits = running.transfer.bits;
        while running.scheduled < running.count() {
            let start = origin.after(Tick(running.scheduled as u64 * self.period.whole().0));
            if start > window {
                break;
            }
            let word = running.transfer.words[running.scheduled / usize::from(bits)];
            let position = self.shape.position((running.scheduled % usize::from(bits)) as u8, bits);
            let data = SpiShape::code(word >> position & 1 == 1);
            let leading = start.after(self.period.first_half());
            if let Some(mosi) = self.pads.mosi
                && !self.shape.second_captures
            {
                self.schedule.push(start, mosi, data);
            }
            self.schedule.push(leading, self.pads.sck, SpiShape::code(!self.shape.idle_high));
            if let Some(mosi) = self.pads.mosi
                && self.shape.second_captures
            {
                self.schedule.push(leading, mosi, data);
            }
            self.schedule.push(start.after(self.period.whole()), self.pads.sck, SpiShape::code(self.shape.idle_high));
            running.scheduled += 1;
        }
    }

    /// The instant bit `index` of a transfer that starts at `origin` is sampled.
    fn sample_at(&self, origin: Tick, index: usize) -> Tick {
        let start = origin.after(Tick(index as u64 * self.period.whole().0));
        start.after(if self.shape.second_captures { self.period.whole() } else { self.period.first_half() })
    }

    /// Reads MISO for the bits sampled now. `false` when the pad cannot be read.
    fn sample(&mut self, bus: &PeripheralBus<'_>) -> bool {
        loop {
            let Some(running) = self.running.as_ref() else { return true };
            let Some(origin) = running.origin else { return true };
            if running.sampled >= running.samples() || self.sample_at(origin, running.sampled) > bus.now() {
                return true;
            }
            let Some(miso) = self.pads.miso else { return true };
            let level = match bus.level(miso) {
                PadLevel::High => 1,
                PadLevel::Low => 0,
                PadLevel::Unknown => return false,
            };
            let Some(running) = self.running.as_mut() else { return true };
            let bits = running.transfer.bits;
            let position = self.shape.position((running.sampled % usize::from(bits)) as u8, bits);
            running.word |= level << position;
            running.sampled += 1;
            if running.sampled % usize::from(bits) == 0 {
                self.received.push(std::mem::take(&mut running.word));
            }
        }
    }
}

impl Peripheral for SpiController {
    /// Commits the edges and samples the data at the edge of the mode.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        if std::mem::take(&mut self.set_up) {
            self.park(bus);
        }
        if let Some(running) = self.running.as_mut() {
            running.origin.get_or_insert(bus.now());
        }
        if !self.sample(bus) {
            self.abort();
            self.set_up = false;
            self.park(bus);
            bus.raise(self.source);
            return Attention::IDLE;
        }
        self.schedule_bits(bus.window());
        self.schedule.commit(bus);
        let Some(running) = self.running.as_ref() else { return Attention::IDLE };
        let (Some(origin), Some(end)) = (running.origin, self.ends_at()) else { return Attention::IDLE };
        let complete = running.scheduled == running.count() && running.sampled == running.samples();
        if complete && bus.now() >= end {
            self.running = None;
            bus.raise(self.source);
            return Attention::IDLE;
        }
        let unscheduled = (running.scheduled < running.count()).then(|| origin.after(Tick(running.scheduled as u64 * self.period.whole().0)));
        let sample = (running.sampled < running.samples()).then(|| self.sample_at(origin, running.sampled));
        let stop = running.ask_end.then_some(end);
        let at = [self.schedule.next(), unscheduled, sample, stop].into_iter().flatten().min();
        Attention { at, ..Attention::IDLE }
    }
}
