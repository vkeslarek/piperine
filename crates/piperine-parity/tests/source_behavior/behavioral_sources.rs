//! The behavioural sources run from MSL source. `tests/operators/behavioral_integral.msl` gives `BehavioralVoltageSource`
//! the law `integral`, which holds an `idt`, and writes the same `idt` by hand in `HandIntegral`; the two outputs are the
//! same at every accepted time. `tests/operators/behavioral_closures.msl` gives the sources a closure for their law, and
//! `tests/operators/behavioral_environment.msl` reads each field of the environment against ngspice.
//! A law that calls `ddt` of its control net, `tests/operators/behavioral_rate.msl`, follows ngspice's `B` source with `ddt(v(a))`.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_parity::probe::OutputProbe;
use piperine_parity::project::ParityProject;
use piperine_parity::waveform::Waveform;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext, NodeIdentifier, ParamValue, TransientAnalysisOptions};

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

/// The benches of `operators/behavioral_closures.msl`.
struct ClosureBenches;

impl ClosureBenches {
    /// The fixture, loaded as a project.
    fn project() -> ParityProject {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/operators/behavioral_closures.msl");
        ParityProject::new(&path)
    }

    /// `v(y)` of the bench `top` at its operating point is `wanted`.
    fn assert_operating_point(top: &str, wanted: f64) {
        let mut running = Self::project().compile(top).unwrap_or_else(|r| panic!("{top}: {r}"));
        let y = OutputProbe::node(&running.ir, top, "y");
        let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(y)", Coordinate::OperatingPoint), wanted, solved.get_node(&y).expect("v(y)"));
    }

    /// `v(y)` of the bench `top` is `wanted` at every point of a transient of 1 ms.
    fn assert_transient(top: &str, wanted: f64) {
        let built = BuiltDesign::of(&Self::project(), top);
        let y = OutputProbe::node(&built.ir, top, "y");
        let (_, result) = built.run_with(1e-3, 0.1e-3);
        assert!(result.iter().count() > 2, "the transient takes steps");
        for point in result.iter() {
            ToleranceContract::TRAN_VOLTAGE.assert(&Point::new(top, "v(y)", Coordinate::Time(point.time())), wanted, point.get_node(&y).expect("v(y)"));
        }
    }
}

#[test]
fn sm19_ac2_sensing_source_closure_reads_i_sp_sn() {
    // SM-19 AC 2, SM-10: 1 V over 1 kohm is 1 mA through the branch the source owns, so `2000.0 * i(sp, sn)` holds `y` at
    // 2 V in the operating point, at twice the level over a `dc` sweep and at every step of a transient; a unit stimulus
    // gives `|v(y)| = 2`; the current form drives 2 mA into 1 kohm
    let top = "SensingVoltageBench";
    ClosureBenches::assert_operating_point(top, 2.0);
    ClosureBenches::assert_transient(top, 2.0);
    let mut running = ClosureBenches::project().compile(top).unwrap_or_else(|r| panic!("{top}: {r}"));
    let y = OutputProbe::node(&running.ir, top, "y");
    for volts in [0.5, 1.0, 1.5, 2.0] {
        running.circuit.set(&format!("{top}.held"), "volts", ParamValue::Real(volts)).expect("`volts` is a param of the level source");
        let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(y)", Coordinate::Sweep(volts)), 2.0 * volts, solved.get_node(&y).expect("v(y)"));
    }
    let top = "SensingVoltageAcBench";
    let mut running = ClosureBenches::project().compile(top).unwrap_or_else(|r| panic!("{top}: {r}"));
    let y = OutputProbe::node(&running.ir, top, "y");
    let mut ac = running.circuit.ac(AnalysisContext::default()).expect("ac");
    let sweep = ac.solve_sweep(AcSweepAnalysisOptions { start_frequency: 1e3, stop_frequency: 1e5, steps: 3, logarithmic: true }).unwrap_or_else(|e| panic!("{top}: the sweep does not solve: {e}"));
    for step in sweep.iter() {
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new(top, "|v(y)|", Coordinate::Frequency(step.frequency)), 2.0, step.get_node(&y).expect("v(y)").norm());
    }
    ClosureBenches::assert_operating_point("SensingCurrentBench", 2.0);
}

