//! One operating point as one instant (Part V §15, §16, §16.1): the state a small-signal analysis linearizes, the microsteps
//! its records are stamped with, and a `finish` in it.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, ApiRecordField, Record, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// A current source of `level` with a unit stimulus into a conductance `g`, which the settle phase sets to 2 S. The noise
/// source is 4 A^2/Hz.
const CONDUCTANCE: &str = "module Source(p: Electrical) { level: f64 = 1.0; }\n\
    analog for Source { i(p, gnd) +> -(level + ac_stim(1.0, 0.0)); }\n\
    module Top() { signal g: Bit<f64> = 1.0; signal a: Electrical; let s = Source(a); }\n\
    analog for Top { i(a, gnd) +> g * v(a) + noise(4.0); }\n\
    digital for Top { on settle() { g <- 2.0; } }\n";

/// One analysis of a source whose top is `Top`.
struct PointRun {
    /// What the run printed.
    table: Table,
    /// The records it delivered.
    records: Vec<Record>,
    /// The names of the summary lines of a noise run.
    summary: Vec<String>,
}

impl PointRun {
    /// Runs `source` as `overrides` ask.
    fn of(source: &str, overrides: RequestOverrides) -> PointRun {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("point.msl");
        std::fs::write(&file, source).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), ..overrides };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        let kept = Rc::new(RefCell::new(Kept::default()));
        let table = session.run(kept.clone()).unwrap_or_else(|f| panic!("{f}"));
        let records = kept.borrow().0.clone();
        let summary = session.noise_report().map(|report| Table::summary(report).into_iter().map(|(name, _)| name).collect()).unwrap_or_default();
        PointRun { table, records, summary }
    }

    /// `analysis` over the two frequencies 1 and 10 Hz, with the node `a` printed or, for `noise`, as the output.
    fn frequencies(analysis: &str) -> RequestOverrides {
        let print = if analysis == "ac" { vec!["a".to_string()] } else { Vec::new() };
        let output = (analysis == "noise").then(|| "a".to_string());
        RequestOverrides { analysis: Some(analysis.into()), from: Some(1.0), to: Some(10.0), points: Some(2), print, output, ..RequestOverrides::default() }
    }

    /// An operating point that prints `signals`.
    fn op(signals: &[&str]) -> RequestOverrides {
        RequestOverrides { analysis: Some("op".into()), print: signals.iter().map(|signal| signal.to_string()).collect(), ..RequestOverrides::default() }
    }

    /// The reals of column `column` of the table.
    fn column(&self, column: usize) -> Vec<f64> {
        let real = |row: &Vec<TableCell>| match &row[column] {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        };
        self.table.rows.iter().map(real).collect()
    }

    /// The microstep and the one field's name of each record of stream `s`.
    fn stamps(&self) -> Vec<(u32, &str)> {
        self.records.iter().filter(|record| record.stream == "s").map(|record| (record.microstep, record.fields[0].0.as_str())).collect()
    }
}

#[test]
fn a_small_signal_sweep_does_not_read_a_settle_commit() {
    // §16.1 rule 4: the sweep linearizes with the discrete state of the fixed point, where `g` is 1. The settle commit of 2.0
    // belongs to a next time point (§15 S6, §16 O4) and there is none: |v(a)| is 1 / 1, the output density sqrt(4) / 1
    // and the gain 1 / 1, not half of each
    let ac = PointRun::of(CONDUCTANCE, PointRun::frequencies("ac"));
    for magnitude in ac.column(1) {
        assert!((magnitude - 1.0).abs() <= 1e-9, "{:?}", ac.table);
    }
    let noise = PointRun::of(CONDUCTANCE, PointRun::frequencies("noise"));
    for density in noise.column(1) {
        assert!((density - 2.0).abs() <= 1e-9, "{:?}", noise.table);
    }
    let transfer = RequestOverrides { analysis: Some("tf".into()), input: Some("s".into()), output: Some("a".into()), ..RequestOverrides::default() };
    let gain = PointRun::of(CONDUCTANCE, transfer);
    assert_eq!(gain.table.rows[0][0], TableCell::Text("gain".into()));
    assert!((gain.column(1)[0].abs() - 1.0).abs() <= 1e-9, "{:?}", gain.table);
}

