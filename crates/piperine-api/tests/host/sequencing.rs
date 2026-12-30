//! A session run in pieces: the waits and the stops that end a call, what a pause and a continuation keep, the states of a
//! session and the calls each one takes, and the run bound for a host that stops it.
#![cfg(unix)]

use std::path::PathBuf;

use piperine_api::fusion::FusionOff;
use piperine_api::{
    At, CancelToken, CsvTable, Failure, HostValue, NodeSource, Progress, Project, Record, RecordField, RequestAnalysis, RequestOverrides, RunSink, RunSpec, Session, SessionState, Stop, StopReason, Table, TableCell,
    Verdict, Wait,
};
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::{Ignore, Kept};

/// A counter of a 100 ns clock that writes a record at each rise, a reaction on a port the host drives, and a filter of 1 us
/// behind a source that an equilibrium solve reads as 0 V.
const MIXED: &str = "\
module Osc(out clk: Bit = false) { f: f64 = 10M where f > 0.0; }
digital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }
module Counter(in clk: Bit, in enable: Bit, out count: Bit<u8> = 0) {}
digital for Counter { on clk.rise() { if enable { count <- count + 1; } emit(\"edge\", count: count, still: is_static()); } }
module Listener(in level: Bit<u8>) {}
digital for Listener { on level.changed() { emit(\"heard\", level: level); } }
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> (if is_static() { 0.0 } else { dc }) + ac_stim(1.0); }
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c > 0.0; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
module Top(in level: Bit<u8> = 0) {
    signal clk: Bit;
    signal enable: Bit = true;
    signal count: Bit<u8>;
    signal a: Electrical;
    signal r#out: Electrical;
    let osc = Osc(clk);
    let ctr = Counter(clk, enable, count);
    let ear = Listener(level);
    let v1 = Vsource(a, gnd);
    let r1 = Resistor(a, r#out) { r: 1k };
    let c1 = Capacitor(r#out, gnd) { c: 1n };
}
";

/// The filter of `MIXED` alone, for the analyses that are no transient.
const FILTER: &str = "\
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc + ac_stim(1.0); }
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c > 0.0; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
module Top() {
    signal a: Electrical;
    signal r#out: Electrical;
    let v1 = Vsource(a, gnd);
    let r1 = Resistor(a, r#out) { r: 1k };
    let c1 = Capacitor(r#out, gnd) { c: 1n };
}
";

/// The time constant of the filter of `MIXED`, seconds.
const TIME_CONSTANT: f64 = 1e-6;

/// A counter and a step that reads its count: one fused domain, the clock left out.
const FUSED: &str = "\
module Osc(out clk: Bit = false) { f: f64 = 100M where f > 0.0; }
digital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }
module Src(in clk: Bit, out q: Bit<u32> = 0) {}
digital for Src { on clk.rise() { q <- q + 1; } }
module Mix(in a: Bit<u32>, in seed: Bit<u32>, out y: Bit<u32>) { y = (a ^ (a >> 3)) + seed; }
module Top(in seed: Bit<u32> = 7) {
    signal clk: Bit;
    signal n: Bit<u32>;
    signal m: Bit<u32>;
    let osc = Osc(clk);
    let src = Src(clk, n);
    let mix = Mix(n, seed, m);
}
";

/// A carrier that never goes quiet once 1 us sets it: `E0501`.
// `x.changed()` also fires at (0, 0), for the initial value (§13 rule 6): the loop starts only when `armed` says so
const RESTLESS: &str = "module Top(in level: Bit<u8> = 0) { signal x: Bit = false; signal armed: Bit = false; }\ndigital for Top { on x.changed() { if armed { x <- !x; } } on at(1u) { armed <- true; x <- true; } }\n";

/// A model that ends the run at 2 us.
const FINISHING: &str = "module Top() { signal x: Bit = false; }\ndigital for Top { on at(2u) { finish(); } }\n";

/// A check that fails at 1 us and one that passes at 3 us.
const CHECKED: &str = "module Top() {}\ndigital for Top { on at(1u) { require(\"low\", false); } on at(3u) { require(\"high\", true); } }\n";

/// A model that ends the run at its operating point, by a flag it raises there, beside a port the host drives.
const FINISHING_AT_ONCE: &str = "module Top(in level: Bit<u8> = 0) { signal ready: Bit = false; }\ndigital for Top { on init() { ready <- true; } on ready.rise() { finish(); } }\n";

/// The interface of the serial firmware of the fixtures, as a bundle.
const MCU_IO: &str = "\
struct McuIo {
    out drive: [Bit<u8>; 16] = [2; 16],
    out pull: [Bit<u8>; 16] = [0; 16],
    in level: [Bit<u8>; 16] = [0; 16],
    out adc_request: [Bit<u32>; 4] = [0; 4],
    in adc_reply: [Bit<u32>; 4] = [0; 4],
    in adc_code: [Bit<u32>; 4] = [0; 4],
    out dac_code: [Bit<u32>; 2] = [0; 2],
    in adc_bits: Bit<u8> = 12,
    in dac_bits: Bit<u8> = 8,
}
";

/// The sessions of this module and what the tests read of them.
struct Pieces;

impl Pieces {
    /// A session of `design` for the request of `overrides`, its options changed by `options`.
    fn open(design: &str, overrides: RequestOverrides, options: impl FnOnce(&mut RunSpec)) -> Session {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("pieces.msl");
        std::fs::write(&file, design).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let mut spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        options(&mut spec);
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()))
    }

    /// A transient to `stop` that prints `print`, a row each `print_step`.
    fn transient(stop: f64, print_step: f64, print: &[&str]) -> RequestOverrides {
        let print = print.iter().map(|path| path.to_string()).collect();
        RequestOverrides { analysis: Some("transient".into()), stop: Some(stop), max_step: Some(1e-8), print_step: Some(print_step), print, ..RequestOverrides::default() }
    }

    /// `MIXED` to `stop`, a row each 50 ns.
    fn mixed(stop: f64) -> Session {
        Pieces::open(MIXED, Pieces::transient(stop, 5e-8, &["clk", "count", "out"]), |_| {})
    }

    /// `MIXED` to 1 us, suspended before the first rise of its clock: past (0, 0), where the initial value of the clock is
    /// a change and no rise (§13 rule 6, §5.3.8).
    fn after_the_start() -> Session {
        let mut session = Pieces::mixed(1e-6);
        Pieces::until(&mut session, &[], Some(1e-8), &mut Ignore);
        session
    }

    /// `FUSED` to 1 us, a row each 10 ns.
    fn fused() -> Session {
        Pieces::open(FUSED, Pieces::transient(1e-6, 1e-8, &["clk", "n", "m"]), |_| {})
    }

    /// The rest of the run, its records to `sink`.
    fn run(session: &mut Session, sink: &mut dyn RunSink) -> Table {
        session.run(sink).unwrap_or_else(|f| panic!("{f}"))
    }

    /// One call of the run.
    fn until(session: &mut Session, waits: &[Wait], stop: Option<f64>, sink: &mut dyn RunSink) -> Stop {
        session.run_until(waits, stop, sink).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The code and the message of a refusal.
    fn refusal<T: std::fmt::Debug>(refused: Result<T, Failure>) -> (&'static str, String) {
        match refused {
            Err(Failure::Host { code, message }) => (code, message),
            other => panic!("a refusal with a code, found {other:?}"),
        }
    }

    /// The real in `cell`.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// Whether two times are the same tick of 1 fs, or its neighbours.
    fn is_at(time: f64, wanted: f64) -> bool {
        (time - wanted).abs() <= 1e-15
    }

    /// Asserts that `found` has the rows of `wanted`: the reals in `column` under `TRAN_VOLTAGE`, everything else exactly.
    fn assert_rows(found: &Table, wanted: &Table, column: usize) {
        assert_eq!((&found.columns, found.rows.len()), (&wanted.columns, wanted.rows.len()));
        for (row, wanted) in found.rows.iter().zip(&wanted.rows) {
            assert_eq!(row[..column], wanted[..column]);
            assert_eq!(row[column + 1..], wanted[column + 1..]);
            let at = Point::new("a run in pieces", "out", Coordinate::Time(Pieces::real(&row[0])));
            ToleranceContract::TRAN_VOLTAGE.assert(&at, Pieces::real(&wanted[column]), Pieces::real(&row[column]));
        }
    }

    /// Asserts that each call of `calls` is refused with `P0012` naming itself, and `because`.
    fn assert_not_taken(calls: Vec<(&str, Result<(), Failure>)>, because: &str) {
        for (name, answer) in calls {
            let (code, message) = Pieces::refusal(answer);
            assert_eq!(code, "P0012", "{name}: {message}");
            assert!(message.contains(&format!("`{name}`")) && message.contains(because), "{name}: {message}");
        }
    }

    /// The answer of each call that runs or acts, on `level` or on nothing of the design.
    fn running_calls(session: &mut Session) -> Vec<(&'static str, Result<(), Failure>)> {
        vec![
            ("run_until", session.run_until(&[], None, &mut Ignore).map(|_| ())),
            ("run", session.run(&mut Ignore).map(|_| ())),
            ("continue_to", session.continue_to(1.0)),
            ("analyze_here", session.analyze_here(RequestAnalysis::Op, &[], &mut Ignore).map(|_| ())),
            ("set", session.set("osc.f", HostValue::Real(1e6), At::Now)),
            ("drive", session.drive("level", HostValue::Integer(1), At::Now)),
            ("force", session.force("level", HostValue::Integer(1), At::Now)),
            ("release", session.release("level", At::Now)),
        ]
    }

    /// Compiles only for a `T` another thread may own.
    fn is_send<T: Send>() {}

    /// The records of the stream `stream`.
    fn on<'r>(records: &'r [Record], stream: &str) -> Vec<&'r Record> {
        records.iter().filter(|record| record.stream == stream).collect()
    }

    /// The text of the field `name` of `record`.
    fn text<'r>(record: &'r Record, name: &str) -> &'r str {
        match record.fields.iter().find(|(field, _)| field == name) {
            Some((_, RecordField::Text(text))) => text,
            other => panic!("the text `{name}` of {record:?}, found {other:?}"),
        }
    }

    /// The request of each analysis that is no transient, over `FILTER`.
    fn other_analyses() -> Vec<RequestOverrides> {
        let print = || vec!["out".to_string()];
        let of = |analysis: &str| RequestOverrides { analysis: Some(analysis.into()), ..RequestOverrides::default() };
        let decade = |analysis: &str| RequestOverrides { from: Some(1e3), to: Some(1e6), per_decade: Some(2), ..of(analysis) };
        let transfer = |analysis: &str| RequestOverrides { input: Some("v1".into()), output: Some("out".into()), ..of(analysis) };
        vec![
            RequestOverrides { print: print(), ..of("op") },
            RequestOverrides { sweep: Some("r1.r".into()), from: Some(1e3), to: Some(3e3), step: Some(1e3), print: print(), ..of("dc") },
            RequestOverrides { print: print(), ..decade("ac") },
            RequestOverrides { output: Some("out".into()), ..decade("noise") },
            transfer("tf"),
            transfer("pz"),
            RequestOverrides { with_respect_to: vec!["r1.r".into()], print: print(), ..of("sens") },
            RequestOverrides { period: Some(1e-6), tstab: Some(0.0), print_step: Some(5e-7), print: print(), ..of("pss") },
            RequestOverrides { ports: Some(vec!["out".into()]), ..decade("sp") },
        ]
    }

    /// The serial firmware of the fixtures to `stop`.
    fn serial(stop: f64) -> Session {
        let library = McuFixtureLibrary::path(McuFixtureLibrary::SERIAL);
        let design = format!("{MCU_IO}#[link(\"{}\")]\nextern \"cosim\" module Core(io: McuIo) {{ watchdog: f64 = 10.0; }}\nmodule Top() {{ signal io: McuIo; let core = Core(io); }}\n", library.display());
        Pieces::open(&design, RequestOverrides { analysis: Some("transient".into()), stop: Some(stop), ..RequestOverrides::default() }, |_| {})
    }

    /// The due time and the text of every line the serial firmware writes by 2.5 ms: 300 bytes at 0 in two records, then
    /// `hello <n>` at 2 us and each 1.002 ms after it (`tests/records/extern_records.rs`).
    fn serial_lines() -> Vec<(f64, String)> {
        let long = "0123456789".repeat(30);
        let hello = |ticks: u64, n: u32| (ticks as f64 * 1e-15, format!("hello {n}"));
        vec![(0.0, long[..256].to_string()), (0.0, long[256..].to_string()), hello(2_000_000_000, 0), hello(1_004_000_000_000, 1), hello(2_006_000_000_000, 2)]
    }

    /// The due time and the text of each record.
    fn lines(records: &[Record]) -> Vec<(f64, String)> {
        records.iter().map(|record| (record.time.expect("a time"), Pieces::text(record, "text").to_string())).collect()
    }
}

/// A sink that cancels its token at the first record.
struct CancelAtFirst(CancelToken);

impl RunSink for CancelAtFirst {
    fn record(&mut self, _: &Record) {
        self.0.cancel();
    }
}

/// A sink that panics at the first record.
struct PanicAtFirst;

impl RunSink for PanicAtFirst {
    fn record(&mut self, _: &Record) {
        panic!("the sink's own");
    }
}

/// A sink that watches the file at `path` grow while the run is under way.
struct FileWatch {
    /// The file.
    path: PathBuf,
    /// Its most bytes at a step before the stop.
    bytes: u64,
}

impl RunSink for FileWatch {
    fn progress(&mut self, progress: &Progress) {
        if progress.at.time < progress.stop {
            self.bytes = self.bytes.max(std::fs::metadata(&self.path).map_or(0, |file| file.len()));
        }
    }
}

#[test]
fn a_run_stops_at_the_first_wait() {
    // HIII-05 AC 17: the clock rises at 50 ns and falls at 100 ns; the run waits at the instant and goes on from it
    let mut session = Pieces::mixed(1e-6);
    let waits = [Wait::Fall("clk".into()), Wait::Rise("clk".into())];
    let stop = Pieces::until(&mut session, &waits, None, &mut Ignore);
    assert_eq!(stop.reason, StopReason::Wait { index: 1, record: None });
    assert!(Pieces::is_at(stop.at.time, 5e-8), "{stop:?}");
    assert_eq!(session.state(), SessionState::Suspended(stop.at));
    let stop = Pieces::until(&mut session, &waits, None, &mut Ignore);
    assert_eq!(stop.reason, StopReason::Wait { index: 0, record: None });
    assert!(Pieces::is_at(stop.at.time, 1e-7), "{stop:?}");
}

#[test]
fn a_run_with_stops_is_the_run_without() {
    // HIII-05 AC 19: paused at edges, inside an instant, at records and at times no event falls at
    let mut whole_records = Kept::default();
    let whole = Pieces::run(&mut Pieces::mixed(2e-6), &mut whole_records);
    let mut session = Pieces::mixed(2e-6);
    let mut records = Kept::default();
    let first = [Wait::Rise("clk".into()), Wait::Change("count".into()), Wait::Record("edge".into()), Wait::Time(3.217e-7)];
    for wait in first {
        let stop = Pieces::until(&mut session, &[wait], None, &mut records);
        assert!(matches!(stop.reason, StopReason::Wait { index: 0, .. }), "{stop:?}");
    }
    for stop in [6.543e-7, 1.05e-6, 1.05e-6] {
        assert_eq!(Pieces::until(&mut session, &[], Some(stop), &mut records).reason, StopReason::StopTime);
    }
    let paused = Pieces::run(&mut session, &mut records);
    assert_eq!(Pieces::on(&whole_records.0, "edge").len(), 20, "one record for each rise by 2 us");
    assert_eq!(records.0, whole_records.0);
    Pieces::assert_rows(&paused, &whole, 3);
}

#[test]
fn the_first_given_wait_wins() {
    // HIII-07 AC 27: a rise is a change too, so both fire at one microstep; and a stop at the time of a wait reports the wait
    for waits in [[Wait::Rise("clk".into()), Wait::Change("clk".into())], [Wait::Change("clk".into()), Wait::Rise("clk".into())]] {
        assert_eq!(Pieces::until(&mut Pieces::after_the_start(), &waits, None, &mut Ignore).reason, StopReason::Wait { index: 0, record: None });
    }
    let waits = [Wait::Fall("clk".into()), Wait::Change("clk".into()), Wait::Rise("clk".into())];
    assert_eq!(Pieces::until(&mut Pieces::after_the_start(), &waits, None, &mut Ignore).reason, StopReason::Wait { index: 1, record: None });
    let stop = Pieces::until(&mut Pieces::mixed(1e-6), &[Wait::Time(3.2e-7)], Some(3.2e-7), &mut Ignore);
    assert_eq!(stop.reason, StopReason::Wait { index: 0, record: None });
}

#[test]
fn a_stop_with_no_wait_fired_suspends() {
    // HIII-07 AC 28
    let mut session = Pieces::mixed(1e-6);
    let stop = Pieces::until(&mut session, &[Wait::Time(9e-7)], Some(3.3e-7), &mut Ignore);
    assert_eq!(stop.reason, StopReason::StopTime);
    assert!(Pieces::is_at(stop.at.time, 3.3e-7), "{stop:?}");
    assert_eq!(session.state(), SessionState::Suspended(stop.at));
    // a stop that is past, one after the run's own and one that is no time are refused, and nothing moves
    for refused in [1e-7, 2e-6, f64::NAN, f64::INFINITY] {
        assert_eq!(Pieces::refusal(session.run_until(&[], Some(refused), &mut Ignore)).0, "E0806", "{refused}");
        assert_eq!(session.state(), SessionState::Suspended(stop.at));
    }
    // the run's own stop, given, is the end of the run
    let end = Pieces::until(&mut session, &[], Some(1e-6), &mut Ignore);
    assert_eq!((end.reason, session.state()), (StopReason::StopTime, SessionState::Finished(end.at)));
}

#[test]
fn a_failure_while_waiting_is_returned() {
    // HIII-07 AC 29: the instant at 1 us never goes quiet
    let mut session = Pieces::open(RESTLESS, Pieces::transient(3e-6, 1e-7, &["x"]), |_| {});
    let failure = session.run_until(&[Wait::Time(2e-6)], None, &mut Ignore).expect_err("the instant does not go quiet");
    assert!(matches!(failure, Failure::Solver { analysis: "transient", .. }), "{failure:?}");
    assert!(failure.to_string().contains("E0501"), "{failure}");
    assert_eq!(session.state(), SessionState::Failed);
    // the rows made before it are kept
    let last = session.table().rows.last().expect("rows");
    assert!(Pieces::real(&last[0]) <= 1e-6 + 1e-15, "{last:?}");
}

#[test]
fn a_failed_session_names_its_failure() {
    // HIII-07 AC 30
    let mut session = Pieces::open(RESTLESS, Pieces::transient(3e-6, 1e-7, &["x"]), |_| {});
    let failure = session.run(&mut Ignore).expect_err("the instant does not go quiet").to_string();
    let mut calls = Pieces::running_calls(&mut session);
    calls.push(("read", session.read("x").map(|_| ())));
    calls.push(("subscribe", session.subscribe(&[])));
    calls.push(("source", session.source("level", NodeSource::dc(0.0))));
    calls.push(("forceable", session.forceable("x")));
    Pieces::assert_not_taken(calls, &failure);
    assert_eq!(session.state(), SessionState::Failed);
}

#[test]
fn a_finish_record_ends_the_wait() {
    // HIII-07 AC 31: whether or not the run keeps the stream `sim`
    let mut session = Pieces::open(FINISHING, Pieces::transient(5e-6, 1e-6, &["x"]), |_| {});
    let stop = Pieces::until(&mut session, &[Wait::Time(3e-6)], None, &mut Ignore);
    let StopReason::Finished { record } = &stop.reason else { panic!("the finish, found {stop:?}") };
    assert_eq!((record.instance.as_str(), record.stream.as_str()), ("Top", "sim"));
    assert!(record.fields.contains(&("finish".to_string(), RecordField::Bool(true))), "{record:?}");
    assert!(Pieces::is_at(record.time.expect("a time"), 2e-6) && Pieces::is_at(stop.at.time, 2e-6), "{stop:?}");
    assert_eq!(session.state(), SessionState::Finished(stop.at));
}

#[test]
fn a_verdict_lent_to_every_piece_judges_the_whole_run() {
    let mut session = Pieces::open(CHECKED, RequestOverrides { analysis: Some("transient".into()), stop: Some(4e-6), ..RequestOverrides::default() }, |_| {});
    let mut verdict = Verdict::new();
    Pieces::until(&mut session, &[], Some(2e-6), &mut verdict);
    assert_eq!((verdict.checks(), verdict.passed()), (1, false));
    Pieces::until(&mut session, &[], None, &mut verdict);
    assert_eq!((verdict.checks(), verdict.passed()), (2, false), "the check that passes later forgives nothing");
    assert_eq!(verdict.requires(), [("low".to_string(), false), ("high".to_string(), true)]);
    let [failed] = verdict.failed() else { panic!("one failed check, found {:?}", verdict.failed()) };
    assert!(Pieces::is_at(failed.time.expect("a time"), 1e-6), "{failed:?}");
}

#[test]
fn a_panic_in_a_sink_ends_the_session() {
    // the run was inside the call and did not come back: the panic is the host's to catch, and the session says so from then on
    let mut session = Pieces::mixed(1e-6);
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session.run(&mut PanicAtFirst).map(|_| ())));
    assert_eq!(panicked.expect_err("the sink's panic").downcast_ref::<&str>(), Some(&"the sink's own"));
    assert_eq!(session.state(), SessionState::Failed);
    Pieces::assert_not_taken(Pieces::running_calls(&mut session), "did not come back");
}

