//! `ddt` off a whole addend, run from MSL source: a factor of a product with a probe, a result read by an event, of a
//! carrier with a tolerance of its own, and the held state of §11.2's `Bounded`; and `ddx` through the forms of a body, read at the operating point.
//! Each module is written in
//! `tests/structure/derivative.msl`; every expected value is written from the criterion it cites.
#![cfg(unix)]

use piperine_parity::probe::OutputProbe;
use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext, NodeIdentifier, Solver, TransientAnalysisOptions};
use piperine_solver::protocol::ObservationKind;

use piperine_parity::mixed_design::BuiltDesign;

/// The model file `tests/structure/derivative.msl`, loaded as a project.
struct DerivativeModels;

impl DerivativeModels {
    fn project() -> ParityProject {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/structure/derivative.msl");
        ParityProject::new(&path)
    }

    /// The model file `tests/structure/capturing_fields.msl`, whose benches are refused, loaded as a project.
    fn refused_project() -> ParityProject {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/structure/capturing_fields.msl");
        ParityProject::new(&path)
    }
}

/// What the derivative benches record and how many steps they take.
struct DerivativeReadings;

impl DerivativeReadings {
    /// The `x` of the one record the watcher of `top` emits at 1 ms of a transient to 2 ms.
    fn derivative_recorded_at_one_millisecond(top: &str) -> f64 {
        let seen = BuiltDesign::of(&DerivativeModels::project(), top).run(2e-3, 0.1e-3);
        let records: Vec<(f64, Vec<u8>)> = seen.all().iter().filter_map(|o| match &o.kind {
            ObservationKind::Record { bytes, .. } => Some((o.time, bytes.clone())),
            _ => None,
        }).collect();
        assert_eq!(records.len(), 1, "one record: {records:?}");
        assert!((records[0].0 - 1e-3).abs() <= 1e-12, "at 1 ms, got {}", records[0].0);
        f64::from_le_bytes(records[0].1[..8].try_into().expect("the field x"))
    }

    /// The accepted steps of the transient of `top` to 10 us with the step cap of the whole run.
    fn accepted_steps(top: &str) -> usize {
        let built = BuiltDesign::of(&DerivativeModels::project(), top);
        let mut options = TransientAnalysisOptions::new(10e-6, 10e-6);
        options.max_time_step = 10e-6;
        let circuit = built.compiled.circuit().unwrap_or_else(|e| panic!("{e}"));
        let mut solver = Solver::new(circuit).with_tran_opts(options).build();
        solver.tran().unwrap_or_else(|e| panic!("{e}")).solve().unwrap_or_else(|e| panic!("{e}")).iter().count()
    }
}

#[test]
fn a_derivative_times_a_probe_is_gain_voltage_derivative_over_time() {
    // AS-07 AC 2: `i +> k * v(c) * ddt(a)` into 1 ohm, k = 1 m, v(c) = 2 V. On a 1 kV/s ramp the
    // current is k * v(c) * dv/dt = 1e-3 * 2 * 1000 = 2 A: v(o) = 2 V at every step after the first
    // (the operating point has no derivative). In AC it is k * v(c) * j w * v(a): |v(o)| =
    // 1e-3 * 2 * 2 pi f for a unit stimulus at `a`.
    let built = BuiltDesign::of(&DerivativeModels::project(), "ProductBench");
    let o = OutputProbe::node(&built.ir, "ProductBench", "o");
    let (_, result) = built.run_with(1e-3, 0.1e-3);
    let points: Vec<_> = result.iter().skip(1).collect();
    assert!(points.len() > 2, "the transient takes steps");
    for point in points {
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("product", "v(o)", Coordinate::Time(point.time())), 2.0, point.get_node(&o).expect("v(o)"));
    }
    let mut running = DerivativeModels::project().compile("ProductAcBench").unwrap_or_else(|r| panic!("{r}"));
    let o = OutputProbe::node(&running.ir, "ProductAcBench", "o");
    let mut ac = running.circuit.ac(AnalysisContext::default()).expect("ac");
    let sweep = ac.solve_sweep(AcSweepAnalysisOptions { start_frequency: 1e3, stop_frequency: 1e5, steps: 3, logarithmic: true }).unwrap_or_else(|e| panic!("the sweep does not solve: {e}"));
    for step in sweep.iter() {
        let wanted = 1e-3 * 2.0 * 2.0 * std::f64::consts::PI * step.frequency;
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new("product ac", "|v(o)|", Coordinate::Frequency(step.frequency)), wanted, step.get_node(&o).expect("v(o)").norm());
    }
}

