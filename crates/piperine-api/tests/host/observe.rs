//! What a sink sees of a transient: its rows, its progress, a cancel (T22).
//!
//! The circuit is a low pass of 1 kohm and 1 nF charging from 0 to 1 V, whose voltage at `t` is `1 - exp(-t / RC)`. What a
//! sink gets is compared with the table the session gives, and a run in pieces with the one that never stopped.

use piperine_api::{At, CancelToken, HostValue, Progress, Project, Record, RequestOverrides, RunSink, Session, SessionState, StopReason, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::{Ignore, Kept};

/// The devices of both circuits.
const DEVICES: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\n\
analog for Resistor { i(p, n) +> v(p, n) / r; }\n\
pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c >= 0.0; }\n\
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\n\
module Source(p: Electrical) { }\n\
analog for Source { v(p) +> 1.0; }\n\
module Jump(p: Electrical) { }\n\
analog for Jump { v(p) +> if now() < 500u { 0.0 } else { 1.0 }; }\n\
module Clock(out clk: Bit = false) {}\n\
digital for Clock { on clk.changed() { clk <- !clk after 130n; } }\n";

/// The low pass, held at 0 V at the start, beside a clock whose edges lie off the print grid.
const LOW_PASS: &str = "module Top() {\n signal vin: Electrical;\n signal vout: Electrical = 0.0;\n signal clk: Bit;\n\
 let v1 = Source(vin);\n let r1 = Resistor(vin, vout) { r: 1k };\n let c1 = Capacitor(vout, gnd) { c: 1n };\n let osc = Clock(clk);\n}\n";

/// A low pass of 1 ms behind a source that jumps at 0.5 ms and announces nothing.
const JUMP_SOURCE: &str = "module Top() {\n signal vin: Electrical;\n signal vout: Electrical;\n\
 let v1 = Jump(vin);\n let r1 = Resistor(vin, vout) { r: 1k };\n let c1 = Capacitor(vout, gnd) { c: 1u };\n}\n";

/// The time constant of `LOW_PASS`, seconds.
const TIME_CONSTANT: f64 = 1e-6;

/// The end of the runs of `LOW_PASS`, seconds.
const STOP: f64 = 5e-6;

/// The step of the print grid, seconds.
const PRINT_STEP: f64 = 1e-7;

/// A sink that keeps the rows and the progress it is given, and cancels a token at one step.
#[derive(Default)]
struct RowsAndProgress {
    rows: Vec<Vec<TableCell>>,
    progress: Vec<Progress>,
    /// The token, and the count of steps to cancel it at.
    cancel: Option<(CancelToken, u64)>,
}

impl RunSink for RowsAndProgress {
    fn record(&mut self, _: &Record) {}

    fn row(&mut self, row: &[TableCell]) {
        self.rows.push(row.to_vec());
    }

    fn progress(&mut self, progress: &Progress) {
        self.progress.push(*progress);
        if let Some((token, at)) = &self.cancel
            && progress.steps == *at
        {
            token.cancel();
        }
    }
}

/// The sessions of the tests, and what is read of their tables.
struct ObservedRun;

impl ObservedRun {
    /// A session over `top` with `overrides`, whose run `cancel` stops.
    fn open(top: &str, overrides: RequestOverrides, cancel: Option<CancelToken>) -> Session {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("observed.msl");
        std::fs::write(&file, format!("{DEVICES}{top}")).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), ..overrides };
        let mut spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        spec.options.cancel = cancel;
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The low pass to `stop`, on the print grid when `gridded`.
    fn low_pass(stop: f64, gridded: bool, cancel: Option<CancelToken>) -> Session {
        let print = ["vin", "vout", "i(r1)", "clk"].iter().map(|entry| entry.to_string()).collect();
        let overrides = RequestOverrides { stop: Some(stop), max_step: Some(1e-8), print_step: gridded.then_some(PRINT_STEP), print, ..RequestOverrides::default() };
        ObservedRun::open(LOW_PASS, overrides, cancel)
    }

    /// The real in `cell`.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// The time `session` is suspended at.
    fn time(session: &Session) -> f64 {
        match session.state() {
            SessionState::Suspended(at) => at.time,
            other => panic!("a suspended session, found {other:?}"),
        }
    }

    /// The table of a run of the low pass that nothing stops.
    fn whole(gridded: bool) -> Table {
        ObservedRun::low_pass(STOP, gridded, None).run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"))
    }
}

#[test]
fn the_sink_gets_the_rows_of_the_table() {
    // HIII-17 AC 62: on a grid and with every step printed, in one call and in three
    for gridded in [true, false] {
        for stops in [vec![], vec![1.25e-6, 3e-6]] {
            let mut session = ObservedRun::low_pass(STOP, gridded, None);
            let mut sink = RowsAndProgress::default();
            for stop in &stops {
                session.run_until(&[], Some(*stop), &mut sink).unwrap_or_else(|f| panic!("{f}"));
            }
            let table = session.run(&mut sink).unwrap_or_else(|f| panic!("{f}"));
            assert!(table.rows.len() > 50, "{} rows", table.rows.len());
            assert_eq!(sink.rows, table.rows, "gridded {gridded}, stops {stops:?}");
            assert_eq!(session.table().rows, table.rows);
        }
    }
}

