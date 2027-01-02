//! The target side of SPI in Rust: a simulated chip that is a peripheral of another.
//!
//! It watches its select and the clock and drives MISO while selected, the data changing and being sampled by the phase of
//! its mode. Words are bytes. A byte not finished when the select is let go is dropped.

use std::collections::VecDeque;

use piperine_embedded::bus::{SpiConfig, SpiPins};
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::{BusId, PinFunction, PinId};
use piperine_embedded::interrupt::InterruptSource;

use crate::drivers::DriverHandle;
use crate::peripheral::{Attention, DriveCode, PadIndex, PadLevel, PadMask, Peripheral, PeripheralBus};
use crate::peripherals::spi_controller::{SpiPads, SpiShape};
use crate::simulated::{Claim, Simulated};

/// The levels last seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SelectAndClock {
    /// Whether the select is low.
    selected: bool,
    /// Whether the clock is at the level opposite its idle one.
    active: bool,
}

/// A target selected by its own pad. The names of the pads are the controller's: it drives `miso` while selected.
pub struct SpiTargetPort {
    /// The pads of the bus.
    pads: SpiPads,
    /// The select.
    select: PadIndex,
    /// The mode and the bit order.
    shape: SpiShape,
    /// The interrupt of the bus.
    source: InterruptSource,
    /// The lines at the last run; `None` before the first.
    lines: Option<SelectAndClock>,
    /// The bytes of the next selection.
    reply: Vec<u8>,
    /// The bytes of the selection under way.
    sending: Vec<u8>,
    /// The bits sampled in the selection under way.
    bits: usize,
    /// The byte being received.
    byte: u8,
    /// The bytes received in the selection under way.
    received: Vec<u8>,
    /// The selections ended and not taken.
    ended: VecDeque<Vec<u8>>,
}

impl SpiTargetPort {
    /// Takes, of `chip`, the bus and the pins of `pins` as a target that `select`, low, selects.
    pub(crate) fn taken(chip: &mut Simulated, pins: SpiPins, select: PinId, config: &SpiConfig) -> Result<DriverHandle<SpiTargetPort>, ConfigError> {
        chip.claim(Claim::Bus(pins.bus), "an SPI target")?;
        chip.claim(Claim::Pin(pins.sck, PinFunction::Input), "the clock of an SPI target")?;
        if let Some(mosi) = pins.mosi {
            chip.claim(Claim::Pin(mosi, PinFunction::Input), "the MOSI of an SPI target")?;
        }
        if let Some(miso) = pins.miso {
            chip.claim(Claim::Pin(miso, PinFunction::Output), "the MISO of an SPI target")?;
        }
        chip.claim(Claim::Pin(select, PinFunction::Input), "the select of an SPI target")?;
        let pads = SpiPads { sck: PadIndex::of(pins.sck), mosi: pins.mosi.map(PadIndex::of), miso: pins.miso.map(PadIndex::of) };
        let peripheral = chip.clock().attach(SpiTargetPort::new(pins.bus, pads, PadIndex::of(select), config));
        let handle = DriverHandle::new(chip.clock(), peripheral);
        handle.change(|_| ());
        Ok(handle)
    }

    /// The target on `pads`, selected while `select` is low; the mode and the bit order are those of `config`.
    pub fn new(bus: BusId, pads: SpiPads, select: PadIndex, config: &SpiConfig) -> SpiTargetPort {
        SpiTargetPort {
            pads,
            select,
            shape: SpiShape::of(config),
            source: InterruptSource::Bus(bus),
            lines: None,
            reply: Vec::new(),
            sending: Vec::new(),
            bits: 0,
            byte: 0,
            received: Vec::new(),
            ended: VecDeque::new(),
        }
    }

    /// The bytes of the next selection, 0 past them.
    pub fn reply(&mut self, bytes: Vec<u8>) {
        self.reply = bytes;
    }

    /// Whether a selection has ended.
    pub fn is_done(&self) -> bool {
        !self.ended.is_empty()
    }

    /// Takes the bytes received in the oldest selection that ended.
    pub fn take(&mut self) -> Option<Vec<u8>> {
        self.ended.pop_front()
    }

    /// The interrupt raised at the end of a selection.
    pub fn source(&self) -> InterruptSource {
        self.source
    }

    /// Puts on MISO the bit of the reply that goes with the next bit sampled.
    fn shift_out(&self, bus: &mut PeripheralBus<'_>) {
        let Some(miso) = self.pads.miso else { return };
        let byte = self.sending.get(self.bits / 8).copied().unwrap_or(0);
        let position = self.shape.position((self.bits % 8) as u8, 8);
        bus.drive(miso, SpiShape::code(byte >> position & 1 == 1), bus.now());
    }

    /// Takes the bit on MOSI. A pad that never decided is a panic: a floating line is no bit.
    fn shift_in(&mut self, bus: &PeripheralBus<'_>) {
        let bit = self.pads.mosi.is_some_and(|mosi| match bus.level(mosi) {
            PadLevel::High => true,
            PadLevel::Low => false,
            PadLevel::Unknown => panic!("the MOSI of an SPI target never decided"),
        });
        self.byte |= u8::from(bit) << self.shape.position((self.bits % 8) as u8, 8);
        self.bits += 1;
        if self.bits % 8 == 0 {
            self.received.push(std::mem::take(&mut self.byte));
        }
    }

    /// Follows the change from `last` to `lines`.
    fn follow(&mut self, bus: &mut PeripheralBus<'_>, last: SelectAndClock, lines: SelectAndClock) {
        if lines.selected && !last.selected {
            self.sending = std::mem::take(&mut self.reply);
            (self.bits, self.byte) = (0, 0);
            self.received.clear();
            if !self.shape.second_captures {
                self.shift_out(bus);
            }
            return;
        }
        if !lines.selected {
            if last.selected {
                if let Some(miso) = self.pads.miso {
                    bus.drive(miso, DriveCode::Released, bus.now());
                }
                self.ended.push_back(std::mem::take(&mut self.received));
                bus.raise(self.source);
            }
            return;
        }
        if lines.active == last.active {
            return;
        }
        // The leading edge leaves the idle level. It captures in the first phase and shifts in the second.
        if lines.active != self.shape.second_captures {
            self.shift_in(bus);
        } else {
            self.shift_out(bus);
        }
    }
}

impl Peripheral for SpiTargetPort {
    /// Follows the clock while selected, and gives or takes the bits.
    /// Latency 0: its data line changes at the edges of the clock.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        let held = self.lines.unwrap_or(SelectAndClock { selected: false, active: false });
        let selected = match bus.level(self.select) {
            PadLevel::Low => true,
            PadLevel::High => false,
            PadLevel::Unknown => held.selected,
        };
        let active = match bus.level(self.pads.sck) {
            PadLevel::Low => self.shape.idle_high,
            PadLevel::High => !self.shape.idle_high,
            PadLevel::Unknown => held.active,
        };
        let lines = SelectAndClock { selected, active };
        if let Some(last) = self.lines.replace(lines) {
            self.follow(bus, last, lines);
        }
        Attention::pads(PadMask::of(self.select).union(PadMask::of(self.pads.sck)))
    }
}
