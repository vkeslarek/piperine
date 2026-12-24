//! The devices of the solver target `sensitivity_fallback`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::F64;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinSpecification, FunctionSpecification, LimitSpecification, Linkage, OperatingPointVariableSpecification, Read, TermEnd,
    TermOperator, TermSpecification, Write,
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

/// A conductance `k * x` behind a limit whose unlimited input `x = k * v(p)` declares no partial against `k`: `i = k^2 * v(p)`,
/// of which the partials declared against `k` say one half.
/// pins: k=0 (PARAM F64, 1e-3); p=1 (PORT)      limits: x      terms: T0 FLOW{p, GROUND} "i"
/// fn 0 "limit": reads [p, k] writes [x.PROPOSED, x.VALUE] partials (0<-p)
/// fn 1 "i": reads [x, k] writes [T0] partials (0<-x) (0<-k)
pub struct SilentLimit;
static SILENT_LIMIT: OnceLock<RawDeviceType> = OnceLock::new();

impl SilentLimit {
    /// The shape of `SilentLimit`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let k = ShapeParts::real_parameter(&mut builder, "k", Some(&G_DEFAULT));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let x = builder.limit(LimitSpecification::new("x").origin(ORIGIN));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground).origin(ORIGIN));
        let mut limit = FunctionSpecification::new("limit").origin(ORIGIN);
        let read_p = limit.read::<f64>(Read::continuous_pin_value(p));
        limit.read::<f64>(Read::discrete_pin_value(k));
        let proposed = limit.write::<f64>(Write::limit_proposed(x));
        limit.write::<f64>(Write::limit_value(x));
        limit.partial(proposed, read_p);
        builder.function(limit);
        let mut flow = FunctionSpecification::new("i").origin(ORIGIN);
        let (read_x, read_k) = (flow.read::<f64>(Read::limit_value(x)), flow.read::<f64>(Read::discrete_pin_value(k)));
        let write = flow.write::<f64>(Write::term_value(current));
        flow.partial(write, read_x);
        flow.partial(write, read_k);
        builder.function(flow);
        builder.freeze().expect("the silent limit freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<SilentLimit>(&SILENT_LIMIT, "SilentLimit")
    }
}

impl DeviceImplementation for SilentLimit {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, SilentLimit::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((SilentLimit, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (input, k) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
        frame.write(WritePosition::at(0), &(k * input))?;
        if function.position() == 0 {
            frame.write(WritePosition::at(1), &(k * input))?;
            frame.partials(&[k])
        } else {
            frame.partials(&[k, input])
        }
    }
}

/// A current `g * x` behind a limit whose unlimited input `x = scale * v(p)` declares no partial against `scale`: `g` has a
/// declared partial, the value the limit holds, and `scale` moves that value.
/// pins: scale=0 (PARAM F64, 1e-3); g=1 (PARAM F64, 1e-3); p=2 (PORT)      limits: x      terms: T0 FLOW{p, GROUND} "i"
/// fn 0 "limit": reads [p, scale] writes [x.PROPOSED, x.VALUE] partials (0<-p)
/// fn 1 "i": reads [x, g] writes [T0] partials (0<-x) (0<-g)
pub struct ScaledLimit;
static SCALED_LIMIT: OnceLock<RawDeviceType> = OnceLock::new();

impl ScaledLimit {
    /// The shape of `ScaledLimit`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let scale = ShapeParts::real_parameter(&mut builder, "scale", Some(&G_DEFAULT));
        let g = ShapeParts::real_parameter(&mut builder, "g", Some(&G_DEFAULT));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let x = builder.limit(LimitSpecification::new("x").origin(ORIGIN));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground).origin(ORIGIN));
        let mut limit = FunctionSpecification::new("limit").origin(ORIGIN);
        let read_p = limit.read::<f64>(Read::continuous_pin_value(p));
        limit.read::<f64>(Read::discrete_pin_value(scale));
        let proposed = limit.write::<f64>(Write::limit_proposed(x));
        limit.write::<f64>(Write::limit_value(x));
        limit.partial(proposed, read_p);
        builder.function(limit);
        let mut flow = FunctionSpecification::new("i").origin(ORIGIN);
        let (read_x, read_g) = (flow.read::<f64>(Read::limit_value(x)), flow.read::<f64>(Read::discrete_pin_value(g)));
        let write = flow.write::<f64>(Write::term_value(current));
        flow.partial(write, read_x);
        flow.partial(write, read_g);
        builder.function(flow);
        builder.freeze().expect("the scaled limit freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<ScaledLimit>(&SCALED_LIMIT, "ScaledLimit")
    }
}

impl DeviceImplementation for ScaledLimit {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ScaledLimit::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ScaledLimit, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (input, factor) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
        frame.write(WritePosition::at(0), &(factor * input))?;
        if function.position() == 0 {
            frame.write(WritePosition::at(1), &(factor * input))?;
            frame.partials(&[factor])
        } else {
            frame.partials(&[factor, input])
        }
    }
}

/// A conductance `g` beside a convolution of the same voltage whose steady gain is `2 * g`, taken from a discrete pin that a
/// function computes with no partial: at an equilibrium `i = 3 * g * v(p)`.
/// pins: g=0 (PARAM F64, 1e-3); gain=1 (PRIVATE F64); p=2 (PORT)
/// terms: T0 FLOW{p, GROUND} "i" = g * v(p);  T1 CONVOLUTION{p, GROUND} "y" = v(p)
/// fn 0 "gain" (discrete): reads [g] writes [gain] = 2 * g
/// fn 1 "value": reads [p, g] writes [T0, T1] partials (0<-p) (0<-g) (1<-p)
/// fn 2 "kernel", fn 3 "steady", fn 4 "response": the kernel `gain * delta(t)`, whose second integral is `K(lag) = gain * lag`
pub struct SilentGain;
static SILENT_GAIN: OnceLock<RawDeviceType> = OnceLock::new();