#[test]
fn progress_counts_the_accepted_steps() {
    // HIII-17 AC 63: one report per accepted step, with its instant, the stop of the run and the count, across a pause too
    let mut session = ObservedRun::low_pass(STOP, true, None);
    let mut sink = RowsAndProgress::default();
    session.run_until(&[], Some(2e-6), &mut sink).unwrap_or_else(|f| panic!("{f}"));
    let paused = *sink.progress.last().expect("the run took steps");
    assert_eq!((paused.at.time, paused.stop), (ObservedRun::time(&session), STOP), "a pause does not move the stop of the run");
    session.run(&mut sink).unwrap_or_else(|f| panic!("{f}"));
    let counted: Vec<u64> = sink.progress.iter().map(|progress| progress.steps).collect();
    assert_eq!(counted, (1..=counted.len() as u64).collect::<Vec<_>>());
    let statistics = session.outcome().statistics.as_ref().expect("a transient has statistics");
    assert_eq!(counted.len() as u64, statistics.steps().accepted());
    assert!(sink.progress.windows(2).all(|pair| pair[0].at.time < pair[1].at.time), "the time rises from step to step");
    assert!(sink.progress.iter().all(|progress| progress.stop == STOP));
}

#[test]
fn a_cancelled_run_is_resumed() {
    // HIII-17 AC 64: a cancel suspends after the step it was seen in; once the token is reset the run gives the table of the
    // run nobody cancelled, to the bit
    let token = CancelToken::new();
    let mut session = ObservedRun::low_pass(STOP, true, Some(token.clone()));
    let mut sink = RowsAndProgress { cancel: Some((token.clone(), 40)), ..RowsAndProgress::default() };
    let stop = session.run_until(&[], Some(STOP), &mut sink).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(stop.reason, StopReason::Cancelled);
    let last = *sink.progress.last().expect("the run took steps");
    assert_eq!(stop.at.time, last.at.time, "the run is at the last step it reported");
    assert!(last.steps <= 41 && last.at.time < STOP, "{last:?}");

    token.reset();
    let table = session.run(&mut sink).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table, ObservedRun::whole(true));
    assert_eq!(sink.rows, table.rows, "no row is lost or given twice at the cancel");
}

#[test]
fn a_rejected_step_records_a_force_once() {
    // HIII-03, the edge of a rejected step: the source jumps 0.5 us before the force is due, so the step that ends on the
    // force is rejected and the force is due again in a smaller one
    let (at, level) = (5.005e-4, 0.25);
    let overrides = RequestOverrides { stop: Some(1e-3), print: vec!["vout".into()], ..RequestOverrides::default() };
    let mut session = ObservedRun::open(JUMP_SOURCE, overrides, None);
    session.forceable("vout").unwrap_or_else(|f| panic!("{f}"));
    session.force("vout", HostValue::Real(level), At::Time(at)).unwrap_or_else(|f| panic!("{f}"));
    let mut kept = Kept::default();
    let table = session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));

    let statistics = session.outcome().statistics.as_ref().expect("a transient has statistics");
    assert!(statistics.analog().steps_rejected > 0, "the jump rejects a step");
    let forces: Vec<&Record> = kept.0.iter().filter(|record| record.stream == "sim").collect();
    assert_eq!(forces.len(), 1, "{forces:?}");
    assert_eq!((forces[0].time.expect("a time") * 1e9).round() as i64, 500_500);
    let held = ObservedRun::real(&table.rows.last().expect("a row")[1]);
    ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("jump_source", "v(vout)", Coordinate::Time(1e-3)), level, held);
}

#[test]
fn a_continued_grid_repeats_no_row_and_misses_no_cell() {
    // HIII-11 AC 47: the first stop lies on the grid and the second between two of its multiples
    let mut session = ObservedRun::low_pass(1e-6, true, None);
    let mut sink = RowsAndProgress::default();
    session.run(&mut sink).unwrap_or_else(|f| panic!("{f}"));
    for stop in [2.25e-6, STOP] {
        session.continue_to(stop).unwrap_or_else(|f| panic!("{f}"));
        session.run(&mut sink).unwrap_or_else(|f| panic!("{f}"));
    }
    let table = session.table();
    assert_eq!(table.columns, ["time", "Top.vin", "Top.vout", "i(Top.r1)", "Top.clk"]);
    let times: Vec<f64> = table.rows.iter().map(|row| ObservedRun::real(&row[0])).collect();
    assert_eq!(times, (0..=50).map(|multiple| f64::from(multiple) * PRINT_STEP).collect::<Vec<_>>());
    assert_eq!(sink.rows, table.rows);
    for row in &table.rows {
        let [time, vin, vout, current] = [0, 1, 2, 3].map(|at| ObservedRun::real(&row[at]));
        let point = |quantity| Point::new("low_pass", quantity, Coordinate::Time(time));
        ToleranceContract::TRAN_VOLTAGE.assert(&point("v(vout)"), 1.0 - (-time / TIME_CONSTANT).exp(), vout);
        // the current is of the same steps as the two voltages, the first step after each stop included
        ToleranceContract::FUNCTION_GRID.assert(&point("i(r1)"), (vin - vout) / 1e3, current);
        // the clock changes at every multiple of 130 ns: true after an odd count of edges
        let edges = ((time * 1e9).round() as i64) / 130;
        assert_eq!(row[4], TableCell::Bool(edges % 2 == 1), "the clock at {time:e}");
    }
}
