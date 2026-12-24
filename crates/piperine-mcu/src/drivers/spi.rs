//! The SPI controller as `embedded-hal` has it, for words of 8 and 16 bits.

use piperine_embedded::bus::{SpiConfig, SpiPins};
use piperine_embedded::chip::ProvidesSpi;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::hal::spi::{ErrorKind, ErrorType, SpiBus};

use crate::drivers::DriverHandle;
use crate::peripherals::spi_controller::SpiController;
use crate::simulated::Simulated;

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
pub struct SimulatedSpi;

impl SimulatedSpi {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<SpiController> {
        panic!("not built yet (mcu-toolkit T37): the SPI controller")
    }
}

impl ErrorType for SimulatedSpi {
    type Error = ErrorKind;
}

impl <W: SpiWord> SpiBus<W> for SimulatedSpi {
    /// Reads into `words`, sending zeros.
    fn read(&mut self, _words: &mut [W]) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T37): a read of an SPI bus")
    }

    /// Sends `words`; what comes back is dropped.
    fn write(&mut self, _words: &[W]) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T37): a write of an SPI bus")
    }

    /// Sends `write` while it reads into `read`; the shorter is extended.
    fn transfer(&mut self, _read: &mut [W], _write: &[W]) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T37): a transfer of an SPI bus")
    }

    /// Sends `words` and replaces them by what comes back.
    fn transfer_in_place(&mut self, _words: &mut [W]) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T37): a transfer of an SPI bus")
    }

    /// Waits until the bus is idle.
    fn flush(&mut self) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T37): the flush of an SPI bus")
    }
}

impl ProvidesSpi for Simulated {
    type Spi = SimulatedSpi;

    /// Takes the bus and the pins of `pins`.
    fn spi(&mut self, _pins: SpiPins, _config: &SpiConfig) -> Result<SimulatedSpi, ConfigError> {
        panic!("not built yet (mcu-toolkit T37): an SPI controller")
    }
}