impl SilentGain {
    /// The shape of `SilentGain`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let g = ShapeParts::real_parameter(&mut builder, "g", Some(&G_DEFAULT));
        let gain = builder.discrete_pin(DiscretePinSpecification::new("gain", &F64, Linkage::private()));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground).origin(ORIGIN));
        let convolved = builder.term(TermSpecification::new("y", TermOperator::Convolution, TermEnd::Pin(p), TermEnd::Ground).origin(ORIGIN));
        let mut derive = FunctionSpecification::new("gain").origin(ORIGIN);
        derive.read::<f64>(Read::discrete_pin_value(g));
        derive.write::<f64>(Write::discrete_pin_value(gain));
        builder.function(derive);
        let mut value = FunctionSpecification::new("value").origin(ORIGIN);
        let (read_p, read_g) = (value.read::<f64>(Read::continuous_pin_value(p)), value.read::<f64>(Read::discrete_pin_value(g)));
        let (write_i, write_y) = (value.write::<f64>(Write::term_value(current)), value.write::<f64>(Write::term_value(convolved)));
        value.partial(write_i, read_p);
        value.partial(write_i, read_g);
        value.partial(write_y, read_p);
        builder.function(value);
        let mut kernel = FunctionSpecification::new("kernel").origin(ORIGIN);
        kernel.read::<f64>(Read::discrete_pin_value(gain));
        kernel.read::<f64>(Read::term_kernel_lag(convolved));
        kernel.write::<f64>(Write::term_kernel_value(convolved));
        builder.function(kernel);
        let mut steady = FunctionSpecification::new("steady").origin(ORIGIN);
        steady.read::<f64>(Read::discrete_pin_value(gain));
        steady.write::<f64>(Write::term_steady_gain(convolved));
        builder.function(steady);
        let mut response = FunctionSpecification::new("response").origin(ORIGIN);
        response.read::<f64>(Read::discrete_pin_value(gain));
        response.read::<f64>(Read::frequency());
        response.write::<[f64; 2]>(Write::term_response(convolved));
        builder.function(response);
        builder.freeze().expect("the silent gain freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<SilentGain>(&SILENT_GAIN, "SilentGain")
    }
}

impl DeviceImplementation for SilentGain {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, SilentGain::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((SilentGain, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let first = ShapeParts::real(frame, 0)?;
        match function.position() {
            0 => frame.write(WritePosition::at(0), &(2.0 * first)),
            1 => {
                let g = ShapeParts::real(frame, 1)?;
                frame.write(WritePosition::at(0), &(g * first))?;
                frame.write(WritePosition::at(1), &first)?;
                frame.partials(&[g, first, 1.0])
            }
            2 => {
                let lag = ShapeParts::real(frame, 1)?;
                frame.write(WritePosition::at(0), &(first * lag))
            }
            3 => frame.write(WritePosition::at(0), &first),
            _ => frame.write(WritePosition::at(0), &[first, 0.0]),
        }
    }
}

/// A conductance `g + from` whose second part comes back through a net of the circuit: `to = 2 * g`, and `from` is bound to the
/// net of `to`, so `i = 3 * g * v(p)`. Every partial is declared.
/// pins: g=0 (PARAM F64, 1e-3); p=1 (PORT 0); to=2 (PORT 1, F64), from=3 (PORT 2, F64)      terms: T0 FLOW{p, GROUND} "i"
/// fn 0 "to" (discrete): reads [g] writes [to] partials (0<-g) = 2
/// fn 1 "i": reads [p, g, from] writes [T0] partials (0<-p) (0<-g) (0<-from)
pub struct ForwardedConductance;
static FORWARDED: OnceLock<RawDeviceType> = OnceLock::new();

impl ForwardedConductance {
    /// The shape of `ForwardedConductance`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let g = ShapeParts::real_parameter(&mut builder, "g", Some(&G_DEFAULT));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let to = builder.discrete_pin(DiscretePinSpecification::new("to", &F64, Linkage::port(1)));
        let from = builder.discrete_pin(DiscretePinSpecification::new("from", &F64, Linkage::port(2)));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground).origin(ORIGIN));
        let mut forward = FunctionSpecification::new("to").origin(ORIGIN);
        let read_g = forward.read::<f64>(Read::discrete_pin_value(g));
        let write_to = forward.write::<f64>(Write::discrete_pin_value(to));
        forward.partial(write_to, read_g);
        builder.function(forward);
        let mut flow = FunctionSpecification::new("i").origin(ORIGIN);
        let reads = [
            flow.read::<f64>(Read::continuous_pin_value(p)),
            flow.read::<f64>(Read::discrete_pin_value(g)),
            flow.read::<f64>(Read::discrete_pin_value(from)),
        ];
        let write = flow.write::<f64>(Write::term_value(current));
        for read in reads {
            flow.partial(write, read);
        }
        builder.function(flow);
        builder.freeze().expect("the forwarded conductance freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<ForwardedConductance>(&FORWARDED, "ForwardedConductance")
    }
}

impl DeviceImplementation for ForwardedConductance {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ForwardedConductance::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ForwardedConductance, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let first = ShapeParts::real(frame, 0)?;
        if function.position() == 0 {
            frame.write(WritePosition::at(0), &(2.0 * first))?;
            return frame.partials(&[2.0]);
        }
        let conductance = ShapeParts::real(frame, 1)? + ShapeParts::real(frame, 2)?;
        frame.write(WritePosition::at(0), &(conductance * first))?;
        frame.partials(&[conductance, first, first])
    }
}
