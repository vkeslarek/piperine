//! The quadrature encoder.

use piperine_embedded::chip::ProvidesEncoder;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::TimerId;
use piperine_embedded::encoder::{EncoderConfig, EncoderPins, QuadratureEncoder};

use crate::simulated::Simulated;

/// A timer that counts an encoder.
pub struct SimulatedEncoder;

impl QuadratureEncoder for SimulatedEncoder {
    /// The count, four to a cycle.
    fn count(&self) -> i32 {
        panic!("not built yet (mcu-toolkit T34): the count of an encoder")
    }

    /// Sets the count to 0.
    fn reset(&mut self) {
        panic!("not built yet (mcu-toolkit T34): the reset of an encoder")
    }

    /// The changes of both inputs at once.
    fn illegal_jumps(&self) -> u32 {
        panic!("not built yet (mcu-toolkit T34): the illegal jumps of an encoder")
    }
}

impl ProvidesEncoder for Simulated {
    type Encoder = SimulatedEncoder;

    /// Takes `timer` and the two inputs of `pins`.
    fn encoder(&mut self, _timer: TimerId, _pins: EncoderPins, _config: &EncoderConfig) -> Result<SimulatedEncoder, ConfigError> {
        panic!("not built yet (mcu-toolkit T34): an encoder")
    }
}
