//! The device of the solver target `term_rates`: a reaction that reads the time derivative of its input at the accepted point where
//! it runs, through the pin whose equation is that derivative (ABI §6.1).

use std::cell::RefCell;
use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read, ReactionSpecification, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::examples::ShapeParts;

const ORIGIN: &str = "term_rates.rs";

/// What the reaction read in one run.
#[derive(Clone, Copy, Debug)]
pub struct ReadRate {
    /// The time of the instant.
    pub time: f64,
    /// The potential of the input.
    pub input: f64,
    /// The rate of the input, in volts per second.
    pub rate: f64,
}

thread_local! {
    /// What the reaction of `RateWatch` read on this thread, one entry per run.
    pub static RATES: RefCell<Vec<ReadRate>> = const { RefCell::new(Vec::new()) };
}

/// Holds on a private pin the time derivative of the potential of `input`, and logs it at every `SETTLE`.
/// pins: input=0 (PORT), rate=1 (PRIVATE); settle=0 (GLOBAL SETTLE event)
/// terms: T0 DIRECT{rate, GROUND} "d0.rate", T1 TIME_DERIVATIVE{rate, GROUND} "d0.state": `rate - d/dt(input) = 0`
/// fn 0 "derivative": reads [input, rate] writes [T0, T1] partials (T0←rate) (T1←input)
/// reaction 0 "watch": on [settle] reads [TIME, input, rate]
pub struct RateWatch;
static WATCH: OnceLock<RawDeviceType> = OnceLock::new();

impl RateWatch {
    /// The shape of `RateWatch`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let input = builder.continuous_pin(ContinuousPinSpecification::new("input", Linkage::port(0)));
        let rate = builder.continuous_pin(ContinuousPinSpecification::new("rate", Linkage::private()));
        let settle = builder.event_pin(EventPinSpecification::new("settle", Linkage::settle()));
        let held = builder.term(TermSpecification::new("d0.rate", TermOperator::Direct, TermEnd::Pin(rate), TermEnd::Ground).origin(ORIGIN));
        let state = builder.term(TermSpecification::new("d0.state", TermOperator::TimeDerivative, TermEnd::Pin(rate), TermEnd::Ground).origin(ORIGIN));
        let mut derivative = FunctionSpecification::new("derivative").origin(ORIGIN);
        let read_input = derivative.read::<f64>(Read::continuous_pin_value(input));
        let read_rate = derivative.read::<f64>(Read::continuous_pin_value(rate));
        let write_held = derivative.write::<f64>(Write::term_value(held));
        let write_state = derivative.write::<f64>(Write::term_value(state));
        derivative.partial(write_held, read_rate);
        derivative.partial(write_state, read_input);
        builder.function(derivative);
        let mut watch = ReactionSpecification::new("watch").origin(ORIGIN);
        watch.triggered_by(settle);
        watch.read::<f64>(Read::time());
        watch.read::<f64>(Read::continuous_pin_value(input));
        watch.read::<f64>(Read::continuous_pin_value(rate));
        builder.reaction(watch);
        builder.freeze().expect("the rate watch freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<RateWatch>(&WATCH, "RateWatch")
    }

    /// Empties the log of what the reaction read, and returns what it held.
    pub fn take_log() -> Vec<ReadRate> {
        RATES.with(|log| std::mem::take(&mut *log.borrow_mut()))
    }
}

