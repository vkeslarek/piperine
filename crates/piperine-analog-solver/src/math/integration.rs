//! Numerical integration for transient analysis: TR-BDF2 is the sole
//! transient scheme (there is no method-selection surface).
//!
//! The companion coefficients `(c0, c1, c2)` a kernel stamps into the
//! reactive form `i_C = c0·Q_n + c1·Q_{n-1} + c2·Q_{n-2}` come from
//! [`TrBdf2::phase_coefficients`] / [`TrBdf2::stage_coefficients`], so the codegen
//! kernel does not need to know the integration formula family. (Breakpoint
//! landing belongs to the owner protocol, not to a separate trait.)

use crate::tolerances::Tolerances;

// ── TR-BDF2 (sole transient integration scheme) ────────────────────────────
//
// TR-BDF2 (Hosea & Shampine, 1996) advances `[t_n, t_{n+1}]` in two stages
// with the damping parameter γ = 2 − √2: a Trapezoidal stage over `γh` to the
// intermediate point `x_{n+γ}`, then a BDF2 stage over the remaining `(1−γ)h`
// to `x_{n+1}` using `x_{n+γ}` and `x_n` as history. The BDF2 stage is a
// native low-pass filter, giving L-stability (no trapezoidal ringing on
// stiff/LC circuits). This is the only transient scheme — there is no
// method-selection surface.

/// Which sub-step of a TR-BDF2 step the kernel is stamping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrBdf2Phase {
    /// Trapezoidal stage over `γh` → solves for the intermediate `x_{n+γ}`.
    Trapezoidal,
    /// BDF2 stage over `(1−γ)h` → solves for `x_{n+1}` from `x_{n+γ}` and `x_n`.
    Bdf2,
}

/// One `ddt` state's history across a TR-BDF2 step: the argument of one `ddt` instance
/// (§15.2 rule 1), the quantity the integrator advances and the truncation error is measured on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DdtState {
    /// The state at `t_n`, `t_{n+γ}` and `t_{n+1}`.
    pub charge: [f64; 3],
    /// The companion current (the state's derivative) at `t_n`, `t_{n+γ}` and `t_{n+1}`.
    pub current: [f64; 3],
    /// The state's own tolerance (§14.5.2, §17.2.1), the `ABSTOL` of the nature of its carrier, when its term gives one: the
    /// absolute floor of its error, in the place of `reltol` times the run's `chgtol`.
    pub abstol: Option<f64>,
}

/// TR-BDF2 — the sole transient integration scheme. Owns the per-phase
/// companion coefficients and the truncation-error estimate.
pub struct TrBdf2;

impl TrBdf2 {
    /// BDF2 (non-uniform) coefficients for `dQ/dt ≈ c0·Q_n + c1·Q_{n-1} + c2·Q_{n-2}`.
    ///
    /// `dt0 = t_n − t_{n-1}` is the current step; `dt1 = t_{n-1} − t_{n-2}` is the
    /// previous step. With `dt1 = 0` (first step), the formula collapses to
    /// backward-Euler to avoid division by zero.
    fn bdf2_coefficients(dt0: f64, dt1: f64) -> (f64, f64, f64) {
        if dt1 <= 0.0 || !dt1.is_finite() {
            // First step (no history) — fall back to backward-Euler.
            return (1.0 / dt0, -1.0 / dt0, 0.0);
        }
        let sum = dt0 + dt1;
        let c0 = (2.0 * dt0 + dt1) / (dt0 * sum);
        let c1 = -sum / (dt0 * dt1);
        let c2 = dt0 / (dt1 * sum);
        (c0, c1, c2)
    }

    /// The damping parameter γ = 2 − √2 (Hosea & Shampine). With this value
    /// both stages share equal weight and the method is L-stable. Pre-computed
    /// because `f64::sqrt` is not `const` on stable Rust.
    pub const GAMMA: f64 = 0.5857864376269049; // = 2.0 − 1.4142135623730951