#[test]
fn an_action_after_a_finish_is_p0012_before_the_host_was_told_too() {
    // HIII-16 AC 58 and §23.1 W3: the wait at time 0 is told before the `finish` of that instant. The run is over for the
    // model, so no action is taken, and the next call gives the finish
    let mut session = Pieces::open(FINISHING_AT_ONCE, Pieces::transient(1e-6, 1e-7, &["ready"]), |_| {});
    let stop = Pieces::until(&mut session, &[Wait::Equals("ready".into(), HostValue::Bool(true))], None, &mut Ignore);
    assert_eq!((&stop.reason, stop.at.time), (&StopReason::Wait { index: 0, record: None }, 0.0));
    assert_eq!(session.state(), SessionState::Suspended(stop.at));
    let actions = |session: &mut Session| {
        vec![
            ("set", session.set("level", HostValue::Integer(1), At::Now)),
            ("drive", session.drive("level", HostValue::Integer(1), At::Now)),
            ("drive", session.drive("level", HostValue::Integer(1), At::Time(5e-7))),
            ("force", session.force("level", HostValue::Integer(1), At::Now)),
            ("release", session.release("level", At::Now)),
        ]
    };
    Pieces::assert_not_taken(actions(&mut session), "`finish`");
    assert_eq!(session.read("level").unwrap_or_else(|f| panic!("{f}")), TableCell::Integer(0));
    let end = Pieces::until(&mut session, &[], None, &mut Ignore);
    assert!(matches!(&end.reason, StopReason::Finished { record } if record.time == Some(0.0)), "{end:?}");
    assert_eq!(session.state(), SessionState::Finished(end.at));
    Pieces::assert_not_taken(actions(&mut session), "`finish`");
}

