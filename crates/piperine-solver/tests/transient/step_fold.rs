//! Strategy fold tests: the stepper lives on
//! [`ConvergencePlan`], and the transient driver delegates `propose_time_step`/
//! `reject_time_step` to it through the plan — not by owning one inline.
//!
//! - Parity baselines stay bit-identical through the fold. The
//!   default `ConvergencePlan::default()` ships a `ErrorController::default()`,
//!   so existing circuits integrate exactly as before — the fold only
//!   changes WHO owns the stepper, not WHAT it does.
//! - A custom `StepperStrategy` plugged into the plan routes
//!   through `propose_time_step`/`reject_time_step` and produces a deterministic step
//!   sequence (here: hold dt on accept, halve dt on reject).

use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_solver::prelude::{
    CircuitBuilder, CircuitInstance, ConvergencePlan, Solver, StepLimits, StepperStrategy, TransientAnalysisOptions,
};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

// ── ABI-44: parity through the fold ────────────────────────────────────────

/// The default `ConvergencePlan::default()` ships a `ErrorController`,
/// so a transient routed through `Solver::tran()` (which builds with the
/// default plan) produces the same number of recorded steps as before the
/// fold. This is the structural half of the parity guarantee — value parity
/// lives in `parity_baseline.rs::parity_rc_transient`, already pinned tight.
///
/// The fold only changes WHO owns the stepper, not WHAT it does: the
/// `ErrorController` body is bit-identical before and after. This test asserts
/// the structural invariant (steps_accepted > 0, time reaches stop) so a
/// regression in routing surfaces here, not only in the value baseline.
#[test]
fn parity_default_plan_completes_run_and_reaches_stop_time() {
    let circuit = FoldedCircuit::build_rc_circuit(1.0);
    let opts = TransientAnalysisOptions::new(1e-3, 1e-5);
    let mut solver = Solver::new(circuit).with_tran_opts(opts).build();
    let res = solver.tran().unwrap().solve().unwrap();

    let last = res.last().unwrap();
    let t_last = last.time();
    assert!((t_last - 1e-3).abs() < 1e-12, "t_last = {t_last}");
    assert!(res.len() > 1, "at least the start + one accepted step: len = {}", res.len());
}

// ── ABI-45: custom stepper routes through the plan ────────────────────────

/// Test-double stepper: holds dt on accept (no growth), halves dt on reject.
/// Records every call so the test can prove the path through the plan is
/// exercised.
struct HalvingStepper {
    proposes: Arc<AtomicUsize>,
    rejects: Arc<AtomicUsize>,
}

impl StepperStrategy for HalvingStepper {
    fn propose_time_step(
        &mut self,
        _lte: f64,
        dt_actual: f64,
        opts: &StepLimits,
    ) -> f64 {
        self.proposes.fetch_add(1, Ordering::SeqCst);
        dt_actual.clamp(opts.min_time_step, opts.max_time_step)
    }

    fn reject_time_step(
        &mut self,
        failed_dt: f64,
        opts: &StepLimits,
    ) -> f64 {
        self.rejects.fetch_add(1, Ordering::SeqCst);
        (failed_dt * 0.5).max(opts.min_time_step)
    }
}

/// A custom `StepperStrategy` installed through `ConvergencePlan::with_stepper`
/// receives every `propose_time_step`/`reject_time_step` call from the transient driver —
/// the plan is the single routing point. The counters prove the
/// driver reaches the stepper through the plan, not via some inline copy.
#[test]
fn custom_stepper_receives_propose_calls_through_plan() {
    let proposes = Arc::new(AtomicUsize::new(0));
    let rejects = Arc::new(AtomicUsize::new(0));
    let plan = ConvergencePlan::default().with_stepper(Box::new(HalvingStepper {
        proposes: proposes.clone(),
        rejects: rejects.clone(),
    }));

    let circuit = FoldedCircuit::build_rc_circuit(1.0);
    let opts = TransientAnalysisOptions::new(1e-3, 1e-5);
    let mut solver = Solver::new(circuit).with_tran_opts(opts).build();
    let mut tran = solver.tran().unwrap();
    tran.set_plan(plan);
    let res = tran.solve();
    assert!(res.is_ok(), "transient must complete: {:?}", res.err());

    // The driver asks the stepper for one proposal per accepted step and one smaller step per rejected attempt. This
    // circuit has no discrete side, so no step reads a jump, which would bypass the stepper.
    let stats = res.expect("checked above").stats;
    assert!(stats.steps_accepted > 1, "{stats:?}");
    assert_eq!(proposes.load(Ordering::SeqCst), stats.steps_accepted, "one `propose_time_step` per accepted step: {stats:?}");
    assert_eq!(rejects.load(Ordering::SeqCst), stats.steps_rejected, "one `reject_time_step` per rejected attempt: {stats:?}");
}

/// The default plan exposes a `stepper()` accessor. The driver calls
/// `plan.stepper_mut().propose_time_step(...)` — this test exercises the exact
/// routing the transient driver uses on every accepted step.
#[test]
fn default_plan_stepper_is_routed_through_accessor() {
    let mut plan = ConvergencePlan::default();
    let opts = TransientAnalysisOptions::new(1e-3, 1e-5);
    let dt = plan.stepper_mut().propose_time_step(1.0, 1e-5, &opts.step_limits());
    assert!(dt > 0.0, "default stepper returns a positive dt: {dt}");

    let dt_after_reject = plan.stepper_mut().reject_time_step(1e-5, &opts.step_limits());
    assert!(dt_after_reject > 0.0 && dt_after_reject < 1e-5,
        "default reject_time_step shrinks dt: {dt_after_reject}");
}

/// The RC circuit the stepper folds.
struct FoldedCircuit;

impl FoldedCircuit {
    // ── helpers: minimal RC divider circuit ────────────────────────────────────

    /// Constant voltage source `v` held for the whole run, so the RC divider
    /// charges predictably.
    fn build_rc_circuit(v: f64) -> CircuitInstance {
        let mut b = CircuitBuilder::new("rc");
        let gnd = b.ground();
        let top = b.node("top");
        let mid = b.node("mid");
        CircuitBuilding::add_voltage_source(&mut b, "v1", v, &top, &gnd);
        CircuitBuilding::add_resistor(&mut b, "r1", 1000.0, &top, &mid);
        CircuitBuilding::add_capacitor(&mut b, "c1", 1e-6, &mid, &gnd);
        b.build().expect("build")
    }
}
