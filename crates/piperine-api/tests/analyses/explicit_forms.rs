//! A signal the host names reads as a node does in every analysis (Part II §6 rule 19): one design whose signals are explicit nodes, and the same
//! one with each signal contributing half of itself too, so that it keeps its unknown whoever reads it, give the same tables in `op`,
//! `dc`, `ac`, `noise`, `sens`, `tf`, `pz`, `sp`, `pss`, a transient and the analyses at its last instant.

use piperine_api::{CompiledDesign, Failure, Project, RequestAnalysis, RequestGrid, RequestOverrides, RunSpec, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// 2 V, with a stimulus of 1, over two noisy resistors of 1 kOhm, and 1 nF at their middle `a`. `e` is twice the potential of `a`, and
/// `r` is that of `a` and 1 us of its rate, over the signal `k`, which only a table of every signal names: a zero at 1 Mrad/s.
const CIRCUIT: &str = "\
module Vsource(p: Electrical, n: Electrical) { dc: f64 = 2.0; mag: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc + ac_stim(mag); }
module Resistor(p: Electrical, n: Electrical) { r: f64 = 1.0k; }
analog for Resistor { i(p, n) +> v(p, n) / r + white_noise(1.0e-18); }
module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 = 1.0n; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
module Top() {
    signal s: Electrical;
    signal a: Electrical;
    signal e: VSignal;
    signal k: VSignal;
    signal r: VSignal;
    let v1 = Vsource(s, gnd);
    let r1 = Resistor(s, a);
    let r2 = Resistor(a, gnd);
    let c1 = Capacitor(a, gnd);
}
";

/// The two forms of the block of `Top`.
#[derive(Clone, Copy, Debug)]
enum Form {
    /// Each signal is its expression.
    Explicit,
    /// Each signal reads itself within the solve, so it has an unknown.
    Unknown,
}

impl Form {
    /// The design in this form.
    fn source(self) -> String {
        let block = match self {
            Form::Explicit => "v(e) +> 2.0 * v(a, gnd); v(k) +> 1u * v(a, gnd); v(r) +> v(a, gnd) + ddt(k);",
            Form::Unknown => "v(e) +> 0.5 * v(e) + v(a, gnd); v(k) +> 0.5 * v(k) + 0.5u * v(a, gnd); v(r) +> 0.5 * v(r) + 0.5 * v(a, gnd) + 0.5 * ddt(k);",
        };
        format!("{CIRCUIT}analog for Top {{ {block} }}\n")
    }

    /// The project of this form, and the folder of its file, which lives as long as the project.
    fn project(self) -> (Project, tempfile::TempDir) {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("forms.msl");
        std::fs::write(&file, self.source()).expect("write the model");
        (Project::file(&file).unwrap_or_else(|f| panic!("{f}")), directory)
    }

    /// The session of `analysis` under `overrides` in this form.
    fn session(self, analysis: &str, overrides: &RequestOverrides) -> Session {
        let (project, _directory) = self.project();
        let spec = Requests::of(&project, analysis, overrides);
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{self:?} {analysis}: {f}"))
    }

    /// The table of `analysis` under `overrides` in this form.
    fn table(self, analysis: &str, overrides: &RequestOverrides) -> Table {
        self.session(analysis, overrides).run(&mut Ignore).unwrap_or_else(|f| panic!("{self:?} {analysis}: {f}"))
    }
}

/// The requests of the tests.
struct Requests;

impl Requests {
    /// The request of `analysis` under `overrides`, its top `Top`.
    fn of(project: &Project, analysis: &str, overrides: &RequestOverrides) -> RunSpec {
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some(analysis.into()), ..overrides.clone() };
        project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"))
    }

    /// Three frequencies from 1 Hz to 1 MHz, about the pole at 318 kHz.
    fn frequencies() -> RequestOverrides {
        RequestOverrides { from: Some(1.0), to: Some(1e6), points: Some(3), ..RequestOverrides::default() }
    }

    /// From `v1` to `output`.
    fn from_the_source_to(output: &str) -> RequestOverrides {
        RequestOverrides { input: Some("v1".into()), output: Some(output.into()), ..RequestOverrides::default() }
    }

    /// `overrides` with the signals named one by one.
    fn naming(overrides: RequestOverrides) -> RequestOverrides {
        RequestOverrides { print: ["a", "e", "r"].map(String::from).to_vec(), ..overrides }
    }
}