#[test]
fn a_continued_run_keeps_its_queue_and_state() {
    // HIII-10 AC 38: the clock's next edge, 1.05 us, is in the queue at the first stop, and the counter is at 10
    let mut whole_records = Kept::default();
    let whole = Pieces::run(&mut Pieces::mixed(3e-6), &mut whole_records);
    let mut session = Pieces::mixed(1.03e-6);
    let mut records = Kept::default();
    let first = Pieces::run(&mut session, &mut records);
    assert_eq!(Pieces::on(&records.0, "edge").len(), 10);
    session.continue_to(3e-6).unwrap_or_else(|f| panic!("{f}"));
    let continued = Pieces::run(&mut session, &mut records);
    assert_eq!(records.0, whole_records.0);
    assert!(continued.rows.iter().take(first.rows.len()).eq(&first.rows), "the rows of the first part are unchanged");
    Pieces::assert_rows(&continued, &whole, 3);
    // the stop may move again before anything runs, and once more after
    for stop in [3.5e-6, 3.7e-6] {
        session.continue_to(stop).unwrap_or_else(|f| panic!("{f}"));
    }
    Pieces::run(&mut session, &mut records);
    assert_eq!(Pieces::on(&records.0, "edge").len(), 37, "one record for each rise by 3.7 us");
}