#[test]
fn an_event_reads_the_derivative_of_the_step() {
    // AS-07 AC 4 (§14.5.4): on `v(a)` = 1 kV/s * t, `on at(1m) { emit("d", x: dv); }` with
    // `let dv = ddt(a);` records 1000 V/s within 1e-6 relative; on a node at equilibrium (held at
    // 2 V) the same record is 0.
    let dv = DerivativeReadings::derivative_recorded_at_one_millisecond("EventBench");
    assert!((dv - 1000.0).abs() <= 1e-6 * 1000.0, "dv/dt = {dv}");
    let at_rest = DerivativeReadings::derivative_recorded_at_one_millisecond("EquilibriumBench");
    assert!(at_rest.abs() <= 1e-6, "dv/dt at equilibrium = {at_rest}");
}

#[test]
fn a_looser_derivative_abstol_takes_fewer_steps() {
    // AS-07 AC 5, HIST-01 AC 5: the RC of the twins with a charge whose nature has `ABSTOL` 1e-3 takes fewer accepted
    // steps than the same RC with 1e-18: the `ABSTOL` is the state tolerance of that `ddt` term (§14.5.2).
    let tight = DerivativeReadings::accepted_steps("RcBench");
    let loose = DerivativeReadings::accepted_steps("LooseRcBench");
    assert!(loose < tight, "1e-3 takes {loose} steps, 1e-18 takes {tight}");
}

#[test]
fn bounded_holds_its_state_at_the_bound() {
    // AS-04 AC 1 (§11.2, `hi` = 1.0): with v(p, n) = +1 kV until 2 s and -1 kV after, `drift` is
    // +1 per second then -1 per second. `pos(xs)` integrates it: 0.5 at 0.5 s; at 1 s it reaches
    // `hi`, the branch becomes a potential source and holds 1.0 from 1 s to 2 s; once `drift` goes
    // negative at 2 s the branch is a flow again and `pos(xs)` falls: 1.0 - 0.5 = 0.5 at 2.5 s.
    let built = BuiltDesign::of(&DerivativeModels::project(), "BoundedBench");
    let xs = OutputProbe::node(&built.ir, "BoundedBench", "b.xs");
    let (_, result) = built.run_with(2.6, 0.01);
    let steps: Vec<_> = result.iter().collect();
    let waveform = piperine_parity::waveform::Waveform::new(steps.iter().map(|s| s.time()).collect(), steps.iter().map(|s| s.get_node(&xs).expect("pos(xs)")).collect());
    for (time, wanted) in [(0.5, 0.5), (1.0, 1.0), (1.5, 1.0), (2.0, 1.0), (2.5, 0.5)] {
        let actual = waveform.at(time).unwrap_or_else(|| panic!("no point at {time} s"));
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("bounded", "pos(xs)", Coordinate::Time(time)), wanted, actual);
    }
}

#[test]
fn sm13_ac1_input_ddt_under_whose_condition_arms_read() {
    // SM-13 AC 1: `ddt(q)` of a `q` that holds `if c { g * v(a) } else { v(a) }` with `g` a body `let` that calls a `fn` or binds an `Option`
    // gives the current of the same expression written inline: on a 1 kV/s ramp it is 3e-3 * 1000 = 3 A into 1 ohm,
    // so `v(o)` is 3 V after the first step (the operating point has no derivative).
    let mut inline = Vec::new();
    for top in ["InlineIfBench", "FnIfBench", "OptionIfBench", "HeldIfBench", "BodyFnBench", "BodyOptionBench"] {
        let built = BuiltDesign::of(&DerivativeModels::project(), top);
        let o = OutputProbe::node(&built.ir, top, "o");
        let (_, result) = built.run_with(1e-3, 0.1e-3);
        let readings: Vec<f64> = result.iter().skip(1).map(|point| point.get_node(&o).expect("v(o)")).collect();
        assert!(readings.len() > 2, "{top}: the transient takes steps");
        for (index, reading) in readings.iter().enumerate() {
            ToleranceContract::TRAN_VOLTAGE.assert(&Point::new(top, "v(o)", Coordinate::Time(index as f64)), 3.0, *reading);
        }
        if top == "InlineIfBench" {
            inline = readings;
        } else {
            assert_eq!(readings, inline, "{top} equals the inline expression");
        }
    }
}

/// The operating point of a bench whose output `o` is forced to the value of one `ddx`.
struct DerivativeOperatingPoint;

impl DerivativeOperatingPoint {
    /// `v(o)` of the bench `top` at its operating point.
    fn output(top: &str) -> f64 {
        Self::output_of(top, "o")
    }

    /// The node `node` of the bench `top` at its operating point.
    fn output_of(top: &str, node: &str) -> f64 {
        let mut running = DerivativeModels::project().compile(top).unwrap_or_else(|report| panic!("{report}"));
        let o = NodeIdentifier::Anonymous(running.ir.node_at(&format!("{top}.{node}")).expect("the node").id().index());
        let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
        solved.get_node(&o).expect("v(o)")
    }

