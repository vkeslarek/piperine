//! The transient driver on devices: an RC step reads
//! `1 - e^-1` with the literal and tolerance of `helper_devices.rs`; a
//! continuous pin's `init` starts Newton and is held through a transient's
//! operating point only; a rejected stage leaves the term histories as they
//! were; a stop off the tick grid is reached exactly once, by a step that integrates; the
//! step whose target is the stop ends at the stop bit for bit.

use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::solver_devices::abi_tran::{ChargedCapacitor, FlakyCapacitor};
use piperine_device_fixtures::circuits::Counting;
use piperine_device_fixtures::mixed_design;
use piperine_device_fixtures::digital;
use std::sync::Arc;

use piperine_abi::raw::RawDeviceType;
use piperine_solver::device_authoring::{ParamValue, BindPort};
use piperine_solver::device_authoring::InitialValue;
use piperine_solver::prelude::{CircuitBuilder, AnalysisContext, TransientAnalysisOptions};

/// One tick of the session's default resolution, 1 fs.
const TICK: f64 = 1.0e-15;
const INITIAL_VOLTAGE: f64 = 3.0;

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn rc_step_reads_one_minus_exp_on_devices() {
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

    let mut solver = circuit
        .transient(TransientAnalysisOptions::new(tau, tau / 100.0), AnalysisContext::default())
        .expect("tran");
    solver.apply_initial_conditions(vec![InitialValue { reference: out.clone(), value: 0.0 }]);
    let result = solver.solve().expect("solve");
    let last = result.last().expect("steps");

    let v = last.get_node(&CircuitBuilding::node_id(&out)).expect("v(out)");
    let analytic = 1.0 - (-1.0_f64).exp();
    assert!((last.time() - tau).abs() < 1.0e-12, "stopped at t = {}", last.time());
    assert!((v - analytic).abs() < 1.0e-3, "v(rc) = {v} vs 1 - 1/e = {analytic}");
}

#[test]
fn a_stop_off_the_tick_grid_is_reached_once_by_an_integrating_step() {
    let tau: f64 = 1.0e3 * 1.5915494309189535e-9;
    let fraction = (tau / 1.0e-15).fract();
    assert!(fraction > 0.5, "the stop must round up on the 1 fs grid: {fraction}");
    let (_, steps) = ChargedCircuit::rc_to(tau);
    StepChecks::assert_strictly_increasing(&steps);
    let (t, v) = *steps.last().expect("steps");
    // the stop is rounded to the tick before the run (§15 T2)
    let rounded = (tau / TICK).round() * TICK;
    assert!((t - rounded).abs() < 1.0e-12 * tau, "stopped at t = {t:e}");
    let analytic = 1.0 - (-1.0_f64).exp();
    assert!((v - analytic).abs() < 1.0e-3, "v(out) at the stop = {v} vs 1 - 1/e = {analytic}");
    let at_stop = steps.iter().filter(|(s, _)| (s - rounded).abs() < 1.0e-12 * tau).count();
    assert_eq!(at_stop, 1, "one record at the stop: {:?}", &steps[steps.len().saturating_sub(3)..]);
}

#[test]
fn a_stop_on_the_tick_grid_ends_on_its_own_step() {
    let stop = 1.6e-6;
    let (tau, steps) = ChargedCircuit::rc_to(stop);
    StepChecks::assert_strictly_increasing(&steps);
    let (t, v) = *steps.last().expect("steps");
    assert!((t - stop).abs() < 1.0e-12 * stop, "stopped at t = {t:e}");
    let analytic = 1.0 - (-stop / tau).exp();
    assert!((v - analytic).abs() < 1.0e-3, "v(out) at the stop = {v} vs {analytic}");
}

#[test]
fn a_step_that_would_end_one_tick_short_of_the_stop_ends_at_the_stop() {
    // Appendix C.2: a step whose end lies within two ticks short of the stop ends at the stop (the
    // remainder would be a step of a tick, integrated as noise). The grid of 100 ns steps reaches
    // 1 us one tick short of this stop: the step to 1 us is not taken, the last step ends at the stop.
    let stop = 1.0e-6 + TICK;
    let times = ChargedCircuit::capped_rc_times(stop, None);
    assert_eq!(*times.last().expect("steps"), stop, "the run ends at the stop");
    let before = times[times.len() - 2];
    assert!(stop - before > 0.5e-7, "no step ends within two ticks of the stop: the one before it is at {before:e}");
}

