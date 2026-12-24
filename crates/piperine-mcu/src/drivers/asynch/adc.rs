//! An ADC input, awaited.

use std::convert::Infallible;

use piperine_embedded::adc::{AdcConfig, AsyncOneShot, OneShot};
use piperine_embedded::asynch::ProvidesAsyncAdc;
use piperine_embedded::chip::ProvidesAdc;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::AdcPin;

use crate::drivers::adc::SimulatedAdc;
use crate::simulated::Simulated;

impl AsyncOneShot for SimulatedAdc {
    type Error = Infallible;

    /// Converts, and gives the code once it is there.
    async fn read(&mut self) -> Result<u16, Infallible> {
        panic!("not built yet (mcu-toolkit T52): an awaited conversion")
    }

    /// The greatest code of the configured resolution.
    fn max_code(&self) -> u16 {
        OneShot::max_code(self)
    }
}

impl ProvidesAsyncAdc for Simulated {
    type Adc = SimulatedAdc;

    /// The input of `ProvidesAdc`, which can be awaited too.
    fn adc(&mut self, pin: AdcPin, config: &AdcConfig) -> Result<SimulatedAdc, ConfigError> {
        ProvidesAdc::adc(self, pin, config)
    }
}
