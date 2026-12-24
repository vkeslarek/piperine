//! The sequencer of an ADC: one queue of conversions for the four ways to ask for one.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_embedded::description::AdcPin;
use piperine_embedded::interrupt::InterruptSource;
use piperine_embedded::power_pwm::PwmEvent;

use crate::peripheral::{Attention, EventListener, Peripheral, PeripheralBus};
use crate::tick::Tick;

/// An input to convert, and its times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SampledInput {
    /// The input.
    pub pin: AdcPin,
    /// Its place in the `adc` arrays of `McuIo` (`ChipDescription::adc_input`).
    pub channel: usize,
    /// How long the switch is closed.
    pub sample: Tick,
    /// From the end of the sample to the code.
    pub conversion: Tick,
}

/// A request of the sequencer, for the driver that made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ConversionRequest(pub u32);

/// A stream lost conversions: its buffer was full when one ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamOverrun;

/// The start of a conversion by an event of a PWM: what `PwmTimer::subscribe` takes.
pub struct AdcTrigger {
    /// The sequencer.
    pub sequencer: Rc<RefCell<AdcSequencer>>,
    /// The request that waits for the event (`AdcSequencer::arm`).
    pub request: ConversionRequest,
}

impl EventListener for AdcTrigger {
    /// Puts the conversion in the queue at the instant of the event.
    fn on_event(&mut self, _event: PwmEvent, at: Tick) {
        self.sequencer.borrow_mut().trigger(self.request, at);
    }
}

/// The conversions of one ADC, one after another. The codes are those of the converter, not yet of the resolution asked.
pub struct AdcSequencer;

impl AdcSequencer {
    /// The sequencer of converter `converter`, its queue empty.
    pub fn new(_converter: u8) -> AdcSequencer {
        panic!("not built yet (mcu-toolkit T26): the sequencer of an ADC")
    }

    /// Puts one conversion of each input in the queue, in order.
    pub fn start(&mut self, _inputs: &[SampledInput]) -> ConversionRequest {
        panic!("not built yet (mcu-toolkit T26): a conversion")
    }

    /// A request whose conversions `trigger` starts, one each time.
    pub fn arm(&mut self, _input: SampledInput) -> ConversionRequest {
        panic!("not built yet (mcu-toolkit T26): a triggered conversion")
    }

    /// Puts the conversion of `request` in the queue at `at`.
    pub fn trigger(&mut self, _request: ConversionRequest, _at: Tick) {
        panic!("not built yet (mcu-toolkit T26): the trigger of a conversion")
    }

    /// A request that converts `inputs` again and again, a round each `period`, into a buffer of `depth` codes.
    pub fn stream(&mut self, _inputs: &[SampledInput], _period: Tick, _depth: usize) -> ConversionRequest {
        panic!("not built yet (mcu-toolkit T26): a stream of conversions")
    }

    /// Whether `request` has a round of codes not taken yet.
    pub fn is_done(&self, _request: ConversionRequest) -> bool {
        panic!("not built yet (mcu-toolkit T26): the end of a conversion")
    }

    /// Takes the oldest round of codes of `request`, one per input; `None` when there is none.
    pub fn take(&mut self, _request: ConversionRequest) -> Option<Result<Vec<u32>, StreamOverrun>> {
        panic!("not built yet (mcu-toolkit T26): the codes of a request")
    }

    /// The code of the last conversion of `request` that ended, taken or not.
    pub fn latest(&self, _request: ConversionRequest) -> Option<u32> {
        panic!("not built yet (mcu-toolkit T26): the last code of a request")
    }

    /// Ends `request`: a conversion under way is dropped.
    pub fn cancel(&mut self, _request: ConversionRequest) {
        panic!("not built yet (mcu-toolkit T26): the end of a request")
    }

    /// The interrupt raised at the end of each conversion of `pin`.
    pub fn source(_pin: AdcPin) -> InterruptSource {
        panic!("not built yet (mcu-toolkit T26): the interrupt of a conversion")
    }
}

impl Peripheral for AdcSequencer {
    /// Closes and opens the switch, asks for the conversion and takes the code that echoes its number.
    fn advance(&mut self, _bus: &mut PeripheralBus<'_>) -> Attention {
        panic!("not built yet (mcu-toolkit T26): the conversions of an ADC")
    }
}