#[test]
fn the_cap_still_bounds_a_step_the_stop_snap_would_stretch() {
    // The snap moves an end to the stop; it must not stretch the step past the `CAP` of the last
    // accepted solution. The cap is 100 ns and the stop lies 1.5 ticks past the 1 us the capped
    // grid reaches: no step is wider than the cap, and the run still ends at the stop.
    // a tick and a half past 1 us, rounded to the tick before the run (§15 T2)
    let given = 1.0e-6 + 1.5 * TICK;
    let stop = (given / TICK).round() * TICK;
    let cap = 1.0e-7;
    let times = ChargedCircuit::capped_rc_times(given, Some(cap));
    assert_eq!(*times.last().expect("steps"), stop, "the run ends at the stop");
    for pair in times.windows(2) {
        let width = pair[1] - pair[0];
        assert!(width <= cap + 0.1 * TICK, "a step of {width:e} s past the {cap:e} s cap, ending at {:e}", pair[1]);
    }
}

/// The step whose target is the stop ends at the stop bit for bit, on the tick grid or off it,
/// and records it once: a non-landing step ends at the controller's proposal only short of the stop.
#[test]
fn the_stop_is_reached_bit_exactly_and_recorded_once() {
    let off_grid: f64 = 1.0e3 * 1.5915494309189535e-9;
    // The `tran_rc` twin's run: 10 us with the step capped at 10 ns.
    let mut capped = TransientAnalysisOptions::new(1.0e-5, 1.0e-8);
    capped.max_time_step = 1.0e-8;
    let mut off_grid_capped = TransientAnalysisOptions::new(off_grid * 6.0, 1.0e-8);
    off_grid_capped.max_time_step = 1.0e-8;
    let runs = [
        TransientAnalysisOptions::new(off_grid, off_grid / 400.0),
        TransientAnalysisOptions::new(1.6e-6, 1.6e-6 / 400.0),
        capped,
        off_grid_capped,
    ];
    for options in runs {
        // the run ends at the stop rounded to the tick (§15 T2); one on the grid keeps its bits
        let given = options.stop_time;
        let ticks = given / TICK;
        let on_grid = (ticks - ticks.round()).abs() <= (1e-9 + ticks * 1e-13).min(0.5);
        let stop = if on_grid { given } else { ticks.round() * TICK };
        let (_, steps) = ChargedCircuit::rc_with(options);
        StepChecks::assert_strictly_increasing(&steps);
        let (t, _) = *steps.last().expect("steps");
        assert_eq!(t.to_bits(), stop.to_bits(), "stop {stop:e}: the last record is at t = {t:e}");
        let at_stop = steps.iter().filter(|(s, _)| *s == stop).count();
        assert_eq!(at_stop, 1, "stop {stop:e}: one record at the stop");
    }
}

#[test]
fn a_continuous_initial_value_starts_newton_and_is_held_through_the_operating_point() {
    let tau = 1.0e3 * 1.0e-6;
    let (mut circuit, out) = ChargedCircuit::discharge();

    // A plain operating point has no source: the `init` is not a hold there.
    let result = circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("solve");
    assert!(result.get_node(&CircuitBuilding::node_id(&out)).expect("v(out)").abs() < 1.0e-12);

    let result = circuit
        .transient(TransientAnalysisOptions::new(tau, tau / 100.0), AnalysisContext::default())
        .expect("tran")
        .solve()
        .expect("solve");
    // The transient's operating point starts at, and is held to, the seed ...
    let first = result.get(0).expect("the operating point").get_node(&CircuitBuilding::node_id(&out)).expect("v(out)");
    assert!((first - INITIAL_VOLTAGE).abs() < 1.0e-9, "v(out) at t = 0 is {first}");
    // ... and the hold is released afterwards: the capacitor discharges.
    let last = result.last().expect("steps").get_node(&CircuitBuilding::node_id(&out)).expect("v(out)");
    let analytic = INITIAL_VOLTAGE * (-1.0_f64).exp();
    assert!((last - analytic).abs() < 3.0e-3, "v(out) = {last} vs {analytic}");
}

