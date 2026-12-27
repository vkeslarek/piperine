//! Scope: the truncation test and the step floor on the `ddt` states (spec Part V §17.2 Resolution "Where rule 1 is measured"). A sine source drives a nonlinear capacitor
//! directly, so its node voltage is the source's and only the charge says where the step is
//! too large; `chgtol` is read; every expected current is the analytic `dq/dt`.

use piperine_device_fixtures::circuit;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::solver_devices::truncation::{CubicCapacitor, FAULTED, FaultOnce, StepSource};
use std::f64::consts::PI;

use piperine_abi::raw::RawDeviceType;
use piperine_analog_solver::netlist::BranchIdentifier;
use piperine_solver::device_authoring::{BindPort, InitialValue, ParamValue};
use piperine_solver::prelude::{CircuitBuilder, AnalysisContext, TransientAnalysisOptions};

const FREQUENCY: f64 = 1.0e5;

#[test]
fn a_source_driven_nonlinear_capacitor_meets_the_current_tolerance() {
    // HYG-07 AC 2 (amended 2026-11-17, ngspice CKTterr's criterion per Q1(a)): the source holds
    // the node at `sin(ωt)`, so the node basis sees only the sine's curvature; the charge basis
    // sees the cubic. At every accepted step the source current (minus the capacitor's, KCL at
    // the node) differs from the analytic `dq/dt = (c0 + 3·c1·v²)·dv/dt`, `v = sin(ωt)`, by at
    // most `trtol·tol` with `tol = max(abstol + reltol·|i|, reltol·max(|q|, chgtol)/h)`, ngspice's
    // own tolerance. Measured when written: the new basis peaks at 0.27 of that bound, the
    // node-potential basis at 2.28 (it fails).
    let tol = AnalysisContext::default().tolerances;
    let (c0, c1) = (1.0e-10, 1.0e-9);
    // The run refuses a step at 1 times the tolerance (`trtol = 1`); the bound below stays `trtol`'s default, 7. The bound is
    // on the current, the estimate on the charge: a step the default accepts (up to 7 times the tolerance) may leave the
    // current past it, and nothing in the step control holds the current itself.
    let mut held = AnalysisContext::default();
    held.tolerances.trtol = 1.0;
    let steps = TruncationRuns::run(c0, c1, held);
    // An exact count. The source moves at t = 0, where the operating point gives the charge no rate: with the method's
    // own estimate alone at the first step, which read that rate as error, it was 131; with the step law's exponent of
    // the old estimate, 0.7 with an integral term and a growth of 1.5, it was 120.
    assert_eq!(steps.len(), 127, "{} steps", steps.len());
    let omega = 2.0 * PI * FREQUENCY;
    let charge = |t: f64| {
        let v = (omega * t).sin();
        c0 * v + c1 * v * v * v
    };
    for pair in steps.windows(2) {
        let ((t_before, _), (t, branch)) = (pair[0], pair[1]);
        let h = t - t_before;
        let v = (omega * t).sin();
        let analytic = (c0 + 3.0 * c1 * v * v) * omega * (omega * t).cos();
        let per_step = (tol.abstol + tol.reltol * analytic.abs()).max(tol.reltol * charge(t).abs().max(charge(t_before).abs()).max(tol.chgtol) / h);
        let bound = tol.trtol * per_step;
        let error = (-branch - analytic).abs();
        assert!(error <= bound, "t = {t:e}: source current {} against dq/dt {analytic} (error {error:e}, bound {bound:e})", -branch);
    }
}

#[test]
fn a_larger_chgtol_takes_fewer_steps() {
    // HYG-07 AC 3: every charge here is under the default `chgtol` (1e-14 C: c0·1 V = 1e-16 C),
    // so the charge floor `reltol·chgtol` sets the bound; raising `chgtol` by 10⁶ loosens it
    // 10⁶-fold and the run takes fewer steps.
    let default = AnalysisContext::default();
    let mut loose = AnalysisContext::default();
    loose.tolerances.chgtol = default.tolerances.chgtol * 1e6;
    let tight_steps = TruncationRuns::run(1.0e-16, 1.0e-16, default).len();
    let loose_steps = TruncationRuns::run(1.0e-16, 1.0e-16, loose).len();
    assert!(loose_steps < tight_steps, "{loose_steps} steps with chgtol raised, {tight_steps} with the default");
}