/// Two tables of one request.
struct Tables;

impl Tables {
    /// Asserts that the two forms give the same columns and the same cells under `contract`; the table of the explicit one.
    fn assert_same(analysis: &str, overrides: &RequestOverrides, contract: &ToleranceContract) -> Table {
        let (explicit, unknown) = (Form::Explicit.table(analysis, overrides), Form::Unknown.table(analysis, overrides));
        Self::assert_equal(analysis, &explicit, &unknown, contract);
        explicit
    }

    /// Asserts that `explicit` has the columns and the cells of `unknown`, the reals under `contract`.
    fn assert_equal(analysis: &str, explicit: &Table, unknown: &Table, contract: &ToleranceContract) {
        assert_eq!((&explicit.columns, explicit.rows.len()), (&unknown.columns, unknown.rows.len()), "{analysis}");
        for (row, wanted) in explicit.rows.iter().zip(unknown.rows.iter()) {
            Self::assert_row(analysis, &explicit.columns, row, wanted, contract);
        }
    }

    /// Asserts that `row` holds what `wanted` holds, the reals under `contract`.
    fn assert_row(analysis: &str, columns: &[String], row: &[TableCell], wanted: &[TableCell], contract: &ToleranceContract) {
        for (column, (found, wanted)) in columns.iter().zip(row.iter().zip(wanted)) {
            match (found, wanted) {
                (TableCell::Real(found), TableCell::Real(wanted)) => contract.assert(&Point::new(analysis, column, Coordinate::OperatingPoint), *wanted, *found),
                _ => assert_eq!(found, wanted, "{analysis}: {column}"),
            }
        }
    }

    /// Asserts that column `name` of `table` is `wanted` in its first row, under `contract`.
    fn assert_first(table: &Table, name: &str, wanted: f64, contract: &ToleranceContract) {
        let at = table.columns.iter().position(|column| column == name).unwrap_or_else(|| panic!("no column `{name}` in {:?}", table.columns));
        let TableCell::Real(found) = table.rows[0][at] else { panic!("a real in `{name}`, found {:?}", table.rows[0]) };
        contract.assert(&Point::new("explicit forms", name, Coordinate::OperatingPoint), wanted, found);
    }
}

#[test]
fn op_and_dc_give_one_table_in_both_forms() {
    let sweep = RequestOverrides { sweep: Some("v1.dc".into()), from: Some(1.0), to: Some(3.0), step: Some(1.0), ..RequestOverrides::default() };
    for (analysis, overrides) in [("op", RequestOverrides::default()), ("dc", sweep)] {
        Tables::assert_same(analysis, &overrides, &ToleranceContract::DC_VOLTAGE);
        Tables::assert_same(analysis, &Requests::naming(overrides), &ToleranceContract::DC_VOLTAGE);
    }
}

#[test]
fn ac_gives_the_phasor_of_a_signal_in_both_forms() {
    for overrides in [Requests::frequencies(), Requests::naming(Requests::frequencies())] {
        // at 1 Hz the divider halves the stimulus, `e` doubles it back and the rate in `r` is nothing
        let table = Tables::assert_same("ac", &overrides, &ToleranceContract::AC_MAGNITUDE);
        Tables::assert_first(&table, "mag(Top.e)", 1.0, &ToleranceContract::AC_MAGNITUDE);
        Tables::assert_first(&table, "mag(Top.r)", 0.5, &ToleranceContract::AC_MAGNITUDE);
    }
}

