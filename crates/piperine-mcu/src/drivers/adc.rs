//! The ADC in its four forms, over the one sequencer of a converter: on demand, several channels at once, at an event of a
//! PWM, and at a rate into a buffer.
//!
//! A conversion under the converter's resolution is its code without the low bits.
//!
//! A call that the stop of the run releases gets no conversion: it gives 0, or leaves the buffer as it was, to a firmware
//! that is unwinding and whose outputs reach no circuit.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::convert::Infallible;
use std::rc::Rc;

use piperine_embedded::adc::{AdcConfig, AdcSequence, OneShot, SampleStream, TriggeredAdc};
use piperine_embedded::chip::{Chip, ProvidesAdc, ProvidesAdcSequence, ProvidesAdcStream, ProvidesTriggeredAdc};
use piperine_embedded::configuration::{Duration, Hertz};
use piperine_embedded::configuration_error::{ConfigError, ConfigQuantity};
use piperine_embedded::description::{AdcPin, PeripheralKind, PinFunction, TimerId};
use piperine_embedded::power_pwm::TriggerSource;

use crate::drivers::DriverHandle;
use crate::peripheral::PadIndex;
use crate::peripherals::adc_sequencer::{AdcSequencer, AdcTrigger, ConversionRequest, SampledInput, StreamOverrun};
use crate::peripherals::pwm_timer::PwmTimer;
use crate::simulated::{Claim, Simulated};
use crate::tick::{CallKind, Tick};

/// The codes a stream holds before a conversion finds it full.
const STREAM_BUFFER_CODES: usize = 1024;

/// The widths of a converter and of the codes its driver gives.
#[derive(Clone, Copy, Debug)]
struct AdcResolution {
    /// The bits of the converter.
    converter_bits: u8,
    /// The bits asked, at least one and at most those of the converter.
    bits: u8,
}

impl AdcResolution {
    /// The code of the asked width: that of the converter without its low bits.
    fn code_of(self, converted: u32) -> u16 {
        (converted >> (self.converter_bits - self.bits)) as u16
    }

    /// The greatest code of the asked width.
    fn max_code(self) -> u16 {
        ((1u32 << self.bits) - 1) as u16
    }
}

/// The times of a conversion, in ticks.
#[derive(Clone, Copy, Debug)]
struct AdcTimes {
    /// How long the switch is closed.
    sample: Tick,
    /// From the end of the sample to the code.
    conversion: Tick,
}

/// What a configuration was accepted as.
#[derive(Clone, Copy, Debug)]
struct AdcSetting {
    /// The widths.
    resolution: AdcResolution,
    /// The times.
    times: AdcTimes,
}

/// One input, converted on demand.
pub struct SimulatedAdc {
    /// The sequencer of the input's converter.
    handle: DriverHandle<AdcSequencer>,
    /// The input.
    input: SampledInput,
    /// The widths.
    resolution: AdcResolution,
}

/// Several inputs, converted in one request.
pub struct SimulatedAdcSequence {
    /// The sequencer of the inputs' converter.
    handle: DriverHandle<AdcSequencer>,
    /// The inputs, in the order given.
    inputs: Vec<SampledInput>,
    /// The widths.
    resolution: AdcResolution,
}

/// One input, converted at each event of a PWM.
pub struct SimulatedTriggeredAdc {
    /// The sequencer of the input's converter.
    handle: DriverHandle<AdcSequencer>,
    /// The request the event puts in the queue.
    request: ConversionRequest,
    /// The widths.
    resolution: AdcResolution,
}

/// Inputs converted at a rate into a buffer.
pub struct SimulatedAdcStream {
    /// The sequencer of the inputs' converter.
    handle: DriverHandle<AdcSequencer>,
    /// The request of the stream.
    request: ConversionRequest,
    /// The codes of a round already taken and not yet read.
    unread: VecDeque<u32>,
    /// The widths.
    resolution: AdcResolution,
}

impl DriverHandle<AdcSequencer> {
    /// Converts each of `inputs` once and waits for the codes, one per input; `None` when the wait was released.
    fn converted_round(&self, inputs: &[SampledInput]) -> Option<Vec<u32>> {
        let request = self.change(|sequencer| sequencer.start(inputs));
        let round = self.awaited_round(request);
        self.ask(|sequencer| sequencer.cancel(request));
        round.and_then(Result::ok)
    }

