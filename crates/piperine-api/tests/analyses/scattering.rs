//! The `sp` run: the S-matrix of `tests/e2e/twins/sp_lpf.msl` against its closed form, what a port and a `print` entry of
//! the run may name, and the operating point the sweep is linearized at, where each port ties its node to `gnd` through its
//! `z0`; and what a model reads in the linearized analyses of Part V §16.3.

use piperine_api::{Failure, Project, RequestOverrides, Session, Table, TableCell};
use piperine_parity::bench::Bench;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// 1 mA into `a` from `x`, whose `level` is the potential of `a`; 100 ohms from `a` to `b` and 1 nF from `b` to `gnd`.
const DRIVEN: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c >= 0.0; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
pub module Drive(p: Electrical, n: Electrical) { }
analog for Drive {
    let level = v(n);
    i(p, n) +> 1.0e-3 * source_scale();
}
module Top() {
    signal a: Electrical;
    signal b: Electrical;
    let x = Drive(gnd, a);
    let r1 = Resistor { r: 100.0 }(a, b);
    let c1 = Capacitor { c: 1n }(b, gnd);
}
";

/// 1 mA into `a`, whose `level` is its potential, and 1 nF from `a` to `gnd`: no DC path but what a port gives.
const ONE_PORT: &str = "pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c >= 0.0; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
pub module Drive(p: Electrical, n: Electrical) { }
analog for Drive {
    let level = v(n);
    i(p, n) +> 1.0e-3 * source_scale();
}
module Top() {
    signal a: Electrical;
    let x = Drive(gnd, a);
    let c1 = Capacitor { c: 1n }(a, gnd);
}
";

/// An RC between `a` and `b` beside a discrete net `q`, and `t`, whose signal `inner` is shorted to the node its port is
/// bound to (`b`): `Top.t.inner` is a second name of `Top.b`.
const NAMED: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c >= 0.0; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
pub module Tap(p: Electrical) { signal inner: Electrical; }
analog for Tap { v(p, inner) +> 0.0; }
module Top() {
    signal a: Electrical;
    signal b: Electrical;
    signal q: Bit = false;
    let r1 = Resistor { r: 100.0 }(a, b);
    let c1 = Capacitor { c: 1n }(b, gnd);
    let t = Tap(b);
}
";

/// A source of `acmag` 1 behind 50 ohms, seen from `a`.
const STIMULATED: &str = "use std::spice::source::VoltageSource;
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Top() {
    signal s: Electrical;
    signal a: Electrical;
    let v1 = VoltageSource { acmag: Some(1.0) }(s, gnd);
    let r1 = Resistor { r: 50.0 }(s, a);
}
";