#[test]
fn a_stop_that_gives_more_rows_than_the_limit_is_p0010() {
    // a row each 50 ns: 1 s is 20 000 000 rows, over the limit of 10 000 000; the refusal leaves the session as it was
    let mut session = Pieces::mixed(1e-6);
    let mut records = Kept::default();
    let first = Pieces::run(&mut session, &mut records);
    let (code, message) = Pieces::refusal(session.continue_to(1.0));
    assert_eq!(code, "P0010", "{message}");
    assert!(message.contains("`print_step`") && message.contains("10000000"), "{message}");
    session.continue_to(2e-6).unwrap_or_else(|f| panic!("{f}"));
    assert!(Pieces::run(&mut session, &mut records).rows.len() > first.rows.len());
}

#[test]
fn a_run_shares_its_rows_and_a_continuation_leaves_them() {
    // HIII-10 AC 38: the table a run returned and the session's hold one storage; the rows of the continuation go to another
    let mut session = Pieces::mixed(1e-6);
    let mut records = Kept::default();
    let first = Pieces::run(&mut session, &mut records);
    assert!(!first.rows.is_empty());
    assert!(std::ptr::eq(&first.rows[0], &session.table().rows[0]), "a run in one piece holds its rows once");
    let kept = first.rows.to_vec();
    session.continue_to(2e-6).unwrap_or_else(|f| panic!("{f}"));
    let continued = Pieces::run(&mut session, &mut records);
    assert_eq!(first.rows, kept, "the table already returned is as it was");
    assert!(continued.rows.len() > kept.len());
    assert!(continued.rows.iter().take(kept.len()).eq(&kept));
    assert!(std::ptr::eq(&continued.rows[0], &session.table().rows[0]), "the longer table is held once too");
}

