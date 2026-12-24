//! The ADC in its four forms, over the one sequencer of a converter: on demand, several channels at once, at an event of a
//! PWM, and at a rate into a buffer.
//!
//! A conversion under the converter's resolution is its code without the low bits.

use std::convert::Infallible;

use piperine_embedded::adc::{AdcConfig, AdcSequence, OneShot, SampleStream, TriggeredAdc};
use piperine_embedded::chip::{ProvidesAdc, ProvidesAdcSequence, ProvidesAdcStream, ProvidesTriggeredAdc};
use piperine_embedded::configuration::Hertz;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::AdcPin;
use piperine_embedded::power_pwm::TriggerSource;

use crate::drivers::DriverHandle;
use crate::peripherals::adc_sequencer::{AdcSequencer, SampledInput, StreamOverrun};
use crate::simulated::Simulated;

/// One input, converted on demand.
pub struct SimulatedAdc;

/// Several inputs, converted in one request.
pub struct SimulatedAdcSequence;

/// One input, converted at each event of a PWM.
pub struct SimulatedTriggeredAdc;

/// Inputs converted at a rate into a buffer.
pub struct SimulatedAdcStream;

impl SimulatedAdc {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<AdcSequencer> {
        panic!("not built yet (mcu-toolkit T27): the sequencer of an ADC input")
    }

    /// The input, as its sequencer takes it.
    pub fn input(&self) -> SampledInput {
        panic!("not built yet (mcu-toolkit T27): an ADC input")
    }

    /// The code of the configured resolution, from the converter's.
    pub fn code_of(&self, _converted: u32) -> u16 {
        panic!("not built yet (mcu-toolkit T27): the resolution of an ADC input")
    }
}

impl OneShot for SimulatedAdc {
    type Error = Infallible;

    /// Converts, and gives the code once it is there.
    fn read(&mut self) -> Result<u16, Infallible> {
        panic!("not built yet (mcu-toolkit T27): a conversion on demand")
    }

    /// The greatest code of the configured resolution.
    fn max_code(&self) -> u16 {
        panic!("not built yet (mcu-toolkit T27): the resolution of an ADC input")
    }
}

impl AdcSequence for SimulatedAdcSequence {
    type Error = Infallible;

    /// Converts every input once, in order, into `codes`.
    fn read(&mut self, _codes: &mut [u16]) -> Result<(), Infallible> {
        panic!("not built yet (mcu-toolkit T27): a sequence of conversions")
    }

    /// The greatest code of the configured resolution.
    fn max_code(&self) -> u16 {
        panic!("not built yet (mcu-toolkit T27): the resolution of an ADC input")
    }
}

impl TriggeredAdc for SimulatedTriggeredAdc {
    type Error = Infallible;

    /// The code of the last conversion that ended.
    fn latest(&self) -> Option<u16> {
        panic!("not built yet (mcu-toolkit T27): the last triggered conversion")
    }

    /// Waits for the end of the next conversion.
    fn next(&mut self) -> Result<u16, Infallible> {
        panic!("not built yet (mcu-toolkit T27): the next triggered conversion")
    }

    /// The greatest code of the configured resolution.
    fn max_code(&self) -> u16 {
        panic!("not built yet (mcu-toolkit T27): the resolution of an ADC input")
    }
}

impl SampleStream for SimulatedAdcStream {
    type Error = StreamOverrun;

    /// Waits for `codes` to fill, a round after another.
    fn read(&mut self, _codes: &mut [u16]) -> Result<(), StreamOverrun> {
        panic!("not built yet (mcu-toolkit T27): a stream of conversions")
    }

    /// The greatest code of the configured resolution.
    fn max_code(&self) -> u16 {
        panic!("not built yet (mcu-toolkit T27): the resolution of an ADC input")
    }
}

impl ProvidesAdc for Simulated {
    type Adc = SimulatedAdc;

    /// Takes the channel of `pin`.
    fn adc(&mut self, _pin: AdcPin, _config: &AdcConfig) -> Result<SimulatedAdc, ConfigError> {
        panic!("not built yet (mcu-toolkit T27): an ADC input")
    }
}

impl ProvidesAdcSequence for Simulated {
    type Sequence = SimulatedAdcSequence;

    /// Takes the channels of `pins`.
    fn adc_sequence(&mut self, _pins: &[AdcPin], _config: &AdcConfig) -> Result<SimulatedAdcSequence, ConfigError> {
        panic!("not built yet (mcu-toolkit T27): a sequence of ADC inputs")
    }
}

impl ProvidesTriggeredAdc for Simulated {
    type Triggered = SimulatedTriggeredAdc;

    /// Takes the channel of `pin`; each event of `source` starts a conversion.
    fn triggered_adc(&mut self, _pin: AdcPin, _source: TriggerSource, _config: &AdcConfig) -> Result<SimulatedTriggeredAdc, ConfigError> {
        panic!("not built yet (mcu-toolkit T27): a triggered ADC input")
    }
}

impl ProvidesAdcStream for Simulated {
    type Stream = SimulatedAdcStream;

    /// Takes the channels of `pins`, each converted `rate` times a second.
    fn adc_stream(&mut self, _pins: &[AdcPin], _rate: Hertz, _config: &AdcConfig) -> Result<SimulatedAdcStream, ConfigError> {
        panic!("not built yet (mcu-toolkit T27): a stream of an ADC")
    }
}
