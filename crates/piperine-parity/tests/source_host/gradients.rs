//! The gradients of designs with no event against their closed forms and the finite difference, from source through a session (`tests/e2e/gradients/`).

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};

/// The central difference of whole runs (design.md, "Oracles"): the derivative of a response at a point, and a bound of its own error. It
/// reads what the runs give and nothing of the code it judges.
#[derive(Clone, Copy, Debug)]
pub struct FiniteDifference {
    /// The difference over the smaller step.
    pub estimate: f64,
    /// How far the estimate can be from the derivative.
    pub bound: f64,
}

impl FiniteDifference {
    /// The larger step, relative to the point; the smaller is half of it.
    const STEP: f64 = 1e-3;

    /// The derivative of `response` at `point`, each reading of which is off by at most `noise`. With `g(s)` the difference over `s`, whose
    /// truncation goes with `s^2`: `g(S) - g(S/2)` is three quarters of the truncation of `g(S)`, so `4/3 |g(S) - g(S/2)|` is all of it, and
    /// the two readings of the smaller difference add `2 noise / (2 S/2) = 2 noise / S`.
    pub fn of(point: f64, noise: f64, mut response: impl FnMut(f64) -> f64) -> FiniteDifference {
        let step = FiniteDifference::STEP * point.abs();
        let mut over = |half_width: f64| (response(point + half_width) - response(point - half_width)) / (2.0 * half_width);
        let (coarse, estimate) = (over(step), over(step / 2.0));
        FiniteDifference { estimate, bound: 4.0 / 3.0 * (coarse - estimate).abs() + 2.0 * noise / step }
    }

    /// Whether the difference can judge a derivative held to `GRADIENT`: its own error is under a tenth of that bound.
    pub fn is_an_oracle(&self) -> bool {
        self.bound < 0.1 * ToleranceContract::GRADIENT.reltol() * self.estimate.abs()
    }

    /// Holds `actual` to the difference under `GRADIENT`, once the difference has shown that it can judge.
    pub fn holds(&self, fixture: &str, quantity: &str, actual: f64) {
        eprintln!("{fixture} {quantity}: finite difference {:e} within {:e}, piperine {actual:e}, relative {:e}", self.estimate, self.bound, actual / self.estimate - 1.0);
        assert!(self.is_an_oracle(), "{fixture} {quantity}: the finite difference {:e} is no oracle, its own error may be {:e}", self.estimate, self.bound);
        ToleranceContract::GRADIENT.assert(&Point::new(fixture, quantity, Coordinate::OperatingPoint), self.estimate, actual);
    }
}

#[test]
fn the_difference_of_a_quadratic_is_exact() {
    // 3 p^2 + 2 p at p = 2: the central difference of a quadratic has no truncation, so both steps give 6 p + 2 = 14 but for rounding
    let difference = FiniteDifference::of(2.0, 0.0, |p| 3.0 * p * p + 2.0 * p);
    assert!((difference.estimate - 14.0).abs() < 1e-10, "{difference:?}");
    assert!(difference.is_an_oracle(), "{difference:?}");
    difference.holds("quadratic", "d/dp", 14.0);
}

#[test]
fn a_difference_with_a_large_error_is_no_oracle() {
    // exp(20 (p - 1)) at 1: the truncation over 1e-3 is (20e-3)^2 / 6 = 6.7e-5 of the derivative, over a tenth of GRADIENT (1e-5)
    let steep = FiniteDifference::of(1.0, 0.0, |p| (20.0 * (p - 1.0)).exp());
    assert!((steep.bound / steep.estimate - 6.7e-5).abs() < 0.1e-5, "{steep:?}");
    assert!(!steep.is_an_oracle(), "{steep:?}");
    // the line 2 p read to 1e-6: 2e-6 / 1e-3 / 2 = 1e-3 of the derivative
    let noisy = FiniteDifference::of(1.0, 1e-6, |p| 2.0 * p);
    assert!(!noisy.is_an_oracle(), "{noisy:?}");
    let judged = std::panic::catch_unwind(|| noisy.holds("noisy", "d/dp", 2.0));
    let message = judged.expect_err("a bad oracle fails even beside the right number");
    assert!(message.downcast_ref::<String>().is_some_and(|text| text.contains("is no oracle")), "it fails as an oracle");
}
