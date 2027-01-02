//! An ADC input, awaited.

use std::convert::Infallible;

use piperine_embedded::adc::{AdcConfig, AsyncOneShot, OneShot};
use piperine_embedded::asynch::ProvidesAsyncAdc;
use piperine_embedded::chip::ProvidesAdc;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::AdcPin;

use crate::drivers::adc::SimulatedAdc;
use crate::drivers::asynch::UnfinishedWork;
use crate::peripherals::adc_sequencer::AdcSequencer;
use crate::simulated::Simulated;

impl AsyncOneShot for SimulatedAdc {
    type Error = Infallible;

    /// Converts, and gives the code once it is there. Dropped before, it leaves the queue. After the end of the run there is
    /// no conversion: it gives 0 to a firmware whose outputs reach no circuit, as the blocking form does.
    async fn read(&mut self) -> Result<u16, Infallible> {
        let (handle, input) = (self.handle(), self.input());
        let request = handle.change(|sequencer| sequencer.start(&[input]));
        let work = UnfinishedWork::on(handle, |sequencer: &mut AdcSequencer| sequencer.cancel(request));
        if !handle.end_of_work(AdcSequencer::source(input.pin), |sequencer: &AdcSequencer| sequencer.is_done(request)).await {
            return Ok(0);
        }
        let round = handle.ask(|sequencer| sequencer.take(request));
        // The request is over: dropping the work takes it out of the sequencer.
        drop(work);
        match round {
            Some(Ok(codes)) if codes.len() == 1 => Ok(self.code_of(codes[0])),
            other => panic!("the conversion of pin {} ended with {other:?}, not with one code", input.pin.pin().0),
        }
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
