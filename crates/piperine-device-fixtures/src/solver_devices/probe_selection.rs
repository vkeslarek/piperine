//! The devices of the solver target `probe_selection`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::F64;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, FunctionSpecification, Linkage, OperatingPointVariableSpecification, Read, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::examples::ShapeParts;

const ORIGIN: &str = "probe_selection.rs";

/// A conductor to ground that declares two observables: its term `state[0]`
/// (the current `1 mS · V(p)`) and its `VAR` watch `var[0]` (`10 · V(p)`).
/// Driven by a ramp both advance with the time.
/// pins: p=0 (PORT); terms: T0 FLOW{p, GROUND} "state[0]"; variables: V0 "var[0]"
/// fn 0 "i": reads [p] writes [T0] partials (0<-0); fn 1 "show": reads [p] writes [V0]
pub struct StateAndVariableProbe;
static STUB: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for StateAndVariableProbe {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ProbeSelectionShapes::stub_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((StateAndVariableProbe, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let vp = ShapeParts::real(frame, 0)?;
        if function.position() == 1 {
            frame.write(WritePosition::at(0), &(10.0 * vp))
        } else {
            frame.write(WritePosition::at(0), &(1.0e-3 * vp))?;
            frame.partials(&[1.0e-3])
        }
    }
}

impl StateAndVariableProbe {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<StateAndVariableProbe>(&STUB, "Stub")
    }
}

/// The shapes the `probe_selection` devices are built from.
pub struct ProbeSelectionShapes;

impl ProbeSelectionShapes {
    /// The shape of `StateAndVariableProbe`, built once and shared by every instance.
    pub fn stub_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let state = builder.term(TermSpecification::new("state[0]", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground).origin(ORIGIN));
        let variable = builder.operating_point_variable(OperatingPointVariableSpecification::new("var[0]", &F64).origin(ORIGIN));
        let mut current = FunctionSpecification::new("i").origin(ORIGIN);
        let read = current.read::<f64>(Read::continuous_pin_value(p));
        let write = current.write::<f64>(Write::term_value(state));
        current.partial(write, read);
        builder.function(current);
        let mut show = FunctionSpecification::new("show").origin(ORIGIN);
        show.read::<f64>(Read::continuous_pin_value(p));
        show.write::<f64>(Write::operating_point_variable_value(variable));
        builder.function(show);
        builder.freeze().expect("the probe freezes")
    }
}
