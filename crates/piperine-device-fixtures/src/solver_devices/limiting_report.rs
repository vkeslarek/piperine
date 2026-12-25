//! The devices of the solver target `limiting_report`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, FunctionSpecification, LimitSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::examples::{LimitingDiode, ShapeParts};

const ORIGIN: &str = "limiting_report.rs";
const IS_DEFAULT: [u8; 8] = 1.0e-14_f64.to_le_bytes();
const OFFSET_DEFAULT: [u8; 8] = 0.3_f64.to_le_bytes();
const THERMAL_VOLTAGE: f64 = 0.02585;

/// A conductor with a `LIMIT` that clamps the iterate `off` above the
/// proposed value, always: the limit is active at every iteration.
/// pins: off=0 (PARAM F64); a=1 (PORT)
/// limits: L0 "x"; terms: T0 FLOW{a, GROUND} "i" = 1e-3·x̂
/// fn 0 "limit": reads [a, off] writes [L0.PROPOSED = v, L0.LIMITED = v + off] partial (0<-0)=1
/// fn 1 "i": reads [L0] writes [T0] partial (0<-0)=1e-3
pub struct AlwaysLimited;
static ALWAYS: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for AlwaysLimited {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, LimitingReportShapes::always_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((AlwaysLimited, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            let (v, off) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
            frame.write(WritePosition::at(0), &v)?;
            frame.write(WritePosition::at(1), &(v + off))?;
            frame.partials(&[1.0])
        } else {
            let value = ShapeParts::real(frame, 0)?;
            frame.write(WritePosition::at(0), &(1.0e-3 * value))?;
            frame.partials(&[1.0e-3])
        }
    }
}

/// The diode of `abi_devices` with `pnjlim` on its junction voltage.
/// pins: is_sat=0 (PARAM F64); p=1, n=2 (PORT)
/// limits: L0 "vd"; terms: T0 FLOW{p, n} "i" = is·(exp(vd/vt) − 1)
/// fn 0 "limit": reads [p, n, is, L0.LAST, L0.AGE, STATIC] writes [L0.PROPOSED, L0.LIMITED]
///               partials (0<-0)=1 (0<-1)=-1
/// fn 1 "i": reads [L0, is] writes [T0] partials (0<-0)=gd (0<-1)
pub struct LimitedDiode;
static LD: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for LimitedDiode {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, LimitingReportShapes::limited_diode_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((LimitedDiode, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            let vt = THERMAL_VOLTAGE;
            let vcrit = vt * (vt / (std::f64::consts::SQRT_2 * ShapeParts::real(frame, 2)?)).ln();
            let v = ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?;
            let (age, is_static) = (frame.read::<u8>(ReadPosition::at(4))?, frame.read::<u8>(ReadPosition::at(5))? != 0);
            let is_seeded = age == 0 || (is_static && age == 1);
            let old = if is_seeded { vcrit } else { ShapeParts::real(frame, 3)? };
            let limited = LimitingDiode::limit_junction(v, old, vt, vcrit);
            frame.write(WritePosition::at(0), &v)?;
            // a site that holds its seed keeps it against a lower value (docs/spec §18 rule 2)
            frame.write(WritePosition::at(1), &if is_seeded { limited.max(vcrit) } else { limited })?;
            frame.partials(&[1.0, -1.0])
        } else {
            let (vd, is) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
            let e = (vd / THERMAL_VOLTAGE).exp();
            frame.write(WritePosition::at(0), &(is * (e - 1.0)))?;
            frame.partials(&[is * e / THERMAL_VOLTAGE, e - 1.0])
        }
    }
}

impl AlwaysLimited {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<AlwaysLimited>(&ALWAYS, "AlwaysLimited")
    }
}

impl LimitedDiode {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<LimitedDiode>(&LD, "LimitedDiode")
    }
}

/// The shapes the `limiting_report` devices are built from.
pub struct LimitingReportShapes;

impl LimitingReportShapes {
    /// The shape of `AlwaysLimited`, built once and shared by every instance.
    pub fn always_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let off = ShapeParts::real_parameter(&mut builder, "off", Some(&OFFSET_DEFAULT));
        let a = builder.continuous_pin(ContinuousPinSpecification::new("a", Linkage::port(0)));
        let x = builder.limit(LimitSpecification::new("x").origin(ORIGIN));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(a), TermEnd::Ground).origin(ORIGIN));
        let mut limiting = FunctionSpecification::new("limit").origin(ORIGIN);
        let read_a = limiting.read::<f64>(Read::continuous_pin_value(a));
        limiting.read::<f64>(Read::discrete_pin_value(off));
        let proposed = limiting.write::<f64>(Write::limit_proposed(x));
        limiting.write::<f64>(Write::limit_value(x));
        limiting.partial(proposed, read_a);
        builder.function(limiting);
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        let read_x = code.read::<f64>(Read::limit_value(x));
        let write = code.write::<f64>(Write::term_value(current));
        code.partial(write, read_x);
        builder.function(code);
        builder.freeze().expect("the always-limited conductor freezes")
    }

    /// The shape of `LimitedDiode`, built once and shared by every instance.
    pub fn limited_diode_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let is = ShapeParts::real_parameter(&mut builder, "is_sat", Some(&IS_DEFAULT));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let vd = builder.limit(LimitSpecification::new("vd").origin(ORIGIN));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)).origin(ORIGIN));
        let mut limiting = FunctionSpecification::new("limit").origin(ORIGIN);
        let read_p = limiting.read::<f64>(Read::continuous_pin_value(p));
        let read_n = limiting.read::<f64>(Read::continuous_pin_value(n));
        limiting.read::<f64>(Read::discrete_pin_value(is));
        limiting.read::<f64>(Read::limit_previous(vd));
        limiting.read::<u8>(Read::limit_age(vd));
        limiting.read::<u8>(Read::equilibrium());
        let proposed = limiting.write::<f64>(Write::limit_proposed(vd));
        limiting.write::<f64>(Write::limit_value(vd));
        limiting.partial(proposed, read_p);
        limiting.partial(proposed, read_n);
        builder.function(limiting);
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        let read_vd = code.read::<f64>(Read::limit_value(vd));
        let read_is = code.read::<f64>(Read::discrete_pin_value(is));
        let write = code.write::<f64>(Write::term_value(current));
        code.partial(write, read_vd);
        code.partial(write, read_is);
        builder.function(code);
        builder.freeze().expect("the limited diode freezes")
    }
}