    /// Waits for a round of codes of `request` and takes it; `None` when the wait was released.
    fn awaited_round(&self, request: ConversionRequest) -> Option<Result<Vec<u32>, StreamOverrun>> {
        self.wait(|sequencer| sequencer.is_done(request));
        let round = self.ask(|sequencer| sequencer.take(request));
        assert!(round.is_some() || self.clock().is_released(), "the sequencer ended the wait of {request:?} with no code");
        round
    }
}

impl SimulatedAdc {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<AdcSequencer> {
        &self.handle
    }

    /// The input, as its sequencer takes it.
    pub fn input(&self) -> SampledInput {
        self.input
    }

    /// The code of the configured resolution, from the converter's.
    pub fn code_of(&self, converted: u32) -> u16 {
        self.resolution.code_of(converted)
    }
}

impl OneShot for SimulatedAdc {
    type Error = Infallible;

    /// Converts, and gives the code once it is there.
    fn read(&mut self) -> Result<u16, Infallible> {
        let round = self.handle.converted_round(&[self.input]);
        Ok(round.and_then(|codes| codes.first().copied()).map_or(0, |converted| self.resolution.code_of(converted)))
    }

    /// The greatest code of the configured resolution.
    fn max_code(&self) -> u16 {
        self.resolution.max_code()
    }
}

impl AdcSequence for SimulatedAdcSequence {
    type Error = Infallible;

    /// Converts every input once, in order, into `codes`. A buffer of another length than the inputs is a panic of the
    /// firmware naming both.
    fn read(&mut self, codes: &mut [u16]) -> Result<(), Infallible> {
        assert!(codes.len() == self.inputs.len(), "a sequence of {} inputs was read into a buffer of {} codes", self.inputs.len(), codes.len());
        if let Some(round) = self.handle.converted_round(&self.inputs) {
            for (code, converted) in codes.iter_mut().zip(round) {
                *code = self.resolution.code_of(converted);
            }
        }
        Ok(())
    }

    /// The greatest code of the configured resolution.
    fn max_code(&self) -> u16 {
        self.resolution.max_code()
    }
}

impl TriggeredAdc for SimulatedTriggeredAdc {
    type Error = Infallible;

    /// The code of the last conversion that ended. The question is a call of the kind register, so a loop that asks for
    /// the code and nothing else still advances the firmware time.
    fn latest(&self) -> Option<u16> {
        self.handle.clock().call(CallKind::Register);
        self.handle.ask(|sequencer| sequencer.latest(self.request)).map(|converted| self.resolution.code_of(converted))
    }

    /// Waits for the end of the next conversion: those that ended before this call and were not taken are dropped.
    fn next(&mut self) -> Result<u16, Infallible> {
        let request = self.request;
        self.handle.ask(|sequencer| while sequencer.take(request).is_some() {});
        let round = self.handle.awaited_round(request).and_then(Result::ok);
        Ok(round.and_then(|codes| codes.first().copied()).map_or(0, |converted| self.resolution.code_of(converted)))
    }

    /// The greatest code of the configured resolution.
    fn max_code(&self) -> u16 {
        self.resolution.max_code()
    }
}

impl SampleStream for SimulatedAdcStream {
    type Error = StreamOverrun;

    /// Waits for `codes` to fill, a round after another. An overrun drops what was taken and not read.
    fn read(&mut self, codes: &mut [u16]) -> Result<(), StreamOverrun> {
        for code in codes {
            if self.unread.is_empty() {
                match self.handle.awaited_round(self.request) {
                    Some(Ok(round)) => self.unread.extend(round),
                    Some(Err(overrun)) => return Err(overrun),
                    None => break,
                }
            }
            if let Some(converted) = self.unread.pop_front() {
                *code = self.resolution.code_of(converted);
            }
        }
        Ok(())
    }

    /// The greatest code of the configured resolution.
    fn max_code(&self) -> u16 {
        self.resolution.max_code()
    }
}

