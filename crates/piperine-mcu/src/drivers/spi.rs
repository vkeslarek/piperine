//! The SPI controller as `embedded-hal` has it, for words of 8 and 16 bits.

use piperine_embedded::bus::{SpiConfig, SpiPins};
use piperine_embedded::chip::ProvidesSpi;
use piperine_embedded::configuration_error::{ConfigError, ConfigQuantity};
use piperine_embedded::description::PinFunction;
use piperine_embedded::hal::spi::{ErrorKind, ErrorType, SpiBus};

use crate::drivers::DriverHandle;
use crate::peripheral::{PadIndex, PadMask};
use crate::peripherals::spi_controller::{SpiController, SpiPads, SpiTransfer};
use crate::simulated::{Claim, Simulated};

/// A word a bus transfers.
pub trait SpiWord: Copy + 'static {
    /// Its bits.
    const BITS: u8;

    /// The word as the controller holds it.
    fn to_wire(self) -> u16;

    /// The word of the low `BITS` of `wire`.
    fn from_wire(wire: u16) -> Self;
}

impl SpiWord for u8 {
    const BITS: u8 = 8;

    /// The byte, in the low bits.
    fn to_wire(self) -> u16 {
        u16::from(self)
    }

    /// The low byte.
    fn from_wire(wire: u16) -> u8 {
        wire.to_le_bytes()[0]
    }
}

impl SpiWord for u16 {
    const BITS: u8 = 16;

    /// The word itself.
    fn to_wire(self) -> u16 {
        self
    }

    /// The word itself.
    fn from_wire(wire: u16) -> u16 {
        wire
    }
}

/// A bus: the clock and the two data lines. A chip select and a delay make a device of it (`SimulatedSpiDevice`).
pub struct SimulatedSpi {
    /// The hold on the controller.
    handle: DriverHandle<SpiController>,
}

impl SimulatedSpi {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<SpiController> {
        &self.handle
    }

    /// Sends `words` and waits for the end of the transfer by the clock; gives what came back when `receive`.
    fn exchange(&mut self, words: Vec<u16>, bits: u8, receive: bool) -> Result<Vec<u16>, ErrorKind> {
        self.handle.wait(SpiController::is_done);
        if words.is_empty() {
            return Ok(Vec::new());
        }
        self.handle.change(|controller| controller.start_timed(SpiTransfer { words, bits, receive }));
        if let Some(end) = self.handle.ask(|controller| controller.ends_at()) {
            self.handle.clock().block_until(Some(end), PadMask::NONE, &mut |now| now >= end);
            self.handle.change(|_| ());
        }
        self.handle.ask(SpiController::take)
    }
}

impl ErrorType for SimulatedSpi {
    type Error = ErrorKind;
}

impl<W: SpiWord> SpiBus<W> for SimulatedSpi {
    /// Reads into `words`, sending zeros.
    fn read(&mut self, words: &mut [W]) -> Result<(), ErrorKind> {
        let received = self.exchange(vec![0; words.len()], W::BITS, true)?;
        for (word, wire) in words.iter_mut().zip(received) {
            *word = W::from_wire(wire);
        }
        Ok(())
    }

    /// Sends `words`; what comes back is dropped.
    fn write(&mut self, words: &[W]) -> Result<(), ErrorKind> {
        self.exchange(words.iter().map(|word| word.to_wire()).collect(), W::BITS, false).map(drop)
    }

    /// Sends `write` while it reads into `read`; the shorter is extended.
    fn transfer(&mut self, read: &mut [W], write: &[W]) -> Result<(), ErrorKind> {
        let mut words: Vec<u16> = write.iter().map(|word| word.to_wire()).collect();
        words.resize(write.len().max(read.len()), 0);
        let received = self.exchange(words, W::BITS, !read.is_empty())?;
        for (word, wire) in read.iter_mut().zip(received) {
            *word = W::from_wire(wire);
        }
        Ok(())
    }

    /// Sends `words` and replaces them by what comes back.
    fn transfer_in_place(&mut self, words: &mut [W]) -> Result<(), ErrorKind> {
        let received = self.exchange(words.iter().map(|word| word.to_wire()).collect(), W::BITS, true)?;
        for (word, wire) in words.iter_mut().zip(received) {
            *word = W::from_wire(wire);
        }
        Ok(())
    }

    /// Waits until the bus is idle.
    fn flush(&mut self) -> Result<(), ErrorKind> {
        self.handle.wait(SpiController::is_done);
        Ok(())
    }
}

impl ProvidesSpi for Simulated {
    type Spi = SimulatedSpi;

    /// Takes the bus and the pins of `pins`.
    fn spi(&mut self, pins: SpiPins, config: &SpiConfig) -> Result<SimulatedSpi, ConfigError> {
        if config.frequency.0 == 0 {
            return Err(ConfigError::OutOfRange { what: ConfigQuantity::Frequency, asked: 0, limit: 1 });
        }
        self.claim(Claim::Bus(pins.bus), "an SPI controller")?;
        self.claim(Claim::Pin(pins.sck, PinFunction::Output), "the clock of an SPI controller")?;
        if let Some(mosi) = pins.mosi {
            self.claim(Claim::Pin(mosi, PinFunction::Output), "the MOSI of an SPI controller")?;
        }
        if let Some(miso) = pins.miso {
            self.claim(Claim::Pin(miso, PinFunction::Input), "the MISO of an SPI controller")?;
        }
        let pads = SpiPads { sck: PadIndex::of(pins.sck), mosi: pins.mosi.map(PadIndex::of), miso: pins.miso.map(PadIndex::of) };
        let resolution = self.clock().timing().resolution;
        let peripheral = self.clock().attach(SpiController::new(pins.bus, pads, config, resolution));
        let handle = DriverHandle::new(self.clock(), peripheral);
        handle.change(|_| ());
        Ok(SimulatedSpi { handle })
    }
}
