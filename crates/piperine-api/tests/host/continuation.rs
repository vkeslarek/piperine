//! A transient continued to a later stop, against the run in one go and closed forms.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_api::{At, Failure, HostValue, Progress, Project, Record, RequestOverrides, RunSink, Session, SessionState, StopReason, Table, TableCell, Wait};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Kept;

/// The clock of Appendix D.2 with a jitter, so that a continuation that lost its generator would move an edge; each change
/// of `clk` is one `edge` record.
const CLOCK: &str = "module ClockGen(out clk: Bit = false) {\n    period: f64 where period > 0.0;\n    jitter: f64 = 0.0 where jitter < period / 10.0;\n    seed: u64 = 1;\n    signal rng: Bit<u64> = seed;\n}\ndigital for ClockGen {\n    on clk.changed() {\n        let (j, next) = normal(rng, 0.0, jitter);\n        rng <- next;\n        clk <- !clk after period / 2.0 + j;\n        emit(\"edge\", level: clk);\n    }\n}\nmodule Top() {\n    signal clk: Bit;\n    let source = ClockGen(clk) { period: 300n, jitter: 10n };\n}\n";

/// A flag the settle phase raises once the host armed it, beside 1 us of RC: a commit of `on settle()` waits for the next time
/// point.
const SETTLED: &str = "pub module Source(p: Electrical, n: Electrical) {}\nanalog for Source { v(p, n) +> 1.0; }\npub module Resistor(p: Electrical, n: Electrical) { r: f64 = 1k where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 = 1n; }\nanalog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\nmodule Top(in armed: Bit = false) {\n    signal late: Bit = false;\n    signal a: Electrical;\n    signal r#out: Electrical;\n    let v1 = Source(a, gnd);\n    let r1 = Resistor(a, r#out);\n    let c1 = Capacitor(r#out, gnd);\n}\ndigital for Top { on settle() { if armed && !late { late <- true; } } }\n";

/// The time of each accepted step of a call.
#[derive(Default)]
struct Steps(Vec<f64>);

impl RunSink for Steps {
    fn progress(&mut self, progress: &Progress) {
        self.0.push(progress.at.time);
    }
}

/// The sessions of these tests.
struct Continued;

impl Continued {
    /// A session of the transient `overrides` ask of the design in `file`.
    fn session(file: &Path, overrides: RequestOverrides) -> Session {
        let project = Project::file(file).unwrap_or_else(|failure| panic!("{failure}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}"))
    }

    /// A session of the transient `overrides` ask of `design`.
    fn of(design: &str, overrides: RequestOverrides) -> Session {
        let dir = tempfile::tempdir().expect("a directory");
        let file = dir.path().join("design.msl");
        std::fs::write(&file, design).expect("the design is written");
        Continued::session(&file, overrides)
    }

    /// The clock to `stop`, printed every 50 ns.
    fn clock(stop: f64) -> Session {
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(stop), print_step: Some(5e-8), print: vec!["clk".into()], ..RequestOverrides::default() };
        Continued::of(CLOCK, overrides)
    }

    /// The twin `tran_rc.msl`.
    fn rc_file() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/twins/tran_rc.msl")
    }

    /// The twin `tran_rc` to `stop` with the request's `max_step` and `print_step`.
    fn rc(stop: f64, max_step: Option<f64>, print_step: Option<f64>, print: &[&str]) -> Session {
        let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(stop), max_step, print_step, print: print.iter().map(|path| path.to_string()).collect(), ..RequestOverrides::default() };
        Continued::session(&Continued::rc_file(), overrides)
    }

    /// The run of `session` to its stop, its records added to `records`.
    fn run(session: &mut Session, records: &mut Kept) -> Table {
        session.run(records).unwrap_or_else(|failure| panic!("{failure}"))
    }

    /// The real number of `cell`.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real number, found {other:?}"),
        }
    }

    /// The time of each row of `table`.
    fn times(table: &Table) -> Vec<f64> {
        table.rows.iter().map(|row| Continued::real(&row[0])).collect()
    }

    /// `seconds` as a count of ticks of the default resolution, 1 fs.
    fn ticks(seconds: f64) -> i64 {
        (seconds / 1e-15).round() as i64
    }
}

