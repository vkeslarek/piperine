//! The finite-difference verifier of declared partials (ABI §8): exact partials verify; a partial
//! off by 1 % is reported with its index, declared value and finite
//! difference; a point where a written limit is active is skipped.

use std::sync::OnceLock;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::F64;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::{CallModule, DeviceType};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinSpecification, FunctionSpecification, LimitSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification,
    Write,
};
use piperine_abi::verify::VerifyVerdict;
use piperine_device_fixtures::examples::ShapeParts;

static FLOW_SHAPE: OnceLock<SharedShape> = OnceLock::new();
static DDT_SHAPE: OnceLock<SharedShape> = OnceLock::new();

/// ABI §11.1, the resistor: `i = v / r`.
struct Resistor;
/// ABI §11.3, the capacitor: `q = c · v`.
struct Capacitor;
/// The capacitor with `∂q/∂v(n)` declared 1 % too large.
struct SkewedCapacitor;

impl DeviceImplementation for Resistor {
    fn default_shape() -> &'static SharedShape {
        CheckedDevices::shared(&FLOW_SHAPE, TermOperator::Direct)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Resistor, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (v, r) = (ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        frame.write(WritePosition::at(0), &(v / r))?;
        frame.partials(&[1.0 / r, -1.0 / r, -v / (r * r)])
    }
}

impl DeviceImplementation for Capacitor {
    fn default_shape() -> &'static SharedShape {
        CheckedDevices::shared(&DDT_SHAPE, TermOperator::TimeDerivative)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Capacitor, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        CheckedDevices::capacitor_eval(frame, 1.0)
    }
}

impl DeviceImplementation for SkewedCapacitor {
    fn default_shape() -> &'static SharedShape {
        CheckedDevices::shared(&DDT_SHAPE, TermOperator::TimeDerivative)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((SkewedCapacitor, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        CheckedDevices::capacitor_eval(frame, 1.01)
    }
}

/// A limiter: pins a=0, k=1 (PORT); input I0 LIMIT "vd";
/// fn 0: reads [a, k, I0.LAST] writes [I0.PROPOSED, I0.LIMITED]
/// partials (0←0)=1 (0←1)=-1; LIMITED clamps PROPOSED to LAST ± 0.1.
struct Limiter;

impl DeviceImplementation for Limiter {
    fn default_shape() -> &'static SharedShape {
        CheckedDevices::limiter_shape()
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Limiter, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (v, last) = (ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        frame.write(WritePosition::at(0), &v)?;
        frame.write(WritePosition::at(1), &v.clamp(last - 0.1, last + 0.1))?;
        frame.partials(&[1.0, -1.0])
    }
}

#[test]
fn exact_partials_verify() {
    let r = DeviceHandle::create(CheckedDevices::leaked::<Resistor>("r"), &[]).unwrap();
    let c = DeviceHandle::create(CheckedDevices::leaked::<Capacitor>("c"), &[]).unwrap();
    for at in [[1.2, -0.3, 1e3], [0.0, 0.0, 47.0], [-5.0, 2.0, 0.5]] {
        assert_eq!(VerifyVerdict::of_partials(&r, 0, &CheckedDevices::point(&at), 1e-6), Ok(VerifyVerdict::Exact), "resistor at {at:?}");
    }
    for at in [[1.2, -0.3, 1e-12], [0.7, 0.1, 2e-9], [-3.0, 4.0, 1.0]] {
        assert_eq!(VerifyVerdict::of_partials(&c, 0, &CheckedDevices::point(&at), 1e-6), Ok(VerifyVerdict::Exact), "capacitor at {at:?}");
    }
}

#[test]
fn a_wrong_partial_is_reported_with_its_index() {
    let c = DeviceHandle::create(CheckedDevices::leaked::<SkewedCapacitor>("c_skew"), &[]).unwrap();
    let cap = 2e-9;
    let verdict = VerifyVerdict::of_partials(&c, 0, &CheckedDevices::point(&[0.7, 0.1, cap]), 1e-3).unwrap();
    let VerifyVerdict::Mismatch(found) = verdict else { panic!("a 1 % error is not found: {verdict:?}") };
    assert_eq!(found.len(), 1, "only partial 1 is wrong: {found:?}");
    let m = found[0];
    assert_eq!(m.partial, 1);
    assert_eq!(m.declared, -cap * 1.01);
    assert!((m.finite - -cap).abs() <= 1e-9 * cap, "the finite difference is the true -c: {}", m.finite);
}

#[test]
fn a_point_where_the_limit_is_active_is_skipped() {
    let h = DeviceHandle::create(CheckedDevices::leaked::<Limiter>("lim"), &[]).unwrap();
    // v = 0.9 against LAST = 0.5: clamped to 0.6, so LIMITED != PROPOSED.
    assert_eq!(VerifyVerdict::of_partials(&h, 0, &CheckedDevices::point(&[1.0, 0.1, 0.5]), 1e-6), Ok(VerifyVerdict::Skipped { limit: 0 }));
    // v = 0.55 against LAST = 0.5: inside the band, the partials are compared.
    assert_eq!(VerifyVerdict::of_partials(&h, 0, &CheckedDevices::point(&[0.6, 0.05, 0.5]), 1e-6), Ok(VerifyVerdict::Exact));
}

/// One port, f(x) with a declared df/dx: `NanJacobian` declares NaN; `WrongLog`
/// is ln(x) with a partial 5× too large, whose finite difference is NaN
/// below x = h.
struct NanJacobian;
struct WrongLog;

impl DeviceImplementation for NanJacobian {
    fn default_shape() -> &'static SharedShape {
        CheckedDevices::one_port()
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((NanJacobian, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let x = ShapeParts::real(frame, 0)?;
        frame.write(WritePosition::at(0), &(x * x))?;
        frame.partials(&[f64::NAN])
    }
}

impl DeviceImplementation for WrongLog {
    fn default_shape() -> &'static SharedShape {
        CheckedDevices::one_port()
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((WrongLog, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let x = ShapeParts::real(frame, 0)?;
        frame.write(WritePosition::at(0), &x.ln())?;
        frame.partials(&[5.0 / x])
    }
}

#[test]
fn a_non_finite_partial_is_a_mismatch() {
    let h = DeviceHandle::create(CheckedDevices::leaked::<NanJacobian>("nan"), &[]).unwrap();
    let verdict = VerifyVerdict::of_partials(&h, 0, &CheckedDevices::point(&[2.0]), 1e-6).unwrap();
    let VerifyVerdict::Mismatch(found) = verdict else { panic!("a NaN partial verified: {verdict:?}") };
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].partial, 0);
    assert!(found[0].declared.is_nan());
    assert!((found[0].finite - 4.0).abs() < 1e-6, "the finite difference is 2x = 4: {}", found[0].finite);