#[test]
fn a_rejected_stage_restores_the_term_history() {
    let tau = 1.0e3 * 1.0e-6;
    let dt = tau / 100.0;

    // The histories after the operating point only: the step budget is spent before any step.
    let (mut control, _) = ChargedCircuit::discharge_of(ChargedCircuit::flaky_capacitor());
    {
        let options = TransientAnalysisOptions::new(tau, dt).with_max_steps(0);
        let mut solver = control.transient(options, AnalysisContext::default()).expect("tran");
        assert!(solver.solve().is_err(), "no step may run");
    }
    let at_start = control.bound().analog.snapshot();

    // The first step's first stage converges and pushes a row of every history; its second stage
    // (t = dt, past the time the device faults at) fails, and at `dt_min = dt` the run ends there.
    // The rejected attempt must leave nothing of that first stage behind.
    let (mut failing, _) = ChargedCircuit::discharge_of(ChargedCircuit::flaky_capacitor());
    {
        let options = TransientAnalysisOptions::new(tau, dt).with_min_time_step(dt);
        let mut solver = failing.transient(options, AnalysisContext::default()).expect("tran");
        let err = solver.solve().err().expect("the second stage faults").to_string();
        assert!(err.contains("late"), "{err}");
    }
    assert_eq!(failing.bound().analog.snapshot(), at_start);

    // Accepted steps do move the histories, so the comparison above has teeth.
    let (mut running, _) = ChargedCircuit::discharge();
    running.transient(TransientAnalysisOptions::new(tau, dt), AnalysisContext::default()).expect("tran").solve().expect("solve");
    let (mut still, _) = ChargedCircuit::discharge();
    {
        let options = TransientAnalysisOptions::new(tau, dt).with_max_steps(0);
        let _ = still.transient(options, AnalysisContext::default()).expect("tran").solve();
    }
    assert_ne!(running.bound().analog.snapshot(), still.bound().analog.snapshot());
}

#[test]
fn the_transient_driver_iterates_with_the_plans_strategy() {
    // Every Newton solve of a run goes through the strategy of the plan the driver was given,
    // the transient's operating point included (HYG-10 AC 1): one damp_update per iteration, so
    // the strategy's count is the steps' iterations plus the iterations of the same operating
    // point solved alone under the same plan.
    let counting_plan = || {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let plan = piperine_analog_solver::convergence::ConvergencePlan::default().with_newton(Box::new(Counting(Arc::clone(&calls))));
        (calls, plan)
    };
    let (operating_calls, operating_plan) = counting_plan();
    let mut alone = ChargedCircuit::diode_clamp();
    let operating = alone.dc(AnalysisContext::default()).expect("dc").with_plan(operating_plan).solve().expect("the operating point");
    let operating_iterations = operating_calls.load(std::sync::atomic::Ordering::SeqCst);
    assert!(operating_iterations > 2, "the operating point needs several iterations: {operating_iterations}");
    assert_eq!(operating_iterations, operating.stats.newton_iterations, "the strategy sees every iteration of a DC solve");

    let (calls, plan) = counting_plan();
    let mut circuit = ChargedCircuit::diode_clamp();
    let mut solver = circuit.transient(TransientAnalysisOptions::new(1.0e-4, 1.0e-6), AnalysisContext::default()).expect("tran");
    solver.set_plan(plan);
    let result = solver.solve().expect("solve");
    let seen = calls.load(std::sync::atomic::Ordering::SeqCst);
    assert!(result.len() > 10, "the run took steps");
    assert_eq!(seen, operating_iterations + result.stats.newton_iterations, "the strategy saw the steps and the operating point ({operating_iterations} op, {} steps)", result.stats.newton_iterations);
}

#[test]
fn the_step_after_a_jump_is_capped_at_a_tenth_of_the_last() {
    // One timer edges every microsecond; a controller that has grown its step (the RC is at rest
    // between edges, the ceiling is 100 ns) would otherwise take a full step into the jump.
    let mut b = CircuitBuilder::new("jumps");
    ChargedCircuit::jump_into_rc(&mut b, "a", 1.0e-6);
    let mut circuit = b.build().expect("build");
    let options = TransientAnalysisOptions::new(4.5e-6, 1.0e-7);
    let result = circuit.transient(options, AnalysisContext::default()).expect("tran").solve().expect("solve");
    let times: Vec<f64> = result.iter().map(|s| s.time()).collect();
    let edges = [1.0e-6, 2.0e-6, 3.0e-6, 4.0e-6];
    assert_eq!(StepChecks::assert_jump_steps_are_capped(&times, &edges), 4, "every edge was a landing: {times:?}");
}