/// The chip, as the four forms of the ADC take its inputs, its converters and its timers.
struct AdcClaims<'a>(&'a mut Simulated);

impl AdcClaims<'_> {
    /// What `config` is on this chip: a resolution the converter has, the reference the package wires and a sample time
    /// the converter accepts; anything else is the error.
    fn setting(&self, config: &AdcConfig) -> Result<AdcSetting, ConfigError> {
        let limits = self.0.description().adc;
        let bits = config.resolution_bits.unwrap_or(limits.bits);
        if bits == 0 || bits > limits.bits {
            let limit = if bits == 0 { 1 } else { u64::from(limits.bits) };
            return Err(ConfigError::OutOfRange { what: ConfigQuantity::ResolutionBits, asked: u64::from(bits), limit });
        }
        if let Some(asked) = config.reference.filter(|asked| *asked != limits.reference) {
            return Err(ConfigError::ReferenceCannot { asked, wired: limits.reference });
        }
        if config.sample_time_ns < limits.minimum_sample_time_ns {
            let (asked, limit) = (u64::from(config.sample_time_ns), u64::from(limits.minimum_sample_time_ns));
            return Err(ConfigError::OutOfRange { what: ConfigQuantity::SampleTime, asked, limit });
        }
        let ticks = |nanoseconds: u32| self.0.clock().ticks(Duration::nanoseconds(u64::from(nanoseconds)));
        let times = AdcTimes { sample: ticks(config.sample_time_ns), conversion: ticks(limits.conversion_time_ns) };
        Ok(AdcSetting { resolution: AdcResolution { converter_bits: limits.bits, bits }, times })
    }

    /// Claims `pin` for `user` and turns its pad's digital input off: the input as the sequencer takes it.
    fn take(&mut self, pin: AdcPin, times: AdcTimes, user: &'static str) -> Result<SampledInput, ConfigError> {
        self.0.claim(Claim::AdcInput(pin), user)?;
        let pad = PadIndex::of(pin.pin());
        self.0.clock().on_bus(|bus| bus.sense(pad, false, bus.now()));
        Ok(SampledInput { pin, channel: self.0.description().adc_input(pin), sample: times.sample, conversion: times.conversion })
    }

    /// Takes every one of `pins`, which are of one converter and at least one.
    fn take_all(&mut self, pins: &[AdcPin], times: AdcTimes, user: &'static str) -> Result<Vec<SampledInput>, ConfigError> {
        let first = AdcClaims::converter(pins)?;
        if let Some(other) = pins.iter().find(|pin| pin.converter() != first) {
            return Err(ConfigError::PinCannot { pin: other.pin(), function: PinFunction::Adc { converter: first, channel: other.channel() } });
        }
        pins.iter().map(|pin| self.take(*pin, times, user)).collect()
    }

    /// The converter of the first of `pins`; no pin is a request of no channel.
    fn converter(pins: &[AdcPin]) -> Result<u8, ConfigError> {
        pins.first().map(AdcPin::converter).ok_or(ConfigError::OutOfRange { what: ConfigQuantity::ChannelCount, asked: 0, limit: 1 })
    }

    /// The sequencer of `converter`, made at its first use.
    fn sequencer(&mut self, converter: u8) -> Rc<RefCell<AdcSequencer>> {
        self.0.shared_peripheral(converter, || AdcSequencer::new(converter))
    }

    /// The hold on the sequencer of `converter`.
    fn handle(&mut self, converter: u8) -> DriverHandle<AdcSequencer> {
        let sequencer = self.sequencer(converter);
        DriverHandle::new(self.0.clock(), sequencer)
    }

    /// The hold on the timer of `timer`, which a PWM made: the plain timers are the instances from 0, the power timers
    /// follow them.
    fn trigger_timer(&mut self, timer: TimerId) -> Result<DriverHandle<PwmTimer>, ConfigError> {
        self.0.description().check_instance(timer.kind(), timer.index())?;
        let first = if timer.kind() == PeripheralKind::PowerTimer { self.0.description().peripherals.timers } else { 0 };
        let peripheral = self.0.shared_peripheral::<PwmTimer>(first + timer.index(), || {
            panic!("no PWM was made on {} {}: make the PWM before the ADC it triggers", timer.kind().name(), timer.index())
        });
        Ok(DriverHandle::new(self.0.clock(), peripheral))
    }

    /// The period of a stream of `channels` inputs at `rate` rounds a second, rounded up to a tick. A rate of 0, one over
    /// the converter's conversions a second, or one whose round does not fit in its period is the error.
    fn period(&self, channels: usize, rate: Hertz, times: AdcTimes) -> Result<Tick, ConfigError> {
        let channels = channels as u64;
        let second = self.0.clock().ticks(Duration::nanoseconds(1_000_000_000)).0;
        let round = channels.saturating_mul(times.sample.after(times.conversion).0).max(1);
        let limit = (u64::from(self.0.description().adc.maximum_rate.0) / channels).min(second / round);
        let asked = u64::from(rate.0);
        if asked == 0 || asked > limit {
            let limit = if asked == 0 { 1 } else { limit };
            return Err(ConfigError::OutOfRange { what: ConfigQuantity::SampleRate, asked, limit });
        }
        Ok(Tick(second.div_ceil(asked)))
    }
}

