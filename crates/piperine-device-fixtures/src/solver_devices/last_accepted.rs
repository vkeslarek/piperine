//! The devices of the solver target `last_accepted`, one type per device: the shape the front end lowers
//! `last_accepted(x)` to (ABI §6.1.2), written by hand.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, WritePosition};
use piperine_abi::shape::specification::{ContinuousPinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write};

use crate::examples::ShapeParts;

const ORIGIN: &str = "last_accepted.rs";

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