#[test]
fn two_jumps_in_one_restart_step_restart_from_the_later() {
    // Two timers whose edges are 0.25 us apart: the step after the later edge is capped from the
    // step that landed on it, not from the earlier jump's.
    let mut b = CircuitBuilder::new("two jumps");
    ChargedCircuit::jump_into_rc(&mut b, "a", 1.0e-6);
    ChargedCircuit::jump_into_rc(&mut b, "b", 1.25e-6);
    let mut circuit = b.build().expect("build");
    let options = TransientAnalysisOptions::new(3.0e-6, 1.0e-7);
    let result = circuit.transient(options, AnalysisContext::default()).expect("tran").solve().expect("solve");
    let times: Vec<f64> = result.iter().map(|s| s.time()).collect();
    let edges = [1.0e-6, 1.25e-6, 2.0e-6, 2.5e-6];
    assert_eq!(StepChecks::assert_jump_steps_are_capped(&times, &edges), 4, "every edge was a landing: {times:?}");
}

/// The RC circuits of the ABI transient tests: charged, flaky, discharging, clamped and jumped.
struct ChargedCircuit;

impl ChargedCircuit {

    /// The charged c helper `charged_capacitor`.
    fn charged_capacitor() -> &'static RawDeviceType {
        ChargedCapacitor::module()
    }

    /// The flaky c helper `flaky_capacitor`.
    fn flaky_capacitor() -> &'static RawDeviceType {
        FlakyCapacitor::module()
    }

    /// The RC of `rc_step_reads_one_minus_exp_on_devices` with the corner of the `ac_rc`/`tran_rc`
    /// twins: `tau = 1 kohm * 1.5915494309189535e-9 F`, 1591549430.92 ticks of the default 1 fs grid.
    fn rc_to(stop: f64) -> (f64, Vec<(f64, f64)>) {
        let options = TransientAnalysisOptions::new(stop, stop / 400.0);
        ChargedCircuit::rc_with(options)
    }

    /// `rc_to` under the given options.
    fn rc_with(options: TransientAnalysisOptions) -> (f64, Vec<(f64, f64)>) {
        let (r, c) = (1.0e3, 1.5915494309189535e-9);
        let tau = r * c;
        let mut b = CircuitBuilder::new("rc");
        let gnd = b.ground();
        let top = b.node("top");
        let out = b.node("out");
        CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &top, &gnd);
        CircuitBuilding::add_resistor(&mut b, "r1", r, &top, &out);
        CircuitBuilding::add_capacitor(&mut b, "c1", c, &out, &gnd);
        let mut circuit = b.build().expect("build");
        let mut solver = circuit.transient(options, AnalysisContext::default()).expect("tran");
        solver.apply_initial_conditions(vec![InitialValue { reference: out.clone(), value: 0.0 }]);
        let result = solver.solve().expect("solve");
        let id = CircuitBuilding::node_id(&out);
        (tau, result.iter().map(|s| (s.time(), s.get_node(&id).expect("v(out)"))).collect())
    }

    /// A 1 V source through 1 kohm into 1 nF at `out`, with an optional `CAP` watch of `cap` seconds on
    /// `top`, run to `stop` with the steps at most 100 ns: the accepted times.
    fn capped_rc_times(stop: f64, cap: Option<f64>) -> Vec<f64> {
        let mut b = CircuitBuilder::new("capped rc");
        let gnd = b.ground();
        let top = b.node("top");
        let out = b.node("out");
        CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &top, &gnd);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &top, &out);
        CircuitBuilding::add_capacitor(&mut b, "c1", 1.0e-9, &out, &gnd);
        if let Some(cap) = cap {
            b.device(mixed_design::Capped::module(), "cap0", &[("cap", ParamValue::Real(cap))], &[BindPort::Node(top)]);
        }
        let mut circuit = b.build().expect("build");
        let mut options = TransientAnalysisOptions::new(stop, 1.0e-7);
        options.max_time_step = 1.0e-7;
        let result = circuit.transient(options, AnalysisContext::default()).expect("tran").solve().expect("solve");
        result.iter().map(|step| step.time()).collect()
    }

    /// A capacitor of `module` (seeded to `INITIAL_VOLTAGE`) over a resistor to
    /// ground: `v(out)` decays from its `init`.
    fn discharge_of(
        module: &'static RawDeviceType,
    ) -> (piperine_solver::prelude::CircuitInstance, piperine_solver::prelude::AnalogReference) {
        let mut b = CircuitBuilder::new("discharge");
        let gnd = b.ground();
        let out = b.node("out");
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &out, &gnd);
        b.device(module, "c1", &[("c", ParamValue::Real(1.0e-6))], &[BindPort::Node(out.clone()), BindPort::Node(gnd)]);
        (b.build().expect("build"), out)
    }

    /// The discharge helper `discharge`.
    fn discharge() -> (piperine_solver::prelude::CircuitInstance, piperine_solver::prelude::AnalogReference) {
        ChargedCircuit::discharge_of(ChargedCircuit::charged_capacitor())
    }

    /// A 5 V source through 1 kohm into a diode (the operating point needs several Newton
    /// iterations) with a 1 uF capacitor across it, as a built circuit.
    fn diode_clamp() -> piperine_solver::prelude::CircuitInstance {
        let mut b = CircuitBuilder::new("clamp");
        let gnd = b.ground();
        let top = b.node("top");
        let out = b.node("out");
        CircuitBuilding::add_voltage_source(&mut b, "v1", 5.0, &top, &gnd);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &top, &out);
        CircuitBuilding::add_diode(&mut b, "d1", 1.0e-14, &out, &gnd);
        CircuitBuilding::add_capacitor(&mut b, "c1", 1.0e-6, &out, &gnd);
        b.build().expect("build")
    }

    /// A timer on `code` toggling every `half`, a DAC of 1 V on it driving `o`, and `o` charging 1 nF
    /// through 1 kohm.
    fn jump_into_rc(b: &mut CircuitBuilder, name: &str, half: f64) {
        let gnd = b.ground();
        let o = b.node(&format!("{name}_o"));
        let c = b.node(&format!("{name}_c"));
        let code = || BindPort::Net(format!("{name}_code"));
        b.device(digital::Timer::module(), &format!("clk_{name}"), &[("half", ParamValue::Real(half))], &[code()]);
        b.device(mixed_design::BitDigitalToAnalog::module(), &format!("dac_{name}"), &[("vref", ParamValue::Real(1.0))], &[code(), BindPort::Node(o.clone())]);
        CircuitBuilding::add_resistor(b, &format!("r_{name}"), 1.0e3, &o, &c);
        CircuitBuilding::add_capacitor(b, &format!("c_{name}"), 1.0e-9, &c, &gnd);
    }
}

