//! The rows of a transient, made while the run goes:
//! a session's transient keeps no step and records the signals it prints, with the print grid
//! applied as the steps arrive. Each table is compared with what the run it replaces gave: the
//! table of a `Keep::Every` run (`Table::transient`), and that table on the grid
//! (`Table::on_grid`), by bits. The RC is the twin `tests/e2e/twins/tran_rc.msl`; the counter is
//! written by the test. Sessions build into a cache directory of this target.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_api::{HostValue, RecordField, Project, Failure, Record, RunSink, RequestOverrides, Session, Table, TableCell, Advanced};
use piperine_solver::prelude::{AnalysisContext, TransientAnalysisOptions};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// A twin of the examples run over a grid of rows.
struct GridRun;

impl GridRun {
    fn twin(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/twins").join(name)
    }

    fn tran(stop: f64, print: &[&str]) -> RequestOverrides {
        RequestOverrides { analysis: Some("transient".into()), stop: Some(stop), print: print.iter().map(|s| s.to_string()).collect(), ..RequestOverrides::default() }
    }

    fn session(path: &Path, overrides: RequestOverrides) -> Session {
        let project = Project::file(path).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The rows of the run of `overrides`.
    fn run(path: &Path, overrides: RequestOverrides) -> Table {
        GridRun::session(path, overrides).run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The table of the same run that keeps every accepted step: the solver's options as the session
    /// sets them, with `Keep::Every` (the default) and the window `from` if any.
    fn kept_every(path: &Path, overrides: RequestOverrides, stop: f64, from: Option<f64>) -> Table {
        let mut session = GridRun::session(path, overrides);
        let probes = session.probes().to_vec();
        let mut options = TransientAnalysisOptions::new(stop, stop / 1000.0);
        if let Some(from) = from {
            options = options.with_record_from(from);
        }
        let circuit = Advanced::circuit(&mut session).expect("a circuit before any run");
        let result = circuit.transient(options, AnalysisContext::default()).and_then(|mut t| t.solve()).unwrap_or_else(|e| panic!("{e}"));
        Table::transient(&probes, &result).unwrap_or_else(|f| panic!("{f}"))
    }
}

/// Two tables equal cell for cell.
struct TableEquality;

impl TableEquality {
    /// Two tables equal cell for cell, a real by its bits.
    fn assert_bit_equal(got: &Table, want: &Table, what: &str) {
        assert_eq!(got.columns, want.columns, "{what}");
        assert_eq!(got.rows.len(), want.rows.len(), "{what}: row count");
        for (n, (row, want)) in got.rows.iter().zip(&want.rows).enumerate() {
            assert_eq!(row.len(), want.len(), "{what}: row {n}");
            for (cell, want) in row.iter().zip(want) {
                match (cell, want) {
                    (TableCell::Real(a), TableCell::Real(b)) => assert_eq!(a.to_bits(), b.to_bits(), "{what}: row {n}: {a} against {b}"),
                    (a, b) => assert_eq!(a, b, "{what}: row {n}"),
                }
            }
        }
    }
}

#[test]
fn a_gridless_transient_equals_the_table_of_a_run_that_kept_every_step() {
    // LR-03 AC 1, 2 and LR-07 AC 1: no print grid, so one row per accepted step (and per step
    // from `from`), whose cells are the ones a run that kept every step reads
    let plain = GridRun::tran(10e-6, &["vin", "out", "i(v1)"]);
    let want = GridRun::kept_every(&GridRun::twin("tran_rc.msl"), plain.clone(), 10e-6, None);
    assert!(want.rows.len() > 10, "the run took {} steps", want.rows.len());
    TableEquality::assert_bit_equal(&GridRun::run(&GridRun::twin("tran_rc.msl"), plain), &want, "whole run");
    let from = RequestOverrides { from: Some(3e-6), ..GridRun::tran(10e-6, &["vin", "out", "i(v1)"]) };
    let want = GridRun::kept_every(&GridRun::twin("tran_rc.msl"), from.clone(), 10e-6, Some(3e-6));
    assert!(want.rows.len() > 5, "{} rows from 3 us", want.rows.len());
    TableEquality::assert_bit_equal(&GridRun::run(&GridRun::twin("tran_rc.msl"), from), &want, "from 3 us");
}

#[test]
fn the_gridded_tran_rc_is_bit_equal_to_on_grid() {
    // LR-06 AC 1: the rows of a run with `print_step` are the rows `Table::on_grid` makes of the
    // table of every step, by bits, for a grid that hits the steps and one that does not
    let all = GridRun::kept_every(&GridRun::twin("tran_rc.msl"), GridRun::tran(10e-6, &["vin", "out", "i(v1)"]), 10e-6, None);
    for step in [1e-6, 0.37e-6] {
        let want = all.on_grid(step, 0.0, 10e-6).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { print_step: Some(step), ..GridRun::tran(10e-6, &["vin", "out", "i(v1)"]) };
        TableEquality::assert_bit_equal(&GridRun::run(&GridRun::twin("tran_rc.msl"), overrides), &want, &format!("print_step {step:e}"));
    }
}

#[test]
fn a_gridded_run_with_from_starts_at_the_first_multiple_not_before_it() {
    // LR-05 AC 1: with `from` 2.5 us on a 1 us grid the first row is 3 us, interpolated from the
    // steps around it, and the rows are those `on_grid` makes of the whole run from `from`
    let all = GridRun::kept_every(&GridRun::twin("tran_rc.msl"), GridRun::tran(10e-6, &["out"]), 10e-6, None);
    let want = all.on_grid(1e-6, 2.5e-6, 10e-6).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { print_step: Some(1e-6), from: Some(2.5e-6), ..GridRun::tran(10e-6, &["out"]) };
    let got = GridRun::run(&GridRun::twin("tran_rc.msl"), overrides);
    assert_eq!(got.rows[0][0], TableCell::Real(3.0 * 1e-6), "the first row");
    assert_eq!(got.rows.len(), 8, "3 to 10 us");
    TableEquality::assert_bit_equal(&got, &want, "from 3 us on a 1 us grid");
}

/// An RC under a source and a 1 MHz clock that a counter counts: its rising edges are at
/// 0.5, 1.5, 2.5 us (the oscillator toggles every half period).
const COUNTER: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\npub module Osc(out clk: Bit = false) { f: f64 = 1M where f > 0.0; }\ndigital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }\npub module Counter(in clk: Bit, out q: Bit<u8> = 0) {}\ndigital for Counter { on clk.rise() { q <- q + 1; } }\n\nmodule Top() {\n    signal a: Electrical;\n    signal clk: Bit;\n    signal q: Bit<u8>;\n    let v1 = Vsource(a, gnd) { dc: 1.0 };\n    let r1 = Resistor(a, gnd) { r: 1k };\n    let osc = Osc { f: 1M }(clk);\n    let cnt = Counter(clk, q);\n}\n";

#[test]
fn a_counter_that_changes_between_analog_steps_is_exact_on_the_grid() {
    // LR-05 AC 4, LR-06 AC 3: the counter counts the rising edges at (n + 0.5) periods; a row at
    // `t` shows the edges at or before it, however far apart the analog steps are
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("counter.msl");
    std::fs::write(&file, COUNTER).expect("write");
    let period = 1e-6;
    let edges = |t: f64| (0..).map(|n| (n as f64 + 0.5) * period).take_while(|edge| *edge <= t).count() as i128;
    // a 0.505 us grid never lands on an edge before 3 us; its second row (0.505 us) lies just
    // after the first edge, between two analog steps (the solver takes steps of about 0.03 us
    // there and none at the edge), where a column sampled at the steps would still be 0
    let overrides = RequestOverrides { print_step: Some(0.505e-6), max_step: Some(1e-6), top: Some("Top".into()), ..GridRun::tran(3e-6, &["clk", "q"]) };
    let table = GridRun::run(&file, overrides);
    assert_eq!(table.rows.len(), 6, "the multiples of 0.505 us up to 3 us");
    for row in &table.rows {
        let TableCell::Real(t) = row[0] else { panic!("a time") };
        assert_eq!(row[2], TableCell::Integer(edges(t)), "q at {t:e} s");
    }
    assert_eq!(table.rows[1][2], TableCell::Integer(1), "the edge at 0.5 us is before the row at 0.505 us");
    assert_eq!(table.rows[5][2], TableCell::Integer(3), "three edges by 2.525 us");
}

#[test]
fn a_run_table_and_flags_give_equal_tables() {
    // LR-07 AC 2: `examples/rc`'s `step` (a `[run]` table with `print_step`) and the same run
    // given as flags on its bench are one table
    let rc = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rc");
    let project = Project::at(&rc).unwrap_or_else(|f| panic!("{f}"));
    let spec = project.request(Some("step"), &RequestOverrides::default()).unwrap_or_else(|f| panic!("{f}"));
    let from_table = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}")).run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let bench = rc.join("benches/step.msl");
    let flags = RequestOverrides { analysis: Some("transient".into()), stop: Some(5e-6), print_step: Some(1e-6), ..RequestOverrides::default() };
    let from_flags = GridRun::run(&bench, flags);
    assert_eq!(from_table.rows.len(), 6, "0 to 5 us on a 1 us grid");
    TableEquality::assert_bit_equal(&from_flags, &from_table, "flags against the table");
}

