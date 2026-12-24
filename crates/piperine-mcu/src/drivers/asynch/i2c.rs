//! The I2C controller, awaited.

use piperine_embedded::asynch::ProvidesAsyncI2c;
use piperine_embedded::bus::{I2cConfig, I2cPins};
use piperine_embedded::chip::ProvidesI2c;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::hal::i2c::{ErrorKind, Operation, SevenBitAddress, TenBitAddress};
use piperine_embedded::hal_async::i2c::I2c;

use crate::drivers::i2c::SimulatedI2c;
use crate::simulated::Simulated;

impl I2c<SevenBitAddress> for SimulatedI2c {
    /// Runs `operations` as one transaction.
    async fn transaction(&mut self, _address: SevenBitAddress, _operations: &mut [Operation<'_>]) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited I2C transaction")
    }
}

impl I2c<TenBitAddress> for SimulatedI2c {
    /// Runs `operations` as one transaction.
    async fn transaction(&mut self, _address: TenBitAddress, _operations: &mut [Operation<'_>]) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited I2C transaction")
    }
}

impl ProvidesAsyncI2c for Simulated {
    type I2c = SimulatedI2c;

    /// The controller of `ProvidesI2c`, which can be awaited too.
    fn i2c(&mut self, pins: I2cPins, config: &I2cConfig) -> Result<SimulatedI2c, ConfigError> {
        ProvidesI2c::i2c(self, pins, config)
    }
}