/// What the steps of a run must show: strictly increasing, or capped around a jump.
struct StepChecks;

impl StepChecks {
    /// Times strictly increase: no record repeats a time (a zero-length step records one).
    fn assert_strictly_increasing(steps: &[(f64, f64)]) {
        for pair in steps.windows(2) {
            assert!(pair[1].0 > pair[0].0, "records at {:e} then {:e}: {steps:?}", pair[0].0, pair[1].0);
        }
    }

    /// The step after each edge in `edges` is at most a tenth of the step that landed on the edge and
    /// of the gap to the next edge; returns how many edges were checked.
    fn assert_jump_steps_are_capped(times: &[f64], edges: &[f64]) -> usize {
        let mut checked = 0;
        for (n, edge) in edges.iter().enumerate() {
            let Some(k) = times.iter().position(|t| (t - edge).abs() < 1.0e-15) else { continue };
            if k == 0 || k + 1 >= times.len() {
                continue;
            }
            let (landing, after) = (times[k] - times[k - 1], times[k + 1] - times[k]);
            let gap = edges.get(n + 1).map_or(f64::INFINITY, |next| next - edge);
            let bound = 0.1 * landing.min(gap);
            assert!(after <= bound * (1.0 + 1.0e-9) + 1.0e-15, "after the edge at {edge:e}: step {after:e} exceeds a tenth of the landing step {landing:e} and of the gap {gap:e}");
            assert!(after >= 1.0e-15, "the step is floored at dt_min, not zero: {after:e}");
            checked += 1;
        }
        checked
    }
}