#[test]
fn a_state_that_moves_from_the_start_takes_the_first_step_the_run_gives() {
    // A capacitor held at 0 V charges through 1 kOhm from 1 V: its current at t = 0 is 1 mA, which the operating point does not
    // give the state. The first step has no derivative behind it, so it is tested with the first-order estimate, which at a
    // step of a thousandth of the time constant passes: it is the step the run gives, and nothing is rejected.
    let (r, c) = (1.0e3, 1.0e-6);
    let tau = r * c;
    let mut b = CircuitBuilder::new("rc");
    let gnd = b.ground();
    let top = b.node("top");
    let out = b.node("out");
    CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &top, &gnd);
    CircuitBuilding::add_resistor(&mut b, "r1", r, &top, &out);
    CircuitBuilding::add_capacitor(&mut b, "c1", c, &out, &gnd);
    let mut circuit = b.build().expect("build");
    let first = tau / 1000.0;
    let mut solver = circuit.transient(TransientAnalysisOptions::new(tau, first), AnalysisContext::default()).expect("tran");
    solver.apply_initial_conditions(vec![InitialValue { reference: out, value: 0.0 }]);
    let result = solver.solve().expect("solve");
    let times: Vec<f64> = result.iter().map(|step| step.time()).collect();
    assert_eq!(times[0], 0.0);
    assert!((times[1] - first).abs() < 1e-6 * first, "the first step is {:e}, not {first:e}", times[1]);
    assert_eq!(result.stats.rejected_truncation, 0, "{:?}", result.stats);
}

#[test]
fn an_unannounced_corner_is_accepted_at_the_floor_and_counted() {
    // HYG-09 AC 1 (amended 2026-11-18, ngspice's floor rule): a 1 V step at 1.03 us that nothing
    // announces, across 1 nF, leaves a step at the 1 ns floor whose charge still jumps by 1 nC.
    // Nothing smaller is tried and ngspice completes this circuit, so the run completes: the step
    // at the floor is accepted, counted in `floor_accepts`, and the run reaches its stop.
    let result = TruncationRuns::run_corner(1.03e-6, 0.0, 1.0e-9, 2.0e-6).expect("the corner is accepted at the floor, not failed");
    assert!(result.stats.floor_accepts >= 1, "the step at the floor was counted: {:?}", result.stats);
    assert_eq!(result.last().expect("a last step").time(), 2.0e-6, "the run reaches its stop");
}

#[test]
fn the_default_floor_takes_the_same_corner_too() {
    // The corner of the verifier's evidence: the default `dt_min` (1e-15) and a hard step.
    let result = TruncationRuns::run_corner(1.03e-6, 0.0, 1.0e-15, 2.0e-6).expect("the corner completes with the default floor");
    assert!(result.stats.floor_accepts >= 1, "{:?}", result.stats);
    assert_eq!(result.last().expect("a last step").time(), 2.0e-6);
}

#[test]
fn a_proposal_that_lands_on_the_floor_is_accepted_not_failed() {
    // HYG-09 AC 2 (amended): a 5 ns `tanh` corner with a 1 ns floor. The controller's proposal
    // after an accepted step lands on the floor before the corner; that attempt (no larger
    // attempt failed before it) is taken, not failed: the run completes.
    let result = TruncationRuns::run_corner(1.03e-6, 5.0e-9, 1.0e-9, 2.0e-6).expect("the tanh corner completes");
    assert_eq!(result.last().expect("a last step").time(), 2.0e-6);
}

#[test]
fn a_corner_at_the_stop_time_is_accepted_at_the_floor() {
    // Edge case 6 (amended): the corner is at the stop time, so the step at the floor is the one
    // that ends there; it is accepted and the run ends at that time.
    let stop = 1.03e-6;
    let result = TruncationRuns::run_corner(stop, 0.0, 1.0e-9, stop).expect("the step at the floor is accepted");
    assert_eq!(result.last().expect("a last step").time(), stop);
    assert!(result.stats.floor_accepts >= 1, "{:?}", result.stats);
}

#[test]
fn a_failed_step_that_falls_to_the_floor_is_retaken_there_once() {
    // HYG-09 AC 2 (amended, ngspice's `olddelta` rule): the attempt of 100 ns fails Newton once;
    // an eighth of it is under the 50 ns floor, so the step is retaken at the floor, counted
    // once, and the retry (which converges) lets the run complete.
    let result = TruncationRuns::run_once_faulting(5.0e-8).expect("the retry at the floor converges");
    assert_eq!(result.stats.min_time_step_floor_hits, 1, "one retake at the floor: {:?}", result.stats);
    assert!(result.stats.steps_rejected >= 1, "{:?}", result.stats);
    assert_eq!(result.last().expect("a last step").time(), 1.0e-6);
}

