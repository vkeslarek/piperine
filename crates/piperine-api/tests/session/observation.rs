//! What the host prints never changes what the model computes (docs/spec §15, §17.2 rule 2): the same design run with and without a
//! printed value has the same records at the same times, in the order they were made, and what a reaction reads of a potential is
//! the left value whether the solver holds an unknown for it or not. Beside it, the crossings nothing hears: a `cross` under a guard
//! that is false makes no time point (§13 rule 5), and one of a potential no node moves is compiled as any other. A contribution is
//! evaluated in every solve (§10 rule 10), so the panic of one nothing reads fails the run, printed or not; and a potential read at the
//! instant of a host `set` holds the value the solve gave it before the `set`.
//!
//! A potential stands in a module `Top` places: the default table of a run prints those of the top.
//!
//! Every time and value below is worked out by hand from the source; the runs last 30 ns with steps of at most 100 ns, but for the one
//! that says its own.

use piperine_api::{At, Failure, HostValue, Project, Record, RecordField, RequestOverrides, RunSink, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;

/// `level` follows `high` alone: true from 10 ns to 20 ns.
const PULSED: &str = "module Inner() { signal level: NATURE; signal high: Bit = false; }
analog for Inner { potential(level) +> if high { 1.0 } else { 0.0 }; }
digital for Inner {
    on init() { high <- true after 10n; }
    on high.rise() { emit(\"rise\", t: now(), v: potential(level)); high <- false after 10n; }
    on high.fall() { emit(\"fall\", t: now(), v: potential(level)); }
    on at(17n) { emit(\"middle\", t: now(), v: potential(level)); }
    on settle() { emit(\"point\", t: now()); }
}
module Top() { let inner = Inner(); }
";

/// `level` follows the time alone, and one reaction reads it at 12 ns.
const TIMED: &str = "module Inner() { signal level: Tracked; }
analog for Inner { potential(level) +> 1e7 * now(); }
digital for Inner {
    on at(12n) { emit(\"middle\", t: now(), v: potential(level)); }
    on settle() { emit(\"point\", t: now()); }
}
module Top() { let inner = Inner(); }
";

/// Nothing reads `level`, which follows a carrier that changes at 7 ns.
const UNREAD: &str = "module Inner() { signal level: Tracked; signal n: Bit<u8> = 0; }
analog for Inner { potential(level) +> n as f64; }
digital for Inner {
    on at(7n) { n <- 3; }
    on settle() { emit(\"point\", t: now()); }
}
module Top() { let inner = Inner(); }
";

/// Nothing continuous: `twice` is a value of the host alone, 0 until 7 ns, 6 until 12 ns and 10 after.
const DISCRETE: &str = "module Top() { signal n: Bit<u8> = 0; let twice = n as f64 * 2.0; }
digital for Top {
    on at(7n) { n <- 3; }
    on at(12n) { n <- 5; }
    on settle() { emit(\"point\", t: now()); }
}
";

/// A counter of a placed digital module, 1, 2 and 3 from 5 ns, 15 ns and 25 ns, beside a value nothing changes, one that follows the
/// counter and one that follows the time.
const COUNTED: &str = "module Clock(out clk: Bit = false) {}
digital for Clock { on clk.changed() { clk <- !clk after 5n; } }
module Cell(in clk: Bit, out q: Bit<u8> = 0) { signal d: Bit<u8> = 3; let fixed = d as f64 * 2.0; let follows = q as f64 * 2.0; let time = 1e9 * now(); }
digital for Cell { on clk.rise() { q <- q + 1; } on settle() { emit(\"point\", t: now()); } }
module Top() { signal clk: Bit; signal q: Bit<u8>; let clock = Clock(clk); let cell = Cell(clk, q); }
";

/// The same value beside an unknown, in a design whose equations read nothing of `n`.
const BESIDE_AN_UNKNOWN: &str = "module Top() { signal a: Electrical; signal n: Bit<u8> = 0; let twice = n as f64 * 2.0; }
analog for Top { i(a, gnd) +> 1n * ddt(a) + 1e-3 * (v(a) - 1.0 - 1e8 * now()); }
digital for Top {
    on at(7.3n) { n <- 3; }
    on at(12n) { n <- 5; }
    on settle() { emit(\"point\", t: now()); }
}
";

/// The carrier `twice` reads is written by the settle phase, so its commits land at the next time point (§15 S1).
const WRITTEN_AT_SETTLE: &str = "module Top() { signal a: Electrical; signal n: Bit<u8> = 0; let twice = n as f64 * 2.0; }
analog for Top { i(a, gnd) +> 1n * ddt(a) + 1e-3 * (v(a) - 1.0 - 1e8 * now()); }
digital for Top { on settle() { n <- 1; emit(\"point\", t: now(), n: n); } }
";

/// `a` crosses zero at 23.45 ns; the crossing is heard while `open` is true.
const GUARDED: &str = "module Top() { signal a: Electrical; signal open: Bit = START; }
analog for Top { v(a) +> 1e7 * now() - 0.2345; }
digital for Top {
    REACTION
    on cross(a) && open { emit(\"hit\", t: now()); }
    on settle() { emit(\"point\", t: now()); }
}
";

/// Three potentials no node moves: `x` is 1 V all along, `y` goes from −0.5 V to 0.5 V at 10 ns, and `z`, of the time alone, passes
/// zero at 23.45 ns.
const CROSSED_WITHOUT_A_NODE: &str = "module Top() { signal x: Tracked; signal y: Tracked; signal z: Tracked; signal n: Bit<u8> = 0; }
analog for Top { potential(x) +> 1.0; potential(y) +> n as f64 - 0.5; potential(z) +> 1e7 * now() - 0.2345; }
digital for Top {
    on at(10n) { n <- 1; }
    on cross(x) { emit(\"constant\", t: now()); }
    on cross(y) { emit(\"carrier\", t: now()); }
    on cross(z) { emit(\"time\", t: now()); }
}
";

/// `a` passes 0.1 V at 10 ns, where the value contributed to `level`, which nothing reads, panics.
const UNREAD_PANIC: &str = "fn check(x: f64) -> f64 { if x > 0.1 { panic(\"too high\") } else { x } }
module Inner() { signal a: Electrical; signal level: Tracked; }
analog for Inner { v(a) +> 1e7 * now(); potential(level) +> check(v(a)); }
module Top() { let inner = Inner(); }
";

/// The same panic at 10 ns in a `let` nothing reads, in a design with no unknown.
const PANIC_WITHOUT_A_NODE: &str = "module Top() { }
analog for Top { let unread = if 1e7 * now() > 0.1 { panic(\"too high\") } else { 0.0 }; }
";

/// Values of the host alone: `bad` and `twice` panic from 10 ns to 20 ns, where the index is 5, and `good` never does.
const PANICKING_LET: &str = "module Cell() { signal n: Bit<u8> = 1; signal q: Bit<f64> = 0.0;
    let bad = [1.0, 2.0][n]; let twice = bad * 2.0; let good = q + 1.0; }
digital for Cell {
    on at(10n) { n <- 5; q <- 1.0; }
    on at(20n) { n <- 0; }
    on settle() { emit(\"point\", t: now()); }
}
module Top() { let cell = Cell(); }
";

/// `level` is `gain` times a node held at 1 V, and a reaction reads both at 10 ns and at 20 ns.
const GAINED: &str = "module Inner() { gain: f64 = 2.0; signal a: Electrical; signal level: Tracked; }
analog for Inner { v(a) +> 1.0; potential(level) +> gain * v(a); }
digital for Inner {
    on at(10n) { emit(\"read\", v: potential(level), gain: gain); }
    on at(20n) { emit(\"read\", v: potential(level), gain: gain); }
}
module Top() { let inner = Inner(); }
";

/// The sink that keeps every record.
#[derive(Default)]
struct Kept(Vec<Record>);

impl RunSink for Kept {
    fn record(&mut self, record: &Record) {
        self.0.push(record.clone());
    }
}

/// A 30 ns transient of one design.
struct Observation {
    /// Its records, in order.
    records: Vec<Record>,
    /// Its table.
    table: Table,
}

impl Observation {
    /// The run of `source` that prints `print`.
    fn of(source: &str, print: &[&str]) -> Observation {
        Observation::attempt(source, print, &[]).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The run of `source` that prints `print`, each param of `sets` set to its value at its time, or its failure.
    fn attempt(source: &str, print: &[&str], sets: &[(&str, f64, f64)]) -> Result<Observation, Failure> {
        Observation::stepped(source, print, sets, 100e-9)
    }

    /// [`Self::attempt`] with steps of at most `max_step`.
    fn stepped(source: &str, print: &[&str], sets: &[(&str, f64, f64)], max_step: f64) -> Result<Observation, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("observed.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let print = print.iter().map(|name| name.to_string()).collect();
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(30e-9), max_step: Some(max_step), print, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut kept = Kept::default();
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        for (param, value, time) in sets {
            session.set(param, HostValue::Real(*value), At::Time(*time)).unwrap_or_else(|f| panic!("{f}"));
        }
        session.run(&mut kept).map(|table| Observation { records: kept.0, table })
    }

    /// The run of `source` with no value printed, after the one that prints `name` was found to have the same records.
    fn unmoved(source: &str, name: &str) -> Observation {
        let unprinted = Observation::of(source, &[]);
        let printed = Observation::of(source, &[name]);
        assert_eq!(printed.records, unprinted.records, "printing `{name}` moves a record");
        unprinted
    }

    /// The real field `field` of each record of the stream `stream`.
    fn field(&self, stream: &str, field: &str) -> Vec<f64> {
        let of_stream = self.records.iter().filter(|record| record.stream == stream);
        of_stream.map(|record| match record.fields.iter().find(|(name, _)| name == field) {
            Some((_, RecordField::Real(value))) => *value,
            other => panic!("a real `{field}`: {other:?}"),
        }).collect()
    }

    /// Whether the settle phase ran within a femtosecond of `time`.
    fn has_a_point_at(&self, time: f64) -> bool {
        self.field("point", "t").iter().any(|point| (point - time).abs() < 1e-15)
    }

    /// Whether the settle phase ran at the start and at the stop and nowhere else.
    fn has_the_end_points_alone(&self) -> bool {
        self.field("point", "t").len() == 2 && self.has_a_point_at(0.0) && self.has_a_point_at(30e-9)
    }

    /// The printed value in the row at `time`.
    fn row_at(&self, time: f64) -> f64 {
        let row = self.table.rows.iter().find(|row| matches!(row[0], TableCell::Real(at) if (at - time).abs() < 1e-15));
        match row.map(|row| &row[1]) {
            Some(TableCell::Real(value)) => *value,
            other => panic!("a real in the row at {time:e}: {other:?}"),
        }
    }
}

#[test]
fn a_potential_that_follows_a_carrier_is_the_same_printed_or_not() {
    for nature in ["Tracked", "Electrical"] {
        let run = Observation::unmoved(&PULSED.replace("NATURE", nature), "inner.level");
        // each edge reads the value the solve had before it, and 17 ns the one between them
        for (stream, value) in [("rise", 0.0), ("middle", 1.0), ("fall", 1.0)] {
            assert_eq!(run.field(stream, "v"), [value], "{stream} of a {nature}");
        }
        for time in [0.0, 10e-9, 17e-9, 20e-9, 30e-9] {
            assert!(run.has_a_point_at(time), "a time point at {time:e} of a {nature}: {:?}", run.field("point", "t"));
        }
    }
}

#[test]
fn a_potential_that_follows_the_time_is_the_same_printed_or_not() {
    let run = Observation::unmoved(TIMED, "inner.level");
    assert!((run.field("middle", "v")[0] - 0.12).abs() < 1e-9, "1e7 · 12 ns: {:?}", run.field("middle", "v"));
    assert!(run.has_a_point_at(12e-9), "an instant that reads a potential is a time point: {:?}", run.field("point", "t"));
}

#[test]
fn a_potential_nothing_reads_keeps_its_time_points() {
    let run = Observation::unmoved(UNREAD, "inner.level");
    assert!(run.has_a_point_at(7e-9), "`analog` reads the carrier: {:?}", run.field("point", "t"));
}

#[test]
fn a_printed_let_makes_no_time_point() {
    let run = Observation::unmoved(DISCRETE, "twice");
    assert!(run.has_the_end_points_alone(), "{:?}", run.field("point", "t"));
    let run = Observation::unmoved(BESIDE_AN_UNKNOWN, "twice");
    assert!(!run.has_a_point_at(7.3e-9) && !run.has_a_point_at(12e-9), "no equation reads `n`: {:?}", run.field("point", "t"));
}

#[test]
fn a_printed_let_has_a_row_where_it_changes() {
    // a row holds the value before the instant's own changes, as that of a potential does
    let run = Observation::of(DISCRETE, &["twice"]);
    for (time, value) in [(0.0, 0.0), (7e-9, 0.0), (12e-9, 6.0), (30e-9, 10.0)] {
        assert_eq!(run.row_at(time), value, "at {time:e}: {:?}", run.table.rows);
    }
    let beside = Observation::of(BESIDE_AN_UNKNOWN, &["twice"]);
    assert_eq!((beside.row_at(0.0), beside.row_at(30e-9)), (0.0, 10.0), "{:?}", beside.table.rows);
}

#[test]
fn a_printed_let_makes_no_step_of_its_own() {
    // nothing continuous: the run has its start and its stop, and a row more only where the printed value changes
    assert_eq!(Observation::unmoved(COUNTED, "q").field("point", "t").len(), 2);
    assert_eq!(Observation::of(COUNTED, &["q"]).table.rows.len(), 2);
    assert_eq!(Observation::unmoved(COUNTED, "cell.fixed").field("point", "t").len(), 2);
    assert_eq!(Observation::of(COUNTED, &["cell.fixed"]).table.rows.len(), 2);
    assert_eq!(Observation::unmoved(COUNTED, "cell.follows").field("point", "t").len(), 2);
    let followed = Observation::of(COUNTED, &["cell.follows"]);
    assert_eq!(followed.table.rows.len(), 5, "{:?}", followed.table.rows);
    for (time, value) in [(0.0, 0.0), (5e-9, 0.0), (15e-9, 2.0), (25e-9, 4.0), (30e-9, 6.0)] {
        assert_eq!(followed.row_at(time), value, "at {time:e}: {:?}", followed.table.rows);
    }
}

#[test]
fn a_printed_let_that_follows_the_time_has_the_rows_of_a_waveform() {
    // Part V §15, T2: `max_step` is the longest step of a run, so the value has a row at least each 2 ns
    let [unprinted, printed] = [&[][..], &["cell.time"]].map(|print| Observation::stepped(COUNTED, print, &[], 2e-9).unwrap_or_else(|f| panic!("{f}")));
    assert_eq!(printed.records, unprinted.records, "printing `cell.time` moves a record");
    assert_eq!(unprinted.field("point", "t").len(), 2, "its steps are no time points");
    assert!(printed.table.rows.len() > 10, "{:?}", printed.table.rows);
    assert!((printed.row_at(30e-9) - 30.0).abs() < 1e-9);
}

#[test]
fn a_printed_let_reads_a_settle_commit_at_the_next_time_point() {
    // the operating point holds `n <- 1`: every later solution is reached with it (§15 S2)
    let run = Observation::unmoved(WRITTEN_AT_SETTLE, "twice");
    assert!(run.field("point", "t").len() > 1);
    let printed = Observation::of(WRITTEN_AT_SETTLE, &["twice"]);
    let values: Vec<&TableCell> = printed.table.rows.iter().map(|row| &row[1]).collect();
    assert_eq!(values[0], &TableCell::Real(0.0));
    assert!(values[1..].iter().all(|value| **value == TableCell::Real(2.0)), "{values:?}");
}

#[test]
fn a_crossing_under_a_false_guard_makes_no_time_point() {
    let run = |start: &str, reaction: &str| Observation::of(&GUARDED.replace("START", start).replace("REACTION", reaction), &[]);
    let never = run("false", "");
    assert!(never.field("hit", "t").is_empty() && never.has_the_end_points_alone(), "{:?}", never.field("point", "t"));

    // true all along, or from an instant within the step the crossing lies in
    for (start, reaction) in [("true", ""), ("false", "on at(23n) { open <- true; }")] {
        let heard = run(start, reaction);
        let hits = heard.field("hit", "t");
        assert!(hits.len() == 1 && (hits[0] - 23.45e-9).abs() < 1e-12, "{reaction}: {hits:?}");
        assert!(heard.field("point", "t").contains(&hits[0]), "the crossing is a time point: {:?}", heard.field("point", "t"));
    }

    // true after the crossing: false where it lies, so it is not heard and makes no time point
    let late = run("false", "on at(24n) { open <- true; }");
    assert!(late.field("hit", "t").is_empty() && late.has_the_end_points_alone(), "{:?}", late.field("point", "t"));
    // false again before it
    let early = run("true", "on at(23n) { open <- false; }");
    assert!(early.field("hit", "t").is_empty() && early.has_the_end_points_alone(), "{:?}", early.field("point", "t"));
}

#[test]
fn a_crossing_no_node_moves_is_compiled_and_fires_where_its_carrier_takes_it() {
    let run = Observation::of(CROSSED_WITHOUT_A_NODE, &[]);
    assert!(run.field("constant", "t").is_empty(), "a constant crosses nothing");
    // the solve at 10 ns reads the carrier before its change; the step after it, the shorter one of a jump, reads 0.5 V
    let crossed = run.field("carrier", "t");
    assert!(crossed.len() == 1 && crossed[0] > 10e-9 && crossed[0] < 12e-9, "{crossed:?}");
    let timed = run.field("time", "t");
    assert!(timed.len() == 1 && (timed[0] - 23.45e-9).abs() < 1e-12, "{timed:?}");
}

#[test]
fn a_panic_in_a_contribution_nothing_reads_fails_the_run() {
    for print in [&[][..], &["inner.level"][..]] {
        match Observation::attempt(UNREAD_PANIC, print, &[]) {
            Err(Failure::Host { code: "E0105", message }) => assert!(message.contains("too high") && message.contains("Top.inner"), "{message}"),
            Err(other) => panic!("expected E0105 with {print:?} printed, found {other}"),
            Ok(run) => panic!("expected E0105 with {print:?} printed, found {:?}", run.table.rows),
        }
    }
}

#[test]
fn a_let_that_panics_for_the_host_alone_fails_its_read_and_not_the_run() {
    // §21 rule 6: the run is the one nobody prints, and each value stands or is absent for itself
    let unprinted = Observation::of(PANICKING_LET, &[]);
    let print = ["cell.bad", "cell.twice", "cell.good"];
    let printed = Observation::of(PANICKING_LET, &print);
    let (warned, records): (Vec<Record>, Vec<Record>) = printed.records.iter().cloned().partition(|record| record.stream == "sim");
    assert_eq!(records, unprinted.records, "the panic moves no record");
    let column = |at: usize| printed.table.rows.iter().map(|row| row[at + 1].clone()).collect::<Vec<_>>();
    let [bad, twice, good] = [column(0), column(1), column(2)];
    let real = TableCell::Real;
    assert!((bad.first(), bad.last()) == (Some(&real(2.0)), Some(&real(1.0))) && bad.contains(&TableCell::Absent), "{bad:?}");
    assert!((twice.first(), twice.last()) == (Some(&real(4.0)), Some(&real(2.0))), "{twice:?}");
    assert_eq!(bad.iter().map(|cell| *cell == TableCell::Absent).collect::<Vec<_>>(), twice.iter().map(|cell| *cell == TableCell::Absent).collect::<Vec<_>>());
    assert!((good.first(), good.last()) == (Some(&real(1.0)), Some(&real(2.0))) && !good.contains(&TableCell::Absent), "{good:?}");
    // one warning per `let`, where the panic begins
    let texts: Vec<String> = warned.iter().map(|record| format!("{} {:?} {:?}", record.instance, record.time, record.fields)).collect();
    assert_eq!(texts.len(), 2, "{texts:?}");
    for (text, name) in texts.iter().zip(["`bad`", "`twice`"]) {
        assert!(text.contains("Top.cell") && text.contains("E0105") && text.contains(name) && text.contains("out of range"), "{text}");
    }
}

#[test]
fn a_panic_in_a_design_without_a_node_fails_the_run() {
    match Observation::attempt(PANIC_WITHOUT_A_NODE, &[], &[]) {
        Err(Failure::Host { code: "E0105", message }) => assert!(message.contains("too high"), "{message}"),
        Err(other) => panic!("expected E0105, found {other}"),
        Ok(run) => panic!("expected E0105, found {:?}", run.table.rows),
    }
}

#[test]
fn a_potential_read_at_a_set_holds_the_value_before_it() {
    // the solution at 10 ns is reached before the `set` of that instant, and the reaction runs after it (§15, §15.2)
    let run = Observation::attempt(GAINED, &[], &[("Top.inner.gain", 3.0, 10e-9)]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(run.field("read", "gain"), [3.0, 3.0]);
    let read = run.field("read", "v");
    assert!(read.len() == 2 && (read[0] - 2.0).abs() < 1e-6 && (read[1] - 3.0).abs() < 1e-6, "{read:?}");
}

/// Two carriers that follow a param each, of an instance whose params lie in one net.
const PARAM_PAIR: &str = "module Dev() { p1: f64 = 1.0; p2: f64 = 2.0; signal first: Bit<u8>; signal second: Bit<u8>; first = p1 as u8; second = p2 as u8; }
digital for Dev {
    on first.changed() { emit(\"first\", v: first as f64); }
    on second.changed() { emit(\"second\", v: second as f64); }
    on at(20n) { emit(\"late\", v: second as f64); }
}
module Top() { let dev = Dev(); }
";

#[test]
fn a_set_of_one_param_fires_nothing_for_another_of_its_instance() {
    // both carriers are written at the start; the `set` of `p1` at 10 ns runs both definitions, for every param of the
    // instance is in the one net the write marks changed, and moves `first` alone
    let still = Observation::of(PARAM_PAIR, &[]);
    let set = Observation::attempt(PARAM_PAIR, &[], &[("Top.dev.p1", 5.0, 10e-9)]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(still.field("first", "v"), [1.0]);
    assert_eq!(set.field("first", "v"), [1.0, 5.0]);
    assert_eq!((set.field("second", "v"), set.field("late", "v")), (still.field("second", "v"), still.field("late", "v")));
    assert_eq!(set.field("second", "v"), [2.0]);
}