    /// The nodes `nodes` of the bench `top` at one operating point, in order.
    fn outputs_of(top: &str, nodes: &[&str]) -> Vec<f64> {
        let mut running = DerivativeModels::project().compile(top).unwrap_or_else(|report| panic!("{report}"));
        let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
        nodes.iter().map(|node| solved.get_node(&NodeIdentifier::Anonymous(running.ir.node_at(&format!("{top}.{node}")).expect("the node").id().index())).expect("v(node)")).collect()
    }

    /// The codes of the diagnostics that refuse the bench `top` of `project`, in order.
    fn refusal_codes(project: &ParityProject, top: &str) -> Vec<String> {
        let Err(refused) = project.compile(top) else { panic!("{top} compiles") };
        refused.diagnostics.iter().map(|d| d.diagnostic.code.to_string()).collect()
    }
}

#[test]
fn ddx_through_a_captured_value_is_six() {
    // `let k = v(a) * 3.0; let f = |x| x * k; ddx(f(2.0), v(a))` is 6: the tangent flows through the closure's environment
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("captured", "v(o)", Coordinate::Time(0.0)), 6.0, DerivativeOperatingPoint::output("CapturedValueBench"));
}

#[test]
fn a_function_value_chosen_at_run_time_runs_and_its_ddx_is_the_derivative_through_it() {
    // EVAL-08 AC 5, §1.5.10: at x = 0.7, `f = if x > 0 { squared } else { cubed }` is `squared`, so `ddx(f(2) x, x)` = f(2) = 4 (the
    // argument does not move with the probe, so the call has the tangent 0) and `f(x)` = 0.49; the `match` arm `cubed` gives 0.343;
    // `g = squared` then `g = cubed` under `x > 0.5`, 0.343; `[squared, cubed]` read at 1 and 0, 0.343 + 0.49; the closure `2 x`, 1.4;
    // `squared` beside a closure, 0.49; `chosen(true)` returns `cubed`, 0.343; `ddx(f(2) x^2, x)` = 8 x = 5.6; `ddx(cubed(2) x, x)` = 8
    let wanted = [("o1", 4.0), ("o2", 0.49), ("o3", 0.343), ("o4", 0.343), ("o5", 0.343 + 0.49), ("o6", 1.4), ("o7", 0.49), ("o8", 0.343), ("o9", 5.6), ("o10", 8.0)];
    for (node, value) in wanted {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("chosen", &format!("v({node})"), Coordinate::Time(0.0)), value, DerivativeOperatingPoint::output_of("ChosenFunctionBench", node));
    }
    // one whose argument moves with the probe has no `f'` to be given to: `E0459` naming the `fn` pointer
    let Err(refused) = DerivativeModels::project().compile("MovingChosenFunctionBench") else { panic!("a tangent through a moving fn pointer runs") };
    let found: Vec<(String, String)> = refused.diagnostics.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect();
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0459"], "{found:?}");
    assert!(found[0].1.contains("`fn` pointer"), "{found:?}");
}

#[test]
fn a_closure_chosen_at_run_time_carries_the_tangent_of_what_it_captured() {
    // EVAL-08 AC 2, §14.2.3 (the tangent of a function value is that of its environment): at x = 0.7, w = 0.3, `k1 = x^2`,
    // `k2 = 10 x`. `if x > 0.5 { y k1 } else { y }` at 2 is `2 x^2`, 4 x = 2.8; the arm `y k2`, 20; `squared` beside `y k1`, 2.8;
    // the `match` arm `y k1`, 2.8; `[y k1, y k2]` at 0 and 1, `2 x^2 + 10 x`, 12.8; `f(2) x`, 6 x^2 = 2.94; `ddx` of that `ddx`, 4;
    // `y k1` then `y k2` under `x > 0.5`, 20; the field `high = k2` and the element `ks[1] = k2`, 20 each; `y k1` given by
    // a block, 2.8; `y x w` against x and w, `2 w + 10 (2 x)` = 14.6; `y k1 k2` assigned last under `x > 0.6`, `20 x^3`, 29.4;
    // `fs[(2 x) as i64]` = `fs[1]`, 20; a block that assigns `y k2` to its own closure, 20; `f(y) + k2`, 2.8 + 10 = 12.8; the
    // choice inside a `fn`, 2.8; one closure `y k1` called at x, `x^3`, 1.47
    let wanted = [("o1", 2.8), ("o2", 20.0), ("o3", 2.8), ("o4", 2.8), ("o5", 12.8), ("o6", 2.94), ("o7", 4.0), ("o8", 20.0), ("o9", 20.0), ("o10", 20.0), ("o11", 2.8), ("o12", 14.6), ("o13", 29.4), ("o14", 20.0), ("o15", 20.0), ("o16", 12.8), ("o17", 2.8), ("o18", 1.47)];
    for (node, value) in wanted {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("chosen closure", &format!("v({node})"), Coordinate::Time(0.0)), value, DerivativeOperatingPoint::output_of("ChosenClosureBench", node));
    }
    // in loops that stay loops, at x = 0.7: the `for` sums `2 j x`' = 2 j, 0 + 2 + 4 = 6; the `while` adds 2.8 twice, 5.6; the
    // `while` adds 2.8 for `y k1`, then 20 for `y k2` twice, 42.8; the `while` adds 0 for `y`, 2 for `y x`, 2.8 for `y x^2`, 4.8
    for (node, value) in [("o1", 6.0), ("o2", 5.6), ("o3", 42.8), ("o4", 4.8)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("looped closure", &format!("v({node})"), Coordinate::Time(0.0)), value, DerivativeOperatingPoint::output_of("LoopedClosureBench", node));
    }
    // a moving argument through the capturing choice: `f(x) = x k`, `x^3`, 3 x^2 = 1.47
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("moving closure", "v(o)", Coordinate::Time(0.0)), 1.47, DerivativeOperatingPoint::output_of("MovingChosenClosureBench", "o"));
}

