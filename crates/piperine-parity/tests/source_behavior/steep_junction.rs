//! A steep junction (`operators/steep_junction.msl`): the operating point accepted is a solution of its equations, each row
//! within `reltol` of the flows that meet there (§17.1 rule 2), a transient that starts from it begins there and stays, a
//! junction that converged in few iterations still does, and a step that reads a jump of its source accepts a solution or
//! fails by name.

use std::path::{Path, PathBuf};

use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::{AnalysisContext, NodeIdentifier, Solver, TransientAnalysisOptions};

/// The benches of `operators/steep_junction.msl`.
struct SteepJunction;

impl SteepJunction {
    /// The source of the benches.
    fn source() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/operators/steep_junction.msl")
    }

    /// The voltage of each of `nodes` of the bench `top` at each accepted point of a transient of 1 us, in time order.
    fn waveforms(top: &str, nodes: &[&str]) -> Vec<Vec<f64>> {
        let built = BuiltDesign::of(&ParityProject::new(&Self::source()), top);
        let nodes: Vec<NodeIdentifier> = nodes.iter().map(|node| NodeIdentifier::Anonymous(built.ir.node_at(&format!("{top}.{node}")).expect("the node").id().index())).collect();
        let (_, result) = built.run_with(1e-6, 1e-7);
        result.iter().map(|point| nodes.iter().map(|node| point.get_node(node).expect("a voltage")).collect()).collect()
    }

    /// The message a transient of 2 us of the bench `top` fails with.
    fn refusal(top: &str) -> String {
        let built = BuiltDesign::of(&ParityProject::new(&Self::source()), top);
        let circuit = built.compiled.circuit().expect("the circuit");
        let mut options = TransientAnalysisOptions::new(2e-6, 1e-7);
        options.max_time_step = 1e-7;
        let mut solver = Solver::new(circuit).with_tran_opts(options).build();
        let outcome = solver.tran().expect("a transient").solve();
        outcome.err().unwrap_or_else(|| panic!("{top}: the transient accepted its points")).to_string()
    }

    /// Checks the rows of a jump bench at every accepted point of 2 us: the resistor of `ohms` from `a`, the series
    /// resistance of 10 ohm, the junction's flow `junction(volts, kelvin)` and the thermal row over `rt`. The last point
    /// stands at `to` volts.
    fn follows(top: &str, ohms: f64, rt: f64, to: f64, junction: impl Fn(f64, f64) -> f64) {
        let built = BuiltDesign::of(&ParityProject::new(&Self::source()), top);
        let nodes: Vec<NodeIdentifier> = ["a", "b", "t", "d.j"].iter().map(|node| NodeIdentifier::Anonymous(built.ir.node_at(&format!("{top}.{node}")).expect("the node").id().index())).collect();
        let (_, result) = built.run_with(2e-6, 1e-7);
        let mut last = 0.0;
        for point in result.iter() {
            let at: Vec<f64> = nodes.iter().map(|node| point.get_node(node).expect("a voltage")).collect();
            let (a, b, t, j) = (at[0], at[1], at[2], at[3]);
            let flow = junction(j, 300.0 + t);
            Self::agrees("node b", (a - b) / ohms, flow);
            Self::agrees("node j", (b - j) / 10.0, flow);
            Self::agrees("node t", t / rt, flow * b);
            last = a;
        }
        Self::agrees("node a, after the jump", last, to);
    }

    /// The voltage of each of `nodes` of the bench `top` at its operating point, and the iterations it took.
    fn solved(top: &str, nodes: &[&str]) -> (Vec<f64>, usize) {
        let mut running = ParityProject::new(&Self::source()).compile(top).unwrap_or_else(|report| panic!("{report}"));
        let nodes: Vec<NodeIdentifier> = nodes.iter().map(|node| NodeIdentifier::Anonymous(running.ir.node_at(&format!("{top}.{node}")).expect("the node").id().index())).collect();
        let result = running.circuit.dc(AnalysisContext::default()).expect("an operating point").solve().expect("the operating point solves");
        let voltages = nodes.iter().map(|node| result.get_node(node).expect("a voltage")).collect();
        (voltages, result.stats.newton_iterations)
    }

    /// Fails when `left` and `right`, the two sides of a row, differ by more than twice `reltol` of the larger.
    fn agrees(row: &str, left: f64, right: f64) {
        assert!((left - right).abs() <= 2e-3 * left.abs().max(right.abs()), "{row}: {left:e} against {right:e}");
    }

    /// Checks the three rows of a self-heated bench: the resistor's flow, the junction's at `junction` volts, the thermal one.
    fn holds(b: f64, t: f64, junction: f64) {
        let kelvin = 300.0 + t;
        let flow = 1e-14 * (kelvin / 300.0).powf(3.0) * ((junction / (8.617e-5 * kelvin)).min(80.0).exp() - 1.0);
        Self::agrees("node b", (5.0 - b) / 1000.0, flow);
        Self::agrees("node t", t / 50.0, flow * b);
    }
}

