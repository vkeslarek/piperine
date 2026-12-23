//! A module with a result bound to the `value` of a behavioural source, run from MSL source: the fixture
//! `tests/operators/behavioral_integral.msl` gives `BehavioralVoltageSource` the law `integral`, which holds an `idt`, and
//! writes the same `idt` by hand in `HandIntegral`; the two outputs are the same at every accepted time. A law that calls `ddt`
//! of its control net, `tests/operators/behavioral_rate.msl`, follows ngspice's `B` source with `ddt(v(a))`.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_parity::project::ParityProject;
use piperine_parity::waveform::Waveform;
use piperine_solver::prelude::{AnalysisContext, NodeIdentifier, TransientAnalysisOptions};

/// The bench of `operators/behavioral_integral.msl`.
struct BehavioralIntegralBench;

impl BehavioralIntegralBench {
    /// The design of the fixture, built.
    fn built() -> BuiltDesign {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/operators/behavioral_integral.msl");
        BuiltDesign::of(&ParityProject::new(&path), "BehavioralIntegralBench")
    }

    /// `v(y)` and `v(z)` at each accepted time of the transient of `built` to 2 µs with a step cap of 10 ns.
    fn outputs(built: &BuiltDesign) -> Vec<(f64, f64)> {
        let node = |name: &str| NodeIdentifier::Anonymous(built.ir.node_at(&format!("BehavioralIntegralBench.{name}")).expect("a node of the bench").id().index());
        let (placed, by_hand) = (node("y"), node("z"));
        let (_, result) = built.run_with(2e-6, 10e-9);
        result.iter().map(|point| (point.get_node(&placed).expect("v(y)"), point.get_node(&by_hand).expect("v(z)"))).collect()
    }
}

#[test]
fn elab13_ac3_module_result_bound_fn_param_placed_idt() {
    // ELAB-13 AC 3: the source's call `value(controls, environment)` of the module `integral` is a placement inside the
    // source, and the `idt` of `integral` integrates as the one `HandIntegral` writes in its own `analog` block
    let built = BehavioralIntegralBench::built();
    let body = built.ir.instance_at("BehavioralIntegralBench.b1").map(|instance| instance.body().name().to_string()).expect("the source b1");
    assert!(body.contains("module `integral`"), "the source is instantiated over its law: {body}");
    let outputs = BehavioralIntegralBench::outputs(&built);
    assert!(outputs.len() > 100, "the transient accepted {} points", outputs.len());
    let peak = outputs.iter().map(|(placed, _)| placed.abs()).fold(0.0, f64::max);
    assert!(peak > 1e-7, "the integral of a 1 V sine at 1 MHz reaches 1/(pi MHz): {peak}");
    for (index, (placed, by_hand)) in outputs.iter().enumerate() {
        assert_eq!(placed, by_hand, "v(y) and v(z) at accepted point {index}");
    }
}

/// The benches whose law differentiates its control net, and their deck `operators/behavioral_rate.cir`.
struct BehavioralRate;

impl BehavioralRate {
    /// The top module of each bench.
    const TOP: &'static str = "BehavioralRateBench";
    /// The name the deck's run and its export are reported under.
    const FIXTURE: &'static str = "behavioral_rate";
    /// The rows the deck's export holds: every 1 ns from 0 to 500 ns.
    const ROWS: usize = 501;
    /// The end of the deck's transient.
    const STOP: f64 = 500e-9;
    /// The corners of the pulse, where the derivative steps.
    const CORNERS: [f64; 4] = [50e-9, 250e-9, 350e-9, 450e-9];

    /// The file `name` under `tests/operators/`.
    fn path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/operators").join(name)
    }

    /// `v(y)` of the bench in the file `model` against ngspice's at the times the deck exports, and no instance under the source but
    /// those `placed` names. The derivative steps at a corner, so the exported times within 1.5 ns of one are left out:
    /// each side interpolates across the step between its own points.
    fn assert_matches_ngspice(model: &str, placed: &[&str]) {
        let reference = Ngspice::from_environment().run_file(Self::FIXTURE, &Self::path("behavioral_rate.cir"));
        let NgspiceReference::Golden(golden) = &reference else { panic!("ngspice is required for this comparison, it is not skipped") };
        let export = format!("{}_tran", Self::FIXTURE);
        let rows = golden.real(&export);
        golden.expect_rows(&export, &rows, Self::ROWS);

        let mut running = ParityProject::new(&Self::path(model)).compile(Self::TOP).unwrap_or_else(|rejection| panic!("{model}: {rejection}"));
        let source = format!("{}.b1.", Self::TOP);
        let under: Vec<&str> = running.ir.instances().map(|instance| instance.path()).filter_map(|path| path.strip_prefix(source.as_str())).collect();
        assert_eq!(under, placed, "{model}: a `ddt` places no instance");
        let y = NodeIdentifier::Anonymous(running.ir.node_at(&format!("{}.y", Self::TOP)).expect("the node y").id().index());
        let mut options = TransientAnalysisOptions::new(Self::STOP, 1e-9);
        options.max_time_step = 1e-9;
        let result = running.circuit.transient(options, AnalysisContext::default()).expect("transient").solve().unwrap_or_else(|error| panic!("{model}: the transient does not solve: {error}"));
        let steps: Vec<_> = result.iter().collect();
        let twin = Waveform::new(steps.iter().map(|step| step.time()).collect(), steps.iter().map(|step| step.get_node(&y).expect("v(y)")).collect());
        for (time, wanted) in rows.into_iter().filter(|(time, _)| Self::CORNERS.iter().all(|corner| (time - corner).abs() > 1.5e-9)) {
            let actual = twin.at(time).unwrap_or_else(|| panic!("the time {time:e} s lies outside the twin's result"));
            ToleranceContract::TRAN_VOLTAGE.assert(&Point::new(Self::FIXTURE, "v(y)", Coordinate::Time(time)).with_ngspice(golden.version()), wanted, actual);
        }
    }
}

#[test]
fn sm19_ac5_closure_calls_ddt_control_net_matches_ngspice() {
    // SM-19 AC 5: `value: |[a], _| 1n * ddt(a)` is 25 mV on the 25 V/us rise, 0 at rest and -50 mV on the fall, as ngspice-47's
    // `B1 y 0 V=1n*ddt(v(a))`; the closure is no module, so nothing stands under the source
    BehavioralRate::assert_matches_ngspice("behavioral_rate.msl", &[]);
}

#[test]
fn a_law_module_that_calls_ddt_of_its_control_matches_ngspice() {
    // the same law as a module with a result: `ddt(c[0])` is the history of the net the source passes
    BehavioralRate::assert_matches_ngspice("behavioral_rate_module.msl", &[]);
}