    /// Companion coefficients `(c0, c1, c2)` for
    /// `i_C = c0·Q + c1·Q_hist1 + c2·Q_hist2` at the given phase and step `h`.
    ///
    /// - [`Trapezoidal`](TrBdf2Phase::Trapezoidal) over the sub-step `γh`:
    ///   `(2/(γh), −2/(γh), 0)` — the unknown is `Q_{n+γ}`, history is `Q_n`.
    /// - [`Bdf2`](TrBdf2Phase::Bdf2) over the sub-step `(1−γ)h`: the non-uniform
    ///   BDF2 coefficients with previous sub-step `γh` — the unknown is
    ///   `Q_{n+1}`, history is `Q_{n+γ}` then `Q_n`.
    pub fn phase_coefficients(phase: TrBdf2Phase, h: f64) -> (f64, f64, f64) {
        match phase {
            TrBdf2Phase::Trapezoidal => {
                let sub = Self::GAMMA * h;
                (2.0 / sub, -2.0 / sub, 0.0)
            }
            // The BDF2 stage reuses the existing non-uniform formula with the
            // current sub-step `(1−γ)h` and the previous sub-step `γh`.
            TrBdf2Phase::Bdf2 => Self::bdf2_coefficients((1.0 - Self::GAMMA) * h, Self::GAMMA * h),
        }
    }

    /// [`phase_coefficients`](Self::phase_coefficients) with the restart convention
    /// applied — the form device companions stamp.
    ///
    /// The trapezoidal companion `i_{n+γ} = (2/(γh))(Q_{n+γ} − Q_n) − i_n`
    /// needs the previous derivative term `i_n` (capacitor current / inductor
    /// branch voltage). Across a discontinuity — breakpoint edge or a
    /// restarted run — the history is unusable and `prev_h` is 0: keeping the
    /// full `2/(γh)` weight while taking `i_n = 0` doubles the derivative
    /// estimate for the first step (an O(h)·i_n error that scales with the
    /// post-edge current). The standard restart convention degrades that
    /// first TR stage to backward Euler over the `γh` sub-step:
    /// `(1/(γh), −1/(γh), 0)`, no previous-derivative term. The BDF2 stage
    /// only spans the current step and is unaffected.
    pub fn stage_coefficients(phase: TrBdf2Phase, h: f64, prev_h: f64) -> (f64, f64, f64) {
        if matches!(phase, TrBdf2Phase::Trapezoidal) && prev_h <= 0.0 {
            let sub = Self::GAMMA * h;
            return (1.0 / sub, -1.0 / sub, 0.0);
        }
        Self::phase_coefficients(phase, h)
    }

    /// The coefficients of a stage of the step that reads a jump (§15.2.6): the step is first
    /// order throughout. The trapezoidal stage is the restart's backward Euler over `γh`,
    /// `(1/(γh), −1/(γh), 0)`; the second stage is backward Euler over the whole step from the
    /// step's start, `(1/h, 0, −1/h)` on `(Q_{n+1}, Q_{n+γ}, Q_n)`, so the derivative the step
    /// ends with is its secant `(Q_{n+1} − Q_n)/h` and has the sign of the change.
    pub fn jump_coefficients(phase: TrBdf2Phase, h: f64) -> (f64, f64, f64) {
        match phase {
            TrBdf2Phase::Trapezoidal => Self::stage_coefficients(phase, h, 0.0),
            TrBdf2Phase::Bdf2 => (1.0 / h, 0.0, -1.0 / h),
        }
    }

    /// The truncation error of a step over its `ddt` states, normalized as ngspice's `CKTterr`: per state, the method's own
    /// local error `2·C·h·[i_n/γ − i_{n+γ}/(γ(1−γ)) + i_{n+1}/(1−γ)]`, `C = (−3γ² + 4γ − 2) / (12·(2 − γ))`, which is
    /// `h³·q‴` times `C` (M. E. Hosea and L. F. Shampine, "Analysis and implementation of TR-BDF2", Appl. Numer. Math. 20,
    /// 1996, after R. E. Bank et al., 1985), over [`state_bound`](Self::state_bound); the worst is returned. No state is
    /// skipped and a run with no state returns `0.0` (nothing limits the step).
    pub fn state_lte(states: &[DdtState], tol: &Tolerances, h: f64) -> f64 {
        Self::worst_ratio(states, tol, h, |state| Self::own_error(state, h))
    }

    /// The truncation error of the first step of a run, normalized like [`state_lte`](Self::state_lte): per state, the
    /// smaller of the method's own estimate and [`first_order_lte`](Self::first_order_lte)'s. The operating point gives the
    /// states no rate, so `i_n` reads 0. That is the rate of a circuit that starts at rest, and the method's own estimate is
    /// then right. A state that starts from a held or declared value is moving at once, and the method's own estimate reads
    /// the whole rate as error, of order `h` where the step's error is of order `h²`; the first-order estimate reads no `i_n`.
    pub fn first_step_lte(states: &[DdtState], tol: &Tolerances, h: f64) -> f64 {
        Self::worst_ratio(states, tol, h, |state| Self::own_error(state, h).min(Self::first_order_error(state, h)))
    }

