//! The devices of the solver target `protocol_real`, one type per device.

use std::cell::Cell as StdCell;
use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::examples::ShapeParts;

// ---------------------------------------------------------------------------
// A conductance whose function faults once, the first time it is evaluated
// inside `FAULT_WINDOW`: one Newton failure at a step that is then retried.
// ---------------------------------------------------------------------------

thread_local! {
    /// Whether `ProtocolFlakyConductance` has already faulted in this thread.
    pub static FAULTED: StdCell<bool> = const { StdCell::new(false) };
}

const FAULT_WINDOW: (f64, f64) = (3.0e-4, 4.0e-4);

/// pins: p=0, n=1 (PORT); fn 0: reads [p, n, TIME] writes [T0] partials (0<-0) (0<-1); g = 1 mS
pub struct ProtocolFlakyConductance;
static FLAKY_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for ProtocolFlakyConductance {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ProtocolRealShapes::flaky_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ProtocolFlakyConductance, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let t = ShapeParts::real(frame, 2)?;
        if t > FAULT_WINDOW.0 && t < FAULT_WINDOW.1 && !FAULTED.with(|faulted| faulted.replace(true)) {
            return Err(Fault::new(7, "once"));
        }
        let g = 1.0e-3;
        let (p, n) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
        frame.write(WritePosition::at(0), &(g * p - g * n))?;
        frame.partials(&[g, -g])
    }
}

impl ProtocolFlakyConductance {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<ProtocolFlakyConductance>(&FLAKY_MODULE, "FlakyG")
    }
}

/// The shapes the `protocol_real` devices are built from.
pub struct ProtocolRealShapes;

impl ProtocolRealShapes {
    /// The shape of `ProtocolFlakyConductance`, built once and shared by every instance.
    pub fn flaky_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)).origin("protocol_real.rs"));
        let mut code = FunctionSpecification::new("i").origin("protocol_real.rs");
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_n = code.read::<f64>(Read::continuous_pin_value(n));
        code.read::<f64>(Read::time());
        let write = code.write::<f64>(Write::term_value(current));
        code.partial(write, read_p);
        code.partial(write, read_n);
        builder.function(code);
        builder.freeze().expect("the flaky conductance freezes")
    }
}