#[test]
fn a_continued_run_is_not_static() {
    // HIII-10 AC 40: the source gives 0 V where `is_static()` holds and 1 V elsewhere, so `out` goes on toward 1 V from
    // where it was: 1 - (1 - out(1 us)) exp(-(t - 1 us) / RC)
    let mut session = Pieces::mixed(1e-6);
    let mut records = Kept::default();
    let first = Pieces::run(&mut session, &mut records);
    let start = Pieces::real(&first.rows.last().expect("a row")[3]);
    session.continue_to(3e-6).unwrap_or_else(|f| panic!("{f}"));
    let table = Pieces::run(&mut session, &mut records);
    for row in table.rows.iter().skip(first.rows.len()) {
        let time = Pieces::real(&row[0]);
        let wanted = 1.0 - (1.0 - start) * (-(time - 1e-6) / TIME_CONSTANT).exp();
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("a continued run", "out", Coordinate::Time(time)), wanted, Pieces::real(&row[3]));
    }
    for record in Pieces::on(&records.0, "edge") {
        assert!(record.fields.contains(&("still".to_string(), RecordField::Bool(false))), "{record:?}");
    }
}

#[test]
fn an_action_between_two_runs_is_a_commit() {
    // HIII-10 AC 42: the reaction on the port fires at the old stop, once, and the rows already made stay
    let mut session = Pieces::mixed(1.03e-6);
    let mut records = Kept::default();
    let first = Pieces::run(&mut session, &mut records);
    session.drive("level", HostValue::Integer(7), At::Now).unwrap_or_else(|f| panic!("{f}"));
    session.set("v1.dc", HostValue::Real(2.0), At::Now).unwrap_or_else(|f| panic!("{f}"));
    session.continue_to(8e-6).unwrap_or_else(|f| panic!("{f}"));
    let table = Pieces::run(&mut session, &mut records);
    let heard = Pieces::on(&records.0, "heard");
    // the first is of (0, 0), where the initial value of the port is a change (§13 rule 6)
    let [start, heard] = heard.as_slice() else { panic!("two records, found {heard:?}") };
    assert_eq!((start.time, &start.fields), (Some(0.0), &vec![("level".to_string(), RecordField::Integer(0))]));
    assert!(Pieces::is_at(heard.time.expect("a time"), 1.03e-6), "{heard:?}");
    assert_eq!(heard.fields, [("level".to_string(), RecordField::Integer(7))]);
    assert!(table.rows.iter().take(first.rows.len()).eq(&first.rows));
    // seven time constants after the source went to 2 V
    let last = Pieces::real(&table.rows.last().expect("a row")[3]);
    assert!(last > 1.99 && last < 2.0, "{last}");
}

#[test]
fn a_set_while_suspended_wins_over_an_older_timed_one() {
    // HIII-04: a set at 0.3 us is done when the run pauses at 0.5 us, and the one given there stands
    let mut session = Pieces::mixed(8e-6);
    session.set("v1.dc", HostValue::Real(3.0), At::Time(3e-7)).unwrap_or_else(|f| panic!("{f}"));
    Pieces::until(&mut session, &[], Some(5e-7), &mut Ignore);
    assert_eq!(session.read("v1.dc").unwrap_or_else(|f| panic!("{f}")), TableCell::Real(3.0));
    session.set("v1.dc", HostValue::Real(2.0), At::Now).unwrap_or_else(|f| panic!("{f}"));
    session.set("r1.r", HostValue::Real(1e3), At::Time(6e-7)).unwrap_or_else(|f| panic!("{f}"));
    let table = Pieces::run(&mut session, &mut Ignore);
    let last = Pieces::real(&table.rows.last().expect("a row")[3]);
    assert!((last - 2.0).abs() < 0.01, "{last}");
}

#[test]
fn a_stop_not_later_is_e0806() {
    // HIII-10 AC 43
    let mut session = Pieces::mixed(1e-6);
    Pieces::run(&mut session, &mut Ignore);
    let state = session.state();
    for (stop, named) in [(1e-6, "the stop 1 us, which is not after the last instant of the run, 1 us"), (5e-7, "the stop 500 ns,"), (-1.0, "the stop -1 s,"), (f64::NAN, "the stop NaN s,"), (f64::INFINITY, "the stop inf s,")] {
        let (code, message) = Pieces::refusal(session.continue_to(stop));
        assert_eq!(code, "E0806", "{message}");
        assert!(message.contains(named), "{message}");
        assert_eq!(session.state(), state);
    }
    // nothing moved the stop
    assert_eq!(Pieces::refusal(session.run(&mut Ignore)).0, "P0012");
}

