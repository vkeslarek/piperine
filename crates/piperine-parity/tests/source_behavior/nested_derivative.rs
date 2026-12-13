//! A `ddt` of a `ddt` run from MSL source (Part IV §14.5.1: the argument of `ddt` is any `f64` expression; §17.2
//! Resolution "a derivative of a derivative"): a transient refuses every chain, a differentiating `ddt` that reads the
//! derivative another forms, before its operating point and whatever its step, with `E0512` naming the `ddt`s by
//! instance and source position: inline, through a node, through a current, three in a row, summed over an unrolled
//! `for`, under `ddx` and through an RC node. A second-order equation written with `ddt(ddt(..))` of its own node
//! integrates and runs, as ngspice-47's series RLC does; a differentiator into a capacitor is no chain and runs; the
//! small-signal analysis of a chain is `−ω²` times its argument. The twin is `tests/structure/nested_derivative.msl`,
//! the deck `tests/structure/nested_ode.cir`; the tolerances are the existing `TRAN_VOLTAGE` and `AC_MAGNITUDE`.

#![cfg(unix)]

use std::f64::consts::PI;
use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_parity::project::ParityProject;
use piperine_parity::waveform::Waveform;
use piperine_solver::prelude::{AcSweepAnalysisOptions, NodeIdentifier, Solver, TransientAnalysisOptions};

/// One bench of `tests/structure/nested_derivative.msl`.
#[derive(Clone, Copy)]
struct Bench {
    /// The bench.
    top: &'static str,
}

impl Bench {
    /// The end of every transient.
    const STOP: f64 = 1e-3;
    /// The step cap of every transient.
    const STEP: f64 = 10e-6;

    /// The file `name` under `tests/structure/`.
    fn path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/structure").join(name)
    }

    /// The bench compiled.
    fn built(&self) -> BuiltDesign {
        BuiltDesign::of(&ParityProject::new(&Self::path("nested_derivative.msl")), self.top)
    }

    /// The node `name` of the bench.
    fn node(built: &BuiltDesign, top: &str, name: &str) -> NodeIdentifier {
        NodeIdentifier::Anonymous(built.ir.node_at(&format!("{top}.{name}")).expect("the node").id().index())
    }

    /// The error the transient at the cap `step` stops with; panics when it completes.
    fn refusal(&self, step: f64) -> String {
        let built = self.built();
        let circuit = built.compiled.circuit().expect("the circuit binds");
        let mut options = TransientAnalysisOptions::new(Self::STOP, step);
        options.max_time_step = step;
        let mut solver = Solver::new(circuit).with_tran_opts(options).build();
        match solver.tran().expect("the transient sets up").solve() {
            Ok(_) => panic!("{}: the transient completes, it is refused", self.top),
            Err(error) => format!("{error:#}"),
        }
    }

    /// Asserts that the transient stops with `E0512` and exactly `detail` at the 10 µs and 0.1 µs caps.
    fn refused_with(&self, detail: &str) {
        for step in [Self::STEP, 1e-7] {
            let refusal = self.refusal(step);
            assert!(refusal.contains(&format!("E0512: {detail}")), "{}: {refusal}", self.top);
        }
    }

    /// `(time, v(node))` at every accepted point of the transient at the 10 µs cap, the operating point first.
    fn output(&self, node: &str) -> Vec<(f64, f64)> {
        let built = self.built();
        let at = Self::node(&built, self.top, node);
        let (_, result) = built.run_with(Self::STOP, Self::STEP);
        result.iter().map(|point| (point.time(), point.get_node(&at).expect("the node's value"))).collect()
    }
}

/// The detail of the refusal of a chain whose reader and source are `reader` and `source`, two `ddt`s by instance and
/// source position.
struct Refusal;

impl Refusal {
    /// The report for two `ddt`s at different places.
    fn between(reader: &str, source: &str) -> String {
        format!("{reader} differentiates the derivative that {source} forms: a transient does not form a derivative of a derivative; a small-signal analysis does")
    }

    /// The report for a `ddt` whose derivative a further `ddt` of the same expression differentiates.
    fn within(source: &str) -> String {
        format!("a further `ddt` differentiates the derivative that {source} forms: a transient does not form a derivative of a derivative; a small-signal analysis does")
    }
}

#[test]
fn a_chain_of_derivatives_is_refused_before_the_transient_starts() {
    // §17.2 Resolution "a derivative of a derivative": a differentiating `ddt` that reads the derivative another forms
    // stops the transient with `E0512` before its operating point, at every cap, naming both.
    Bench { top: "InlineBench" }.refused_with(&Refusal::within("the `ddt` at nested_derivative.msl:17:36 in `InlineBench.m`"));
    Bench { top: "NodeBench" }.refused_with(&Refusal::between(
        "the `ddt` at nested_derivative.msl:39:46 in `NodeBench.d2`",
        "the `ddt` at nested_derivative.msl:39:46 in `NodeBench.d1`",
    ));
    Bench { top: "CurrentBench" }.refused_with(&Refusal::between(
        "the `ddt` at nested_derivative.msl:39:46 in `CurrentBench.d2`",
        "the `ddt` at nested_derivative.msl:43:53 in `CurrentBench.d1`",
    ));
    Bench { top: "ThriceBench" }.refused_with(&Refusal::between(
        "the `ddt` at nested_derivative.msl:21:36 in `ThriceBench.m`",
        "the `ddt` at nested_derivative.msl:21:40 in `ThriceBench.m`",
    ));
}

