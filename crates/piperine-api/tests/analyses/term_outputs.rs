//! Each reader of the output of a term that names no pin (ABI §6.1), against a value worked by hand. The output is that of a signal of a
//! child, `l.q`: five times the potential of its port, which is half of a source of 2 V with a stimulus of 1 between two resistors.

use piperine_api::{Project, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// `a` is half of the source; `l.q` is 5 · v(a), 2.5 per volt of the source, so 5 V at the operating point.
const SOURCE: &str = "\
module Vsource(p: Electrical, n: Electrical) { dc: f64 = 2.0; mag: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc + ac_stim(mag); }
module Resistor(p: Electrical, n: Electrical) { r: f64 = 1.0k; }
analog for Resistor { i(p, n) +> v(p, n) / r + white_noise(1.0e-18); }
module Leaf(p: Electrical) { signal q: VSignal; }
analog for Leaf { v(q) +> 5.0 * v(p, gnd); }
module Top() {
    signal s: Electrical;
    signal a: Electrical;
    let v1 = Vsource(s, gnd);
    let r1 = Resistor(s, a);
    let r2 = Resistor(a, gnd);
    let l = Leaf(a);
}
";

/// The runs of [`SOURCE`].
struct Leaf;

impl Leaf {
    /// The table of `analysis` under `overrides`.
    fn run(analysis: &str, overrides: RequestOverrides) -> Table {
        Leaf::run_on(SOURCE, analysis, overrides)
    }

    /// The table of `analysis` of `source` under `overrides`.
    fn run_on(source: &str, analysis: &str, overrides: RequestOverrides) -> Table {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("leaf.msl");
        std::fs::write(&file, source).expect("write the model");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some(analysis.into()), ..overrides };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.run(&mut Ignore).unwrap_or_else(|f| panic!("{analysis}: {f}"))
    }

    /// The real in column `column` of row `row` of `table`.
    fn real(table: &Table, row: usize, column: &str) -> f64 {
        let at = table.columns.iter().position(|held| held == column).unwrap_or_else(|| panic!("no column `{column}` in {:?}", table.columns));
        let TableCell::Real(found) = table.rows[row][at] else { panic!("a real in `{column}`, found {:?}", table.rows[row]) };
        found
    }

    /// Asserts that `found` is `wanted` under `contract`.
    fn assert(contract: &ToleranceContract, what: &str, wanted: f64, found: f64) {
        contract.assert(&Point::new("term outputs", what, Coordinate::OperatingPoint), wanted, found);
    }

    /// The overrides that print `l.q`.
    fn printing() -> RequestOverrides {
        RequestOverrides { print: vec!["l.q".into()], ..RequestOverrides::default() }
    }

    /// Two frequencies, on `overrides`.
    fn frequencies(overrides: RequestOverrides) -> RequestOverrides {
        RequestOverrides { from: Some(1.0), to: Some(1e3), points: Some(2), ..overrides }
    }

    /// From `v1` to `l.q`, on `overrides`.
    fn to_the_output(overrides: RequestOverrides) -> RequestOverrides {
        RequestOverrides { input: Some("v1".into()), output: Some("l.q".into()), ..overrides }
    }
}

#[test]
fn a_record_and_a_probe_of_a_child_read_the_output_of_its_term() {
    let op = Leaf::run("op", Leaf::printing());
    let row = op.rows.iter().position(|row| row[0] == TableCell::Text("Top.l.q".into())).unwrap_or_else(|| panic!("{:?}", op.rows));
    Leaf::assert(&ToleranceContract::DC_VOLTAGE, "op", 5.0, Leaf::real(&op, row, "value"));
    let transient = Leaf::run("transient", RequestOverrides { stop: Some(1e-6), ..Leaf::printing() });
    Leaf::assert(&ToleranceContract::TRAN_VOLTAGE, "transient", 5.0, Leaf::real(&transient, transient.rows.len() - 1, "Top.l.q"));
}

