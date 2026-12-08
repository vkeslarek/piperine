//! The devices of the solver target `sensitivity_fallback`, one type per device.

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

const ORIGIN: &str = "sensitivity_fallback.rs";
const G_DEFAULT: [u8; 8] = 1.0e-3_f64.to_le_bytes();

/// A conductance that declares its partial against the param `g`: the sensitivity takes the analytic path.
pub struct AnalyticConductance;
static GAN_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for AnalyticConductance {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, || SensitivityFallbackShapes::conductor_shape(true))
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((AnalyticConductance, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        SensitivityFallbackShapes::conductor_eval(frame, function, true)
    }
}

/// A conductance that declares no partial against the param `g`: the sensitivity falls back to a finite difference.
pub struct FallbackConductance;
static GFB_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for FallbackConductance {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, || SensitivityFallbackShapes::conductor_shape(false))
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((FallbackConductance, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        SensitivityFallbackShapes::conductor_eval(frame, function, false)
    }
}

impl AnalyticConductance {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<AnalyticConductance>(&GAN_MODULE, "Gan")
    }
}

impl FallbackConductance {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<FallbackConductance>(&GFB_MODULE, "Gfb")
    }
}

/// The shapes the `sensitivity_fallback` devices are built from.
pub struct SensitivityFallbackShapes;

impl SensitivityFallbackShapes {
    /// A parametric conductor `I = g·V(p, n)` that shows the `g` it reads as a
    /// `VAR` watch. `AnalyticConductance` declares the partial against its `g` param (the declared
    /// route); `FallbackConductance` declares only the partials against its ports, so its `∂F/∂g`
    /// takes the stamp-perturbation fallback.
    ///
    /// pins: g=0 (PARAM F64, 1e-3); p=1, n=2 (PORT)
    /// terms: T0 FLOW{p, n}; variables: V0 "g"
    /// fn 0 "i": reads [p, n, g] writes [T0] partials (0<-p) (0<-n) [(0<-g) when declared]
    /// fn 1 "show": reads [g] writes [V0]
    pub fn conductor_shape(declared: bool) -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let g = ShapeParts::real_parameter(&mut builder, "g", Some(&G_DEFAULT));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)).origin(ORIGIN));
        let shown = builder.operating_point_variable(OperatingPointVariableSpecification::new("g", &F64).origin(ORIGIN));
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_n = code.read::<f64>(Read::continuous_pin_value(n));
        let read_g = code.read::<f64>(Read::discrete_pin_value(g));
        let write = code.write::<f64>(Write::term_value(current));
        code.partial(write, read_p);
        code.partial(write, read_n);
        if declared {
            code.partial(write, read_g);
        }
        builder.function(code);
        let mut show = FunctionSpecification::new("show").origin(ORIGIN);
        show.read::<f64>(Read::discrete_pin_value(g));
        show.write::<f64>(Write::operating_point_variable_value(shown));
        builder.function(show);
        builder.freeze().expect("the conductor freezes")
    }

    /// The value and partials of the conductor function `function`: 1 shows the param, anything else is the current
    /// `g * V(p, n)` with its partials, and the one against `g` when `declared`.
    pub fn conductor_eval(frame: &mut FunctionFrameLens<'_>, function: FunctionIndex, declared: bool) -> Result<(), Fault> {
        if function.position() == 1 {
            let g = ShapeParts::real(frame, 0)?;
            return frame.write(WritePosition::at(0), &g);
        }
        let (vp, vn, g) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        frame.write(WritePosition::at(0), &(g * vp - g * vn))?;
        if declared {
            // d(g·V)/dg = V(p, n): the declared derivative.
            frame.partials(&[g, -g, vp - vn])
        } else {
            frame.partials(&[g, -g])
        }
    }
}
