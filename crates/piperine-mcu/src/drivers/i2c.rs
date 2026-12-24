//! The I2C controller as `embedded-hal` has it.

use piperine_embedded::bus::{I2cConfig, I2cPins};
use piperine_embedded::chip::ProvidesI2c;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::hal::i2c::{ErrorKind, ErrorType, I2c, Operation, SevenBitAddress, TenBitAddress};

use crate::drivers::DriverHandle;
use crate::peripherals::i2c_controller::I2cController;
use crate::simulated::Simulated;

/// A controller on its two open-drain pins.
pub struct SimulatedI2c;

impl SimulatedI2c {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<I2cController> {
        panic!("not built yet (mcu-toolkit T35): the I2C controller")
    }
}

impl ErrorType for SimulatedI2c {
    type Error = ErrorKind;
}

impl I2c<SevenBitAddress> for SimulatedI2c {
    /// Runs `operations` as one transaction.
    fn transaction(&mut self, _address: SevenBitAddress, _operations: &mut [Operation<'_>]) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T35): an I2C transaction")
    }
}

impl I2c<TenBitAddress> for SimulatedI2c {
    /// Runs `operations` as one transaction.
    fn transaction(&mut self, _address: TenBitAddress, _operations: &mut [Operation<'_>]) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T35): an I2C transaction")
    }
}

impl ProvidesI2c for Simulated {
    type I2c = SimulatedI2c;

    /// Takes the bus and the two pins of `pins`.
    fn i2c(&mut self, _pins: I2cPins, _config: &I2cConfig) -> Result<SimulatedI2c, ConfigError> {
        panic!("not built yet (mcu-toolkit T35): an I2C controller")
    }
}