impl ProvidesAdc for Simulated {
    type Adc = SimulatedAdc;

    /// Takes the channel of `pin`.
    fn adc(&mut self, pin: AdcPin, config: &AdcConfig) -> Result<SimulatedAdc, ConfigError> {
        let mut claims = AdcClaims(self);
        let setting = claims.setting(config)?;
        let input = claims.take(pin, setting.times, "the ADC")?;
        Ok(SimulatedAdc { handle: claims.handle(pin.converter()), input, resolution: setting.resolution })
    }
}

impl ProvidesAdcSequence for Simulated {
    type Sequence = SimulatedAdcSequence;

    /// Takes the channels of `pins`.
    fn adc_sequence(&mut self, pins: &[AdcPin], config: &AdcConfig) -> Result<SimulatedAdcSequence, ConfigError> {
        let mut claims = AdcClaims(self);
        let setting = claims.setting(config)?;
        let converter = AdcClaims::converter(pins)?;
        let inputs = claims.take_all(pins, setting.times, "an ADC sequence")?;
        Ok(SimulatedAdcSequence { handle: claims.handle(converter), inputs, resolution: setting.resolution })
    }
}

impl ProvidesTriggeredAdc for Simulated {
    type Triggered = SimulatedTriggeredAdc;

    /// Takes the channel of `pin`; each event of `source` starts a conversion.
    fn triggered_adc(&mut self, pin: AdcPin, source: TriggerSource, config: &AdcConfig) -> Result<SimulatedTriggeredAdc, ConfigError> {
        let mut claims = AdcClaims(self);
        let setting = claims.setting(config)?;
        let timer = claims.trigger_timer(source.timer())?;
        let input = claims.take(pin, setting.times, "a triggered ADC")?;
        let sequencer = claims.sequencer(pin.converter());
        let handle = DriverHandle::new(claims.0.clock(), Rc::clone(&sequencer));
        let request = handle.change(|sequencer| sequencer.arm(input));
        timer.change(|timer| timer.subscribe(source.event(), Box::new(AdcTrigger { sequencer, request })));
        Ok(SimulatedTriggeredAdc { handle, request, resolution: setting.resolution })
    }
}

impl ProvidesAdcStream for Simulated {
    type Stream = SimulatedAdcStream;

    /// Takes the channels of `pins`, each converted `rate` times a second.
    fn adc_stream(&mut self, pins: &[AdcPin], rate: Hertz, config: &AdcConfig) -> Result<SimulatedAdcStream, ConfigError> {
        let mut claims = AdcClaims(self);
        let setting = claims.setting(config)?;
        let converter = AdcClaims::converter(pins)?;
        let period = claims.period(pins.len(), rate, setting.times)?;
        let inputs = claims.take_all(pins, setting.times, "an ADC stream")?;
        let handle = claims.handle(converter);
        let request = handle.change(|sequencer| sequencer.stream(&inputs, period, STREAM_BUFFER_CODES));
        Ok(SimulatedAdcStream { handle, request, unread: VecDeque::new(), resolution: setting.resolution })
    }
}
