//! The I2C controller: one transaction at a time on two open-drain pads, bit by bit.

use piperine_embedded::bus::I2cConfig;
use piperine_embedded::description::BusId;
use piperine_embedded::hal::i2c::ErrorKind;
use piperine_embedded::interrupt::InterruptSource;

use crate::peripheral::{Attention, PadIndex, Peripheral, PeripheralBus};
use crate::tick::TickLength;

/// The address of a target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum I2cAddress {
    /// Seven bits.
    SevenBit(u8),
    /// Ten bits.
    TenBit(u16),
}

/// One operation of a transaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum I2cOperation {
    /// Reads this many bytes.
    Read(usize),
    /// Writes these bytes.
    Write(Vec<u8>),
}

/// The controller of one bus.
pub struct I2cController;

impl I2cController {
    /// The controller of `bus` on the pads `sda` and `scl`, both released.
    pub fn new(_bus: BusId, _sda: PadIndex, _scl: PadIndex, _config: &I2cConfig, _resolution: TickLength) -> I2cController {
        panic!("not built yet (mcu-toolkit T35): the I2C controller")
    }

    /// Starts a transaction, by the contract of `embedded_hal::i2c::I2c::transaction`.
    pub fn start(&mut self, _address: I2cAddress, _operations: Vec<I2cOperation>) {
        panic!("not built yet (mcu-toolkit T35): an I2C transaction")
    }

    /// Whether no transaction is under way.
    pub fn is_done(&self) -> bool {
        panic!("not built yet (mcu-toolkit T35): the end of an I2C transaction")
    }

    /// Takes the result of the last transaction: the bytes of each read, in order, or why it failed.
    pub fn take(&mut self) -> Result<Vec<Vec<u8>>, ErrorKind> {
        panic!("not built yet (mcu-toolkit T35): the result of an I2C transaction")
    }

    /// Drops the transaction under way and lets the bus go.
    pub fn abort(&mut self) {
        panic!("not built yet (mcu-toolkit T35): the end of an I2C transaction half way")
    }

    /// The interrupt raised at the end of a transaction.
    pub fn source(&self) -> InterruptSource {
        panic!("not built yet (mcu-toolkit T35): the interrupt of an I2C controller")
    }
}

impl Peripheral for I2cController {
    /// Drives and samples the lines at the bits' instants, and waits for a clock a target holds.
    fn advance(&mut self, _bus: &mut PeripheralBus<'_>) -> Attention {
        panic!("not built yet (mcu-toolkit T35): the bits of an I2C transaction")
    }
}