#[test]
fn a_settle_commit_of_a_sweep_point_is_read_by_the_next() {
    // §15 S6: the next sweep point lands the commit before its solve. `a` is level / g: 1/1, then 2/2 and 3/2
    let sweep = RequestOverrides {
        analysis: Some("dc".into()),
        sweep: Some("s.level".into()),
        from: Some(1.0),
        to: Some(3.0),
        step: Some(1.0),
        print: vec!["a".into()],
        ..RequestOverrides::default()
    };
    let run = PointRun::of(CONDUCTANCE, sweep);
    let got = run.column(1);
    assert_eq!(got.len(), 3, "{:?}", run.table);
    for (value, wanted) in got.iter().zip([1.0, 1.0, 1.5]) {
        assert!((value - wanted).abs() <= 1e-6, "{:?}", run.table);
    }
}

#[test]
fn a_settle_record_of_an_operating_point_carries_its_last_microstep() {
    // §19 rules 1 and 8: `k` changes in microstep 1, the last of the instant, so the record of the settle phase is stamped 1 too
    let digital = "module Top() { signal k: Bit = false; }\n\
        digital for Top { on init() { k <- true; } on k.rise() { emit(\"s\", a: 1u8); } on settle() { emit(\"s\", b: 2u8); } }\n";
    assert_eq!(PointRun::of(digital, PointRun::op(&["k"])).stamps(), [(1, "a"), (1, "b")]);
}

#[test]
fn the_rounds_of_an_operating_point_number_their_microsteps_in_one_sequence() {
    // §16 O2: `lvl` changes in microstep 1 and causes round 2, whose solution crosses 0.5: the crossing fires at microstep 2, and
    // the settle phase follows it there. Without the crossing round 2 pends nothing, so the last microstep stays 1
    let source = |reaction: &str| {
        format!(
            "module Top() {{ signal lvl: Bit<f64> = 0.0; signal n: Electrical; signal over: Tracked; }}\n\
             analog for Top {{ v(n, gnd) +> lvl; potential(over) +> v(n) - 0.5; }}\n\
             digital for Top {{ on init() {{ lvl <- 1.0; }} {reaction} on settle() {{ emit(\"s\", b: 2u8); }} }}\n"
        )
    };
    let crossed = PointRun::of(&source("on cross(over) { emit(\"s\", a: 1u8); }"), PointRun::op(&["n"]));
    assert_eq!(crossed.stamps(), [(2, "a"), (2, "b")], "{:?}", crossed.records);
    let quiet = PointRun::of(&source(""), PointRun::op(&["n"]));
    assert_eq!(quiet.stamps(), [(1, "b")], "{:?}", quiet.records);
}

#[test]
fn a_finish_in_an_operating_point_lets_the_point_complete() {
    // §19 rule 5 and its Resolution: the time point completes, so the equilibrium is solved again with `lvl` at 1 (§16 step 4)
    // before the settle phase reads it and the point is printed
    let source = "module Top() { signal lvl: Bit<f64> = 0.0; signal n: Electrical; }\n\
        analog for Top { v(n, gnd) +> lvl; }\n\
        digital for Top { on init() { lvl <- 1.0; finish(failed: false, msg: \"done\"); } on settle() { emit(\"s\", v: v(n)); } }\n";
    let run = PointRun::of(source, PointRun::op(&["n"]));
    let settled: Vec<&ApiRecordField> = run.records.iter().filter(|record| record.stream == "s").map(|record| &record.fields[0].1).collect();
    let [ApiRecordField::Real(read)] = settled.as_slice() else { panic!("one record of `s`: {:?}", run.records) };
    assert!((read - 1.0).abs() <= 1e-9, "{:?}", run.records);
    assert!((run.column(1)[0] - 1.0).abs() <= 1e-9, "{:?}", run.table);
}

#[test]
fn a_finish_in_an_operating_point_performs_no_sweep() {
    // §19 rule 5, Resolution: in the operating point of a small-signal analysis no sweep is performed: a table with its columns
    // and no row, and no band total. The record of the `finish` is delivered
    let source = CONDUCTANCE.replace("on settle() { g <- 2.0; }", "on init() { finish(failed: false, msg: \"done\"); }");
    for (analysis, columns) in [("ac", vec!["freq", "mag(a)", "phase(a)"]), ("noise", vec!["freq", "onoise"])] {
        let run = PointRun::of(&source, PointRun::frequencies(analysis));
        assert_eq!(run.table.columns, columns, "{analysis}");
        assert!(run.table.rows.is_empty(), "{analysis}: {:?}", run.table);
        assert!(run.summary.is_empty(), "{analysis}: {:?}", run.summary);
        assert_eq!(run.records.iter().filter(|record| record.stream == "sim").count(), 1, "{analysis}: {:?}", run.records);
    }
}
