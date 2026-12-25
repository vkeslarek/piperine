//! The default timestep controller of a transient: a run with it reaches its stop time, and it grows and cuts the step.

use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_solver::prelude::{
    CircuitBuilder, CircuitInstance, PiController, Solver, TransientAnalysisOptions,
};

/// A transient through `Solver::tran()` records its steps and reaches the stop time.
#[test]
fn a_default_transient_reaches_its_stop_time() {
    let circuit = FoldedCircuit::build_rc_circuit(1.0);
    let opts = TransientAnalysisOptions::new(1e-3, 1e-5);
    let mut solver = Solver::new(circuit).with_tran_opts(opts).build();
    let res = solver.tran().unwrap().solve().unwrap();

    let last = res.last().unwrap();
    let t_last = last.time();
    assert!((t_last - 1e-3).abs() < 1e-12, "t_last = {t_last}");
    assert!(res.len() > 1, "at least the start + one accepted step: len = {}", res.len());
}

/// The controller proposes a positive step after an accepted one and a smaller one after a rejected one.
#[test]
fn the_default_controller_shrinks_a_rejected_step() {
    let mut controller = PiController::default();
    let opts = TransientAnalysisOptions::new(1e-3, 1e-5);
    let dt = controller.propose_time_step(1.0, 1e-5, &opts.step_limits());
    assert!(dt > 0.0, "a positive dt: {dt}");

    let dt_after_reject = controller.reject_time_step(1e-5, &opts.step_limits());
    assert!(dt_after_reject > 0.0 && dt_after_reject < 1e-5, "reject_time_step shrinks dt: {dt_after_reject}");
}

/// The RC circuit of the run.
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