#[test]
fn a_printed_signal_with_no_value_fails_before_the_first_step() {
    // LR-03 AC 3: a column is resolved against the bound circuit before the solver is built, so
    // a signal the circuit has no value for is a failure naming it with no step taken. `print`
    // only resolves names the design has, and every such name has a value, so the case is made
    // with a probe of a node the circuit lacks, resolved the way the run resolves each of its
    // own (`Probe::column` on the session's circuit); the run's probes all resolve.
    let mut session = GridRun::session(&GridRun::twin("tran_rc.msl"), GridRun::tran(10e-6, &["vin", "out", "i(v1)"]));
    let probes = session.probes().to_vec();
    let circuit = Advanced::circuit(&mut session).expect("a circuit before any run");
    for probe in &probes {
        assert!(probe.column(circuit).is_ok(), "{}", probe.label());
    }
    let ghost = piperine_api::Probe::Node { path: "TranRc.ghost".into(), id: piperine_solver::prelude::NodeIdentifier::Anonymous(9999), minus: None };
    match ghost.column(circuit) {
        Err(Failure::Backend(message)) => assert!(message.contains("TranRc.ghost"), "{message}"),
        other => panic!("a failure naming `TranRc.ghost`, found {other:?}"),
    }
}

/// Every record of a run, in the order they were delivered.
struct SweptRecords(Vec<Record>);