/// A 1 V source behind 75 ohms into `a`, and from `a` to `gnd` 1 nF and a load that is 25 ohms where `analysis(Analysis::Ac)`
/// holds and 100 ohms elsewhere.
const AC_LOAD: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c >= 0.0; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
pub module Source(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Source { v(p, n) +> dc; }
pub module Load(p: Electrical, n: Electrical) { }
analog for Load { i(p, n) +> if analysis(Analysis::Ac) { v(p, n) / 25.0 } else { v(p, n) / 100.0 }; }
module Top() {
    signal s: Electrical;
    signal a: Electrical;
    let v1 = Source(s, gnd);
    let r1 = Resistor { r: 75.0 }(s, a);
    let c1 = Capacitor { c: 1n }(a, gnd);
    let d = Load(a, gnd);
}
";

/// The load of `AC_LOAD` alone on `a`.
const AC_PORT: &str = "pub module Load(p: Electrical, n: Electrical) { }
analog for Load { i(p, n) +> if analysis(Analysis::Ac) { v(p, n) / 25.0 } else { v(p, n) / 100.0 }; }
module Top() {
    signal a: Electrical;
    let d = Load(a, gnd);
}
";

/// The `sp` runs of the tests and their readings.
struct ScatteringRun;

impl ScatteringRun {
    /// The overrides of an `sp` run of the ports `ports` from 1 kHz to 1 GHz, one point per decade.
    fn overrides(ports: &[&str]) -> RequestOverrides {
        RequestOverrides {
            analysis: Some("sp".into()),
            ports: Some(ports.iter().map(|port| port.to_string()).collect()),
            from: Some(1e3),
            to: Some(1e9),
            per_decade: Some(1),
            ..RequestOverrides::default()
        }
    }

    /// [`ScatteringRun::overrides`] with `print`.
    fn printing(ports: &[&str], print: &[&str]) -> RequestOverrides {
        RequestOverrides { print: print.iter().map(|entry| entry.to_string()).collect(), ..Self::overrides(ports) }
    }

    /// The run of the design of `project` under `overrides`.
    fn run(project: &Project, overrides: &RequestOverrides) -> Result<Table, Failure> {
        let spec = project.request(None, overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(project, &spec, &CompileCache::shared().settings())?;
        session.run(&mut Ignore)
    }

    /// The run of the twin `sp_lpf` under `overrides`.
    fn twin(overrides: &RequestOverrides) -> Result<Table, Failure> {
        let project = Project::file(&Bench::twin_path("sp_lpf")).unwrap_or_else(|f| panic!("{f}"));
        Self::run(&project, overrides)
    }

    /// The run of the lone file `text`, its top `Top`, under `overrides`.
    fn text(text: &str, overrides: RequestOverrides) -> Result<Table, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, text).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        Self::run(&project, &RequestOverrides { top: Some("Top".into()), ..overrides })
    }

    /// The code and the message of the refusal `run` gave.
    fn refusal(run: Result<Table, Failure>) -> (&'static str, String) {
        match run {
            Err(Failure::Host { code, message }) => (code, message),
            other => panic!("a refusal, found {other:?}"),
        }
    }

    /// The real of the column `column` in row `row` of `table`.
    fn real(table: &Table, row: usize, column: &str) -> f64 {
        let at = table.columns.iter().position(|name| name == column).unwrap_or_else(|| panic!("no column `{column}`: {:?}", table.columns));
        match &table.rows[row][at] {
            TableCell::Real(value) => *value,
            other => panic!("`{column}` of row {row} is no real: {other:?}"),
        }
    }

    /// Holds `actual` to `wanted` under `contract` at `frequency` hertz.
    fn holds(contract: ToleranceContract, quantity: &str, frequency: f64, wanted: f64, actual: f64) {
        contract.assert(&Point::new("sp_lpf", quantity, Coordinate::Frequency(frequency)), wanted, actual);
    }
}

#[test]
fn an_sp_run_gives_a_frequency_and_a_magnitude_and_phase_per_entry() {
    let table = ScatteringRun::twin(&ScatteringRun::overrides(&["input", "out"])).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns, ["freq", "mag(S11)", "phase(S11)", "mag(S12)", "phase(S12)", "mag(S21)", "phase(S21)", "mag(S22)", "phase(S22)"]);
    assert_eq!(table.rows.len(), 7);
    for (row, frequency) in [(0, 1e3), (6, 1e9)] {
        ScatteringRun::holds(ToleranceContract::FUNCTION_GRID, "freq", frequency, frequency, ScatteringRun::real(&table, row, "freq"));
    }
}

#[test]
fn an_operating_point_variable_prints_after_the_matrix() {
    // at DC each port is 50 ohms to ground: the 1 mA into `a` sees 50 || (100 + 50) = 37.5 ohms
    let table = ScatteringRun::text(DRIVEN, ScatteringRun::printing(&["a", "b"], &["x.level"])).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns.len(), 10, "{:?}", table.columns);
    assert_eq!(table.columns[9], "Top.x.level");
    assert_eq!(table.rows.len(), 7);
    for row in 0..table.rows.len() {
        let frequency = ScatteringRun::real(&table, row, "freq");
        ScatteringRun::holds(ToleranceContract::DC_VOLTAGE, "Top.x.level", frequency, 0.0375, ScatteringRun::real(&table, row, "Top.x.level"));
    }
}

#[test]
fn a_print_entry_that_is_no_operating_point_variable_is_e0801() {
    let (code, message) = ScatteringRun::refusal(ScatteringRun::twin(&ScatteringRun::printing(&["input", "out"], &["out"])));
    assert_eq!(code, "E0801", "{message}");
    assert!(message.contains("`out`") && message.contains("an `sp` run prints the S-matrix and operating-point variables"), "{message}");
}

