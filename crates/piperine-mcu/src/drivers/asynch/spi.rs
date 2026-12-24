//! The SPI bus and a device of it, awaited.

use piperine_embedded::asynch::ProvidesAsyncSpi;
use piperine_embedded::bus::{SpiConfig, SpiPins};
use piperine_embedded::chip::ProvidesSpi;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::hal::spi::{ErrorKind, Operation};
use piperine_embedded::hal_async::spi::{SpiBus, SpiDevice};

use crate::drivers::spi::{SimulatedSpi, SpiWord};
use crate::drivers::spi_device::SimulatedSpiDevice;
use crate::simulated::Simulated;

impl <W: SpiWord> SpiBus<W> for SimulatedSpi {
    /// Reads into `words`, sending zeros.
    async fn read(&mut self, _words: &mut [W]) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): a read of an SPI bus")
    }

    /// Sends `words`; what comes back is dropped.
    async fn write(&mut self, _words: &[W]) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): a write of an SPI bus")
    }

    /// Sends `write` while it reads into `read`; the shorter is extended.
    async fn transfer(&mut self, _read: &mut [W], _write: &[W]) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): a transfer of an SPI bus")
    }

    /// Sends `words` and replaces them by what comes back.
    async fn transfer_in_place(&mut self, _words: &mut [W]) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): a transfer of an SPI bus")
    }

    /// Waits until the bus is idle.
    async fn flush(&mut self) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): the flush of an SPI bus")
    }
}

impl <W: SpiWord> SpiDevice<W> for SimulatedSpiDevice {
    /// Selects, runs `operations`, flushes and deselects, also when the future is dropped.
    async fn transaction(&mut self, _operations: &mut [Operation<'_, W>]) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited transaction of an SPI device")
    }
}

impl ProvidesAsyncSpi for Simulated {
    type Spi = SimulatedSpi;

    /// The bus of `ProvidesSpi`, which can be awaited too.
    fn spi(&mut self, pins: SpiPins, config: &SpiConfig) -> Result<SimulatedSpi, ConfigError> {
        ProvidesSpi::spi(self, pins, config)
    }
}