#[test]
fn a_continued_clock_has_the_edges_of_one_run() {
    // HIII-10 AC 38, 39 and HIII-11 AC 45, 47: the discrete values and the records of a clock run to 1 us and continued to
    // 3 us are exactly those of one run to 3 us; the rows stay on one grid with none repeated
    let mut whole_records = Kept::default();
    let whole = Continued::run(&mut Continued::clock(3e-6), &mut whole_records);

    let mut session = Continued::clock(1e-6);
    let mut records = Kept::default();
    let first = Continued::run(&mut session, &mut records);
    let edges_at_first_stop = records.0.len();
    session.continue_to(3e-6).unwrap_or_else(|failure| panic!("{failure}"));
    let continued = Continued::run(&mut session, &mut records);

    let edges = |kept: &[Record]| kept.iter().filter(|record| record.stream == "edge").cloned().collect::<Vec<_>>();
    // a half period is 150 ns within 10 ns of jitter a sigma: well over a dozen changes by 3 us, some before 1 us
    assert!(edges_at_first_stop > 3 && records.0.len() > edges_at_first_stop + 6, "{} then {} records", edges_at_first_stop, records.0.len());
    assert_eq!(edges(&records.0), edges(&whole_records.0));
    assert_eq!(continued, whole);
    assert!(continued.rows.iter().take(first.rows.len()).eq(&first.rows), "the rows of the first part are kept as they were");
    assert!(matches!(session.state(), SessionState::Finished(at) if Continued::ticks(at.time) == Continued::ticks(3e-6)), "{:?}", session.state());
}

#[test]
fn a_settle_commit_of_the_old_stop_lands_at_the_first_point_after_it() {
    // HIII-10 AC 41 (§15 S6): the host arms the flag at the old stop, 1 us, so the settle phase of that very point commits
    // `late`. It is not there at the stop; continued, it changes at microstep 0 of the first step the run accepts
    let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(1e-6), max_step: Some(1e-8), print: vec!["out".into()], ..RequestOverrides::default() };
    let mut session = Continued::of(SETTLED, overrides);
    session.drive("armed", HostValue::Bool(true), At::Time(1e-6)).unwrap_or_else(|failure| panic!("{failure}"));
    let late = |session: &Session| session.read("late").unwrap_or_else(|failure| panic!("{failure}"));
    session.run_until(&[], Some(1e-6), &mut Steps::default()).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(late(&session), TableCell::Bool(false), "the commit is of the next time point");
    session.continue_to(2e-6).unwrap_or_else(|failure| panic!("{failure}"));
    let mut steps = Steps::default();
    let stop = session.run_until(&[Wait::Rise("late".into())], None, &mut steps).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!((stop.reason, stop.at.microstep), (StopReason::Wait { index: 0, record: None }, 0));
    assert!(stop.at.time > 1e-6 && stop.at.time <= 1.01e-6 + 1e-15, "{:e} s is within one largest step of the old stop", stop.at.time);
    assert!(steps.0.iter().all(|time| *time >= stop.at.time), "no step was accepted between the two: {:?}", steps.0);
    assert_eq!(late(&session), TableCell::Bool(true));
}