    /// The method's own local error of one state over the step `h`.
    fn own_error(state: &DdtState, h: f64) -> f64 {
        let constant = (-3.0 * Self::GAMMA * Self::GAMMA + 4.0 * Self::GAMMA - 2.0) / (12.0 * (2.0 - Self::GAMMA));
        let [i_n, i_gamma, i_n1] = state.current;
        let divided = i_n / Self::GAMMA - i_gamma / (Self::GAMMA * (1.0 - Self::GAMMA)) + i_n1 / (1.0 - Self::GAMMA);
        (2.0 * constant * h * divided).abs()
    }

    /// The first-order estimate of one state's error over the step `h`, from the step's two secants.
    fn first_order_error(state: &DdtState, h: f64) -> f64 {
        let [q_n, q_gamma, q_n1] = state.charge;
        let secant_gamma = (q_gamma - q_n) / (Self::GAMMA * h);
        let secant_whole = (q_n1 - q_n) / h;
        h * (secant_whole - secant_gamma).abs() / (1.0 - Self::GAMMA)
    }

    /// The truncation error of a step with no derivative at its start, normalized like
    /// [`state_lte`](Self::state_lte): the step that reads a jump (§15.2 rule 6). Both its stages are
    /// backward Euler from `q_n`, so the two secants `s_γ = (q_{n+γ} − q_n)/(γh)` and `s_1 = (q_{n+1} − q_n)/h` differ by
    /// `q''·(1−γ)h/2`, and backward Euler's local error over `h` is `(h²/2)·q''`, which gives
    /// `h·|s_1 − s_γ|/(1−γ)` per state. It uses only the step's own two stages, nothing from
    /// before the step, so a jump is not measured and no rate at `t_n` is read. In the first step of a
    /// run the second stage is BDF2: on `q' = λq` the estimate is then `√2` times the true error.
    /// A run with no state returns `0.0`.
    pub fn first_order_lte(states: &[DdtState], tol: &Tolerances, h: f64) -> f64 {
        Self::worst_ratio(states, tol, h, |state| Self::first_order_error(state, h))
    }

    /// The tolerance one state's error is measured against, as ngspice's `CKTterr` takes it: the
    /// larger of `h·(abstol + reltol·max(|i_n|, |i_{n+1}|))` and
    /// `max(reltol·max(|q_n|, |q_{n+1}|), floor)`. The floor is `reltol·chgtol` for a state with no tolerance of its own, and
    /// the tolerance itself, the `ABSTOL` of the nature of its carrier, for a state that has one (§17.2.1): Newton settles that
    /// potential to its `ABSTOL` and no closer, so an error under it is not one the step made.
    fn state_bound(state: &DdtState, tol: &Tolerances, h: f64) -> f64 {
        let by_current = h * (tol.abstol + tol.reltol * state.current[0].abs().max(state.current[2].abs()));
        let by_charge = tol.reltol * state.charge[0].abs().max(state.charge[2].abs());
        let floor = state.abstol.unwrap_or(tol.reltol * tol.chgtol);
        by_current.max(by_charge).max(floor)
    }

    /// The largest `error(state) / state_bound(state)` over the states, `0.0` for none.
    fn worst_ratio(states: &[DdtState], tol: &Tolerances, h: f64, error: impl Fn(&DdtState) -> f64) -> f64 {
        let mut worst = 0.0_f64;
        for state in states {
            let bound = Self::state_bound(state, tol, h);
            if bound > 0.0 {
                worst = worst.max(error(state) / bound);
            }
        }
        worst
    }
}

/// Numerical quadrature over sampled data (noise PSD integration, …).
pub struct Integrator;

impl Integrator {
    /// Trapezoidal integral `Σ ½(x_{i+1} − x_i)·(y_i + y_{i+1})` over
    /// (possibly non-uniform) abscissae. When the slices differ in length the
    /// shorter one bounds the sum; empty/single-point input integrates to 0.
    pub fn trapezoid(xs: &[f64], ys: &[f64]) -> f64 {
        xs.windows(2)
            .zip(ys.windows(2))
            .map(|(x, y)| 0.5 * (x[1] - x[0]) * (y[0] + y[1]))
            .sum()
    }

