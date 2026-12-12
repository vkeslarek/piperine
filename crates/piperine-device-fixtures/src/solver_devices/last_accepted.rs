//! The devices of the solver target `last_accepted`, one type per device: the shape the front end lowers
//! `last_accepted(x)` to (ABI §6.1.2), written by hand.

use std::cell::RefCell;
use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::layout::BIT;
use piperine_abi::shape::index::{FunctionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::examples::ShapeParts;

const ORIGIN: &str = "last_accepted.rs";

thread_local! {
    /// Per call of `LastAcceptedPresence`'s function: whether the solve was an equilibrium one (`EQUILIBRIUM`), and
    /// whether `last_accepted(x)` was `Some` there, as the front end writes it: `ANALYSIS_TRANSIENT` and not
    /// `EQUILIBRIUM`.
    pub static PRESENCE: RefCell<Vec<(bool, bool)>> = const { RefCell::new(Vec::new()) };
}

/// Holds on `out` the potential `input` had at the last accepted solution: the `FLOW` term `u` makes `out` the
/// negative of what the `LAST_ACCEPTED` term `held` adds, `-v(input)` as it was written at that solution. The function
/// declares a partial of `held` against `input`, which the solver ignores (ABI §6.1.2).
/// pins: input=0, out=1 (PORT)   terms: T0 FLOW{out, GROUND} "u", T1 LAST_ACCEPTED{out, GROUND} "held"
/// fn 0 "sample": reads [input, out] writes [T0, T1] partials (T0←out) (T1←input)
pub struct LastAcceptedSampler;
static SAMPLER: OnceLock<RawDeviceType> = OnceLock::new();

impl LastAcceptedSampler {
    /// The shape of `LastAcceptedSampler`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let input = builder.continuous_pin(ContinuousPinSpecification::new("input", Linkage::port(0)));
        let out = builder.continuous_pin(ContinuousPinSpecification::new("out", Linkage::port(1)));
        let u = builder.term(TermSpecification::new("u", TermOperator::Direct, TermEnd::Pin(out), TermEnd::Ground).origin(ORIGIN));
        let held = builder.term(TermSpecification::new("held", TermOperator::LastAccepted, TermEnd::Pin(out), TermEnd::Ground).origin(ORIGIN));
        let mut sample = FunctionSpecification::new("sample").origin(ORIGIN);
        let read_input = sample.read::<f64>(Read::continuous_pin_value(input));
        let read_out = sample.read::<f64>(Read::continuous_pin_value(out));
        let write_u = sample.write::<f64>(Write::term_value(u));
        let write_held = sample.write::<f64>(Write::term_value(held));
        sample.partial(write_u, read_out);
        sample.partial(write_held, read_input);
        builder.function(sample);
        builder.freeze().expect("the last-accepted sampler freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<LastAcceptedSampler>(&SAMPLER, "LastAcceptedSampler")
    }
}

impl DeviceImplementation for LastAcceptedSampler {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, LastAcceptedSampler::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((LastAcceptedSampler, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (input, out) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
        frame.write(WritePosition::at(0), &out)?;
        frame.write(WritePosition::at(1), &(-input))?;
        frame.partials(&[1.0, -1.0])
    }
}

/// `LastAcceptedSampler` with the presence the front end pairs with the read (ABI §6.1.2): `present` is held at `1`
/// where `last_accepted(input)` is `Some` (`ANALYSIS_TRANSIENT` and not `EQUILIBRIUM`) and at `0` where it is `None`,
/// and each call logs what it read into `PRESENCE`.
/// pins: tran=0 (GLOBAL ANALYSIS_TRANSIENT BIT); input=1, held=2, present=3 (PORT)
/// terms: T0 FLOW{held, GROUND} "u", T1 LAST_ACCEPTED{held, GROUND} "kept", T2 FLOW{present, GROUND} "presence"
/// fn 0 "sample": reads [tran, EQUILIBRIUM, input, held, present] writes [T0, T1, T2]
///                partials (T0←held) (T1←input) (T2←present)
pub struct LastAcceptedPresence;
static PRESENCE_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl LastAcceptedPresence {
    /// The shape of `LastAcceptedPresence`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let tran = builder.discrete_pin(DiscretePinSpecification::new("tran", &BIT, Linkage::analysis_transient()));
        let input = builder.continuous_pin(ContinuousPinSpecification::new("input", Linkage::port(0)));
        let held = builder.continuous_pin(ContinuousPinSpecification::new("held", Linkage::port(1)));
        let present = builder.continuous_pin(ContinuousPinSpecification::new("present", Linkage::port(2)));
        let u = builder.term(TermSpecification::new("u", TermOperator::Direct, TermEnd::Pin(held), TermEnd::Ground).origin(ORIGIN));
        let kept = builder.term(TermSpecification::new("kept", TermOperator::LastAccepted, TermEnd::Pin(held), TermEnd::Ground).origin(ORIGIN));
        let presence = builder.term(TermSpecification::new("presence", TermOperator::Direct, TermEnd::Pin(present), TermEnd::Ground).origin(ORIGIN));
        let mut sample = FunctionSpecification::new("sample").origin(ORIGIN);
        sample.read::<u8>(Read::discrete_pin_value(tran));
        sample.read::<u8>(Read::equilibrium());
        let read_input = sample.read::<f64>(Read::continuous_pin_value(input));
        let read_held = sample.read::<f64>(Read::continuous_pin_value(held));
        let read_present = sample.read::<f64>(Read::continuous_pin_value(present));
        let write_u = sample.write::<f64>(Write::term_value(u));
        let write_kept = sample.write::<f64>(Write::term_value(kept));
        let write_presence = sample.write::<f64>(Write::term_value(presence));
        sample.partial(write_u, read_held);
        sample.partial(write_kept, read_input);
        sample.partial(write_presence, read_present);
        builder.function(sample);
        builder.freeze().expect("the last-accepted presence freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<LastAcceptedPresence>(&PRESENCE_MODULE, "LastAcceptedPresence")
    }
}

impl DeviceImplementation for LastAcceptedPresence {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, LastAcceptedPresence::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((LastAcceptedPresence, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (transient, equilibrium) = (frame.read::<u8>(ReadPosition::at(0))? != 0, frame.read::<u8>(ReadPosition::at(1))? != 0);
        let some = transient && !equilibrium;
        PRESENCE.with(|log| log.borrow_mut().push((equilibrium, some)));
        let (input, held, present) = (ShapeParts::real(frame, 2)?, ShapeParts::real(frame, 3)?, ShapeParts::real(frame, 4)?);
        frame.write(WritePosition::at(0), &held)?;
        frame.write(WritePosition::at(1), &(-input))?;
        frame.write(WritePosition::at(2), &(present - f64::from(u8::from(some))))?;
        frame.partials(&[1.0, -1.0, 1.0])
    }
}
