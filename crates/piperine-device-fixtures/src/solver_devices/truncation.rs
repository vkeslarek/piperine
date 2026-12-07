//! The devices of the solver target `truncation`, one type per device.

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

const ONE_NANO: [u8; 8] = 1.0e-9_f64.to_le_bytes();
const STEP_AT: [u8; 8] = 1.03e-6_f64.to_le_bytes();
const ZERO: [u8; 8] = [0; 8];

/// A capacitor whose charge is `q = c0·v + c1·v³` (`v = V(p, n)`).
/// pins: c0=0, c1=1 (PARAM F64); p=2, n=3 (PORT)      terms: T0 DDT{p, n} "q"
/// fn 0 "q": reads [p, n, c0, c1]  writes [T0]  partials (0←0) (0←1)
pub struct CubicCapacitor;
static CUBIC_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for CubicCapacitor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, TruncationShapes::cubic_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((CubicCapacitor, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (v, c0, c1) = (ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?, ShapeParts::real(frame, 3)?);
        frame.write(WritePosition::at(0), &(c0 * v + c1 * v * v * v))?;
        let g = c0 + 3.0 * c1 * v * v;
        frame.partials(&[g, -g])
    }
}

/// A voltage source that goes from 0 to 1 V at the time `at`, computed from `TIME` (nothing
/// announces the corner to the solver): a hard step when `width` is 0, else `½(1 + tanh((t − at)/width))`.
/// Pins: at=0, width=1 (PARAM F64); p=2, n=3 (PORT); f=4 (PRIVATE).
/// fn 0: reads [p, n, f, at, width, TIME] writes [T0, T1] partials (0←f) (1←p) (1←n)
pub struct StepSource;
static STEP_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for StepSource {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, TruncationShapes::step_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((StepSource, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (vp, vn, f) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        let (at, width, t) = (ShapeParts::real(frame, 3)?, ShapeParts::real(frame, 4)?, ShapeParts::real(frame, 5)?);
        let wanted = if width > 0.0 { 0.5 * (1.0 + ((t - at) / width).tanh()) } else if t >= at { 1.0 } else { 0.0 };
        frame.write(WritePosition::at(0), &f)?;
        frame.write(WritePosition::at(1), &(vp - vn - wanted))?;
        frame.partials(&[1.0, 1.0, -1.0])
    }
}

/// A conductance of 1 mS that faults the first time it is evaluated after `FAULT_AFTER`: one
/// Newton failure, at whatever step reaches it first. `FAULTED` says it happened.
/// pins: p=0, n=1 (PORT); fn 0: reads [p, n, TIME] writes [T0] partials (0<-0) (0<-1)
pub struct FaultOnce;
static FAULT_MODULE: OnceLock<RawDeviceType> = OnceLock::new();
const FAULT_AFTER: f64 = 5.0e-7;

thread_local! {
    /// Whether `FaultOnce` has already faulted in this thread.
    pub static FAULTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl DeviceImplementation for FaultOnce {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, TruncationShapes::fault_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((FaultOnce, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if ShapeParts::real(frame, 2)? > FAULT_AFTER && !FAULTED.with(|faulted| faulted.replace(true)) {
            return Err(Fault::new(7, "once"));
        }
        let g = 1.0e-3;
        let (p, n) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
        frame.write(WritePosition::at(0), &(g * (p - n)))?;
        frame.partials(&[g, -g])
    }
}

impl CubicCapacitor {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<CubicCapacitor>(&CUBIC_MODULE, "CubicCapacitor")
    }
}

impl FaultOnce {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<FaultOnce>(&FAULT_MODULE, "FaultOnce")
    }
}

impl StepSource {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<StepSource>(&STEP_MODULE, "StepSource")
    }
}

/// The shapes the `truncation` devices are built from.
pub struct TruncationShapes;

impl TruncationShapes {
    /// The shape of `CubicCapacitor`, built once and shared by every instance.
    pub fn cubic_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let c0 = ShapeParts::real_parameter(&mut builder, "c0", Some(&ONE_NANO));
        let c1 = ShapeParts::real_parameter(&mut builder, "c1", Some(&ONE_NANO));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let charge = builder.term(TermSpecification::new("q", TermOperator::TimeDerivative, TermEnd::Pin(p), TermEnd::Pin(n)).origin("truncation.rs"));
        let mut code = FunctionSpecification::new("q").origin("truncation.rs");
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_n = code.read::<f64>(Read::continuous_pin_value(n));
        code.read::<f64>(Read::discrete_pin_value(c0));
        code.read::<f64>(Read::discrete_pin_value(c1));
        let write = code.write::<f64>(Write::term_value(charge));
        code.partial(write, read_p);
        code.partial(write, read_n);
        builder.function(code);
        builder.freeze().expect("the cubic capacitor freezes")
    }

    /// The shape of `StepSource`, built once and shared by every instance.
    pub fn step_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let at = ShapeParts::real_parameter(&mut builder, "at", Some(&STEP_AT));
        let width = ShapeParts::real_parameter(&mut builder, "width", Some(&ZERO));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let f = builder.continuous_pin(ContinuousPinSpecification::new("f", Linkage::private()));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)).origin("truncation.rs"));
        let equation = builder.term(TermSpecification::new("eq", TermOperator::Direct, TermEnd::Pin(f), TermEnd::Ground).origin("truncation.rs"));
        let mut code = FunctionSpecification::new("v").origin("truncation.rs");
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_n = code.read::<f64>(Read::continuous_pin_value(n));
        let read_f = code.read::<f64>(Read::continuous_pin_value(f));
        code.read::<f64>(Read::discrete_pin_value(at));
        code.read::<f64>(Read::discrete_pin_value(width));
        code.read::<f64>(Read::time());
        let write_current = code.write::<f64>(Write::term_value(current));
        let write_equation = code.write::<f64>(Write::term_value(equation));
        code.partial(write_current, read_f);
        code.partial(write_equation, read_p);
        code.partial(write_equation, read_n);
        builder.function(code);
        builder.freeze().expect("the step source freezes")
    }

    /// The shape of `FaultOnce`, built once and shared by every instance.
    pub fn fault_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)).origin("truncation.rs"));
        let mut code = FunctionSpecification::new("i").origin("truncation.rs");
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_n = code.read::<f64>(Read::continuous_pin_value(n));
        code.read::<f64>(Read::time());
        let write = code.write::<f64>(Write::term_value(current));
        code.partial(write, read_p);
        code.partial(write, read_n);
        builder.function(code);
        builder.freeze().expect("the fault-once conductance freezes")
    }
}
