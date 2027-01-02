//! The I2C controller as `embedded-hal` has it.

use piperine_embedded::bus::{I2cConfig, I2cPins};
use piperine_embedded::chip::ProvidesI2c;
use piperine_embedded::configuration_error::{ConfigError, ConfigQuantity};
use piperine_embedded::description::PinFunction;
use piperine_embedded::hal::i2c::{ErrorKind, ErrorType, I2c, Operation, SevenBitAddress, TenBitAddress};

use crate::drivers::DriverHandle;
use crate::peripheral::PadIndex;
use crate::peripherals::i2c_controller::{I2cAddress, I2cController, I2cOperation};
use crate::simulated::{Claim, Simulated};

/// A controller on its two open-drain pins.
pub struct SimulatedI2c {
    /// The hold on the controller.
    handle: DriverHandle<I2cController>,
}

impl SimulatedI2c {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<I2cController> {
        &self.handle
    }

    /// Runs `operations` as one transaction with the target at `address`, and waits for its end.
    fn run(&mut self, address: I2cAddress, operations: &mut [Operation<'_>]) -> Result<(), ErrorKind> {
        let asked = operations
            .iter()
            .map(|operation| match operation {
                Operation::Read(buffer) => I2cOperation::Read(buffer.len()),
                Operation::Write(bytes) => I2cOperation::Write(bytes.to_vec()),
            })
            .collect();
        self.handle.wait(I2cController::is_done);
        self.handle.change(|controller| controller.start(address, asked));
        self.handle.wait(I2cController::is_done);
        let mut read = self.handle.ask(I2cController::take)?.into_iter();
        for operation in operations {
            if let Operation::Read(buffer) = operation
                && let Some(bytes) = read.next()
            {
                buffer.copy_from_slice(&bytes);
            }
        }
        Ok(())
    }
}

impl ErrorType for SimulatedI2c {
    type Error = ErrorKind;
}

impl I2c<SevenBitAddress> for SimulatedI2c {
    /// Runs `operations` as one transaction.
    fn transaction(&mut self, address: SevenBitAddress, operations: &mut [Operation<'_>]) -> Result<(), ErrorKind> {
        self.run(I2cAddress::SevenBit(address), operations)
    }
}

impl I2c<TenBitAddress> for SimulatedI2c {
    /// Runs `operations` as one transaction.
    fn transaction(&mut self, address: TenBitAddress, operations: &mut [Operation<'_>]) -> Result<(), ErrorKind> {
        self.run(I2cAddress::TenBit(address), operations)
    }
}

impl ProvidesI2c for Simulated {
    type I2c = SimulatedI2c;

    /// Takes the bus and the two pins of `pins`.
    fn i2c(&mut self, pins: I2cPins, config: &I2cConfig) -> Result<SimulatedI2c, ConfigError> {
        if config.frequency.0 == 0 {
            return Err(ConfigError::OutOfRange { what: ConfigQuantity::Frequency, asked: 0, limit: 1 });
        }
        self.claim(Claim::Bus(pins.bus), "an I2C controller")?;
        self.claim(Claim::Pin(pins.sda, PinFunction::OpenDrain), "the data line of an I2C controller")?;
        self.claim(Claim::Pin(pins.scl, PinFunction::OpenDrain), "the clock line of an I2C controller")?;
        let resolution = self.clock().timing().resolution;
        let controller = I2cController::new(pins.bus, PadIndex::of(pins.sda), PadIndex::of(pins.scl), config, resolution);
        let peripheral = self.clock().attach(controller);
        Ok(SimulatedI2c { handle: DriverHandle::new(self.clock(), peripheral) })
    }
}