#[test]
fn a_port_ties_its_node_to_ground_through_z0_at_the_operating_point() {
    let overrides = RequestOverrides { z0: Some(vec![50.0]), ..ScatteringRun::printing(&["a"], &["x.level"]) };
    let table = ScatteringRun::text(ONE_PORT, overrides).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns, ["freq", "mag(S11)", "phase(S11)", "Top.x.level"]);
    assert_eq!(table.rows.len(), 7);
    for row in 0..table.rows.len() {
        let frequency = ScatteringRun::real(&table, row, "freq");
        ScatteringRun::holds(ToleranceContract::DC_VOLTAGE, "Top.x.level", frequency, 0.05, ScatteringRun::real(&table, row, "Top.x.level"));
    }
}

#[test]
fn a_port_that_names_nothing_is_e0801() {
    let (code, message) = ScatteringRun::refusal(ScatteringRun::twin(&ScatteringRun::overrides(&["nowhere"])));
    assert_eq!(code, "E0801", "{message}");
    assert!(message.contains("nowhere"), "{message}");
}

#[test]
fn a_port_that_is_not_one_analog_node_is_p0010() {
    for entry in ["v(a, b)", "i(r1)", "q", "r1.r", "gnd"] {
        let (code, message) = ScatteringRun::refusal(ScatteringRun::text(NAMED, ScatteringRun::overrides(&[entry])));
        assert_eq!(code, "P0010", "{entry}: {message}");
        assert!(message.contains(entry) && message.contains("a port is a node to"), "{entry}: {message}");
    }
}

#[test]
fn two_ports_on_one_node_are_p0010() {
    let same = ScatteringRun::twin(&ScatteringRun::overrides(&["input", "input"]));
    let (code, message) = ScatteringRun::refusal(same);
    assert_eq!(code, "P0010", "{message}");
    assert!(message.contains("by `input` and by `input`"), "{message}");

    let (code, message) = ScatteringRun::refusal(ScatteringRun::text(NAMED, ScatteringRun::overrides(&["b", "t.inner"])));
    assert_eq!(code, "P0010", "{message}");
    assert!(message.contains("by `b` and by `t.inner`"), "{message}");
}

#[test]
fn sp_lpf_agrees_with_its_closed_form() {
    // S11 = (2 + 50Y)/(4 + 150Y), S21 = S12 = 2/(4 + 150Y), S22 = (2 - 150Y)/(4 + 150Y), Y = j 2 pi f C: the row of each
    // frequency, then the magnitude and the phase in degrees of S11, of S21 and S12, and of S22
    let closed = [
        (0, 1e3, [0.4999999922893719, -0.004499999824197678], [0.49999998612086943, -0.013499999750175644], [0.5000000416373895, -0.040499997751581016]),
        (3, 1e6, [0.4926407656645468, -4.331126037158192], [0.486673261223782, -13.258180906118122], [0.5380031695347393, -38.48981810698595]),
        (4, 1e7, [0.363744654111076, -9.484628918739222], [0.19534152684438427, -67.00299232820947], [0.9410234129235651, -145.02217876052327]),
        (6, 1e9, [0.33333708588104843, -0.12158195285417629], [0.0021220467961297223, -89.75683061929342], [0.9999932453532799, -179.6352453814285]),
    ];
    let table = ScatteringRun::twin(&ScatteringRun::overrides(&["input", "out"])).unwrap_or_else(|f| panic!("{f}"));
    for (row, frequency, reflection, transmission, output) in closed {
        for (entry, [magnitude, phase]) in [("S11", reflection), ("S21", transmission), ("S12", transmission), ("S22", output)] {
            let found = ScatteringRun::real(&table, row, &format!("mag({entry})"));
            ScatteringRun::holds(ToleranceContract::AC_MAGNITUDE, entry, frequency, magnitude, found);
            let found = ScatteringRun::real(&table, row, &format!("phase({entry})"));
            ScatteringRun::holds(ToleranceContract::AC_PHASE, entry, frequency, f64::to_radians(phase), found.to_radians());
        }
    }
}

#[test]
fn a_z0_per_port_sets_each_port_reference() {
    // at 1 Hz the capacitor carries next to nothing: 100 ohms between a 50 ohm and a 75 ohm port
    let overrides = RequestOverrides { z0: Some(vec![50.0, 75.0]), from: Some(1.0), to: Some(10.0), ..ScatteringRun::overrides(&["input", "out"]) };
    let table = ScatteringRun::twin(&overrides).unwrap_or_else(|f| panic!("{f}"));
    for (entry, magnitude) in [("S11", 0.5555555555555556), ("S22", 0.3333333333333333), ("S21", 0.5443310539518174), ("S12", 0.5443310539518174)] {
        ScatteringRun::holds(ToleranceContract::AC_MAGNITUDE, entry, 1.0, magnitude, ScatteringRun::real(&table, 0, &format!("mag({entry})")));
    }
}