#[test]
fn a_ddx_through_a_function_given_a_closure_is_the_derivative_of_what_it_computes() {
    // §14.2.3: at x = 0.7, `3 x^2`, 6 x = 4.2; `(x^3)^2`, 6 x^5 = 1.00842; `f(f(x))` with `f(q) = q^2 x` is `x^7`, 7 x^6 = 0.823543
    for (node, value) in [("o1", 4.2), ("o2", 1.00842), ("o3", 0.823543)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("given closure", &format!("v({node})"), Coordinate::Time(0.0)), value, DerivativeOperatingPoint::output_of("GivenClosureBench", node));
    }
}

#[test]
fn a_chosen_closure_that_forwards_a_constant_argument_to_another_chosen_value_carries_its_tangent() {
    // EVAL-08 AC 2, §14.2.3 (`E0459` only for an argument that moves): at x = 0.7, `k = x^2`, `f` chosen `y k`, `named` chosen
    // `squared`. `g(2) = f(2) + k = 3 x^2`, 6 x = 4.2; `named(2) x = 4 x`, 4; `gs[1](2) = f(2) = 2 x^2`, 2.8; `g(2) + g(3) = 7 x^2`,
    // 14 x = 9.8; `{ let z = 2; named(z) k } = 4 x^2`, 8 x = 5.6
    for (node, value) in [("o1", 4.2), ("o2", 4.0), ("o3", 2.8), ("o4", 9.8), ("o5", 5.6)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("forwarded closure", &format!("v({node})"), Coordinate::Time(0.0)), value, DerivativeOperatingPoint::output_of("ForwardedClosureBench", node));
    }
}

#[test]
fn a_ddx_after_a_loop_that_assigns_a_closure_reads_the_closure_the_loop_left() {
    // EVAL-08 AC 2, §14.2.3 with §11 rule 12 (a loop that stays a loop is replayed where it ends): at x = 0.7, `k = x^2`. The
    // `while`, the `while` under `x > 0.5` and the `loop` each leave `y k`: `2 x^2`, 4 x = 2.8; the `while` that carries
    // `m = x^2` leaves `y m`, 2.8; `f1(2) + ddx(f1(3))` = 2 x^2 + 3 (2 x) = 0.98 + 4.2 = 5.18; `y k` at 2 and `y + k` at 1,
    // 2.8 + 1.4 = 4.2
    for (node, value) in [("o1", 2.8), ("o2", 2.8), ("o3", 2.8), ("o4", 2.8), ("o5", 5.18), ("o6", 4.2)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("loop-assigned closure", &format!("v({node})"), Coordinate::Time(0.0)), value, DerivativeOperatingPoint::output_of("LoopAssignedClosureBench", node));
    }
    // a moving argument through the closure the loop left: `x^3`, 3 x^2 = 1.47
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("moving closure", "v(o)", Coordinate::Time(0.0)), 1.47, DerivativeOperatingPoint::output_of("MovingLoopAssignedClosureBench", "o"));
}