#[test]
fn noise_measures_a_signal_in_both_forms() {
    for (output, density) in [("e", 2f64.sqrt() * 1e-6), ("r", 0.5f64.sqrt() * 1e-6), ("v(e, a)", 0.5f64.sqrt() * 1e-6)] {
        let overrides = RequestOverrides { input: Some("v1".into()), output: Some(output.into()), ..Requests::frequencies() };
        let table = Tables::assert_same("noise", &overrides, &ToleranceContract::NOISE);
        // two sources of 1e-18 A²/Hz into the 500 ohms the middle sees, and the gain from it to the output
        Tables::assert_first(&table, "onoise", density, &ToleranceContract::NOISE);
    }
}

#[test]
fn sens_differentiates_a_signal_in_both_forms() {
    let overrides = RequestOverrides { with_respect_to: vec!["r1.r".into()], ..RequestOverrides::default() };
    for overrides in [overrides.clone(), Requests::naming(overrides)] {
        let table = Tables::assert_same("sens", &overrides, &ToleranceContract::SENSITIVITY);
        // `a` is 2 V · r2 / (r1 + r2), its derivative by r1 is -0.5 mV per ohm
        Tables::assert_first(&table, "d(Top.e)", -1e-3, &ToleranceContract::SENSITIVITY);
    }
}

#[test]
fn tf_and_pz_measure_a_signal_in_both_forms() {
    for output in ["e", "r"] {
        Tables::assert_same("tf", &Requests::from_the_source_to(output), &ToleranceContract::TF_RATIO);
        Tables::assert_same("pz", &Requests::from_the_source_to(output), &ToleranceContract::PZ_ROOT);
    }
    let gain = Form::Explicit.table("tf", &Requests::from_the_source_to("e"));
    Tables::assert_first(&gain, "value", 1.0, &ToleranceContract::TF_RATIO);
    // the pole of `a`, -1 / (500 Ohm · 1 nF), and the zero `r` adds, -1 / 1 us
    let roots = Form::Explicit.table("pz", &Requests::from_the_source_to("r"));
    let found: Vec<&TableCell> = roots.rows.iter().map(|row| &row[0]).collect();
    assert_eq!(found, [&TableCell::Text("pole".into()), &TableCell::Text("zero".into())]);
}

#[test]
fn sp_takes_a_signal_as_a_port_in_both_forms() {
    let overrides = RequestOverrides { ports: Some(vec!["a".into(), "e".into()]), z0: Some(vec![50.0, 50.0]), ..Requests::frequencies() };
    let [explicit, unknown] = [Form::Explicit, Form::Unknown].map(|form| form.table("sp", &overrides));
    assert_eq!((&explicit.columns, explicit.rows.len()), (&unknown.columns, unknown.rows.len()));
    // `e` is held, so one entry of the matrix is 0 and has no phase to compare
    for (at, column) in explicit.columns.iter().enumerate().filter(|(_, column)| !column.starts_with("phase")) {
        for (row, wanted) in explicit.rows.iter().zip(unknown.rows.iter()) {
            Tables::assert_row("sp", std::slice::from_ref(column), &row[at..=at], &wanted[at..=at], &ToleranceContract::AC_MAGNITUDE);
        }
    }
}