#[test]
fn sm19_ac3_closure_over_two_controls_infer_v_2() {
    // SM-19 AC 3: `[a, b]` gives `V = 2`, the closure's parameters take their type from the bound, and the source forces
    // `2 (v(a) - v(b))`: 4 V for 3 V and 1 V
    ClosureBenches::assert_operating_point("TwoControlsBench", 4.0);
    ClosureBenches::assert_transient("TwoControlsBench", 4.0);
}

/// The twin `operators/behavioral_environment.msl` and its deck.
struct EnvironmentTwin;

impl EnvironmentTwin {
    /// The top module of the twin.
    const TOP: &'static str = "EnvironmentBench";
    /// The name the deck's run and its exports are reported under.
    const FIXTURE: &'static str = "behavioral_environment";
    /// The run temperature of the deck, 40 degrees Celsius, in kelvin.
    const KELVIN: f64 = 313.15;

    /// The file `name` under `tests/operators/`.
    fn path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/operators").join(name)
    }

    /// The session context at the deck's run temperature.
    fn context() -> AnalysisContext {
        let mut context = AnalysisContext::default();
        context.tolerances.set_temperature(Self::KELVIN);
        context
    }
}

#[test]
fn sm19_ac4_environment_time_temper_hertz_match_ngspice() {
    // SM-19 AC 4: `temper` is the run's temperature (40 C), not the 80 C of the instance, `time` the time of the solve and
    // `hertz` the frequency of the sweep point, 0 in the operating point, as ngspice-47's `ifeval.c` reads them
    let reference = Ngspice::from_environment().run_file(EnvironmentTwin::FIXTURE, &EnvironmentTwin::path("behavioral_environment.cir"));
    let NgspiceReference::Golden(golden) = &reference else { panic!("ngspice is required for this comparison, it is not skipped") };
    let version = golden.version().to_string();
    let top = EnvironmentTwin::TOP;
    let mut running = ParityProject::new(&EnvironmentTwin::path("behavioral_environment.msl")).compile(top).unwrap_or_else(|r| panic!("{r}"));
    let (temperature, frequency) = (OutputProbe::node(&running.ir, top, "t"), OutputProbe::node(&running.ir, top, "h"));
    let solved = running.circuit.dc(EnvironmentTwin::context()).expect("dc").solve().expect("the operating point solves");
    for (node, name) in [(&temperature, "v(t)"), (&frequency, "v(h)")] {
        let at = Point::new(EnvironmentTwin::FIXTURE, name, Coordinate::OperatingPoint).with_ngspice(&version);
        ToleranceContract::DC_VOLTAGE.assert(&at, golden.printed(name), solved.get_node(node).expect("a node of the bench"));
    }
    let export = format!("{}_ac", EnvironmentTwin::FIXTURE);
    let rows = golden.real(&export);
    golden.expect_rows(&export, &rows, 2);
    let mut ac = running.circuit.ac(EnvironmentTwin::context()).expect("ac");
    for (hertz, wanted) in rows {
        let sweep = ac.solve_sweep(AcSweepAnalysisOptions { start_frequency: hertz, stop_frequency: hertz, steps: 1, logarithmic: false }).unwrap_or_else(|e| panic!("the sweep does not solve: {e}"));
        for step in sweep.iter() {
            let at = Point::new(EnvironmentTwin::FIXTURE, "|v(h)|", Coordinate::Frequency(hertz)).with_ngspice(&version);
            ToleranceContract::AC_MAGNITUDE.assert(&at, wanted, step.get_node(&frequency).expect("v(h)").norm());
        }
    }
    let built = BuiltDesign::of(&ParityProject::new(&EnvironmentTwin::path("behavioral_environment.msl")), top);
    let time = OutputProbe::node(&built.ir, top, "s");
    let (_, result) = built.run_in(EnvironmentTwin::context(), 1e-6, 10e-9);
    let steps: Vec<_> = result.iter().collect();
    let twin = Waveform::new(steps.iter().map(|step| step.time()).collect(), steps.iter().map(|step| step.get_node(&time).expect("v(s)")).collect());
    let export = format!("{}_tran", EnvironmentTwin::FIXTURE);
    for (instant, wanted) in golden.real(&export) {
        let actual = twin.at(instant).unwrap_or_else(|| panic!("the time {instant:e} s lies outside the twin's result"));
        let at = Point::new(EnvironmentTwin::FIXTURE, "v(s)", Coordinate::Time(instant)).with_ngspice(&version);
        ToleranceContract::TRAN_VOLTAGE.assert(&at, wanted, actual);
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