#[test]
fn a_ddx_after_a_loop_in_an_arm_reads_the_chain_of_statements_that_assign_the_let() {
    // EVAL-08 AC 2, §14.2.3 with §11 rule 12: the `let` holds what the statements that assign it left, the arms they stand in
    // kept. At x = 0.7, `k = x^2`: a loop in an `if` (or a `match` arm, or an `if` in a block) that does not run leaves `m = 1`, 0;
    // the `if` that runs leaves `x^2`, 2 x = 1.4; a loop that runs (`x^2`) then one in an `if` that does not, 1.4; `m + 100 ddx(m)`
    // with `m = 10` left, 10; the closure `y 10` left, 0; the `if` inside the loop runs once, `x`, 1; the condition `m > 0.5` is read
    // as it was before its arm set `m = 0`, so the arm runs: `2 x`, 2, for the loop and for the plain assignments; `k` then `m x`
    // after the loop, `x^3`, 3 x^2 = 1.47
    let nodes = ["o1", "o2", "o3", "o4", "o5", "o6", "o7", "o8", "o9", "o10", "o11"];
    let values = [0.0, 1.4, 0.0, 0.0, 1.4, 10.0, 0.0, 1.0, 2.0, 2.0, 1.47];
    for ((node, value), found) in nodes.iter().zip(values).zip(DerivativeOperatingPoint::outputs_of("LoopInArmBench", &nodes)) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("loop in an arm", &format!("v({node})"), Coordinate::Time(0.0)), value, found);
    }
}

#[test]
fn a_call_of_a_function_value_reads_its_argument_and_callee_as_they_are_at_the_call() {
    // EVAL-08 AC 2, §14.2.3 (`E0459` only for an argument that moves): at x = 0.7, `k = x^2`. `f(c)` with `c = 2` at the call is
    // `2 k`, 4 x, plus `c = x` after it, 1: 3.8; `f(x) = x k` before `f` is assigned `y`, 3 x^2 = 1.47, and `f(2) = 2` after; the copy
    // `g` keeps `y k`, 1.47; `c` assigned 2 before the call, `2 k`, 2.8
    let nodes = ["o1", "o2", "o3", "o4"];
    for ((node, value), found) in nodes.iter().zip([3.8, 1.47, 1.47, 2.8]).zip(DerivativeOperatingPoint::outputs_of("RebindAtCallBench", &nodes)) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("rebind at the call", &format!("v({node})"), Coordinate::Time(0.0)), value, found);
    }
    // an argument an arm that did not run would have assigned: `f(2)`, `2 k`, 4 x = 2.8
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("arm before the call", "v(o)", Coordinate::Time(0.0)), 2.8, DerivativeOperatingPoint::output_of("ArmBeforeCallBench", "o"));
}

#[test]
fn a_function_value_held_by_a_struct_or_an_enum_runs_with_and_without_ddx() {
    // §1.2.10, §1.2.11, EVAL-08 AC 2: at x = 0.7, `k = x^2`. `squared` in a field: 4 at 2, 2 x = 1.4 under `ddx`; `cubed` in a
    // nested `Holder` plus the field `x`: 3 x^2 + 1 = 2.47; `hs[1]` is `cubed`, 8; `call_held` gives `y^2 + 1`, 10 + 5 = 15;
    // `holder_of(true)` is `cubed`, 8; the field assigned `cubed`, 1.47; `squared` in a variant, 4 and 1.4; `cubed` matched twice,
    // 8 + 1 = 9; `y k` in a generic struct, 2 k = 0.98 and 4 x = 2.8; in a generic enum matched twice, 3 k = 1.47; `cubed` in an
    // `Option`, 8; `y 3`, which captures nothing, in a `fn` field, 6 + 3 = 9
    let nodes = ["o1", "o2", "o3", "o4", "o5", "o6", "o7", "o8", "o9", "o10", "o11", "o12", "o13", "o14", "o15"];
    let values = [4.0, 1.4, 2.47, 8.0, 15.0, 8.0, 1.47, 4.0, 1.4, 9.0, 0.98, 2.8, 1.47, 8.0, 9.0];
    for ((node, value), found) in nodes.iter().zip(values).zip(DerivativeOperatingPoint::outputs_of("HeldFunctionsBench", &nodes)) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("held functions", &format!("v({node})"), Coordinate::Time(0.0)), value, found);
    }
    // a closure that captures, stored in a `fn` field (a struct expression, chosen under `ddx`, a variant, an assignment):
    // no function pointer (§1.2.11)
    assert_eq!(DerivativeOperatingPoint::refusal_codes(&DerivativeModels::refused_project(), "CapturingFunctionFieldsBench"), ["E0180", "E0180", "E0180", "E0180"]);
}