#[test]
fn a_transient_and_the_analyses_at_its_last_instant_give_one_table_in_both_forms() {
    let grid = || RequestGrid::Points(3);
    let analyses = [
        (RequestAnalysis::Op, &ToleranceContract::DC_VOLTAGE),
        (RequestAnalysis::Dc { sweep: "v1.dc".into(), from: 1.0, to: 2.0, step: 1.0 }, &ToleranceContract::DC_VOLTAGE),
        (RequestAnalysis::Ac { from: 1.0, to: 1e6, grid: grid() }, &ToleranceContract::AC_MAGNITUDE),
        (RequestAnalysis::Noise { output: "r".into(), input: Some("v1".into()), from: 1.0, to: 1e6, grid: grid() }, &ToleranceContract::NOISE),
    ];
    let transient = RequestOverrides { stop: Some(1e-6), ..RequestOverrides::default() };
    for overrides in [transient.clone(), Requests::naming(transient)] {
        let mut sessions = [Form::Explicit, Form::Unknown].map(|form| form.session("transient", &overrides));
        let [explicit, unknown] = sessions.each_mut().map(|session| session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}")));
        let (last, wanted) = (explicit.rows.last().expect("a row"), unknown.rows.last().expect("a row"));
        Tables::assert_row("transient", &explicit.columns, last, wanted, &ToleranceContract::TRAN_VOLTAGE);
        for (analysis, contract) in &analyses {
            let [explicit, unknown] = sessions.each_mut().map(|session| session.analyze_here(analysis.clone(), &[], &mut Ignore).unwrap_or_else(|f| panic!("{analysis:?}: {f}")));
            Tables::assert_equal(analysis.name(), &explicit, &unknown, contract);
        }
    }
}

#[test]
fn pss_gives_one_orbit_in_both_forms() {
    let overrides = RequestOverrides { period: Some(1e-6), ..RequestOverrides::default() };
    let (explicit, unknown) = (Form::Explicit.table("pss", &overrides), Form::Unknown.table("pss", &overrides));
    assert_eq!(explicit.columns, unknown.columns);
    let (last, wanted) = (explicit.rows.last().expect("a row"), unknown.rows.last().expect("a row"));
    Tables::assert_row("pss", &explicit.columns, last, wanted, &ToleranceContract::TRAN_VOLTAGE);
}

#[test]
fn a_design_built_without_the_node_a_request_starts_is_not_the_design_of_that_request() {
    // built for a run that prints `a` alone, the design holds no unknown for `e`: a `nodeset` that starts it is of another design
    let (project, _directory) = Form::Explicit.project();
    let printing_a = RequestOverrides { print: vec!["a".into()], ..RequestOverrides::default() };
    let design = CompiledDesign::build(&project, &Requests::of(&project, "op", &printing_a), &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let started = Requests::of(&project, "op", &RequestOverrides { nodeset: vec![("e".into(), 2.0)], ..printing_a });
    match design.session(&started) {
        Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("`nodeset`"), "{message}"),
        Err(other) => panic!("P0010, found {other}"),
        Ok(_) => panic!("P0010, found a session"),
    }
    let other = design.variant(&started).unwrap_or_else(|f| panic!("{f}"));
    let table = other.session(&started).and_then(|mut session| session.run(&mut Ignore)).unwrap_or_else(|f| panic!("{f}"));
    let TableCell::Real(found) = table.rows[0][1] else { panic!("a real, found {:?}", table.rows[0]) };
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("explicit forms", "a", Coordinate::OperatingPoint), 1.0, found);
}

#[test]
fn ac_gives_the_phasor_of_a_signal_of_a_child_and_of_an_element() {
    let source = "\
module Vsource(p: Electrical, n: Electrical) { dc: f64 = 2.0; mag: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc + ac_stim(mag); }
module Leaf(p: Electrical) { signal q: VSignal; signal w: [VSignal; 2]; }
analog for Leaf { v(q) +> 5.0 * v(p, gnd); for i in 0..2 { v(w[i]) +> 3.0 * v(p, gnd); } }
module Top() { signal s: Electrical; let v1 = Vsource(s, gnd); let l = Leaf(s); }
";
    let directory = tempfile::tempdir().expect("a temporary directory");
    let file = directory.path().join("leaf.msl");
    std::fs::write(&file, source).expect("write the model");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { print: vec!["l.q".into(), "l.w[1]".into()], ..Requests::frequencies() };
    let mut session = Session::open(&project, &Requests::of(&project, "ac", &overrides), &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    Tables::assert_first(&table, "mag(Top.l.q)", 5.0, &ToleranceContract::AC_MAGNITUDE);
    Tables::assert_first(&table, "mag(Top.l.w[1])", 3.0, &ToleranceContract::AC_MAGNITUDE);
}