#[test]
fn a_self_heating_junction_solves_to_a_point_where_its_rows_agree() {
    let (at, _) = SteepJunction::solved("HeatedBench", &["b", "t"]);
    SteepJunction::holds(at[0], at[1], at[0]);
}

#[test]
fn a_self_heating_junction_behind_a_series_resistance_solves_to_a_point_where_its_rows_agree() {
    let (at, _) = SteepJunction::solved("ContactedBench", &["b", "t", "d.j"]);
    SteepJunction::holds(at[0], at[1], at[2]);
    SteepJunction::agrees("node j", (at[0] - at[2]) / 0.1, (5.0 - at[0]) / 1000.0);
}

#[test]
fn a_transient_from_a_self_heating_junction_starts_at_its_point_and_stays() {
    let points = SteepJunction::waveforms("ContactedBench", &["b", "t", "d.j"]);
    assert!(points.len() > 1, "a transient has points after its start");
    for at in &points {
        SteepJunction::holds(at[0], at[1], at[2]);
        SteepJunction::agrees("node j", (at[0] - at[2]) / 0.1, (5.0 - at[0]) / 1000.0);
    }
}

#[test]
fn a_steep_junction_converges_in_the_iterations_it_took() {
    let (at, iterations) = SteepJunction::solved("JunctionBench", &["b"]);
    SteepJunction::agrees("node b", (0.7 - at[0]) / 1000.0, 1e-14 * ((at[0] / 25.852e-3).exp() - 1.0));
    assert!(iterations <= ITERATIONS + 1, "{iterations} iterations, {ITERATIONS} before the scale of a row was that of its flows");
}

/// The iterations of `JunctionBench` when the scale of a row was that of its stamps.
const ITERATIONS: usize = 8;

#[test]
fn a_jump_far_above_the_clamp_accepts_no_point_that_is_not_a_solution() {
    for bench in ["FarJumpBench", "FarContactedJumpBench"] {
        let message = SteepJunction::refusal(bench);
        assert!(message.contains("E0504"), "{bench}: {message}");
    }
}

#[test]
fn a_jump_down_and_a_jump_up_are_followed_by_solutions() {
    SteepJunction::follows("JumpDownBench", 4.0, 44.0, 0.6, |volts, kelvin| {
        1e-14 * (kelvin / 300.0).powf(3.0) * ((volts / (8.617e-5 * kelvin)).min(80.0).exp() - 1.0)
    });
    SteepJunction::follows("JumpUpBench", 1000.0, 200.0, 3.0, |volts, kelvin| {
        1e-14 * (kelvin / 300.0).powf(3.0) * ((volts / (8.617e-5 * kelvin)).exp() - 1.0)
    });
}

#[test]
fn a_jump_the_run_is_not_told_of_accepts_no_point_that_is_not_a_solution() {
    let message = SteepJunction::refusal("FarSelectBench");
    assert!(message.contains("E0508"), "{message}");
}