impl DeviceImplementation for RateWatch {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, RateWatch::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((RateWatch, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (input, rate) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
        frame.write(WritePosition::at(0), &rate)?;
        frame.write(WritePosition::at(1), &(-input))?;
        frame.partials(&[1.0, -1.0])
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let read = ReadRate { time: frame.read::<f64>(ReadPosition::at(0))?, input: frame.read::<f64>(ReadPosition::at(1))?, rate: frame.read::<f64>(ReadPosition::at(2))? };
        RATES.with(|log| log.borrow_mut().push(read));
        Ok(ReactionOutcome::Continue)
    }
}

/// [`RateWatch`] as the front end writes it: no private pin, the derivative is the output of a term that names no pin, which
/// the solver gives its unknown because the reaction reads it (ABI §6.1.3).
/// pins: input=0 (PORT); settle=0 (GLOBAL SETTLE event)
/// terms: T0 TIME_DERIVATIVE{GROUND, GROUND} "d0.rate"
/// fn 0 "derivative": reads [input] writes [T0] partials (T0←input)
/// reaction 0 "watch": on [settle] reads [TIME, input, T0]
pub struct OutputRateWatch;
static OUTPUT_WATCH: OnceLock<RawDeviceType> = OnceLock::new();

impl OutputRateWatch {
    /// The shape of `OutputRateWatch`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let input = builder.continuous_pin(ContinuousPinSpecification::new("input", Linkage::port(0)));
        let settle = builder.event_pin(EventPinSpecification::new("settle", Linkage::settle()));
        let rate = builder.term(TermSpecification::new("d0.rate", TermOperator::TimeDerivative, TermEnd::Ground, TermEnd::Ground).origin(ORIGIN));
        let mut derivative = FunctionSpecification::new("derivative").origin(ORIGIN);
        let read_input = derivative.read::<f64>(Read::continuous_pin_value(input));
        let write = derivative.write::<f64>(Write::term_value(rate));
        derivative.partial(write, read_input);
        builder.function(derivative);
        let mut watch = ReactionSpecification::new("watch").origin(ORIGIN);
        watch.triggered_by(settle);
        watch.read::<f64>(Read::time());
        watch.read::<f64>(Read::continuous_pin_value(input));
        watch.read::<f64>(Read::term_output(rate));
        builder.reaction(watch);
        builder.freeze().expect("the rate watch of an output freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<OutputRateWatch>(&OUTPUT_WATCH, "OutputRateWatch")
    }
}

impl DeviceImplementation for OutputRateWatch {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, OutputRateWatch::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((OutputRateWatch, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let input = ShapeParts::real(frame, 0)?;
        frame.write(WritePosition::at(0), &input)?;
        frame.partials(&[1.0])
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        RateWatch.react(reaction, frame)
    }
}

/// A term whose value reads its own output: an equation, which the contract refuses a term that names no pin (ABI §6.1.3).
/// pins: input=0 (PORT)
/// terms: T0 TIME_DERIVATIVE{GROUND, GROUND} "d0.rate" of `input + d0.rate`, T1 DIRECT{input, GROUND} of `d0.rate`
pub struct SelfReadingRate;
static SELF_READING: OnceLock<RawDeviceType> = OnceLock::new();

impl SelfReadingRate {
    /// The shape of `SelfReadingRate`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let input = builder.continuous_pin(ContinuousPinSpecification::new("input", Linkage::port(0)));
        let rate = builder.term(TermSpecification::new("d0.rate", TermOperator::TimeDerivative, TermEnd::Ground, TermEnd::Ground).origin(ORIGIN));
        let flow = builder.term(TermSpecification::new("b0.flow", TermOperator::Direct, TermEnd::Pin(input), TermEnd::Ground).origin(ORIGIN));
        let mut equation = FunctionSpecification::new("equation").origin(ORIGIN);
        let read_input = equation.read::<f64>(Read::continuous_pin_value(input));
        let read_rate = equation.read::<f64>(Read::term_output(rate));
        let write_rate = equation.write::<f64>(Write::term_value(rate));
        let write_flow = equation.write::<f64>(Write::term_value(flow));
        equation.partial(write_rate, read_input);
        equation.partial(write_rate, read_rate);
        equation.partial(write_flow, read_rate);
        builder.function(equation);
        builder.freeze().expect("the self reading rate freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<SelfReadingRate>(&SELF_READING, "SelfReadingRate")
    }
}

impl DeviceImplementation for SelfReadingRate {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, SelfReadingRate::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((SelfReadingRate, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (input, rate) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
        frame.write(WritePosition::at(0), &(input + rate))?;
        frame.write(WritePosition::at(1), &rate)?;
        frame.partials(&[1.0, 1.0, 1.0])
    }
}