#[test]
fn a_failure_at_an_attempt_already_at_the_floor_is_not_retried() {
    // The controller's proposal reaches the floor with no larger attempt before it (the floor is
    // the 100 ns step itself): the one Newton failure ends the run, as ngspice's "Timestep too
    // small" does (`olddelta` is not above `delmin`). A retry would have converged, so the failure
    // is the proof that none was made. The failure keeps its own error (a device fault, which has
    // no run code); a Newton exhaustion at the floor is `E0508` (failure_rules.rs).
    let error = TruncationRuns::run_once_faulting(1.0e-7).map(|_| ()).expect_err("a failure at the floor ends the run");
    let text = error.to_string();
    assert!(text.contains("once") && text.contains("at t = 6"), "{text}");
}

/// The circuits the truncation tests run and the corners they fault in.
struct TruncationRuns;

impl TruncationRuns {

    /// The cubic capacitor helper `cubic_capacitor`.
    fn cubic_capacitor() -> &'static RawDeviceType {
        CubicCapacitor::module()
    }

    /// A 1 V sine of `FREQUENCY` across the cubic capacitor `c0`, `c1`, run for one period with the
    /// step free to grow (`dt_max` = the period) under `context`: every accepted step as
    /// `(time, source branch current)`.
    fn run(c0: f64, c1: f64, context: AnalysisContext) -> Vec<(f64, f64)> {
        let mut b = CircuitBuilder::new("Top");
        let gnd = b.ground();
        let top = b.node("top");
        let nodes = [BindPort::Node(top.clone()), BindPort::Node(gnd)];
        b.device(circuit::SineSource::module(), "v1", &[("amp", ParamValue::Real(1.0)), ("freq", ParamValue::Real(FREQUENCY))], &nodes);
        b.device(TruncationRuns::cubic_capacitor(), "c1", &[("c0", ParamValue::Real(c0)), ("c1", ParamValue::Real(c1))], &nodes);
        let period = 1.0 / FREQUENCY;
        let mut options = TransientAnalysisOptions::new(period, period / 1000.0);
        options.max_time_step = period;
        let mut solver = piperine_solver::prelude::Solver::new(b.build().expect("build")).with_context(context).with_tran_opts(options).build();
        let result = solver.tran().expect("transient").solve().expect("the transient solves");
        let source = BranchIdentifier::new("v1", "f");
        result.iter().map(|step| (step.time(), step.get_branch(source.clone()).expect("the source current"))).collect()
    }

    /// The step source helper `step_source`.
    fn step_source() -> &'static RawDeviceType {
        StepSource::module()
    }

    /// The source across a 1 nF capacitor, run to `stop` with the step cap at 100 ns.
    fn run_corner(at: f64, width: f64, dt_min: f64, stop: f64) -> Result<piperine_solver::prelude::TransientAnalysisResult, piperine_solver::device_authoring::AnalogError> {
        let mut b = CircuitBuilder::new("Top");
        let gnd = b.ground();
        let top = b.node("top");
        let nodes = [BindPort::Node(top), BindPort::Node(gnd)];
        b.device(TruncationRuns::step_source(), "v1", &[("at", ParamValue::Real(at)), ("width", ParamValue::Real(width))], &nodes);
        b.device(circuit::Capacitor::module(), "c1", &[("c", ParamValue::Real(1.0e-9))], &nodes);
        let mut options = TransientAnalysisOptions::new(stop, 1.0e-7);
        options.min_time_step = dt_min;
        options.max_time_step = 1.0e-7;
        let mut solver = piperine_solver::prelude::Solver::new(b.build().expect("build")).with_tran_opts(options).build();
        solver.tran().and_then(|mut t| t.solve())
    }

    /// A 1 kHz sine across 1 nF and the once-faulting conductance, run to 1 us at steps of 100 ns
    /// (the cap and the first step) with the floor at `dt_min`.
    fn run_once_faulting(dt_min: f64) -> Result<piperine_solver::prelude::TransientAnalysisResult, piperine_solver::device_authoring::AnalogError> {
        FAULTED.with(|faulted| faulted.set(false));
        let mut b = CircuitBuilder::new("Top");
        let gnd = b.ground();
        let top = b.node("top");
        let nodes = [BindPort::Node(top), BindPort::Node(gnd)];
        b.device(circuit::SineSource::module(), "v1", &[("amp", ParamValue::Real(1.0)), ("freq", ParamValue::Real(1.0e3))], &nodes);
        b.device(circuit::Capacitor::module(), "c1", &[("c", ParamValue::Real(1.0e-9))], &nodes);
        b.device(FaultOnce::module(), "g1", &[], &nodes);
        let mut options = TransientAnalysisOptions::new(1.0e-6, 1.0e-7);
        options.min_time_step = dt_min;
        options.max_time_step = 1.0e-7;
        let mut solver = piperine_solver::prelude::Solver::new(b.build().expect("build")).with_tran_opts(options).build();
        let outcome = solver.tran().and_then(|mut t| t.solve());
        assert!(FAULTED.with(|faulted| faulted.get()), "the Newton failure happened");
        outcome
    }
}