#[test]
fn a_chain_through_an_rc_node_is_refused() {
    // the second differentiator reads the node of an RC that the first differentiator drives, so it differentiates a
    // derivative through the solve, although the capacitor between them integrates: refused as a chain written inline.
    Bench { top: "RcChainBench" }.refused_with(&Refusal::between(
        "the `ddt` at nested_derivative.msl:39:46 in `RcChainBench.d2`",
        "the `ddt` at nested_derivative.msl:39:46 in `RcChainBench.d1`",
    ));
}

#[test]
fn a_chain_in_an_unrolled_loop_or_under_ddx_is_refused() {
    // §11 rule 12 unrolls the `for` into a pair of nested `ddt`s per iteration, and `ddx` reads a nested `ddt` as a
    // constant leaf (§14.2.3): both hold a chain, refused as written inline.
    Bench { top: "SummedBench" }.refused_with(&Refusal::between(
        "the `ddt` at nested_derivative.msl:28:17 in `SummedBench.m`",
        "the `ddt` at nested_derivative.msl:28:21 in `SummedBench.m`",
    ));
    Bench { top: "PartialBench" }.refused_with(&Refusal::between(
        "the `ddt` at nested_derivative.msl:35:39 in `PartialBench.m`",
        "the `ddt` at nested_derivative.msl:35:43 in `PartialBench.m`",
    ));
}

#[test]
fn a_second_order_equation_written_with_a_ddt_of_a_ddt_integrates_as_ngspice_does() {
    // every `ddt` of `LC·x'' + RC·x' + x = u` reads its own node, so they integrate and the transient runs; the twin
    // follows ngspice's series RLC (`nested_ode.cir`) at every exported time from ten steps of the cap to 1 ms.
    let bench = Bench { top: "OdeBench" };
    let points = bench.output("x");
    let twin = Waveform::new(points.iter().map(|point| point.0).collect(), points.iter().map(|point| point.1).collect());
    let reference = Ngspice::from_environment().run_file("nested_ode", &Bench::path("nested_ode.cir"));
    let NgspiceReference::Golden(golden) = &reference else { panic!("ngspice is required for this comparison, it is not skipped") };
    let compared: Vec<(f64, f64)> = golden.real("nested_ode_x").into_iter().filter(|(time, _)| *time >= 10.0 * Bench::STEP && *time <= Bench::STOP).collect();
    assert!(compared.len() > 50, "the deck exports the run: {compared:?}");
    for (time, wanted) in compared {
        let actual = twin.at(time).unwrap_or_else(|| panic!("the time {time:e} s lies outside the twin's result"));
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("OdeBench", "v(x)", Coordinate::Time(time)).with_ngspice(golden.version()), wanted, actual);
    }
}

#[test]
fn a_differentiator_into_a_capacitor_is_no_chain_and_runs() {
    // the capacitor integrates, so no `ddt` differentiates a derivative: `v(n) = RC·2000·(1 − e^(−t/τ))` V.
    let points = Bench { top: "DifferentiatorRcBench" }.output("n");
    assert!(points.len() > 50, "the transient takes steps: {points:?}");
    for (time, value) in points.iter().skip(1) {
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("DifferentiatorRcBench", "v(n)", Coordinate::Time(*time)), 0.2 * (1.0 - (-time / 1e-4).exp()), *value);
    }
}

#[test]
fn the_small_signal_analysis_of_a_chain_is_minus_omega_squared_times_its_argument() {
    // in a small-signal analysis each `ddt` is `jω` times its argument, so `ddt(ddt(1µ·v(a)))` on a source of
    // magnitude 1 is `−ω²·1µ`, real and negative, at every frequency.
    let built = Bench { top: "SmallSignalBench" }.built();
    let o = Bench::node(&built, "SmallSignalBench", "o");
    let circuit = built.compiled.circuit().expect("the circuit binds");
    let mut solver = Solver::new(circuit).build();
    let mut ac = solver.ac().expect("the small-signal analysis sets up");
    let sweep = ac
        .solve_sweep(AcSweepAnalysisOptions { start_frequency: 1e3, stop_frequency: 1e6, steps: 4, logarithmic: true })
        .unwrap_or_else(|e| panic!("the sweep does not solve: {e}"));
    for step in sweep.iter() {
        let omega = 2.0 * PI * step.frequency;
        let value = step.get_node(&o).expect("v(o)");
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new("SmallSignalBench", "re v(o)", Coordinate::Frequency(step.frequency)), -omega * omega * 1e-6, value.re);
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new("SmallSignalBench", "im v(o)", Coordinate::Frequency(step.frequency)), 0.0, value.im);
    }
}