#[test]
fn a_function_value_called_through_a_struct_field_or_a_holder_assigned_in_a_loop_runs() {
    // §1.2.10, §1.2.11, EVAL-08 AC 2: at x = 0.7, `k = x^2`. `(h.f)(2)` of `cubed`, 8; a holder of `squared` assigned a holder of
    // `cubed` in a `while`, `(l.f)(2)`, 8; read into `g`, `ddx(g(2) x)` is 8; `call_through_field` gives `y^3 + 1`, `ddx(9 x)` is 9;
    // the field assigned `cubed` in a `while`, 8; `g(2) + ddx(g(2) x)` is 16; `cubed` chosen in an `Option`, 16; `(gs.f)(2)` of
    // `y k` in a generic struct, 2 k = 0.98
    let nodes = ["o1", "o2", "o3", "o4", "o5", "o6", "o7", "o8"];
    let values = [8.0, 8.0, 8.0, 9.0, 8.0, 16.0, 16.0, 0.98];
    for ((node, value), found) in nodes.iter().zip(values).zip(DerivativeOperatingPoint::outputs_of("FieldCallsBench", &nodes)) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("field calls", &format!("v({node})"), Coordinate::Time(0.0)), value, found);
    }
}

#[test]
fn a_closure_that_calls_its_parameter_or_reads_a_part_of_it_runs() {
    // §1.2.11, §1.4.5: at x = 0.7. A closure of `f: fn(f64) -> f64` calling `f(2)`, given `squared`, 4, and `y 3`, 6; one of `f` and
    // `y` with a written result, `squared` at 3, 9; `p.0 + p.1` of `(x, 2)`, 2.7; `g.low g.high` of `Gains { x, 2 }`, 1.4;
    // `pair[0] + pair[1]` of `[x, 1]`, 1.7; `(h.f)(2)` of a `Holder` of `cubed`, 8; casts of a `bool`, an `f64` and a `u8` to their
    // own types, `x 3`, 2.1; `ddx` of the field product, 2
    let nodes = ["o1", "o2", "o3", "o4", "o5", "o6", "o7", "o8", "o9"];
    let values = [4.0, 6.0, 9.0, 2.7, 1.4, 1.7, 8.0, 2.1, 2.0];
    for ((node, value), found) in nodes.iter().zip(values).zip(DerivativeOperatingPoint::outputs_of("ClosureParametersBench", &nodes)) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("closure parameters", &format!("v({node})"), Coordinate::Time(0.0)), value, found);
    }
}

#[test]
fn a_ddx_through_a_cast_of_an_aggregate_to_its_own_type_passes_the_tangent() {
    // §1.4.5: a cast to the type a value already has is the value, so its tangent is the tangent of the value. At x = 0.7, `ddx` of
    // `x^2` read back through a tuple, a struct, an array and a generic struct cast to their own types, a `let` of the tuple and of
    // the struct, and a `fn` that casts a tuple and one that casts a struct, 2 x = 1.4 each
    let nodes = ["o1", "o2", "o3", "o4", "o5", "o6", "o7", "o8"];
    for (node, found) in nodes.iter().zip(DerivativeOperatingPoint::outputs_of("AggregateCastsBench", &nodes)) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("aggregate casts", &format!("v({node})"), Coordinate::Time(0.0)), 1.4, found);
    }
}

#[test]
fn a_ddx_of_the_break_value_of_a_loop_reads_the_replay() {
    // §11 rule 12, §14.2.3 (T506): the replay after a `loop` carries the value it gives by `break`. At x = 0.7: a local assigned
    // the loop (`break v(a)^2`) has the derivative 2 x = 1.4, under an arm too; a `let` bound to the loop too; `break 3.0` gives 0
    for (top, expected) in [("LoopBreakValueBench", 1.4), ("LoopBreakArmBench", 1.4), ("LoopBreakLetBench", 1.4), ("LoopBreakConstantBench", 0.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(o)", Coordinate::Time(0.0)), expected, DerivativeOperatingPoint::output(top));
    }
}

#[test]
fn a_ddx_under_a_condition_that_reads_a_loop_carried_local_reads_the_replay() {
    // §11 rule 12, §14.2.3 (T507): a condition of an `if`, the scrutinee of a `match` and a guard that read a local a loop
    // that stays a loop assigns read its replay. At x = 0.7 the loop leaves s = 1.4 > 0.5, so y = x^2 and ddx is 2 x = 1.4
    for top in ["LoopConditionBench", "LoopScrutineeBench", "LoopGuardBench"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(o)", Coordinate::Time(0.0)), 1.4, DerivativeOperatingPoint::output(top));
    }
}

#[test]
fn a_ddx_through_a_closure_that_wraps_itself_is_the_slope_of_every_pass() {
    // §14.2.3: two passes of `g = |x| g(x) * y` over `x^2` leave `g(y) = y^4`, so at y = 0.7 the derivative is `4 y^3` =
    // 1.372; with no pass `g(y) = y^2`, `2 y` = 1.4
    let found = DerivativeOperatingPoint::outputs_of("SelfWrappedBench", &["o1", "o2"]);
    for ((node, value), found) in ["o1", "o2"].iter().zip([1.372, 1.4]).zip(found) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("self wrapped", &format!("v({node})"), Coordinate::Time(0.0)), value, found);
    }
}

