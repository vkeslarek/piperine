//! The devices of the solver target `crossing_rules`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, HIGH, LOW};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, CrossingSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage,
    Read, ReactionSpecification, TermEnd, TermOperator, TermSpecification, ToleranceSource, Write,
};

use crate::examples::ShapeParts;

const ORIGIN: &str = "crossing_rules.rs";
const ONE_PS: [u8; 8] = 1.0e-12f64.to_le_bytes();

// ─── Devices ────────────────────────────────────────────────────────────────

/// A source of 0 V that a reaction on `START` raises to 1 V: the operating point's first
/// round solves 0 V, the instant after it commits `hi`, and the next round solves 1 V.
/// pins: p=0 (PORT continuous); f=1 (PRIVATE continuous); hi=2 (PRIVATE BIT, init LOW);
///       start=3 (GLOBAL START)
/// terms: T0 FLOW{p, GROUND} "i" = f, T1 FLOW{f, GROUND} "eq" = v(p) − (hi ? 1 : 0)
/// fn 0: reads [p, f, hi] writes [T0, T1] partials (0<-f) (1<-p)
/// reaction 0: on [start] writes [S0 {hi}]; hi <- HIGH, no delay
pub struct Riser;
static RISER: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for Riser {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, CrossingRulesShapes::riser_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Riser, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let level = if frame.read::<u8>(ReadPosition::at(2))? == HIGH[0] { 1.0 } else { 0.0 };
        let (p, f) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
        frame.write(WritePosition::at(0), &f)?;
        frame.write(WritePosition::at(1), &(p - level))?;
        frame.partials(&[1.0, 1.0])
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        frame.commit_site(CommitSiteIndex::at(0)).commit(&HIGH, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

/// A comparator whose `ttol` and `etol` are its own params (ABI §6.4, a crossing's tolerance sources).
/// pins: ttol=0, etol=1 (PARAM F64, 1 ps); inp=2, inn=3 (PORT continuous); up=4 (PRIVATE event)
/// crossings: W0 "rise" -> up, tolerances from pins 0 and 1
/// fn 0: reads [inp, inn] writes [W0] partials (0<-0) (0<-1)
pub struct ToleranceWatch;
static TOL: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for ToleranceWatch {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, CrossingRulesShapes::tolerance_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ToleranceWatch, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let error = ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?;
        frame.write(WritePosition::at(0), &error)?;
        frame.partials(&[1.0, -1.0])
    }
}

/// A crossing on `ln(v(inp) - v(inn))`, so its value is not finite where `inp` is not above `inn`; the partials there are
/// zero. Pins and tolerances are `ToleranceWatch`'s.
pub struct LogWatch;
static LOG: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for LogWatch {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, CrossingRulesShapes::tolerance_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((LogWatch, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let error = ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?;
        frame.write(WritePosition::at(0), &error.ln())?;
        let slope = if error > 0.0 { error.recip() } else { 0.0 };
        frame.partials(&[slope, -slope])
    }
}

impl LogWatch {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<LogWatch>(&LOG, "LogComparator")
    }
}

impl Riser {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Riser>(&RISER, "Riser")
    }
}

impl ToleranceWatch {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<ToleranceWatch>(&TOL, "TolComparator")
    }
}

/// The shapes the `crossing_rules` devices are built from.
pub struct CrossingRulesShapes;

impl CrossingRulesShapes {
    /// The shape of `Riser`, built once and shared by every instance.
    pub fn riser_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let f = builder.continuous_pin(ContinuousPinSpecification::new("f", Linkage::private()));
        let hi = builder.discrete_pin(DiscretePinSpecification::new("hi", &BIT, Linkage::private()).initial_value(&LOW));
        let start = builder.event_pin(EventPinSpecification::new("start", Linkage::start()));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground).origin(ORIGIN));
        let equation = builder.term(TermSpecification::new("eq", TermOperator::Direct, TermEnd::Pin(f), TermEnd::Ground).origin(ORIGIN));
        let mut code = FunctionSpecification::new("v").origin(ORIGIN);
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_f = code.read::<f64>(Read::continuous_pin_value(f));
        code.read::<u8>(Read::discrete_pin_value(hi));
        let write_current = code.write::<f64>(Write::term_value(current));
        let write_equation = code.write::<f64>(Write::term_value(equation));
        code.partial(write_current, read_f);
        code.partial(write_equation, read_p);
        builder.function(code);
        let mut rise = ReactionSpecification::new("rise").origin(ORIGIN);
        rise.triggered_by(start);
        rise.commit_site(CommitSiteSpecification::discrete_pin(hi, 0, 1));
        builder.reaction(rise);
        builder.freeze().expect("the riser freezes")
    }

    /// The shape of `ToleranceWatch`, built once and shared by every instance.
    pub fn tolerance_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let ttol = ShapeParts::real_parameter(&mut builder, "ttol", Some(&ONE_PS));
        let etol = ShapeParts::real_parameter(&mut builder, "etol", Some(&ONE_PS));
        let inp = builder.continuous_pin(ContinuousPinSpecification::new("inp", Linkage::port(0)));
        let inn = builder.continuous_pin(ContinuousPinSpecification::new("inn", Linkage::port(1)));
        let up = builder.event_pin(EventPinSpecification::new("up", Linkage::private()));
        let rise = builder.crossing(
            CrossingSpecification::new("rise", up).origin(ORIGIN).time_tolerance(ToleranceSource::Pin(ttol)).value_tolerance(ToleranceSource::Pin(etol)),
        );
        let mut code = FunctionSpecification::new("e").origin(ORIGIN);
        let read_inp = code.read::<f64>(Read::continuous_pin_value(inp));
        let read_inn = code.read::<f64>(Read::continuous_pin_value(inn));
        let write = code.write::<f64>(Write::crossing_value(rise));
        code.partial(write, read_inp);
        code.partial(write, read_inn);
        builder.function(code);
        builder.freeze().expect("the tolerance watch freezes")
    }
}