#[test]
fn a_finished_or_failed_run_is_not_continued() {
    // HIII-10 AC 44
    let mut finished = Pieces::open(FINISHING, Pieces::transient(5e-6, 1e-6, &["x"]), |_| {});
    Pieces::run(&mut finished, &mut Ignore);
    Pieces::assert_not_taken(vec![("continue_to", finished.continue_to(9e-6))], "`finish`");
    let mut failed = Pieces::open(RESTLESS, Pieces::transient(3e-6, 1e-7, &["x"]), |_| {});
    let failure = failed.run(&mut Ignore).expect_err("the instant does not go quiet").to_string();
    Pieces::assert_not_taken(vec![("continue_to", failed.continue_to(9e-6))], &failure);
}

#[test]
fn the_state_follows_the_run() {
    // HIII-16 AC 57
    let mut session = Pieces::mixed(1e-6);
    assert_eq!(session.state(), SessionState::Ready);
    let stop = Pieces::until(&mut session, &[], Some(4e-7), &mut Ignore);
    assert_eq!(session.state(), SessionState::Suspended(stop.at));
    let end = Pieces::until(&mut session, &[], None, &mut Ignore);
    assert_eq!(session.state(), SessionState::Finished(end.at));
    assert!(Pieces::is_at(end.at.time, 1e-6), "{end:?}");
    session.continue_to(2e-6).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(session.state(), SessionState::Finished(end.at), "nothing ran yet");
    let later = Pieces::until(&mut session, &[], Some(1.5e-6), &mut Ignore);
    assert_eq!(session.state(), SessionState::Suspended(later.at));
    Pieces::run(&mut session, &mut Ignore);
    assert!(matches!(session.state(), SessionState::Finished(at) if Pieces::is_at(at.time, 2e-6)), "{:?}", session.state());
}

#[test]
fn a_cancelled_run_goes_on_after_a_reset() {
    // HIII-17 AC 64: `run` says the run was cancelled, and the session is suspended
    let whole = Pieces::run(&mut Pieces::mixed(1e-6), &mut Ignore);
    let token = CancelToken::new();
    let print = Pieces::transient(1e-6, 5e-8, &["clk", "count", "out"]);
    let mut session = Pieces::open(MIXED, print, |spec| spec.options.cancel = Some(token.clone()));
    assert!(matches!(session.run(&mut CancelAtFirst(token.clone())), Err(Failure::Cancelled)));
    assert!(matches!(session.state(), SessionState::Suspended(_)), "{:?}", session.state());
    token.reset();
    Pieces::assert_rows(&Pieces::run(&mut session, &mut Ignore), &whole, 3);
}

#[test]
fn a_cancel_inside_the_operating_point_leaves_a_session_that_never_ran() {
    // HIII-17 AC 64: no solve of the operating point begins once the token is cancelled. Nothing ran then: the session is
    // ready, with everything the host said, and what it gives in the end is what the run nobody cancelled gives, to the bit
    let print = || Pieces::transient(1e-6, 5e-8, &["clk", "count", "out"]);
    let say = |session: &mut Session| {
        let said = [
            session.set("r1.r", HostValue::Real(2e3), At::Start),
            session.drive("level", HostValue::Integer(4), At::Start),
            session.set("v1.dc", HostValue::Real(2.0), At::Time(5e-7)),
            session.drive("level", HostValue::Integer(6), At::Time(3e-7)),
            session.forceable("out"),
            session.force("out", HostValue::Real(0.5), At::Time(4e-7)),
            session.release("out", At::Time(6e-7)),
        ];
        assert!(said.iter().all(Result::is_ok), "{said:?}");
    };
    let (mut whole, mut wanted) = (Pieces::open(MIXED, print(), |_| {}), Kept::default());
    say(&mut whole);
    whole.drive("level", HostValue::Integer(8), At::Time(8e-7)).unwrap_or_else(|f| panic!("{f}"));
    Pieces::until(&mut whole, &[], Some(7e-7), &mut wanted);
    let whole = Pieces::run(&mut whole, &mut wanted);

    let (token, mut records) = (CancelToken::new(), Kept::default());
    let mut session = Pieces::open(MIXED, print(), |spec| spec.options.cancel = Some(token.clone()));
    say(&mut session);
    let fusion = session.outcome().fusion.clone();
    token.cancel();
    assert!(matches!(session.run(&mut records), Err(Failure::Cancelled)));
    assert_eq!(session.state(), SessionState::Ready);
    let stop = Pieces::until(&mut session, &[], Some(7e-7), &mut records);
    assert_eq!((stop.reason, stop.at.time, stop.at.microstep), (StopReason::Cancelled, 0.0, 0));
    assert_eq!(session.state(), SessionState::Ready);
    assert!(session.table().rows.is_empty() && records.0.is_empty(), "nothing was observed");
    assert_eq!(session.outcome().fusion, fusion, "a call that did not begin decides nothing of the fusion");
    assert!(session.outcome().statistics.is_none());
    session.drive("level", HostValue::Integer(8), At::Time(8e-7)).unwrap_or_else(|f| panic!("{f}"));

    token.reset();
    assert_eq!(Pieces::until(&mut session, &[], Some(7e-7), &mut records).reason, StopReason::StopTime);
    assert_eq!(Pieces::run(&mut session, &mut records), whole);
    assert_eq!(records.0, wanted.0);
}