#[test]
fn a_continued_rc_is_the_run_in_one_go() {
    // HIII-11 AC 45 and 47: `tran_rc` to 8 us and continued to 16 us against one run to 16 us in which a set of the value
    // the source already has makes 8 us a time point, and against 1 - exp(-t/RC). Times are exact, values TRAN_VOLTAGE
    let tau = 1000.0 * 1.5915494309189535e-9;
    let (first_stop, stop, step) = (8e-6, 16e-6, 2e-7);
    let print = ["out", "i(v1)"];

    let mut whole_session = Continued::rc(stop, Some(tau / 100.0), Some(step), &print);
    whole_session.set("v1.dc", HostValue::Real(1.0), At::Time(first_stop)).unwrap_or_else(|failure| panic!("{failure}"));
    let whole = Continued::run(&mut whole_session, &mut Kept::default());

    let mut session = Continued::rc(first_stop, Some(tau / 100.0), Some(step), &print);
    let mut records = Kept::default();
    Continued::run(&mut session, &mut records);
    session.continue_to(stop).unwrap_or_else(|failure| panic!("{failure}"));
    let continued = Continued::run(&mut session, &mut records);

    assert_eq!(continued.columns, whole.columns);
    assert_eq!(whole.rows.len(), 81, "one row each 200 ns from 0 to 16 us");
    assert_eq!(Continued::times(&continued), Continued::times(&whole), "one grid, no row repeated or absent");
    for (row, whole_row) in continued.rows.iter().zip(&whole.rows) {
        let time = Continued::real(&row[0]);
        for column in 1..continued.columns.len() {
            let at = Point::new("tran_rc continued", &continued.columns[column], Coordinate::Time(time));
            ToleranceContract::TRAN_VOLTAGE.assert(&at, Continued::real(&whole_row[column]), Continued::real(&row[column]));
        }
        let at = Point::new("tran_rc continued", "v(out) against 1 - exp(-t/RC)", Coordinate::Time(time));
        ToleranceContract::TRAN_VOLTAGE.assert(&at, 1.0 - (-time / tau).exp(), Continued::real(&row[1]));
    }
}

#[test]
fn the_step_budget_is_of_each_stretch_of_a_continued_run() {
    // §16.4 rule 1: a stretch of 2 us is 25 steps of at most 80 ns, so a hundred of them pass a budget of 1000 steps
    let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(2e-6), max_step: Some(8e-8), max_steps: Some(1000), ..RequestOverrides::default() };
    let mut session = Continued::session(&Continued::rc_file(), overrides);
    let mut records = Kept::default();
    Continued::run(&mut session, &mut records);
    for stretch in 2..=100 {
        session.continue_to(f64::from(stretch) * 2e-6).unwrap_or_else(|failure| panic!("{failure}"));
        Continued::run(&mut session, &mut records);
    }
    // one stretch of 100 us needs more than the budget, and the failure is of that stretch
    session.continue_to(300e-6).unwrap_or_else(|failure| panic!("{failure}"));
    let failure = session.run(&mut records).expect_err("the stretch is past its budget").to_string();
    assert!(failure.contains("exceeded the 1000 step budget") && failure.contains("% of this stretch, from t = 200 us to 300 us"), "{failure}");
    assert!(failure.contains("accepted 1000, rejected 0"), "{failure}");
}

#[test]
fn the_default_step_follows_the_new_stop() {
    // HIII-11 AC 46: no `max_step` is given, so the largest step is 1.6 us / 100 up to 16 us and 1.6 ms / 100 after it. The
    // circuit has settled by 16 us (ten time constants), so the steps of the continuation grow to the new bound
    let (first_stop, stop) = (16e-6, 1.6e-3);
    let mut session = Continued::rc(first_stop, None, None, &["out"]);
    let mut records = Kept::default();
    Continued::run(&mut session, &mut records);
    session.continue_to(stop).unwrap_or_else(|failure| panic!("{failure}"));
    let table = Continued::run(&mut session, &mut records);

    // the times are on the grid of 1 fs, so the steps are compared as counts of ticks
    let ticks: Vec<i64> = table.rows.iter().map(|row| Continued::ticks(Continued::real(&row[0]))).collect();
    let largest = |from: i64, to: i64| ticks.windows(2).filter(|pair| pair[0] >= from && pair[1] <= to).map(|pair| pair[1] - pair[0]).max().expect("a step in the span");
    let (old_end, new_end) = (Continued::ticks(first_stop), Continued::ticks(stop));
    assert!(ticks.contains(&old_end), "the first stop is a row");
    assert_eq!(ticks.last(), Some(&new_end));
    assert!(largest(0, old_end) <= Continued::ticks(first_stop / 100.0), "before the first stop: {} ticks", largest(0, old_end));
    assert!(largest(old_end, new_end) > Continued::ticks(first_stop / 100.0), "the old bound still holds after it: {} ticks", largest(old_end, new_end));
    assert!(largest(old_end, new_end) <= Continued::ticks(stop / 100.0), "over the new bound: {} ticks", largest(old_end, new_end));
}