    // x − h < 0: the finite difference is NaN, which is not a pass either.
    let h = DeviceHandle::create(CheckedDevices::leaked::<WrongLog>("log"), &[]).unwrap();
    let verdict = VerifyVerdict::of_partials(&h, 0, &CheckedDevices::point(&[1e-7]), 1e-6).unwrap();
    let VerifyVerdict::Mismatch(found) = verdict else { panic!("a NaN finite difference verified: {verdict:?}") };
    assert_eq!(found[0].partial, 0);
    assert!(found[0].finite.is_nan());
    assert!(matches!(VerifyVerdict::of_partials(&h, 0, &CheckedDevices::point(&[2.0]), 1e-6), Ok(VerifyVerdict::Mismatch(_))));
}

/// The devices and points the verification tests check.
struct CheckedDevices;

impl CheckedDevices {
    /// Two-terminal shape, `PARAM` first: k=0 (PARAM F64), p=1, n=2; term T0
    /// `operator` {p, n}; fn 0: reads [p, n, k] writes [T0] partials (0←0) (0←1) (0←2).
    fn two_terminal(operator: TermOperator) -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let k = builder.discrete_pin(DiscretePinSpecification::new("k", &F64, Linkage::parameter()));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let t = builder.term(TermSpecification::new("t", operator, TermEnd::Pin(p), TermEnd::Pin(n)));
        let mut code = FunctionSpecification::new("f");
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_n = code.read::<f64>(Read::continuous_pin_value(n));
        let read_k = code.read::<f64>(Read::discrete_pin_value(k));
        let write = code.write::<f64>(Write::term_value(t));
        code.partial(write, read_p);
        code.partial(write, read_n);
        code.partial(write, read_k);
        builder.function(code);
        builder.freeze().expect("the two-terminal shape freezes")
    }

    /// The shape of `operator`, built once in `slot`.
    fn shared(slot: &'static OnceLock<SharedShape>, operator: TermOperator) -> &'static SharedShape {
        slot.get_or_init(|| CheckedDevices::two_terminal(operator))
    }

    /// The capacitor eval helper `capacitor_eval`.
    fn capacitor_eval(frame: &mut FunctionFrameLens<'_>, skew: f64) -> Result<(), Fault> {
        let (v, c) = (ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        frame.write(WritePosition::at(0), &(c * v))?;
        frame.partials(&[c, -c * skew, v])
    }

    /// The limiter shape helper `limiter_shape`.
    fn limiter_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(|| {
            let mut builder = ShapeBuilder::new();
            let a = builder.continuous_pin(ContinuousPinSpecification::new("a", Linkage::port(0)));
            let k = builder.continuous_pin(ContinuousPinSpecification::new("k", Linkage::port(1)));
            let vd = builder.limit(LimitSpecification::new("vd"));
            let mut code = FunctionSpecification::new("limit");
            let read_a = code.read::<f64>(Read::continuous_pin_value(a));
            let read_k = code.read::<f64>(Read::continuous_pin_value(k));
            code.read::<f64>(Read::limit_previous(vd));
            let proposed = code.write::<f64>(Write::limit_proposed(vd));
            code.write::<f64>(Write::limit_value(vd));
            code.partial(proposed, read_a);
            code.partial(proposed, read_k);
            builder.function(code);
            builder.freeze().expect("the limiter freezes")
        })
    }

    /// The leaked helper `leaked`.
    fn leaked<D: DeviceImplementation>(name: &'static str) -> &'static CallModule {
        Box::leak(Box::new(DeviceType::implemented_by::<D>(name)))
    }

    /// The point helper `point`.
    fn point(values: &[f64]) -> Vec<Vec<u8>> {
        values.iter().map(|v| v.to_le_bytes().to_vec()).collect()
    }

    /// The one port helper `one_port`.
    fn one_port() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(|| {
            let mut builder = ShapeBuilder::new();
            let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
            let t = builder.term(TermSpecification::new("t", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground));
            let mut code = FunctionSpecification::new("f");
            let read = code.read::<f64>(Read::continuous_pin_value(p));
            let write = code.write::<f64>(Write::term_value(t));
            code.partial(write, read);
            builder.function(code);
            builder.freeze().expect("the one-port shape freezes")
        })
    }
}