    /// The integral of a density that is a power law between successive points, ngspice's
    /// quadrature for a noise band (`Nintegrate`): between `(f₁, N₁)` and `(f₂, N₂)` the density
    /// is `N₁·(f/f₁)^a` with `a = ln(N₂/N₁) / ln(f₂/f₁)`, so the interval adds
    /// `N₁·f₁/(a+1)·((f₂/f₁)^(a+1) − 1)`, and `N₁·f₁·ln(f₂/f₁)` when `a = −1`.
    ///
    /// Where a density is not positive its logarithm does not exist, so the interval takes the
    /// plain `N₁·(f₂ − f₁)` (design D8). An interval that does not start at a positive frequency
    /// has no logarithm either and takes the trapezoid. When the slices differ in length the
    /// shorter one bounds the sum, as for [`Integrator::trapezoid`].
    pub fn power_law(frequencies: &[f64], densities: &[f64]) -> f64 {
        frequencies
            .windows(2)
            .zip(densities.windows(2))
            .map(|(f, n)| Self::power_law_interval((f[0], n[0]), (f[1], n[1])))
            .sum()
    }

    /// One interval of [`Integrator::power_law`] between the points `(f₁, N₁)` and `(f₂, N₂)`.
    fn power_law_interval((f1, n1): (f64, f64), (f2, n2): (f64, f64)) -> f64 {
        /// The distance of `a + 1` from 0 under which the exponent counts as `−1`, as ngspice's.
        const LOG_CASE: f64 = 1.0e-10;
        if f2 == f1 {
            return 0.0;
        }
        if f1 <= 0.0 || f2 <= 0.0 {
            return 0.5 * (f2 - f1) * (n1 + n2);
        }
        if n1 <= 0.0 || n2 <= 0.0 {
            return n1 * (f2 - f1);
        }
        let ratio = f2 / f1;
        let exponent_plus_one = (n2 / n1).ln() / ratio.ln() + 1.0;
        if exponent_plus_one.abs() < LOG_CASE {
            n1 * f1 * ratio.ln()
        } else {
            n1 * f1 / exponent_plus_one * (ratio.powf(exponent_plus_one) - 1.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trapezoid_uniform_grid() {
        // y = x² on [0, 2] with unit spacing: ½(0+1) + ½(1+4) = 3.0.
        let xs = [0.0, 1.0, 2.0];
        let ys = [0.0, 1.0, 4.0];
        assert_eq!(Integrator::trapezoid(&xs, &ys), 3.0);
    }

    #[test]
    fn trapezoid_non_uniform_grid() {
        // y = x on [0, 0.5, 2]: ½·0.5·(0+0.5) + ½·1.5·(0.5+2) = 0.125 + 1.875.
        let xs = [0.0, 0.5, 2.0];
        let ys = [0.0, 0.5, 2.0];
        assert_eq!(Integrator::trapezoid(&xs, &ys), 2.0);
    }

    #[test]
    fn trapezoid_degenerate_inputs_integrate_to_zero() {
        assert_eq!(Integrator::trapezoid(&[], &[]), 0.0);
        assert_eq!(Integrator::trapezoid(&[1.0], &[2.0]), 0.0);
        // Length mismatch: the shorter slice bounds the sum.
        assert_eq!(Integrator::trapezoid(&[0.0, 1.0, 2.0], &[1.0, 1.0]), 1.0);
    }

    // ── bdf2_coeffs (the helper behind `TrBdf2::phase_coefficients` BDF2) ───────

    #[test]
    fn bdf2_uniform_collapses_to_canonical_form() {
        let dt = 1e-3_f64;
        let (c0, c1, c2) = TrBdf2::bdf2_coefficients(dt, dt);
        // Uniform-step BDF2: c0 = 3/(2·dt), c1 = −2/dt, c2 = 1/(2·dt).
        assert!((c0 - 1500.0).abs() < 1e-9, "c0 = {c0}");
        assert!((c1 + 2000.0).abs() < 1e-9, "c1 = {c1}");
        assert!((c2 - 500.0).abs() < 1e-9, "c2 = {c2}");
    }

    #[test]
    fn bdf2_first_step_falls_back_to_backward_euler() {
        // dt1 = 0 → no history → backward-Euler.
        let (c0, c1, c2) = TrBdf2::bdf2_coefficients(1e-3, 0.0);
        assert!((c0 - 1000.0).abs() < 1e-9);
        assert!((c1 + 1000.0).abs() < 1e-9);
        assert_eq!(c2, 0.0);
    }

    #[test]
    fn bdf2_non_uniform_uses_three_point_formula() {
        let dt0 = 1e-3;
        let dt1 = 2e-3;
        let (c0, c1, c2) = TrBdf2::bdf2_coefficients(dt0, dt1);
        // Hand-computed from the non-uniform formula with dt0=1e-3, dt1=2e-3.
        let sum = dt0 + dt1;
        assert!((c0 - (2.0 * dt0 + dt1) / (dt0 * sum)).abs() < 1e-9);
        assert!((c1 + sum / (dt0 * dt1)).abs() < 1e-9);
        assert!((c2 - dt0 / (dt1 * sum)).abs() < 1e-9);
    }

    // ── TR-BDF2 ───────────────────────────────────────────────────────────

    /// Tolerances with a charge tolerance varied.
    struct ChargeTolerance;

    impl ChargeTolerance {
        /// Tolerances with `chgtol` as given, a flow `abstol` of 0 and every other value as the run's default.
        fn with_chgtol(chgtol: f64) -> Tolerances {
            Tolerances { chgtol, abstol: 0.0, ..Tolerances::default() }
        }
    }

    /// The local error of the step over `h` whose one current is `i_{n+1}`: `2·|C|·h·i_{n+1}/(1 − γ)`, with
    /// `|C| = 0.0404401145…`.
    struct LateCurrent;

    impl LateCurrent {
        fn error(h: f64, current: f64) -> f64 {
            2.0 * 0.040_440_114_519_880_86 * h * current / (1.0 - TrBdf2::GAMMA)
        }
    }

    #[test]
    fn the_state_estimate_reads_chgtol() {
        // q up to 3e-16 C, one current of 1e-7 A at t_{n+1}, abstol 0, h 1 ns: h·reltol·i is 1e-19 C. With chgtol 1e-14 the
        // bound is reltol·chgtol = 1e-17 C, with chgtol 1e-16 it is reltol·3e-16 = 3e-19 C.
        let state = DdtState { charge: [0.0, 1e-16, 3e-16], current: [0.0, 0.0, 1e-7], abstol: None };
        let error = LateCurrent::error(1e-9, 1e-7);
        let under = TrBdf2::state_lte(&[state], &ChargeTolerance::with_chgtol(1e-14), 1e-9);
        let above = TrBdf2::state_lte(&[state], &ChargeTolerance::with_chgtol(1e-16), 1e-9);
        assert!((under - error / 1e-17).abs() < 1e-9 * under, "chgtol above the charge: {under}");
        assert!((above - error / 3e-19).abs() < 1e-9 * above, "chgtol below the charge: {above}");
        assert!(above > 10.0 * under);
    }

    #[test]
    fn a_state_with_its_own_tolerance_is_tested_to_it() {
        // v up to 4e-6 V, one rate of 1e3 V/s, h 1 ns, flow abstol 0: the bound is the largest of h·reltol·i = 1e-9 V,
        // reltol·4e-6 = 4e-9 V and the state's 1e-6 V, whatever the run's chgtol.
        let state = DdtState { charge: [0.0, 1e-6, 4e-6], current: [0.0, 0.0, 1e3], abstol: Some(1e-6) };
        let ratio = TrBdf2::state_lte(&[state], &ChargeTolerance::with_chgtol(1e-14), 1e-9);
        let expected = LateCurrent::error(1e-9, 1e3) / 1e-6;
        assert!((ratio - expected).abs() < 1e-9 * expected, "ratio {ratio}, expected {expected}");
        assert_eq!(TrBdf2::state_lte(&[state], &ChargeTolerance::with_chgtol(1.0), 1e-9), ratio, "chgtol is not read");
    }

    #[test]
    fn a_state_far_above_its_own_tolerance_is_tested_against_its_size() {
        // v up to 1.01 V: the bound is reltol·1.01 = 1.01e-3 V, over the 1e-6 V of the state, as without a tolerance of its
        // own.
        let state = DdtState { charge: [1.0, 1.0, 1.01], current: [0.0, 0.0, 1e5], abstol: Some(1e-6) };
        let tolerances = ChargeTolerance::with_chgtol(1e-14);
        let ratio = TrBdf2::state_lte(&[state], &tolerances, 1e-9);
        let expected = LateCurrent::error(1e-9, 1e5) / 1.01e-3;
        assert!((ratio - expected).abs() < 1e-9 * expected, "ratio {ratio}, expected {expected}");
        assert_eq!(TrBdf2::state_lte(&[DdtState { abstol: None, ..state }], &tolerances, 1e-9), ratio);
    }

    #[test]
    fn the_state_estimate_is_the_local_error_of_the_method() {
        // y' = −y from y(0) = 1: one step of the two stages against e^(−h). The estimate over the true error is 1 + O(h).
        for (h, within) in [(0.1, 0.04), (0.01, 0.004)] {
            let g = TrBdf2::GAMMA;
            let trapezoidal = g * h / 2.0;
            let y_gamma = (1.0 - trapezoidal) / (1.0 + trapezoidal);
            let (a1, a0, b) = (1.0 / (g * (2.0 - g)), (1.0 - g) * (1.0 - g) / (g * (2.0 - g)), (1.0 - g) / (2.0 - g));
            let y_next = (a1 * y_gamma - a0) / (1.0 + b * h);
            let state = DdtState { charge: [1.0, y_gamma, y_next], current: [-1.0, -y_gamma, -y_next], abstol: Some(1.0) };
            let tolerances = ChargeTolerance::with_chgtol(1e-14);
            // the bound is the state's tolerance, 1: the ratio is the estimate
            let estimate = TrBdf2::state_lte(&[state], &tolerances, h);
            let truth = ((-h).exp() - y_next).abs();
            assert!((estimate / truth - 1.0).abs() < within, "h {h}: estimate {estimate:e}, true error {truth:e}");
        }
    }

    #[test]
    fn the_state_estimate_is_the_local_error_of_the_method_on_an_oscillator() {
        // The LC pair q' = p, p' = −q, one step from an angle of 0.7 rad, where neither third derivative vanishes. The
        // estimate of each state over its own true error is 1 + O(h).
        for (h, within) in [(0.1_f64, 0.1), (0.01, 0.01)] {
            let g = TrBdf2::GAMMA;
            let t = g * h / 2.0;
            let (q, p) = (0.7_f64.cos(), -0.7_f64.sin());
            let q_gamma = (q * (1.0 - t * t) + 2.0 * t * p) / (1.0 + t * t);
            let p_gamma = (p * (1.0 - t * t) - 2.0 * t * q) / (1.0 + t * t);
            let (a1, a0, b) = (1.0 / (g * (2.0 - g)), (1.0 - g) * (1.0 - g) / (g * (2.0 - g)), (1.0 - g) / (2.0 - g));
            let (q_history, p_history) = (a1 * q_gamma - a0 * q, a1 * p_gamma - a0 * p);
            let denominator = 1.0 + b * b * h * h;
            let q_next = (q_history + b * h * p_history) / denominator;
            let p_next = (p_history - b * h * q_history) / denominator;
            let states = [
                (DdtState { charge: [q, q_gamma, q_next], current: [p, p_gamma, p_next], abstol: Some(1.0) }, q * h.cos() + p * h.sin()),
                (DdtState { charge: [p, p_gamma, p_next], current: [-q, -q_gamma, -q_next], abstol: Some(1.0) }, p * h.cos() - q * h.sin()),
            ];
            for (state, exact) in states {
                let estimate = TrBdf2::state_lte(&[state], &ChargeTolerance::with_chgtol(1e-14), h);
                let truth = (exact - state.charge[2]).abs();
                assert!((estimate / truth - 1.0).abs() < within, "h {h}: estimate {estimate:e}, true error {truth:e}");
            }
        }
    }

    #[test]
    fn the_jump_estimate_reads_the_state_s_own_tolerance() {
        // v = [0, 0, 1e-6] V: backward Euler's estimate is h·(1e-6/h)/(1 − γ) = 1e-6/0.41421356 = 2.41421356e-6 V, against the
        // state's 1e-6 V.
        let state = DdtState { charge: [0.0, 0.0, 1e-6], current: [0.0, 0.0, 0.0], abstol: Some(1e-6) };
        let ratio = TrBdf2::first_order_lte(&[state], &ChargeTolerance::with_chgtol(1e-14), 1e-9);
        assert!((ratio - 2.414_213_562_4).abs() < 1e-9, "ratio {ratio}");
    }

    #[test]
    fn the_state_estimate_is_zero_for_a_linear_charge() {
        // q(t) = 2e-9·t has one current throughout, and the method is exact for it.
        let h = 1e-6;
        let q = |fraction: f64| 2e-9 * fraction * h;
        let state = DdtState { charge: [q(0.0), q(TrBdf2::GAMMA), q(1.0)], current: [2e-9, 2e-9, 2e-9], abstol: None };
        assert!(TrBdf2::state_lte(&[state], &Tolerances::default(), h) < 1e-9);
        assert_eq!(TrBdf2::state_lte(&[], &Tolerances::default(), h), 0.0, "no state, nothing limits the step");
    }

    #[test]
    fn the_jump_estimate_is_zero_for_a_state_linear_in_time() {
        let h = 1e-6;
        let q = |fraction: f64| 2e-9 * fraction * h;
        let state = DdtState { charge: [q(0.0), q(TrBdf2::GAMMA), q(1.0)], current: [2e-9, 2e-9, 2e-9], abstol: None };
        assert!(TrBdf2::first_order_lte(&[state], &Tolerances::default(), h) < 1e-9);
    }

    #[test]
    fn the_jump_estimate_of_a_quadratic_state_is_backward_eulers_error() {
        // q = t²: q'' = 2, so backward Euler's error over h is (h²/2)·q'' = h². The bound is
        // reltol·max(|q_n|, |q_{n+1}|, chgtol) = reltol·h² (abstol 0, no current), so the ratio is
        // 1/reltol.
        let h = 1e-3;
        let tol = Tolerances { abstol: 0.0, ..Tolerances::default() };
        let q = |fraction: f64| (fraction * h).powi(2);
        let state = DdtState { charge: [q(0.0), q(TrBdf2::GAMMA), q(1.0)], current: [0.0, 0.0, 0.0], abstol: None };
        let ratio = TrBdf2::first_order_lte(&[state], &tol, h);
        let expected = 1.0 / tol.reltol;
        assert!((ratio - expected).abs() < 0.01 * expected, "ratio {ratio}, expected {expected}");
    }

    #[test]
    fn the_jump_estimate_of_no_state_is_zero() {
        assert_eq!(TrBdf2::first_order_lte(&[], &Tolerances::default(), 1e-6), 0.0);
    }

    #[test]
    fn the_jump_estimate_is_normalized_like_the_state_estimate() {
        // One state, one error: the two estimates differ only by the error they measure, so the
        // ratio of the results is the ratio of the errors.
        let h = 1e-6;
        let tol = Tolerances::default();
        let state = DdtState { charge: [0.0, 1e-10, 4e-10], current: [0.0, 0.0, 1e-4], abstol: None };
        let own = LateCurrent::error(h, 1e-4);
        let secants = h * (4e-10 / h - 1e-10 / (TrBdf2::GAMMA * h)).abs() / (1.0 - TrBdf2::GAMMA);
        let ratio = TrBdf2::first_order_lte(&[state], &tol, h) / TrBdf2::state_lte(&[state], &tol, h);
        assert!((ratio - secants / own).abs() < 1e-9 * ratio, "ratio {ratio}");
    }

    #[test]
    fn a_rise_from_flat_is_measured_and_rejected() {
        // Flat over γh, a rise of 1e-9 C over the rest: the old node estimate skipped it (the
        // asymmetric differences); the state estimate is 2·|C|·h·1e-3/(1 − γ) = 1.95e-10 C over reltol·1e-9 C.
        let tol = Tolerances::default();
        let state = DdtState { charge: [0.0, 0.0, 1e-9], current: [0.0, 0.0, 1e-3], abstol: None };
        let error = TrBdf2::state_lte(&[state], &tol, 1e-6);
        assert!(error > tol.trtol, "error {error} against trtol {}", tol.trtol);
    }

    #[test]
    fn trbdf2_gamma_is_two_minus_sqrt2() {
        // γ = 2 − √2 ≈ 0.5857864376269049.
        assert!((TrBdf2::GAMMA - (2.0 - 2.0_f64.sqrt())).abs() < 1e-12);
        assert!((TrBdf2::GAMMA - 0.5857864376269049).abs() < 1e-9);
        // Equal-weight stages: γ and (1−γ) both positive.
        const { assert!(TrBdf2::GAMMA > 0.0 && TrBdf2::GAMMA < 1.0); }
        // Sanity: γ + (1−γ) = 1, and 1−γ = √2 − 1.
        assert!(((1.0 - TrBdf2::GAMMA) - (2.0_f64.sqrt() - 1.0)).abs() < 1e-12);
    }

    #[test]
    fn trbdf2_trapezoidal_phase_coefficients_match_formula() {
        // TR phase over γh: i_C = (2/(γh))·Q_{n+γ} − (2/(γh))·Q_n, c2 = 0.
        let h = 1e-3;
        let sub = TrBdf2::GAMMA * h;
        let (c0, c1, c2) = TrBdf2::phase_coefficients(TrBdf2Phase::Trapezoidal, h);
        assert!((c0 - 2.0 / sub).abs() < 1e-6 * (2.0 / sub).abs(), "c0 = {c0}");
        assert!((c1 + 2.0 / sub).abs() < 1e-6 * (2.0 / sub).abs(), "c1 = {c1}");
        assert_eq!(c2, 0.0);
    }

    #[test]
    fn trbdf2_bdf2_phase_coefficients_match_nonuniform_formula() {
        // BDF2 phase over (1−γ)h with previous sub-step γh must equal the
        // existing non-uniform bdf2_coeffs(dt0=(1−γ)h, dt1=γh) — the kernel
        // delegates to that single source of truth.
        let h = 1e-3;
        let dt0 = (1.0 - TrBdf2::GAMMA) * h;
        let dt1 = TrBdf2::GAMMA * h;
        let expected = TrBdf2::bdf2_coefficients(dt0, dt1);
        let got = TrBdf2::phase_coefficients(TrBdf2Phase::Bdf2, h);
        assert!((got.0 - expected.0).abs() < 1e-6 * expected.0.abs(), "c0 {} vs {}", got.0, expected.0);
        assert!((got.1 - expected.1).abs() < 1e-6 * expected.1.abs(), "c1 {} vs {}", got.1, expected.1);
        assert!((got.2 - expected.2).abs() < 1e-6 * expected.2.abs(), "c2 {} vs {}", got.2, expected.2);
    }

    #[test]
    fn trbdf2_bdf2_phase_coefficients_hand_computed() {
        // Hand-computed for h = 1e-3, γ = 2−√2 ≈ 0.5857864:
        //   dt0 = (1−γ)h ≈ 4.14214e-4, dt1 = γh ≈ 5.85786e-4, sum = h = 1e-3
        //   c0 = (2·dt0+dt1)/(dt0·sum) ≈ 3414.21
        //   c1 = −sum/(dt0·dt1)        ≈ −4121.32
        //   c2 = dt0/(dt1·sum)         ≈ 707.107
        let h = 1e-3;
        let (c0, c1, c2) = TrBdf2::phase_coefficients(TrBdf2Phase::Bdf2, h);
        let dt0 = (1.0 - TrBdf2::GAMMA) * h;
        let dt1 = TrBdf2::GAMMA * h;
        let sum = dt0 + dt1;
        assert!((c0 - (2.0 * dt0 + dt1) / (dt0 * sum)).abs() < 1e-3);
        assert!((c1 - (-sum / (dt0 * dt1))).abs() < 1e-3);
        assert!((c2 - dt0 / (dt1 * sum)).abs() < 1e-3);
    }

    #[test]
    fn trbdf2_stage_coefficients_degrade_to_backward_euler_on_restart() {
        // Restart convention (prev_h = 0): the TR stage cannot trust a
        // previous derivative, so it must stamp backward Euler over the γh
        // sub-step — (1/(γh), −1/(γh), 0) — NOT the trapezoid's 2/(γh),
        // which doubles the first-step derivative after a discontinuity.
        let h = 1e-3;
        let sub = TrBdf2::GAMMA * h;
        let (c0, c1, c2) = TrBdf2::stage_coefficients(TrBdf2Phase::Trapezoidal, h, 0.0);
        assert!((c0 - 1.0 / sub).abs() < 1e-6 * (1.0 / sub).abs(), "c0 = {c0}");
        assert!((c1 + 1.0 / sub).abs() < 1e-6 * (1.0 / sub).abs(), "c1 = {c1}");
        assert_eq!(c2, 0.0);
        // The BDF2 stage only spans the current step — unaffected by restart.
        assert_eq!(
            TrBdf2::stage_coefficients(TrBdf2Phase::Bdf2, h, 0.0),
            TrBdf2::phase_coefficients(TrBdf2Phase::Bdf2, h)
        );
    }

    #[test]
    fn trbdf2_stage_coefficients_pass_through_with_history() {
        // With real history (prev_h > 0) the TR stage keeps the full
        // trapezoid weights from phase_coeffs.
        let h = 1e-3;
        assert_eq!(
            TrBdf2::stage_coefficients(TrBdf2Phase::Trapezoidal, h, 2e-4),
            TrBdf2::phase_coefficients(TrBdf2Phase::Trapezoidal, h)
        );
    }
}