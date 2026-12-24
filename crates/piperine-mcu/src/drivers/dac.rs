//! The DAC: a code is an output of the firmware time.

use std::fmt;

use piperine_embedded::chip::ProvidesDac;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::dac::{AnalogOutput, DacConfig};
use piperine_embedded::description::DacPin;

use crate::simulated::Simulated;

/// A code over the range of the DAC; the output kept its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeOutOfRange {
    /// The code.
    pub code: u16,
    /// The greatest code.
    pub max_code: u16,
}

impl fmt::Display for CodeOutOfRange {
    /// Names the code and the range.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "the DAC code {} is out of the range 0..={}", self.code, self.max_code)
    }
}

impl std::error::Error for CodeOutOfRange {}

/// One output of the DAC.
pub struct SimulatedDac;

impl AnalogOutput for SimulatedDac {
    type Error = CodeOutOfRange;

    /// Sets the output to `code`.
    fn write(&mut self, _code: u16) -> Result<(), CodeOutOfRange> {
        panic!("not built yet (mcu-toolkit T28): the output of the DAC")
    }

    /// The greatest code.
    fn max_code(&self) -> u16 {
        panic!("not built yet (mcu-toolkit T28): the resolution of the DAC")
    }
}

impl ProvidesDac for Simulated {
    type Dac = SimulatedDac;

    /// Takes the channel of `pin`, at code 0.
    fn dac(&mut self, _pin: DacPin, _config: &DacConfig) -> Result<SimulatedDac, ConfigError> {
        panic!("not built yet (mcu-toolkit T28): a DAC output")
    }
}