#[test]
fn the_design_s_own_stimulus_is_no_part_of_the_matrix() {
    // §14.3.3, §16.3: the ports are the only stimulus, so the source is a short and `a` sees 50 ohms to ground: S11 = 0
    let table = ScatteringRun::text(STIMULATED, ScatteringRun::overrides(&["a"])).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.len(), 7);
    for row in 0..table.rows.len() {
        let frequency = ScatteringRun::real(&table, row, "freq");
        ScatteringRun::holds(ToleranceContract::AC_MAGNITUDE, "mag(S11)", frequency, 0.0, ScatteringRun::real(&table, row, "mag(S11)"));
    }
}

#[test]
fn a_driven_twin_gives_the_reflection_of_its_passive_network() {
    // `ac_rc.msl` drives `vin` with `ac: 1.0`, a short here: `out` sees R || C, R = 1 kohm, so
    // S11 = (Z - 50) / (Z + 50) with Z = R / (1 + j w R C)
    let project = Project::file(&Bench::twin_path("ac_rc")).unwrap_or_else(|f| panic!("{f}"));
    let table = ScatteringRun::run(&project, &ScatteringRun::overrides(&["out"])).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.len(), 7);
    for row in 0..table.rows.len() {
        let frequency = ScatteringRun::real(&table, row, "freq");
        let product = 2.0 * std::f64::consts::PI * frequency * 1000.0 * 1.5915494309189535e-9;
        let (real, imaginary) = (1000.0 / (1.0 + product * product), -1000.0 * product / (1.0 + product * product));
        let magnitude = (real - 50.0).hypot(imaginary) / (real + 50.0).hypot(imaginary);
        ScatteringRun::holds(ToleranceContract::AC_MAGNITUDE, "mag(S11)", frequency, magnitude, ScatteringRun::real(&table, row, "mag(S11)"));
    }
}

#[test]
fn a_model_sees_ac_in_an_sp_run() {
    // §16.3: the load is 25 ohms in an `sp` run, so behind a 50 ohm port S11 = (25 - 50) / (25 + 50) = -1/3
    let table = ScatteringRun::text(AC_PORT, ScatteringRun::overrides(&["a"])).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.len(), 7);
    for row in 0..table.rows.len() {
        let frequency = ScatteringRun::real(&table, row, "freq");
        ScatteringRun::holds(ToleranceContract::AC_MAGNITUDE, "mag(S11)", frequency, 1.0 / 3.0, ScatteringRun::real(&table, row, "mag(S11)"));
        let phase = ScatteringRun::real(&table, row, "phase(S11)");
        ScatteringRun::holds(ToleranceContract::AC_PHASE, "|phase(S11)|", frequency, std::f64::consts::PI, phase.abs().to_radians());
    }
}

#[test]
fn a_model_sees_ac_in_a_tf_and_in_a_pz_run() {
    // §16.3: the load is 25 ohms: the gain to `a` is 25 / (75 + 25), and the pole -(1/75 + 1/25) / 1 nF
    let transfer = |analysis: &str| {
        let overrides = RequestOverrides { analysis: Some(analysis.into()), input: Some("v1".into()), output: Some("a".into()), ..RequestOverrides::default() };
        ScatteringRun::text(AC_LOAD, overrides).unwrap_or_else(|f| panic!("{f}"))
    };
    let gain = transfer("tf");
    ScatteringRun::holds(ToleranceContract::AC_MAGNITUDE, "gain", 0.0, 0.25, ScatteringRun::real(&gain, 0, "value"));
    let roots = transfer("pz");
    assert_eq!(roots.rows[0][0], TableCell::Text("pole".into()), "{roots:?}");
    let pole = -(1.0 / 75.0 + 1.0 / 25.0) / 1e-9;
    ScatteringRun::holds(ToleranceContract::AC_MAGNITUDE, "pole", 0.0, pole, ScatteringRun::real(&roots, 0, "real"));
}