#[test]
fn a_ddx_through_a_self_wrapping_closure_that_holds_a_function_value_is_the_slope() {
    // §14.2.3: `h(x) = 3x`, so `g(x) = 3x^2` wrapped twice by `y` leaves `3 y^4` and the derivative `12 y^3` = 4.116 at 0.7
    let found = DerivativeOperatingPoint::outputs_of("SelfWrappedOverBench", &["o1"]);
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("self wrapped over", "v(o1)", Coordinate::Time(0.0)), 4.116, found[0]);
}

#[test]
fn a_ddx_of_an_assignment_under_a_guarded_arm_follows_the_arm_taken() {
    // T507: an assignment under an arm of a `match` with a guard. At x = 0.7 and k = 1: `n if n == 1` takes x^2 (2 x = 1.4);
    // `n if n == 2` does not, so 3 x (3); `_ if x > 0.5` takes x^3 before the arm of `1` (3 x^2 = 1.47); `_ if x > 1.0` does
    // not, so the arm of `1` takes x^2 (1.4)
    for (node, value) in [("o1", 1.4), ("o2", 3.0), ("o3", 1.47), ("o4", 1.4)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("guarded arms", &format!("v({node})"), Coordinate::Time(0.0)), value, DerivativeOperatingPoint::output_of("GuardedArmsBench", node));
    }
}

#[test]
fn a_fn_with_no_finite_symbolic_reading_runs_and_its_ddx_is_the_closed_form() {
    // EVAL-08 AC 7, SM-05: each `fn` is left to the differentiator and its derivative is a call of its tangent function. At x = 0.7: a
    // `while` squaring, 2 x = 1.4; a `break` after one pass of `s += x`, 2; a `for` whose bound `(3 x) as u8` = 2 does not fold, 3;
    // an `if let` squaring, 1.4; `let (p, q) = (x, x^2)`, 1 + 2 x = 2.4; a `loop` with a `continue`, 2; an early `return` of x^3, 3 x^2 = 1.47
    let wanted = [("o1", 1.4), ("o2", 2.0), ("o3", 3.0), ("o4", 1.4), ("o5", 2.4), ("o6", 2.0), ("o7", 1.47)];
    for (node, value) in wanted {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("tangent functions", &format!("v({node})"), Coordinate::Time(0.0)), value, DerivativeOperatingPoint::output_of("TangentFunctionsBench", node));
    }
}

#[test]
fn a_ddx_through_a_remainder_runs_with_the_quotient_at_its_integer_part() {
    // H.2: `x.rem_euclid(d)` has the derivative `dx - dd · signum(d) · floor(x / abs(d))` and `a % b` (§1.5.22) `da - db · trunc(a / b)`.
    // At x = 0.7 and d = x + 1 = 1.7: `x.rem_euclid(0.3)` is 1; `4.rem_euclid(d)` is -floor(4 / 1.7) = -2; `4.rem_euclid(-d)`, whose
    // divisor has the tangent -1 and the sign -1, is -floor(4 / 1.7) = -2; `x % 0.3` is 1; `5 % d` is -trunc(5 / 1.7) = -2; `-5 % d` is
    // -trunc(-5 / 1.7) = 2
    let wanted = [("o1", 1.0), ("o2", -2.0), ("o3", -2.0), ("o4", 1.0), ("o5", -2.0), ("o6", 2.0)];
    for (node, value) in wanted {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("remainders", &format!("v({node})"), Coordinate::Time(0.0)), value, DerivativeOperatingPoint::output_of("RemaindersBench", node));
    }
}

#[test]
fn eval08_ac9_value_input_differentiated_differentiate_placer_s_expression() {
    // `OperandDerivative(a, v(a) * 5.0)` reads `ddx(x, v(p))` of its operand `x`: the placer's expression is
    // differentiated, so the output is 5
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("operand", "v(o)", Coordinate::Time(0.0)), 5.0, DerivativeOperatingPoint::output("OperandDerivativeBench"));
}

#[test]
fn ddx_through_a_fn_with_a_loop_is_the_closed_form() {
    // a `while` and a `for` with an early `return` have no symbolic unrolling: the differentiator gives each a tangent
    // function. The sum is 3 x² + 2 x at x = 0.7
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("looped", "v(o)", Coordinate::Time(0.0)), 3.0 * 0.49 + 1.4, DerivativeOperatingPoint::output("LoopedDerivativeBench"));
}

#[test]
fn ddx_through_an_option_local_is_its_payloads() {
    // `held` is `Some(v(a)^2)`: the derivative of the option is that of its payload, 2 x at x = 0.7
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("option", "v(o)", Coordinate::Time(0.0)), 1.4, DerivativeOperatingPoint::output("OptionLocalBench"));
}

