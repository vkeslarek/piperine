//! The I2C controller, awaited.

use piperine_embedded::asynch::ProvidesAsyncI2c;
use piperine_embedded::bus::{I2cConfig, I2cPins};
use piperine_embedded::chip::ProvidesI2c;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::hal::i2c::{ErrorKind, Operation, SevenBitAddress, TenBitAddress};
use piperine_embedded::hal_async::i2c::I2c;

use crate::drivers::DriverHandle;
use crate::drivers::asynch::UnfinishedWork;
use crate::drivers::i2c::SimulatedI2c;
use crate::peripherals::i2c_controller::{I2cAddress, I2cController, I2cOperation};
use crate::simulated::Simulated;

impl DriverHandle<I2cController> {
    /// Runs `operations` as one transaction with the target at `address`. Dropped half way, the bus is released.
    async fn awaited(&self, address: I2cAddress, operations: &mut [Operation<'_>]) -> Result<(), ErrorKind> {
        let asked = operations
            .iter()
            .map(|operation| match operation {
                Operation::Read(buffer) => I2cOperation::Read(buffer.len()),
                Operation::Write(bytes) => I2cOperation::Write(bytes.to_vec()),
            })
            .collect();
        let source = self.ask(|controller| controller.source());
        self.change(|controller| controller.start(address, asked));
        let work = UnfinishedWork::on(self, I2cController::abort);
        if !self.end_of_work(source, I2cController::is_done).await {
            return Err(ErrorKind::Other);
        }
        work.finish();
        let read = self.ask(I2cController::take)?;
        let buffers = operations.iter_mut().filter_map(|operation| match operation {
            Operation::Read(buffer) => Some(buffer),
            Operation::Write(_) => None,
        });
        for (buffer, bytes) in buffers.zip(read) {
            buffer.copy_from_slice(&bytes);
        }
        Ok(())
    }
}

impl I2c<SevenBitAddress> for SimulatedI2c {
    /// Runs `operations` as one transaction.
    async fn transaction(&mut self, address: SevenBitAddress, operations: &mut [Operation<'_>]) -> Result<(), ErrorKind> {
        self.handle().awaited(I2cAddress::SevenBit(address), operations).await
    }
}

impl I2c<TenBitAddress> for SimulatedI2c {
    /// Runs `operations` as one transaction.
    async fn transaction(&mut self, address: TenBitAddress, operations: &mut [Operation<'_>]) -> Result<(), ErrorKind> {
        self.handle().awaited(I2cAddress::TenBit(address), operations).await
    }
}

impl ProvidesAsyncI2c for Simulated {
    type I2c = SimulatedI2c;

    /// The controller of `ProvidesI2c`, which can be awaited too.
    fn i2c(&mut self, pins: I2cPins, config: &I2cConfig) -> Result<SimulatedI2c, ConfigError> {
        ProvidesI2c::i2c(self, pins, config)
    }
}