impl RunSink for SweptRecords {
    /// Keeps a copy of `record`.
    fn record(&mut self, record: &Record) {
        self.0.push(record.clone());
    }
}

/// A divider whose monitor emits one record at every time point.
const SWEPT_MONITOR: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\nmodule Monitor(a: Electrical) {}\ndigital for Monitor { on settle() { emit(\"at\", v: v(a)); } }\n\nmodule Top() {\n    signal vin: Electrical;\n    signal a: Electrical;\n    let v1 = Vsource(vin, gnd) { dc: 1.0 };\n    let r1 = Resistor(vin, a) { r: 1k };\n    let r2 = Resistor(a, gnd) { r: 1k };\n    let mon = Monitor(a);\n}\n";

#[test]
fn core05_ac3_dc_sweep_runs_design_record_stream_deliver() {
    // CORE-05 AC 3: the records of each point of a `dc` sweep, in the order of the points, each with its point. The divider
    // halves `v1.dc`, so the three points at 0, 0.5 and 1 V put 0, 0.25 and 0.5 V on `a`
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("bench.msl");
    std::fs::write(&file, SWEPT_MONITOR).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { analysis: Some("dc".into()), sweep: Some("Top.v1.dc".into()), from: Some(0.0), to: Some(1.0), step: Some(0.5), top: Some("Top".into()), print: vec!["a".into()], ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let mut kept = SweptRecords(Vec::new());
    let table = session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.len(), 3);
    let records = kept.0;
    let found: Vec<(f64, f64)> = records
        .iter()
        .map(|record| match record.fields.as_slice() {
            [(name, RecordField::Real(v))] if name == "v" => (record.point.as_ref().expect("the point").value, *v),
            other => panic!("one real `v`, found {other:?}"),
        })
        .collect();
    assert_eq!(found.len(), 3, "one record per point: {found:?}");
    for ((point, v), wanted) in found.into_iter().zip([0.0, 0.25, 0.5]) {
        assert_eq!(point, 2.0 * wanted);
        assert!((v - wanted).abs() < 1e-9, "{v} at the point of {wanted}");
    }
}

/// A source, a load whose stream records a voltage over its limit, as the devices of `std::spice` do, and a guard that ends the
/// run once the voltage passes 2 V.
const SWEPT_LIMIT: &str = "module Vsource(p: Electrical, n: Electrical) { dc: f64 = 0.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\
module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; bv_max: f64 = 0.9; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\
digital for Resistor { on settle() { if v(p, n).abs() > bv_max { emit(\"resistor_over_voltage\", voltage: v(p, n), limit: bv_max); } } }\n\
module Guard(a: Electrical) {}\ndigital for Guard { on settle() { if v(a) > 2.2 { finish(); } } }\n\
module Top() { signal a: Electrical; let v1 = Vsource(a, gnd); let r1 = Resistor(a, gnd) { r: 1k }; let guard = Guard(a); }\n";

#[test]
fn a_record_of_a_dc_sweep_is_stamped_with_its_point() {
    // §19 rules 1 and 5: the sweep asks for 0, 0.5, .. 4 V. The load records at 1, 1.5, 2 and 2.5 V, each record with the point and
    // no time, and the guard's `finish` at 2.5 V ends the sweep there: six rows
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("bench.msl");
    std::fs::write(&file, SWEPT_LIMIT).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { analysis: Some("dc".into()), sweep: Some("Top.v1.dc".into()), from: Some(0.0), to: Some(4.0), step: Some(0.5), top: Some("Top".into()), print: vec!["a".into()], ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let mut kept = SweptRecords(Vec::new());
    let table = session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.len(), 6, "the sweep ends at the point of the `finish`");
    let records = kept.0.clone();
    let over: Vec<&Record> = records.iter().filter(|record| record.stream == "resistor_over_voltage").collect();
    let stamps: Vec<String> = over.iter().map(|record| record.stamp()).collect();
    assert_eq!(stamps, ["Top.v1.dc=1.000000e0", "Top.v1.dc=1.500000e0", "Top.v1.dc=2.000000e0", "Top.v1.dc=2.500000e0"]);
    for (record, value) in over.into_iter().zip([1.0, 1.5, 2.0, 2.5]) {
        assert_eq!((record.time, record.point.as_ref().map(|point| (&*point.name, point.value))), (None, Some(("Top.v1.dc", value))));
        let mut line = Vec::new();
        piperine_api::JsonRecord::write(record, &mut line).expect("a line");
        let line = String::from_utf8(line).expect("text");
        assert!(line.starts_with(&format!("{{\"point\":{{\"Top.v1.dc\":{value:?}}},\"microstep\":0,\"instance\":\"Top.r1\"")), "{line}");
    }
}

#[test]
fn every_row_late_in_a_run_shows_one_edge_more_than_the_row_before() {
    // a row at k * 100 ns from 1 s and the edge at its instant are one tick, though their two times in seconds differ
    let clock = "module Top() {\n    signal clk: Bit = false;\n    signal n: Bit<u32> = 0;\n}\ndigital for Top {\n    on at(1.0) { clk <- !clk; }\n    on clk.changed() { if now() >= 1.0 - 50n { clk <- !clk after 100n; n <- n + 1; } }\n}\n";
    let dir = tempfile::tempdir().expect("a directory");
    let (file, csv) = (dir.path().join("clock.msl"), dir.path().join("table.csv"));
    std::fs::write(&file, clock).expect("the design is written");
    let asked = RequestOverrides { top: Some("Top".into()), from: Some(1.0), print_step: Some(1e-7), ..GridRun::tran(1.0 + 1000e-7, &["n"]) };
    let counts = |table: &Table| table.rows.iter().map(|row| match row[1] { TableCell::Integer(n) => n, ref other => panic!("a count, not {other:?}") }).collect::<Vec<_>>();
    let shown = counts(&GridRun::run(&file, asked.clone()));
    let first = shown[0];
    assert_eq!(shown, (first..first + 1001).collect::<Vec<_>>());
    // the rows of a table file are the same ones
    let mut session = GridRun::session(&file, RequestOverrides { table_file: Some(csv.clone()), ..asked });
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let written = std::fs::read_to_string(&csv).expect("the table file");
    let filed = written.lines().skip(1).map(|line| line.rsplit(',').next().and_then(|cell| cell.parse::<f64>().ok()).expect("a count") as i128);
    assert_eq!(filed.collect::<Vec<_>>(), shown);
}

/// A delay that turns itself every half period or so into an RC, from `t0` on: past 2^50 fs the times the delays, the
/// filter and the crossings ask for are numbers whose counts in ticks can lie on a half.
const LATE_ANALOG: &str = "use std::spice::passive::{Capacitor, Inductor, Resistor};\nuse std::spice::source::{VoltageSource, sine};\nuse std::spice::diode::Diode;\nuse std::convert::A2D;\nmodule Top() { t0: f64 = 0.0; per: f64 = 1.7u; r: f64 = 1k; signal q: Bit = false; signal n: Bit<u32> = 0; signal o: Electrical; signal a: Electrical; signal hi: Bit; signal over: Tracked;\n let r1 = Resistor(o, a) { r: r }; let c1 = Capacitor(a, gnd) { c: 1n }; let cmp = A2D(a, hi) { vth: 2.0 }; }\nanalog for Top { v(o) +> transition(if q { 5.0 } else { 0.0 }, 0.0, 10n, 10n); potential(over) +> v(a) - 3.0; }\ndigital for Top { on at(t0) { q <- true; } on q.changed() { if now() >= t0 - 1n { q <- !q after if hi { per * 0.55 } else { per * 0.45 }; n <- n + 1; emit(\"q\", t: now(), a: v(a)); } }\n on hi.changed() { emit(\"hi\", t: now(), h: hi); } on cross(over) { emit(\"c\", t: now(), a: v(a)); } }\n";

#[test]
fn a_run_with_an_analog_device_past_2_to_the_50_ticks_keeps_every_bit() {
    // the steps of an analog run are differences of its times: how a time becomes a tick there is not to be refined.
    // The numbers are the ones of release 0.5.0
    let dir = tempfile::tempdir().expect("a directory");
    let file = dir.path().join("late.msl");
    std::fs::write(&file, LATE_ANALOG).expect("the design is written");
    let got = [2.0, 2.3, 4.50359].map(|start| {
        let params = vec![("t0".to_string(), HostValue::Real(start))];
        let table = GridRun::run(&file, RequestOverrides { top: Some("Top".into()), from: Some(start), params, ..GridRun::tran(start + 4e-5, &["a", "q", "n"]) });
        // an FNV-1a fold of the bits of every cell, row by row
        let bits = table.rows.iter().flatten().fold(0xcbf2_9ce4_8422_2325_u64, |fold, cell| {
            let word = match cell {
                TableCell::Real(value) => value.to_bits(),
                TableCell::Bool(value) => u64::from(*value),
                TableCell::Integer(value) => *value as u64,
                other => panic!("a real, a bool or a count, not {other:?}"),
            };
            (fold ^ word).wrapping_mul(0x0100_0000_01b3)
        });
        (table.rows.len(), bits)
    });
    assert_eq!(got, [(1361, 3_064_331_831_801_890_125), (1361, 17_317_111_288_302_201_103), (1361, 8_615_906_034_319_010_315)]);
}

/// A counter of the edges of a clock whose period is the step of the print grid: each row shows one edge more.
const COUNTED: &str = "module Top() {\n    t0: f64 = 1.0;\n    period: f64 = 1u;\n    signal n: Bit<u32> = 0;\n}\ndigital for Top {\n    on every(t0, period) { n <- n + 1; }\n}\n";

/// The counter of `COUNTED` started at `start` seconds with the period of the print step, over the rows from the
/// multiple `first` of the step to the multiple `last`.
struct CountedGrid {
    file: PathBuf,
    start: f64,
    step: f64,
    first: u64,
    last: u64,
}

impl CountedGrid {
    /// `rows` rows from the first multiple of `step` not before `from`.
    fn new(file: &Path, start: f64, step: f64, from: f64, rows: u64) -> CountedGrid {
        let first = CountedGrid::ticks(from).div_euclid(CountedGrid::ticks(step)) as u64 + u64::from(CountedGrid::ticks(from) % CountedGrid::ticks(step) != 0);
        CountedGrid { file: file.to_path_buf(), start, step, first, last: first + rows }
    }

    /// `seconds` in femtoseconds: every time of the table below is a whole number of them.
    fn ticks(seconds: f64) -> i64 {
        (seconds * 1e15).round() as i64
    }

    /// A stop half a step after the row `multiple`.
    fn stop_after(&self, multiple: u64) -> f64 {
        (multiple as f64 + 0.5) * self.step
    }

    fn overrides(&self, from: f64, stop: f64, print_step: Option<f64>) -> RequestOverrides {
        let params = vec![("t0".to_string(), HostValue::Real(self.start)), ("period".to_string(), HostValue::Real(self.step))];
        RequestOverrides { top: Some("Top".into()), from: Some(from), print_step, params, ..GridRun::tran(stop, &["n"]) }
    }

    /// The rows that do not show the count of the edges up to their instant, worked out in whole femtoseconds.
    fn wrong(&self, how: &str, from: f64, table: &Table) -> Option<String> {
        let (start, step) = (CountedGrid::ticks(self.start), CountedGrid::ticks(self.step));
        let want: Vec<(u64, i128)> = (self.first..=self.last)
            .map(|k| (k, if k as i64 * step >= start { i128::from((k as i64 * step - start) / step + 1) } else { 0 }))
            .collect();
        let got: Vec<(u64, i128)> = table.rows.iter().map(|row| match (&row[0], &row[1]) {
            (TableCell::Real(time), TableCell::Integer(n)) => ((time / self.step).round() as u64, *n),
            other => panic!("a time and a count, not {other:?}"),
        }).collect();
        let wrong = got.iter().zip(&want).filter(|(got, want)| got != want).count();
        (got != want).then(|| format!("{how}: start {} from {from} step {:e}: {} rows for {}, {wrong} wrong, first {:?}", self.start, self.step, got.len(), want.len(), got.iter().zip(&want).find(|(got, want)| got != want)))
    }

    /// The rows of the run in one go and continued at a third of the way.
    fn check(&self, from: f64, wrong: &mut Vec<String>) {
        let stop = self.stop_after(self.last);
        let one = GridRun::run(&self.file, self.overrides(from, stop, Some(self.step)));
        wrong.extend(self.wrong("one go", from, &one));
        let mut session = GridRun::session(&self.file, self.overrides(from, self.stop_after(self.first + (self.last - self.first) / 3), Some(self.step)));
        session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        session.continue_to(stop).unwrap_or_else(|f| panic!("{f}"));
        let continued = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        wrong.extend(self.wrong("continued", from, &continued));
    }
}

#[test]
fn each_row_shows_the_edges_up_to_its_instant_from_any_origin() {
    // a row time `k * step` and the edge `start + j * step` name one instant, however the two numbers were summed
    let dir = tempfile::tempdir().expect("a directory");
    let file = dir.path().join("counted.msl");
    std::fs::write(&file, COUNTED).expect("the design is written");
    let mut wrong = Vec::new();
    // 1000 rows of 10 ms from a clock that starts at its first period
    CountedGrid::new(&file, 1e-2, 1e-2, 0.0, 1000).check(0.0, &mut wrong);
    for origin in [0.0, 1.0, 4.0, 10.0, 64.0, 100.0, 1000.0] {
        for step in [1e-7, 1e-6, 3.3e-8, 1e-5, 1e-2] {
            CountedGrid::new(&file, origin, step, origin, 100).check(origin, &mut wrong);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_tick_as_long_as_the_step_puts_no_row_after_the_stop() {
    let dir = tempfile::tempdir().expect("a directory");
    let file = dir.path().join("counted.msl");
    std::fs::write(&file, COUNTED).expect("the design is written");
    let params = vec![("t0".to_string(), HostValue::Real(1e-6))];
    let asked = RequestOverrides { top: Some("Top".into()), print_step: Some(7e-7), resolution: Some(1e-6), params, ..GridRun::tran(2e-6, &["n"]) };
    let table = GridRun::run(&file, asked);
    let got: Vec<(f64, &TableCell)> = table.rows.iter().map(|row| match row[0] {
        TableCell::Real(time) => (time, &row[1]),
        ref other => panic!("a time, not {other:?}"),
    }).collect();
    assert_eq!(got, [(0.0, &TableCell::Integer(0)), (7e-7, &TableCell::Integer(0)), (2.0 * 7e-7, &TableCell::Integer(1))]);
}

/// A design whose one timer fires once, at `t0`.
const ONCE: &str = "module Top() {\n    t0: f64 = 1.0;\n    signal n: Bit<u32> = 0;\n}\ndigital for Top {\n    on at(t0) { n <- n + 1; }\n}\n";

/// The edges of `every(period, period)` counted up to a stop.
struct StoppedClock;

impl StoppedClock {
    /// The tick of 1 fs nearest the number `seconds`, a positive one under 2^60 fs, worked out in whole numbers from its
    /// bits.
    fn tick(seconds: f64) -> i128 {
        let bits = seconds.to_bits();
        let shift = 1075 - (bits >> 52) as u32;
        let mantissa = i128::from(bits & ((1_u64 << 52) - 1) | (1_u64 << 52)) * 1_000_000_000_000_000;
        (mantissa + (1_i128 << (shift - 1))) >> shift
    }

    /// The edges `t0 + k * period` due at a tick not after the one of `stop`.
    fn edges(t0: f64, period: f64, stop: f64) -> i128 {
        (0_u32..).take_while(|k| StoppedClock::tick(t0 + f64::from(*k) * period) <= StoppedClock::tick(stop)).count() as i128
    }

    /// The counting design asked to run to `stop`, its edges at `t0 + k * period`, a print row every `step`.
    fn asked(t0: f64, period: f64, stop: f64, step: Option<f64>) -> RequestOverrides {
        let params = vec![("t0".to_string(), HostValue::Real(t0)), ("period".to_string(), HostValue::Real(period))];
        RequestOverrides { top: Some("Top".into()), print_step: step, params, ..GridRun::tran(stop, &["n"]) }
    }

    /// The count the last row of `table` shows.
    fn counted(table: &Table) -> i128 {
        match table.rows.iter().last().map(|row| row[1].clone()) {
            Some(TableCell::Integer(n)) => n,
            other => panic!("a count, not {other:?}"),
        }
    }
}

#[test]
fn the_edges_due_at_a_round_stop_are_run_in_one_go_and_continued() {
    // `at(x)` is due at the tick nearest `x` (§15 T2), whatever the time it was armed at: an edge whose sum is a unit in
    // the last place off a round stop runs there when its tick is the stop's, and only then
    let dir = tempfile::tempdir().expect("a directory");
    let file = dir.path().join("counted.msl");
    std::fs::write(&file, COUNTED).expect("the design is written");
    let stops = [3.0, 10.5, 19.87, 20.0, 50.2, 135.9, 408.3];
    let mut wrong = Vec::new();
    for (t0, period) in [(0.1, 0.1), (0.9, 0.9), (0.37, 0.13), (3.3, 2.7), (0.7, 19.17), (9.1, 41.1)] {
        let mut session = GridRun::session(&file, StoppedClock::asked(t0, period, stops[0], None));
        for (run, stop) in stops.into_iter().enumerate() {
            let want = StoppedClock::edges(t0, period, stop);
            if run > 0 {
                session.continue_to(stop).unwrap_or_else(|f| panic!("{f}"));
            }
            let continued = StoppedClock::counted(&session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}")));
            let one = StoppedClock::counted(&GridRun::run(&file, StoppedClock::asked(t0, period, stop, None)));
            if (one, continued) != (want, want) {
                wrong.push(format!("every({t0}, {period}) to {stop}: {want} edges, {one} in one go, {continued} continued"));
            }
        }
    }
    // `at(x)` with the stop at `x`: one firing, at times where the quotient `x / 1e-15` rounded to a number names the
    // tick beside the one nearest `x`
    let once = dir.path().join("once.msl");
    std::fs::write(&once, ONCE).expect("the design is written");
    for x in [2.9999999999999996, 4.50359, 9.007199254740993, 10.123456789, 19.87, 33.333, 50.2, 77.7, 135.9, 408.3] {
        let asked = RequestOverrides { top: Some("Top".into()), params: vec![("t0".to_string(), HostValue::Real(x))], ..GridRun::tran(x, &["n"]) };
        let fired = StoppedClock::counted(&GridRun::run(&once, asked));
        if fired != 1 {
            wrong.push(format!("at({x}) to {x}: {fired} firings"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // a row the first table of a continued run holds is the same in the second: what is told is not rewritten
    let mut session = GridRun::session(&file, StoppedClock::asked(0.1, 0.1, 10.5, Some(0.25)));
    let first = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    session.continue_to(20.0).unwrap_or_else(|f| panic!("{f}"));
    let second = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert!(second.rows.len() > first.rows.len());
    for (row, (told, kept)) in first.rows.iter().zip(second.rows.iter()).enumerate() {
        assert_eq!(told, kept, "row {row}");
    }
}
