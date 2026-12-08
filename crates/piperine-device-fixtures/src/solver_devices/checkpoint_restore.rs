//! The devices of the solver target `checkpoint_restore`, one type per device.

use std::cell::RefCell;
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

// ── T3: DC homotopy retry ─────────────────────────────────────────────────
//
// Spec ABI-07: when a DC homotopy strategy falls through (failed attempt →
// next strategy), the retry starts from the pre-attempt state. A stiff diode
// whose plain-Newton attempt is starved of iterations (max_iter=4) falls
// through to gmin stepping, which converges.

const ORIGIN: &str = "checkpoint_restore.rs";
const IS_DEFAULT: [u8; 8] = 1.0e-14_f64.to_le_bytes();
const THERMAL_VOLTAGE: f64 = 0.02585;

thread_local! {
    /// The `AGE` of the junction limit at every evaluation of its limit function.
    pub static AGES: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// A diode with `pnjlim` on its junction voltage that writes down the limit's
/// `AGE` at each evaluation (`AGES`): the limit state the solver checkpoints.
/// pins: is_sat=0 (PARAM F64); p=1, n=2 (PORT)
/// limits: L0 "vd"; terms: T0 FLOW{p, n} "i" = is·(exp(vd/vt) − 1)
/// fn 0 "limit": reads [p, n, is, L0.LAST, L0.AGE, STATIC] writes [L0.PROPOSED, L0.LIMITED]
///               partials (0<-0)=1 (0<-1)=-1
/// fn 1 "i": reads [L0, is] writes [T0] partials (0<-0)=gd (0<-1)
pub struct AgedDiode;
static AGED: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for AgedDiode {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, CheckpointRestoreShapes::aged_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((AgedDiode, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            let vt = THERMAL_VOLTAGE;
            let vcrit = vt * (vt / (std::f64::consts::SQRT_2 * ShapeParts::real(frame, 2)?)).ln();
            let v = ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?;
            let (age, is_static) = (frame.read::<u8>(ReadPosition::at(4))?, frame.read::<u8>(ReadPosition::at(5))? != 0);
            AGES.with(|ages| ages.borrow_mut().push(age));
            let old = if age == 0 || (is_static && age == 1) { vcrit } else { ShapeParts::real(frame, 3)? };
            frame.write(WritePosition::at(0), &v)?;
            frame.write(WritePosition::at(1), &LimitingDiode::limit_junction(v, old, vt, vcrit))?;
            frame.partials(&[1.0, -1.0])
        } else {
            let (vd, is) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
            let e = (vd / THERMAL_VOLTAGE).exp();
            frame.write(WritePosition::at(0), &(is * (e - 1.0)))?;
            frame.partials(&[is * e / THERMAL_VOLTAGE, e - 1.0])
        }
    }
}

impl AgedDiode {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<AgedDiode>(&AGED, "AgedDiode")
    }
}

/// The shapes the `checkpoint_restore` devices are built from.
pub struct CheckpointRestoreShapes;

impl CheckpointRestoreShapes {
    /// The shape of `AgedDiode`, built once and shared by every instance.
    pub fn aged_shape() -> SharedShape {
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
        builder.freeze().expect("the aged diode freezes")
    }
}