#[test]
fn ac_reads_the_phasor_of_the_output_of_a_term() {
    let table = Leaf::run("ac", Leaf::frequencies(Leaf::printing()));
    Leaf::assert(&ToleranceContract::AC_MAGNITUDE, "ac", 2.5, Leaf::real(&table, 0, "mag(Top.l.q)"));
}

#[test]
fn noise_measures_the_output_of_a_term() {
    // two sources of 1e-18 A²/Hz into the 500 ohms `a` sees, and 5 from it to the output
    let table = Leaf::run("noise", Leaf::frequencies(Leaf::to_the_output(RequestOverrides::default())));
    Leaf::assert(&ToleranceContract::NOISE, "onoise", 5.0 * 2f64.sqrt() * 500.0 * 1e-9, Leaf::real(&table, 0, "onoise"));
}

#[test]
fn tf_and_sens_read_the_output_of_a_term() {
    let gain = Leaf::run("tf", Leaf::to_the_output(RequestOverrides::default()));
    Leaf::assert(&ToleranceContract::TF_RATIO, "tf", 2.5, Leaf::real(&gain, 0, "value"));
    let derivative = Leaf::run("sens", RequestOverrides { with_respect_to: vec!["r1.r".into()], ..Leaf::printing() });
    // q = 5 · 2 V · r2 / (r1 + r2), its derivative by r1 is -2.5 mV per ohm
    Leaf::assert(&ToleranceContract::SENSITIVITY, "sens", -2.5e-3, Leaf::real(&derivative, 0, "d(Top.l.q)"));
}

#[test]
fn pz_reads_the_output_of_a_term() {
    // 1 nF at `a`: one pole at -1 / (500 Ohm · 1 nF), and no zero
    let source = SOURCE.replace("    let l = Leaf(a);", "    let c1 = Capacitor(a, gnd);\n    let l = Leaf(a);");
    let capacitor = "module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 = 1.0n; }\nanalog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\n";
    let roots = Leaf::run_on(&format!("{capacitor}{source}"), "pz", Leaf::to_the_output(RequestOverrides::default()));
    assert_eq!((roots.rows.len(), &roots.rows[0][0]), (1, &TableCell::Text("pole".into())), "{:?}", roots.rows);
    Leaf::assert(&ToleranceContract::PZ_ROOT, "pz", -2e6, Leaf::real(&roots, 0, "real"));
}

#[test]
fn sp_takes_the_output_of_a_term_as_a_port() {
    let table = Leaf::run("sp", Leaf::frequencies(RequestOverrides { ports: Some(vec!["a".into(), "l.q".into()]), z0: Some(vec![50.0, 50.0]), ..RequestOverrides::default() }));
    // `q` holds 5 · v(a) behind no resistance: from port 1 the wave at port 2 is 2 · 5 · v(a) / E, `a` behind 50 ohms seeing 500 in parallel
    let held = 500.0 / 550.0;
    Leaf::assert(&ToleranceContract::AC_MAGNITUDE, "S21", 10.0 * held, Leaf::real(&table, 0, "mag(S21)"));
}

#[test]
fn pss_gives_the_orbit_of_the_output_of_a_term() {
    let table = Leaf::run("pss", RequestOverrides { period: Some(1e-6), ..Leaf::printing() });
    Leaf::assert(&ToleranceContract::TRAN_VOLTAGE, "pss", 5.0, Leaf::real(&table, table.rows.len() - 1, "Top.l.q"));
}

#[test]
fn a_gradient_follows_the_output_of_a_term() {
    // q = 5 · 2 V · r2 / (r1 + r2), as for `sens`
    let table = Leaf::run("op", RequestOverrides { gradients: vec!["Top.r1.r".into()], ..Leaf::printing() });
    let row = table.rows.iter().position(|row| row[0] == TableCell::Text("Top.l.q".into())).unwrap_or_else(|| panic!("{:?}", table.rows));
    Leaf::assert(&ToleranceContract::SENSITIVITY, "gradient", -2.5e-3, Leaf::real(&table, row, "d(value)/d(Top.r1.r)"));
}