#[test]
fn each_state_refuses_what_it_does_not_take() {
    // HIII-16 AC 58: a refused call changes nothing, which the run that goes on shows
    let whole = Pieces::run(&mut Pieces::mixed(1e-6), &mut Ignore);
    let mut session = Pieces::mixed(1e-6);
    let not_yet = |session: &mut Session| vec![("continue_to", session.continue_to(2e-6)), ("analyze_here", session.analyze_here(RequestAnalysis::Op, &[], &mut Ignore).map(|_| ()))];
    let too_late = |session: &mut Session| vec![("source", session.source("a", NodeSource::dc(1.0))), ("forceable", session.forceable("out"))];
    Pieces::assert_not_taken(not_yet(&mut session), "ready");
    Pieces::until(&mut session, &[], Some(4e-7), &mut Ignore);
    let state = session.state();
    Pieces::assert_not_taken(not_yet(&mut session), "suspended at");
    Pieces::assert_not_taken(too_late(&mut session), "suspended at");
    assert_eq!(Pieces::refusal(session.subscribe(&["edge"])).0, "E0805");
    assert_eq!(session.state(), state);
    Pieces::assert_rows(&Pieces::run(&mut session, &mut Ignore), &whole, 3);
    let runs = vec![("run", session.run(&mut Ignore).map(|_| ())), ("run_until", session.run_until(&[], None, &mut Ignore).map(|_| ()))];
    Pieces::assert_not_taken(runs, "finished at");
    Pieces::assert_not_taken(too_late(&mut session), "finished at");
    assert_eq!(Pieces::refusal(session.subscribe(&["edge"])).0, "E0805");
    Pieces::assert_rows(session.table(), &whole, 3);
    // an analysis that is no transient leaves nothing to act on
    let mut op = Pieces::open(MIXED, RequestOverrides { analysis: Some("op".into()), print: vec!["out".into()], ..RequestOverrides::default() }, |_| {});
    let table = Pieces::run(&mut op, &mut Ignore);
    Pieces::assert_not_taken(Pieces::running_calls(&mut op), "finished at");
    assert_eq!(op.table(), &table);
}

#[test]
fn run_is_run_until_with_nothing() {
    // HIII-16 AC 59: for every analysis
    let mut requests: Vec<(&str, RequestOverrides)> = Pieces::other_analyses().into_iter().map(|request| (FILTER, request)).collect();
    requests.push((MIXED, Pieces::transient(1e-6, 5e-8, &["clk", "count", "out"])));
    for (design, request) in requests {
        let mut ran = Pieces::open(design, request.clone(), |_| {});
        let table = Pieces::run(&mut ran, &mut Ignore);
        assert!(!table.rows.is_empty(), "{:?}", request.analysis);
        let mut stopped = Pieces::open(design, request.clone(), |_| {});
        assert_eq!(Pieces::until(&mut stopped, &[], None, &mut Ignore).reason, StopReason::StopTime);
        assert_eq!(stopped.table(), &table, "{:?}", request.analysis);
        assert_eq!(ran.table(), &table, "{:?}", request.analysis);
        assert_eq!(stopped.state(), ran.state());
    }
}

#[test]
fn a_wait_on_another_analysis_is_p0010() {
    // HIII-16 AC 60: refused with nothing run, so the session still runs
    for request in Pieces::other_analyses() {
        let name = request.analysis.clone().expect("an analysis");
        let mut session = Pieces::open(FILTER, request, |_| {});
        for (waits, stop) in [(vec![Wait::Rise("clk".into())], None), (vec![], Some(1e-6))] {
            let (code, message) = Pieces::refusal(session.run_until(&waits, stop, &mut Ignore));
            assert_eq!(code, "P0010", "{message}");
            assert!(message.contains(&format!("`{name}`")), "{message}");
            assert_eq!(session.state(), SessionState::Ready);
        }
        Pieces::run(&mut session, &mut Ignore);
    }
}

#[test]
fn a_suspended_session_moves_to_another_thread() {
    // HIII-19 AC 65
    Pieces::is_send::<Session>();
    let whole = Pieces::run(&mut Pieces::mixed(1e-6), &mut Ignore);
    let mut session = Pieces::mixed(1e-6);
    Pieces::until(&mut session, &[Wait::Record("edge".into())], None, &mut Ignore);
    let table = std::thread::spawn(move || Pieces::run(&mut session, &mut Ignore)).join().expect("the thread ends");
    Pieces::assert_rows(&table, &whole, 3);
}

#[test]
fn an_interactive_run_is_not_fused() {
    // HIII-20 AC 66: a wait, a stop or a force given before the run binds every instance as its own device, with what the
    // host said before kept: the clock at 50 MHz and the seed at 9
    let given = || {
        let mut session = Pieces::fused();
        session.set("osc.f", HostValue::Real(5e7), At::Start).unwrap_or_else(|f| panic!("{f}"));
        session.drive("seed", HostValue::Integer(9), At::Start).unwrap_or_else(|f| panic!("{f}"));
        session
    };
    let mut fused = given();
    let whole = Pieces::run(&mut fused, &mut Ignore);
    assert!(fused.outcome().fusion.decision.is_fused(), "{}", fused.outcome().fusion.text());
    // 50 rises by 1 us, and 50 ^ 6 = 52
    assert_eq!(whole.rows.last().expect("a row")[2..], [TableCell::Integer(50), TableCell::Integer(52 + 9)]);
    for (waits, stop) in [(vec![Wait::Rise("clk".into())], None), (vec![], Some(5e-7))] {
        let mut session = given();
        Pieces::until(&mut session, &waits, stop, &mut Ignore);
        assert_eq!(Pieces::run(&mut session, &mut Ignore), whole);
        assert_eq!(session.outcome().fusion.decision.reasons(), &[FusionOff::Interactive]);
    }
    let mut forced = given();
    forced.force("n", HostValue::Integer(3), At::Start).unwrap_or_else(|f| panic!("{f}"));
    let table = Pieces::run(&mut forced, &mut Ignore);
    assert_eq!(table.rows.last().expect("a row")[2..], [TableCell::Integer(3), TableCell::Integer(3 + 9)]);
    assert_eq!(forced.outcome().fusion.decision.reasons(), &[FusionOff::Interactive]);
}

