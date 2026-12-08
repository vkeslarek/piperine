//! The partials verifier over every function of a hand-written device (Port AC 4): each function of the instance's shape is run at
//! generic points built from the byte length of each read, and every
//! declared partial must agree with its central difference. A target that
//! defines its own devices calls `verify_every_function` for each of them
//! (the test of this crate, `its_devices_pass_the_partials_verifier`, holds every device to it).

use piperine_abi::caller::DeviceHandle;
use piperine_abi::shape::frame_lengths::FrameLengths;
use piperine_abi::shape::index::FunctionIndex;
use piperine_abi::shape::view::ShapeView;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::verify::VerifyVerdict;

/// A function that is a fixture of a failure path: what it does at every point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fixture {
    /// It writes a non-finite value (the finite difference is non-finite).
    NonFinite,
    /// Its limit is active at every point (§8: nothing to compare).
    AlwaysLimited,
    /// It breaks purity (F1) by design, so its finite difference disagrees.
    Impure,
}

/// The partials verifier over every function of a hand-written device.
pub struct PartialsCheck;

impl PartialsCheck {
    /// One read's bytes at a point: an `F64` (8 bytes) is `real`; a byte (a `BIT`, a `CHANGED`,
    /// a flag, an age) is `bit`; any other layout is zero bytes.
    fn read_bytes(len: usize, real: f64, bit: u8) -> Vec<u8> {
        match len {
            8 => real.to_le_bytes().to_vec(),
            1 => vec![bit],
            n => vec![0u8; n],
        }
    }

    /// Two points with positive, moderate, distinct reals (a param read as a
    /// divisor or under a logarithm stays meaningful) and both `BIT` values.
    fn points(lens: &[usize]) -> [Vec<Vec<u8>>; 2] {
        let a = lens.iter().enumerate().map(|(j, len)| PartialsCheck::read_bytes(*len, 0.3 + 0.13 * j as f64, 1)).collect();
        let b = lens.iter().enumerate().map(|(j, len)| PartialsCheck::read_bytes(*len, 0.05 + 0.07 * j as f64, 0)).collect();
        [a, b]
    }

    /// Every function of `module` (created with its defaults) passes the partials
    /// verifier at both generic points: no mismatch, no fault, and at least one
    /// point where every limit it writes is inactive (`Exact`). A module whose
    /// default shape has no function has nothing to verify and is not created.
    pub fn verify_every_function(name: &str, module: &'static RawDeviceType) {
        PartialsCheck::run(name, module, &[], &[]);
    }

    /// As `verify_every_function`, with read `read` of function `k` held at
    /// `value` at both points (`(k, read, value)`): a read the fixture guards
    /// (a time window, a threshold) stays on the side the circuit uses.
    pub fn verify_every_function_with(name: &str, module: &'static RawDeviceType, fixed: &[(u32, usize, f64)]) {
        PartialsCheck::run(name, module, fixed, &[]);
    }

    /// As `verify_every_function`, but the functions in `fixtures` are fixtures
    /// of a failure path and must behave as declared at both points.
    pub fn verify_every_function_except(name: &str, module: &'static RawDeviceType, fixtures: &[(u32, Fixture)]) {
        PartialsCheck::run(name, module, &[], fixtures);
    }

    /// Runs every function of `module` at the generic points, holding the reads in `fixed` and treating the functions in `fixtures` as fixtures of a failure path.
    fn run(name: &str, module: &'static RawDeviceType, fixed: &[(u32, usize, f64)], fixtures: &[(u32, Fixture)]) {
        if module.default_shape().functions.is_empty() {
            return;
        }
        let handle = DeviceHandle::create(module, &[]).unwrap_or_else(|e| panic!("create {name}: {e}"));
        let view = ShapeView::of(handle.shape()).unwrap_or_else(|refused| panic!("{name}: {refused}"));
        let lengths = FrameLengths::of(&view);
        for k in 0..view.functions().count() as u32 {
            let lens = lengths.read_lengths_of(FunctionIndex::at(k)).unwrap_or_else(|| panic!("{name} fn {k}: no such function")).to_vec();
            let fixture = fixtures.iter().find(|(f, _)| *f == k).map(|(_, x)| *x);
            let mut exact = false;
            for (i, mut point) in PartialsCheck::points(&lens).into_iter().enumerate() {
                for (_, read, value) in fixed.iter().filter(|(f, _, _)| *f == k) {
                    point[*read] = PartialsCheck::read_bytes(lens[*read], *value, 1);
                }
                let verdict = VerifyVerdict::of_partials(&handle, k, &point, 1.0e-6);
                match (fixture, verdict) {
                    (Some(Fixture::NonFinite), Ok(VerifyVerdict::Mismatch(m))) if m.iter().all(|m| !m.finite.is_finite()) => {}
                    (Some(Fixture::AlwaysLimited), Ok(VerifyVerdict::Skipped { .. })) => {}
                    (Some(Fixture::Impure), Ok(VerifyVerdict::Mismatch(_))) => {}
                    (Some(x), v) => panic!("{name} fn {k} point {i}: the {x:?} fixture gave {v:?}"),
                    (None, Err(e)) => panic!("{name} fn {k} point {i}: the function faulted: {e}"),
                    (None, Ok(VerifyVerdict::Exact)) => exact = true,
                    (None, Ok(VerifyVerdict::Skipped { .. })) => {}
                    (None, Ok(VerifyVerdict::Mismatch(m))) => panic!("{name} fn {k} point {i}: declared partials disagree: {m:?}"),
                }
            }
            assert!(exact || fixture.is_some(), "{name} fn {k}: no point with every limit inactive");
        }
    }
}
