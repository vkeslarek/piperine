//! The target side of I2C in Rust: a simulated chip that is a sensor.

use piperine_embedded::bus::I2cPins;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::BusId;
use piperine_embedded::interrupt::InterruptSource;

use crate::drivers::DriverHandle;
use crate::peripheral::{Attention, PadIndex, Peripheral, PeripheralBus};
use crate::simulated::Simulated;

/// What a controller asked of the target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetRequest {
    /// It wrote these bytes and ended the transaction, or turned it round.
    Written(Vec<u8>),
    /// It wants to read: the target holds the clock until `I2cTargetPort::reply`.
    Read,
}

/// A target at one address.
pub struct I2cTargetPort;

impl I2cTargetPort {
    /// The target of `address` on the pads `sda` and `scl`.
    pub fn new(_bus: BusId, _sda: PadIndex, _scl: PadIndex, _address: u8) -> I2cTargetPort {
        panic!("not built yet (mcu-toolkit T39): the target side of I2C")
    }

    /// Gives the bytes of a read, and lets the clock go.
    pub fn reply(&mut self, _bytes: Vec<u8>) {
        panic!("not built yet (mcu-toolkit T39): the reply of an I2C target")
    }

    /// Whether a request waits.
    pub fn is_done(&self) -> bool {
        panic!("not built yet (mcu-toolkit T39): the requests of an I2C controller")
    }

    /// Takes the oldest request.
    pub fn take(&mut self) -> Option<TargetRequest> {
        panic!("not built yet (mcu-toolkit T39): a request of an I2C controller")
    }

    /// The interrupt raised at each request.
    pub fn source(&self) -> InterruptSource {
        panic!("not built yet (mcu-toolkit T39): the interrupt of an I2C target")
    }
}

impl Peripheral for I2cTargetPort {
    /// Follows the lines, acknowledges its address and gives or takes the bits.
    fn advance(&mut self, _bus: &mut PeripheralBus<'_>) -> Attention {
        panic!("not built yet (mcu-toolkit T39): the bits of an I2C target")
    }
}

impl Simulated {
    /// Takes the bus and the two open-drain pins of `pins` as the target of the seven-bit `address`.
    pub fn i2c_target(&mut self, _pins: I2cPins, _address: u8) -> Result<DriverHandle<I2cTargetPort>, ConfigError> {
        panic!("not built yet (mcu-toolkit T39): the target side of I2C")
    }
}