/// An RC under a pulse train whose corners fall on half seconds: 1 us of rise and fall, a period of 2 s, seven pulses.
const PULSED: &str = "use std::spice::source::VoltageSource;\nuse std::spice::source::waveform::pulse;\nuse std::spice::passive::{Capacitor, Resistor};\nmodule Top() {\n    signal a: Electrical;\n    signal r#out: Electrical;\n    let v1 = VoltageSource(a, gnd) { waveform: pulse { v1: 0.0, v2: 1.0, td: 0.5, tr: 1u, tf: 1u, pw: Some(1.0), per: Some(2.0), np: Some(7) } };\n    let r1 = Resistor(a, r#out) { r: 1k };\n    let c1 = Capacitor(r#out, gnd) { c: 1u };\n}\n";

impl Continued {
    /// The pulsed RC to `stop`, printed every `print_step` when one is given.
    fn pulsed(stop: f64, print_step: Option<f64>) -> Session {
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(stop), print_step, print: vec!["out".into()], ..RequestOverrides::default() };
        Continued::of(PULSED, overrides)
    }

    /// Runs `session` to its stop, then moves the stop to each of `stops` and runs there: each call ends at its stop, and
    /// without a print grid (`exact`) its last row is at that stop, bit for bit.
    fn chain(session: &mut Session, stops: impl IntoIterator<Item = f64>, exact: bool) {
        for stop in stops {
            session.continue_to(stop).unwrap_or_else(|failure| panic!("{failure}"));
            let ended = session.run_until(&[], None, &mut Steps::default()).unwrap_or_else(|failure| panic!("to {stop:?}: {failure}"));
            assert_eq!(ended.reason, StopReason::StopTime, "to {stop:?}");
            if exact {
                let last = session.table().rows.iter().last().map(|row| Continued::real(&row[0]));
                assert_eq!(last, Some(stop));
            }
        }
    }

    /// `count` stops `stretch` apart after `from`, each the sum of the one before and the stretch, as a live host adds them.
    fn stops_apart(from: f64, stretch: f64, count: usize) -> impl Iterator<Item = f64> {
        (0..count).scan(from, move |until, _| {
            *until += stretch;
            Some(*until)
        })
    }
}

#[test]
fn a_long_chain_of_stops_reaches_each_one() {
    // HIII-10: a live host runs a stretch and moves the stop on, for ever. Past 2^52 ticks (about 4.5 s) a time is no longer
    // the seconds of its tick, and the last step of a stretch is still at its stop: with sums off any round number, on the
    // edges and the corners of the source, on a print grid, and hours on
    for print_step in [None, Some(3.1e-3)] {
        let exact = print_step.is_none();
        let mut session = Continued::pulsed(9.0, print_step);
        session.run_until(&[], None, &mut Steps::default()).unwrap_or_else(|failure| panic!("{failure}"));
        Continued::chain(&mut session, Continued::stops_apart(9.0, 7.0000000000013e-3, 150), exact);
        // the source rises at 0.5 s of each period of 2 s and falls at 1.5 s: stops on the corners and between them
        Continued::chain(&mut session, [10.5, 10.500001, 11.5, 11.500000999999999, 12.5], exact);
        // a stop that adds less than a tick is no later stop; the next number of seconds, two ticks on, is one
        let last = 12.5_f64;
        let refused = session.continue_to(last + 1e-16);
        assert!(matches!(refused, Err(Failure::Host { code: "E0806", .. })), "{refused:?}");
        Continued::chain(&mut session, [last.next_up()], exact);
        if exact {
            Continued::chain(&mut session, Continued::stops_apart(3600.1, 1.3e-4, 50), exact);
        }
        let times = Continued::times(session.table());
        assert!(times.is_sorted_by(|one, next| one < next), "each row is after the one before it");
    }
}
