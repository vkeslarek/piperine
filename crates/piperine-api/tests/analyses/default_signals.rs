//! What a run with no `print` gives (Part VI §21): of the signals of the top, those its analysis can print. One design with a
//! node a source holds, a node the solve finds, an explicit node (§6 rule 19), a scalar carrier and an array of carriers, run by every analysis; and
//! the values of the carriers over a periodic steady state. Every expected value is worked out from the circuit.

use piperine_api::{BatchOptions, CompiledDesign, HostValue, Project, RequestOverrides, RunSpec, Session, Sweep, SweepAxis, Table, TableCell, Unwatched};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// 2 V, with a stimulus of 1, over two resistors of 1 kOhm, and 1 nF at their middle `a`; `e` is twice the potential of `a`. Half a
/// microsecond into a transient `n` goes from 3 to 4 and the second element of `bus` becomes true.
const SOURCE: &str = "\
module Vsource(p: Electrical, n: Electrical) { dc: f64 = 2.0; mag: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc + ac_stim(mag); }
module Resistor(p: Electrical, n: Electrical) { r: f64 = 1.0k; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 = 1.0n; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
module Top() {
    signal s: Electrical;
    signal a: Electrical;
    signal e: VSignal;
    signal n: Bit<u8> = 3;
    signal bus: [Bit; 2] = [true, false];
    let v1 = Vsource(s, gnd);
    let r1 = Resistor(s, a);
    let r2 = Resistor(a, gnd);
    let c1 = Capacitor(a, gnd);
}
analog for Top { v(e) +> 2.0 * v(a, gnd); }
digital for Top { on at(0.5u) { bus[1] <- true; n <- 4; } }
";

/// The runs of [`SOURCE`].
struct DefaultSignals {
    /// The design, as a file a project names.
    project: Project,
    /// The folder of the file, which lives as long as the project.
    _directory: tempfile::TempDir,
}

impl DefaultSignals {
    /// The signals of the top, in source order.
    const ALL: [&'static str; 5] = ["Top.s", "Top.a", "Top.e", "Top.n", "Top.bus"];

    /// The project of [`SOURCE`].
    fn new() -> DefaultSignals {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("signals.msl");
        std::fs::write(&file, SOURCE).expect("write the model");
        DefaultSignals { project: Project::file(&file).unwrap_or_else(|f| panic!("{f}")), _directory: directory }
    }

    /// The request of `analysis` under `overrides`, which name nothing to print.
    fn request(&self, analysis: &str, overrides: RequestOverrides) -> RunSpec {
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some(analysis.into()), ..overrides };
        self.project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The table of `analysis` under `overrides`.
    fn run(analysis: &str, overrides: RequestOverrides) -> Table {
        let design = DefaultSignals::new();
        let spec = design.request(analysis, overrides);
        let mut session = Session::open(&design.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"))
    }

    /// From 1 Hz to 10 Hz at two points, far below the pole of the design at 318 kHz.
    fn low_frequencies() -> RequestOverrides {
        RequestOverrides { from: Some(1.0), to: Some(10.0), points: Some(2), ..RequestOverrides::default() }
    }

    /// From `v1` to `a`.
    fn from_source_to_middle() -> RequestOverrides {
        RequestOverrides { input: Some("v1".into()), output: Some("a".into()), ..RequestOverrides::default() }
    }

    /// Whether `cell` holds `expected` to one part in a million.
    fn holds(cell: &TableCell, expected: f64) -> bool {
        matches!(cell, TableCell::Real(value) if (value - expected).abs() <= 1e-6 * expected.abs().max(1e-3))
    }

    /// Whether `row`, a run's leading cell and then every signal, holds the operating point of the design with the source at
    /// `source` volts, `n` at `count` and `bus` as `bus` is.
    fn is_at_rest(row: &[TableCell], source: f64, count: i128, bus: &TableCell) -> bool {
        Self::holds(&row[1], source) && Self::holds(&row[2], source / 2.0) && Self::holds(&row[3], source) && row[4] == TableCell::Integer(count) && row[5] == *bus
    }

    /// The names of every signal after `leading`.
    fn columns(leading: &str) -> Vec<&str> {
        [leading].into_iter().chain(Self::ALL).collect()
    }

    /// The cell of `bus` before and after its second element is written, from a transient's first and last rows.
    fn bus_at_both_ends() -> (TableCell, TableCell) {
        let table = Self::run("transient", RequestOverrides { stop: Some(1e-6), ..RequestOverrides::default() });
        (table.rows[0][5].clone(), table.rows[table.rows.len() - 1][5].clone())
    }
}

#[test]
fn op_gives_every_signal_of_the_top() {
    let table = DefaultSignals::run("op", RequestOverrides::default());
    let names: Vec<TableCell> = table.rows.iter().map(|row| row[0].clone()).collect();
    assert_eq!(names, DefaultSignals::ALL.map(|name| TableCell::Text(name.into())));
    let (start, _) = DefaultSignals::bus_at_both_ends();
    let values: Vec<TableCell> = std::iter::once(TableCell::Absent).chain(table.rows.iter().map(|row| row[1].clone())).collect();
    assert!(DefaultSignals::is_at_rest(&values, 2.0, 3, &start), "{values:?}");
}

#[test]
fn dc_gives_every_signal_of_the_top() {
    let sweep = RequestOverrides { sweep: Some("v1.dc".into()), from: Some(1.0), to: Some(2.0), step: Some(1.0), ..RequestOverrides::default() };
    let table = DefaultSignals::run("dc", sweep);
    assert_eq!(table.columns, DefaultSignals::columns("Top.v1.dc"));
    let (start, _) = DefaultSignals::bus_at_both_ends();
    assert_eq!(table.rows.len(), 2);
    for (row, source) in table.rows.iter().zip([1.0, 2.0]) {
        assert!(DefaultSignals::is_at_rest(row, source, 3, &start), "{row:?}");
    }
}

#[test]
fn transient_gives_every_signal_of_the_top() {
    let table = DefaultSignals::run("transient", RequestOverrides { stop: Some(1e-6), ..RequestOverrides::default() });
    assert_eq!(table.columns, DefaultSignals::columns("time"));
    let (start, end) = DefaultSignals::bus_at_both_ends();
    assert_ne!(start, end, "the second element is written at 0.5 us");
    assert!(DefaultSignals::is_at_rest(&table.rows[0], 2.0, 3, &start), "{:?}", table.rows[0]);
    let last = &table.rows[table.rows.len() - 1];
    assert!(DefaultSignals::is_at_rest(last, 2.0, 4, &end), "{last:?}");
}

#[test]
fn ac_gives_the_phasors_of_the_nodes_and_no_carrier() {
    // the divider halves the stimulus and `e` doubles it back: a printed signal has a phasor, with an unknown or without (§6 rule 19)
    let table = DefaultSignals::run("ac", DefaultSignals::low_frequencies());
    assert_eq!(table.columns, ["freq", "mag(Top.s)", "phase(Top.s)", "mag(Top.a)", "phase(Top.a)", "mag(Top.e)", "phase(Top.e)"]);
    assert_eq!(table.rows.len(), 2);
    for row in &table.rows {
        assert!(DefaultSignals::holds(&row[1], 1.0) && DefaultSignals::holds(&row[3], 0.5) && DefaultSignals::holds(&row[5], 1.0), "{row:?}");
    }
}

#[test]
fn noise_gives_its_densities_and_no_node_and_no_carrier() {
    // nothing in the design makes noise, and no signal of it is an operating-point variable
    let table = DefaultSignals::run("noise", RequestOverrides { input: Some("v1".into()), output: Some("a".into()), ..DefaultSignals::low_frequencies() });
    assert_eq!(table.columns, ["freq", "onoise", "inoise"]);
    assert!(DefaultSignals::holds(&table.rows[0][1], 0.0), "{:?}", table.rows[0]);
}

#[test]
fn sens_gives_the_derivatives_of_the_nodes_and_no_carrier() {
    // `a` is 2 V · r2 / (r1 + r2): its derivative by r1 is -2 V · 1 kOhm / (2 kOhm)² = -0.5 mV per ohm, `e` moves twice as much and `s` is held
    let table = DefaultSignals::run("sens", RequestOverrides { with_respect_to: vec!["r1.r".into()], ..RequestOverrides::default() });
    assert_eq!(table.columns, ["param", "d(Top.s)", "d(Top.a)", "d(Top.e)"]);
    assert_eq!(table.rows.len(), 1);
    let row = &table.rows[0];
    assert_eq!(row[0], TableCell::Text("Top.r1.r".into()));
    assert!(matches!(row[1], TableCell::Real(value) if value.abs() < 1e-12), "{row:?}");
    assert!(matches!(row[2], TableCell::Real(value) if (value + 5e-4).abs() < 1e-9), "{row:?}");
    assert!(matches!(row[3], TableCell::Real(value) if (value + 1e-3).abs() < 1e-9), "{row:?}");
}

#[test]
fn tf_gives_its_quantities_alone() {
    let table = DefaultSignals::run("tf", DefaultSignals::from_source_to_middle());
    let expected = [("gain", 0.5), ("input_impedance", 2e3), ("output_impedance", 5e2)];
    assert_eq!(table.columns, ["quantity", "value"]);
    assert_eq!(table.rows.len(), expected.len());
    for (row, (quantity, value)) in table.rows.iter().zip(expected) {
        assert!(row[0] == TableCell::Text(quantity.into()) && DefaultSignals::holds(&row[1], value), "{row:?}");
    }
}

#[test]
fn pz_gives_its_roots_alone() {
    // one pole, at -1 / (500 Ohm · 1 nF)
    let table = DefaultSignals::run("pz", DefaultSignals::from_source_to_middle());
    assert_eq!(table.columns, ["kind", "real", "imag"]);
    assert_eq!(table.rows.len(), 1);
    assert!(table.rows[0][0] == TableCell::Text("pole".into()) && DefaultSignals::holds(&table.rows[0][1], -2e6), "{:?}", table.rows[0]);
}

#[test]
fn sp_gives_the_scattering_matrix_alone() {
    // `a` sees the two resistors in parallel, 500 ohms: (500 - 50) / (500 + 50)
    let ports = RequestOverrides { ports: Some(vec!["a".into()]), z0: Some(vec![50.0]), ..DefaultSignals::low_frequencies() };
    let table = DefaultSignals::run("sp", ports);
    assert_eq!(table.columns, ["freq", "mag(S11)", "phase(S11)"]);
    assert!(DefaultSignals::holds(&table.rows[0][1], 450.0 / 550.0), "{:?}", table.rows[0]);
}

#[test]
fn pss_gives_every_signal_of_the_top_an_array_of_carriers_whole() {
    // the period starts at 1 us, after `bus[1]` and `n` are written: no function of the analog side reads either
    let table = DefaultSignals::run("pss", RequestOverrides { period: Some(1e-6), tstab: Some(1e-6), ..RequestOverrides::default() });
    assert_eq!(table.columns, DefaultSignals::columns("time"));
    let (_, end) = DefaultSignals::bus_at_both_ends();
    assert!(table.rows.len() > 1, "{table:?}");
    for row in &table.rows {
        assert!(DefaultSignals::is_at_rest(row, 2.0, 4, &end), "{row:?}");
    }
}

#[test]
fn a_sweep_of_ac_runs_gives_the_phasors_of_the_nodes_at_every_point() {
    let design = DefaultSignals::new();
    let spec = design.request("ac", DefaultSignals::low_frequencies());
    let compiled = CompiledDesign::build(&design.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let axis = SweepAxis::Values { param: "r2.r".into(), values: vec![HostValue::Real(1e3), HostValue::Real(3e3)] };
    let table = Sweep { axes: vec![axis] }.run(&compiled, &spec, &BatchOptions::default(), &mut Unwatched).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.columns[1..], ["freq", "mag(Top.s)", "phase(Top.s)", "mag(Top.a)", "phase(Top.a)", "mag(Top.e)", "phase(Top.e)"]);
    // the divider gives 1/2, then 3/4, at each of the two frequencies
    assert_eq!(table.rows.len(), 4);
    for (row, middle) in table.rows.iter().zip([0.5, 0.5, 0.75, 0.75]) {
        assert!(DefaultSignals::holds(&row[4], middle), "{row:?}");
    }
}

#[test]
fn a_design_built_for_an_analysis_that_prints_no_signal_gives_them_to_the_next() {
    let design = DefaultSignals::new();
    let compiled = CompiledDesign::build(&design.project, &design.request("tf", DefaultSignals::from_source_to_middle()), &CompileCache::shared().settings())
        .unwrap_or_else(|f| panic!("{f}"));
    let mut session = compiled.session(&design.request("op", RequestOverrides::default())).unwrap_or_else(|f| panic!("{f}"));
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.len(), DefaultSignals::ALL.len(), "{table:?}");
    assert!(DefaultSignals::holds(&table.rows[2][1], 2.0), "the explicit node: {:?}", table.rows[2]);
}