#[test]
fn ddx_through_a_table_is_the_slope_of_the_table() {
    // §22.2.15 rule 5: the cubic spline of y = x^3 is exact, so at 1.5 the three derivatives are 3 x^2, 6 x and 6
    for (output, expected) in [("v(o1)", 6.75), ("v(o2)", 9.0), ("v(o3)", 6.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("table", output, Coordinate::Time(0.0)), expected, DerivativeOperatingPoint::output_of("TableDerivativeBench", &output[2..output.len() - 1]));
    }
}

#[test]
fn ddx_through_a_block_that_binds_a_let_reads_the_let_as_its_source() {
    // `{ let t = 2 v(a); t * t }` is `4 v(a)^2`, whose derivative at 0.7 is 8 x = 5.6
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("block", "v(o)", Coordinate::Time(0.0)), 5.6, DerivativeOperatingPoint::output("BlockLetBench"));
}

#[test]
fn a_closure_of_an_option_parameter_and_an_option_cast_run() {
    // §1.5.14, §1.4.5: at x = 0.7, the closure `|q: Option<f64>| match q { Some(x) => x^2, None => 0.25 }` gives 0.49 for `Some(x)`
    // and 0.25 for `None`, and under `ddx` 2 x = 1.4; `o as Option<f64>` is `o`, so `Some(x)` reads 0.7 and `None` its default 5
    // (5.7 in all), and `ddx` of `Some(x^2)` cast is 2 x = 1.4; the closure called in a function, under `ddx`, 1.4. The param value
    // `p` is 3^2 + 10 * 0.5 + 100 * 0 + 1000 * 5 = 5014.
    let wanted = [("o1", 0.49), ("o2", 0.25), ("o3", 1.4), ("o4", 5.7), ("o5", 1.4), ("o6", 1.4), ("p", 5014.0)];
    let nodes: Vec<&str> = wanted.iter().map(|(node, _)| *node).collect();
    let found = DerivativeOperatingPoint::outputs_of("OptionClosureBench", &nodes);
    for ((node, value), reading) in wanted.iter().zip(found) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("option closure", &format!("v({node})"), Coordinate::Time(0.0)), *value, reading);
    }
}

#[test]
fn a_flux_of_two_states_runs_as_the_flux_of_one() {
    // The linear solve gave the flow into `link`, which is 0, the rounding of the 1 / h rows beside it (1e-9): no iterate
    // balanced that node, and the run ended at 0.17 ns (E0508). The same flux as one state is the reference. The circuit
    // rests, so both stay at their operating point.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixes/flux_states.msl");
    let anode = |top: &str| {
        let mut running = ParityProject::new(&path).compile(top).unwrap_or_else(|r| panic!("{r}"));
        let node = OutputProbe::node(&running.ir, top, "a");
        let mut options = TransientAnalysisOptions::new(20e-9, 0.1e-9);
        options.max_time_step = 0.1e-9;
        let result = running.circuit.transient(options, AnalysisContext::default()).and_then(|mut transient| transient.solve()).unwrap_or_else(|e| panic!("{top}: {e}"));
        let volts: Vec<f64> = result.iter().map(|point| point.get_node(&node).expect("v(a)")).collect();
        assert!(volts.len() > 200, "{top} runs to its end by the cap: {} steps", volts.len());
        volts
    };
    let (two, one) = (anode("TwoStatesBench"), anode("OneStateBench"));
    for volts in [&two, &one] {
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("flux states", "v(a)", Coordinate::Time(20e-9)), one[0], volts[volts.len() - 1]);
    }
}

#[test]
fn the_states_of_one_branch_are_measured_with_their_smallest_tolerance() {
    // §17.2, where rule 1 is measured: a branch with a `ddt` of a charge of `ABSTOL` 1e-3 and one of a charge of `ABSTOL` 1e-18 that holds a part
    // in 1e12 of the other takes the steps of the capacitor whose one charge has 1e-18; measured each on its own, it would take those of 1e-3
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/structure/branch_states.msl");
    let steps = |top: &str| {
        let built = BuiltDesign::of(&ParityProject::new(&path), top);
        let mut options = TransientAnalysisOptions::new(10e-6, 10e-6);
        options.max_time_step = 10e-6;
        let circuit = built.compiled.circuit().unwrap_or_else(|e| panic!("{e}"));
        let mut solver = Solver::new(circuit).with_tran_opts(options).build();
        solver.tran().unwrap_or_else(|e| panic!("{e}")).solve().unwrap_or_else(|e| panic!("{e}")).iter().count()
    };
    let (fine, loose, mixed) = (steps("FineBench"), steps("LooseBench"), steps("MixedBench"));
    assert!(loose < fine, "1e-3 takes {loose} steps, 1e-18 takes {fine}");
    assert_eq!(mixed, fine, "1e-3 alone takes {loose}");
}