#[test]
fn a_record_due_after_a_pause_is_delivered_once() {
    // `hello 0` is written at 0 and due at 2 us: a pause between the two, and a stop between the two that then moves, lose
    // no line and give none twice
    let mut paused = Pieces::serial(2.5e-3);
    let mut records = Kept::default();
    let stop = Pieces::until(&mut paused, &[Wait::Record("serial".into())], None, &mut records);
    let StopReason::Wait { index: 0, record: Some(record) } = stop.reason else { panic!("a line, found {stop:?}") };
    assert_eq!(Pieces::lines(&[record]), Pieces::serial_lines()[..1]);
    Pieces::until(&mut paused, &[], Some(1e-6), &mut records);
    Pieces::run(&mut paused, &mut records);
    assert_eq!(Pieces::lines(&records.0), Pieces::serial_lines());

    let mut continued = Pieces::serial(1e-6);
    let mut records = Kept::default();
    Pieces::run(&mut continued, &mut records);
    assert_eq!(Pieces::lines(&records.0), Pieces::serial_lines()[..2], "nothing due after the stop is delivered");
    continued.continue_to(2.5e-3).unwrap_or_else(|f| panic!("{f}"));
    Pieces::run(&mut continued, &mut records);
    assert_eq!(Pieces::lines(&records.0), Pieces::serial_lines());
}

#[test]
fn a_wait_on_sim_fires_on_a_force_and_a_release() {
    // the simulator's own records of what a host forces are of the stream `sim`, which this design does not write itself
    let mut session = Pieces::mixed(1e-6);
    session.force("enable", HostValue::Bool(false), At::Time(2e-7)).unwrap_or_else(|f| panic!("{f}"));
    let waits = [Wait::Record("sim".into())];
    let fired = |session: &mut Session| {
        let stop = Pieces::until(session, &waits, None, &mut Ignore);
        assert!(Pieces::is_at(stop.at.time, 2e-7), "{stop:?}");
        match stop.reason {
            StopReason::Wait { index: 0, record: Some(record) } => record,
            other => panic!("a record, found {other:?}"),
        }
    };
    let forced = fired(&mut session);
    assert_eq!((forced.stream.as_str(), Pieces::text(&forced, "kind"), Pieces::text(&forced, "target"), Pieces::text(&forced, "value")), ("sim", "force", "Top.enable", "false"));
    session.release("enable", At::Now).unwrap_or_else(|f| panic!("{f}"));
    let released = fired(&mut session);
    assert_eq!((Pieces::text(&released, "kind"), Pieces::text(&released, "target")), ("release", "Top.enable"));
    assert_eq!(Pieces::until(&mut session, &waits, None, &mut Ignore).reason, StopReason::StopTime);
}

#[test]
fn a_run_with_a_table_file_streams_its_rows() {
    // 10 001 rows of a grid of 0.1 ns: the file grows while the run is under way, the session keeps none of them, and the
    // file is the table of the run in memory, in one call and in three
    let request = || Pieces::transient(1e-6, 1e-10, &["clk", "count"]);
    let directory = tempfile::tempdir().expect("tmp");
    let mut wanted = Vec::new();
    CsvTable::write(&Pieces::run(&mut Pieces::open(MIXED, request(), |_| {}), &mut Ignore), &mut wanted).expect("a vector takes writes");
    for stops in [vec![], vec![2.5e-7, 7e-7]] {
        let path = directory.path().join(format!("rows{}.csv", stops.len()));
        let mut session = Pieces::open(MIXED, request(), |spec| spec.options.table_file = Some(path.clone()));
        let mut watch = FileWatch { path: path.clone(), bytes: 0 };
        for stop in &stops {
            Pieces::until(&mut session, &[], Some(*stop), &mut watch);
        }
        let table = Pieces::run(&mut session, &mut watch);
        assert!(watch.bytes > wanted.len() as u64 / 2, "{} bytes of {} before the stop", watch.bytes, wanted.len());
        assert!(table.rows.is_empty(), "{} rows in memory", table.rows.len());
        assert_eq!(session.table_file_rows(), Some(10_001));
        assert_eq!(std::fs::read(&path).expect("the file"), wanted);
    }
}

#[test]
fn a_source_follows_its_corners_past_the_first_stop() {
    // 1 V a us up to 2 us, down to 0 V at 3 us and held: the corners at 2 us and 3 us lie after the first stop
    let design = "module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\nmodule Top(a: Electrical) { let r1 = Resistor(a, gnd) { r: 1k }; }\n";
    let mut session = Pieces::open(design, Pieces::transient(1.5e-6, 1e-7, &["a"]), |_| {});
    session.source("a", NodeSource::dc(0.0).with_corners(vec![(0.0, 0.0), (2e-6, 2.0), (3e-6, 0.0)])).unwrap_or_else(|f| panic!("{f}"));
    Pieces::run(&mut session, &mut Ignore);
    session.continue_to(4e-6).unwrap_or_else(|f| panic!("{f}"));
    let table = Pieces::run(&mut session, &mut Ignore);
    assert_eq!(table.rows.len(), 41);
    for row in &table.rows {
        let time = Pieces::real(&row[0]);
        let wanted = if time <= 2e-6 { time * 1e6 } else { (2.0 * (3e-6 - time) * 1e6).max(0.0) };
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("a continued source", "a", Coordinate::Time(time)), wanted, Pieces::real(&row[1]));
    }
}

#[test]
fn a_param_set_before_a_forceable_node_is_kept_in_an_interactive_run() {
    // the clock at 50 MHz gives 50 rises by 1 us, and at its own 100 MHz it gives 100
    let devices = "module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n";
    let design = format!("{devices}{}", FUSED.replace("    signal clk: Bit;\n", "    signal clk: Bit;\n    signal b: Electrical;\n    let r1 = Resistor(b, gnd) { r: 1k };\n"));
    let mut session = Pieces::open(&design, Pieces::transient(1e-6, 1e-8, &["clk", "n", "b"]), |_| {});
    session.set("osc.f", HostValue::Real(5e7), At::Start).unwrap_or_else(|f| panic!("{f}"));
    session.forceable("b").unwrap_or_else(|f| panic!("{f}"));
    session.force("b", HostValue::Real(0.5), At::Time(3e-7)).unwrap_or_else(|f| panic!("{f}"));
    Pieces::until(&mut session, &[], Some(5e-7), &mut Ignore);
    let table = Pieces::run(&mut session, &mut Ignore);
    let last = table.rows.last().expect("a row");
    assert_eq!(last[2], TableCell::Integer(50));
    ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("a re-bound run", "b", Coordinate::Time(1e-6)), 0.5, Pieces::real(&last[3]));
}
