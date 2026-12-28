//! A steep junction (`operators/steep_junction.msl`): the operating point accepted is a solution of its equations, each row
//! within `reltol` of the flows that meet there (§17.1 rule 2), a transient that starts from it begins there and stays, and a
//! junction that converged in few iterations still does.

use std::path::{Path, PathBuf};

use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::{AnalysisContext, NodeIdentifier};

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

    /// The voltage of each of `nodes` of the bench `top` at its operating point, and the iterations it took.
    fn solved(top: &str, nodes: &[&str]) -> (Vec<f64>, usize) {
        let mut running = ParityProject::new(&Self::source()).compile(top).unwrap_or_else(|report| panic!("{report}"));
        let nodes: Vec<NodeIdentifier> = nodes.iter().map(|node| NodeIdentifier::Anonymous(running.ir.node_at(&format!("{top}.{node}")).expect("the node").id().index())).collect();
        let result = running.circuit.dc(AnalysisContext::default()).expect("an operating point").solve().expect("the operating point solves");
        let voltages = nodes.iter().map(|node| result.get_node(node).expect("a voltage")).collect();
        (voltages, result.stats.newton_iterations)
    }

    /// Fails when `left` and `right`, the two sides of a row, differ by more than twice `reltol` of the larger.
    fn balanced(row: &str, left: f64, right: f64) {
        assert!((left - right).abs() <= 2e-3 * left.abs().max(right.abs()), "{row}: {left:e} against {right:e}");
    }

    /// Checks the three rows of a self-heated bench: the resistor's flow, the junction's at `junction` volts, the thermal one.
    fn holds(b: f64, t: f64, junction: f64) {
        let kelvin = 300.0 + t;
        let flow = 1e-14 * (kelvin / 300.0).powf(3.0) * ((junction / (8.617e-5 * kelvin)).min(80.0).exp() - 1.0);
        Self::balanced("node b", (5.0 - b) / 1000.0, flow);
        Self::balanced("node t", t / 50.0, flow * b);
    }
}

#[test]
fn a_self_heated_junction_solves_to_a_point_that_balances_its_rows() {
    let (at, _) = SteepJunction::solved("HeatedBench", &["b", "t"]);
    SteepJunction::holds(at[0], at[1], at[0]);
}

#[test]
fn a_self_heated_junction_behind_a_series_resistance_solves_to_a_point_that_balances_its_rows() {
    let (at, _) = SteepJunction::solved("ContactedBench", &["b", "t", "d.j"]);
    SteepJunction::holds(at[0], at[1], at[2]);
    SteepJunction::balanced("node j", (at[0] - at[2]) / 0.1, (5.0 - at[0]) / 1000.0);
}

#[test]
fn a_transient_from_a_self_heated_junction_begins_at_its_point_and_stays() {
    let points = SteepJunction::waveforms("ContactedBench", &["b", "t", "d.j"]);
    assert!(points.len() > 1, "a transient has points after its start");
    for at in &points {
        SteepJunction::holds(at[0], at[1], at[2]);
        SteepJunction::balanced("node j", (at[0] - at[2]) / 0.1, (5.0 - at[0]) / 1000.0);
    }
}

#[test]
fn a_steep_junction_converges_in_the_iterations_it_took() {
    let (at, iterations) = SteepJunction::solved("JunctionBench", &["b"]);
    SteepJunction::balanced("node b", (0.7 - at[0]) / 1000.0, 1e-14 * ((at[0] / 25.852e-3).exp() - 1.0));
    assert!(iterations <= ITERATIONS + 1, "{iterations} iterations, {ITERATIONS} before the scale of a row was that of its flows");
}

/// The iterations of `JunctionBench` when the scale of a row was that of its stamps.
const ITERATIONS: usize = 8;
