//! The devices of the solver target `protocol_crossings`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, HIGH, LOW};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, CrossingSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage,
    Read, ReactionSpecification, ToleranceSource, Write,
};

use crate::examples::ShapeParts;

const ORIGIN: &str = "protocol_crossings.rs";
const ONE_PS: [u8; 8] = 1.0e-12f64.to_le_bytes();
const ONE_US: [u8; 8] = 1.0e-6f64.to_le_bytes();
const VTH: [u8; 8] = 0.999f64.to_le_bytes();

/// A comparator whose `ttol` and `etol` are its own params (ABI §6.4, a crossing's tolerance sources).
/// pins: ttol=0, etol=1 (PARAM F64); inp=2, inn=3 (PORT continuous); out=4 (PORT BIT, init LOW);
///       up=5 (PRIVATE event)
/// crossings: W0 "rise" -> up, tolerances from pins 0 and 1
/// fn 0: reads [inp, inn] writes [W0] partials (0<-0) (0<-1);  reaction 0: on [up] out <- HIGH
pub struct ToleranceComparator;
static TOL: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for ToleranceComparator {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ProtocolCrossingsShapes::tolerance_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ToleranceComparator, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let error = ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?;
        frame.write(WritePosition::at(0), &error)?;
        frame.partials(&[1.0, -1.0])
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        frame.commit_site(CommitSiteIndex::at(0)).commit(&HIGH, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

/// A `CROSS` watch on a curved function of time: `e = 1 − exp(−t/tau) − vth`, concave, so the
/// secant of a bracket always lands past the crossing.
/// pins: tau=0, vth=1 (PARAM F64); up=2 (PRIVATE event)
/// crossings: W0 "rise" -> up;  fn 0: reads [TIME, tau, vth] writes [W0]
pub struct Saturating;
static SAT: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for Saturating {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ProtocolCrossingsShapes::saturating_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Saturating, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (t, tau, vth) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        frame.write(WritePosition::at(0), &(1.0 - (-t / tau).exp() - vth))
    }
}

impl Saturating {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Saturating>(&SAT, "Saturating")
    }
}

impl ToleranceComparator {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<ToleranceComparator>(&TOL, "TolComparator")
    }
}

/// The shapes the `protocol_crossings` devices are built from.
pub struct ProtocolCrossingsShapes;

impl ProtocolCrossingsShapes {
    /// The shape of `ToleranceComparator`, built once and shared by every instance.
    pub fn tolerance_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let ttol = ShapeParts::real_parameter(&mut builder, "ttol", Some(&ONE_PS));
        let etol = ShapeParts::real_parameter(&mut builder, "etol", Some(&ONE_PS));
        let inp = builder.continuous_pin(ContinuousPinSpecification::new("inp", Linkage::port(0)));
        let inn = builder.continuous_pin(ContinuousPinSpecification::new("inn", Linkage::port(1)));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(2)).initial_value(&LOW));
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
        let mut reaction = ReactionSpecification::new("up").origin(ORIGIN);
        reaction.triggered_by(up);
        reaction.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1));
        builder.reaction(reaction);
        builder.freeze().expect("the tolerance comparator freezes")
    }

    /// The shape of `Saturating`, built once and shared by every instance.
    pub fn saturating_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let tau = ShapeParts::real_parameter(&mut builder, "tau", Some(&ONE_US));
        let vth = ShapeParts::real_parameter(&mut builder, "vth", Some(&VTH));
        let up = builder.event_pin(EventPinSpecification::new("up", Linkage::private()));
        let rise = builder.crossing(CrossingSpecification::new("rise", up).origin(ORIGIN));
        let mut code = FunctionSpecification::new("e").origin(ORIGIN);
        code.read::<f64>(Read::time());
        code.read::<f64>(Read::discrete_pin_value(tau));
        code.read::<f64>(Read::discrete_pin_value(vth));
        code.write::<f64>(Write::crossing_value(rise));
        builder.function(code);
        builder.freeze().expect("the saturating crossing freezes")
    }
}
