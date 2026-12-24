//! Rules of the library and host chapters (§22.3 to §23.3) that only a run through the host library observes: a monitor's
//! output turned into X and monitors in a sweep, the small-signal gain of a `D2A`, an `inertial` through a sweep, the margin
//! a target keeps, a diode's `off`, the host's drives, actions, waits and suspensions on a running transient, and what an optimization does with a `require` and with a yield of 0. Every expected value
//! is worked out by hand from the source beside it.

use piperine_api::{
    At, BatchOptions, CancelToken, Combine, CompiledDesign, Distribution, DrawScope, Failure, HostValue, Method, MonteCarlo, Objective, Optimize,
    OptimizeReport, Project, Record, RecordField, RequestAnalysis, RequestOverrides, RunSink, RunSpec, Session, SessionState, Spread, StopReason, TableCell, TargetMargin,
    Unwatched, Vary, Wait,
};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::{Ignore, Kept};

/// A resistor and a DC source, which the standard library does not declare under these names.
const PARTS: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\n\
analog for Resistor { i(p, n) +> v(p, n) / r; }\n\
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\n\
analog for Vsource { v(p, n) +> dc; }\n";

/// One design written to a file of its own, with the request made of it.
struct LibraryBench {
    /// Holds the file for as long as the bench lives.
    _directory: tempfile::TempDir,
    /// The project of the file.
    project: Project,
    /// The request.
    spec: RunSpec,
}

impl LibraryBench {
    /// `PARTS` and `source`, whose top is `Top`, with the request of `overrides`.
    fn of(source: &str, overrides: RequestOverrides) -> LibraryBench {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("bench.msl");
        std::fs::write(&file, format!("{PARTS}{source}")).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        LibraryBench { _directory: directory, project, spec }
    }

    /// A transient to `stop` seconds with steps no larger than `max_step`.
    fn transient(stop: f64, max_step: f64) -> RequestOverrides {
        RequestOverrides { analysis: Some("transient".into()), stop: Some(stop), max_step: Some(max_step), ..RequestOverrides::default() }
    }

    /// The operating point, printing `print`.
    fn operating_point(print: &str) -> RequestOverrides {
        RequestOverrides { analysis: Some("op".into()), print: vec![print.into()], ..RequestOverrides::default() }
    }

    /// A session over the design.
    fn session(&self) -> Session {
        Session::open(&self.project, &self.spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()))
    }

    /// The design compiled, for a batch.
    fn design(&self) -> CompiledDesign {
        CompiledDesign::build(&self.project, &self.spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The records of the run.
    fn records(&self) -> Vec<Record> {
        let mut kept = Kept::default();
        self.session().run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        kept.0
    }
}

/// What the tests read of a record and of a report.
struct LibraryReading;

impl LibraryReading {
    /// The records of the stream `stream`.
    fn on<'r>(records: &'r [Record], stream: &str) -> Vec<&'r Record> {
        records.iter().filter(|record| record.stream == stream).collect()
    }

    /// The field `name` of `record`.
    fn field<'r>(record: &'r Record, name: &str) -> &'r RecordField {
        let found = record.fields.iter().find(|(field, _)| field == name);
        &found.unwrap_or_else(|| panic!("a field `{name}` of {record:?}")).1
    }

    /// The flag in the field `name` of `record`.
    fn flag(record: &Record, name: &str) -> bool {
        match LibraryReading::field(record, name) {
            RecordField::Bool(flag) => *flag,
            other => panic!("the flag `{name}`, found {other:?}"),
        }
    }

    /// The integer in the field `name` of `record`.
    fn integer(record: &Record, name: &str) -> i128 {
        match LibraryReading::field(record, name) {
            RecordField::Integer(value) => *value,
            other => panic!("the integer `{name}`, found {other:?}"),
        }
    }

    /// The real in `cell`.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// The times of the records of `records`, seconds.
    fn times(records: &[&Record]) -> Vec<f64> {
        records.iter().map(|record| record.time.expect("a transient's record has a time")).collect()
    }

    /// Whether `times` has one at `wanted`, to the tick of 1 fs.
    fn has_time(times: &[f64], wanted: f64) -> bool {
        times.iter().any(|time| (time - wanted).abs() <= 1e-15)
    }
}

/// A sink that keeps every record and asks the run to suspend when one of the time `at` or later arrives.
struct CancellingSink {
    /// What the run is asked through.
    token: CancelToken,
    /// The time from which a record asks.
    at: f64,
    /// Every record so far.
    records: Vec<Record>,
}

impl RunSink for CancellingSink {
    fn record(&mut self, record: &Record) {
        if record.time.is_some_and(|time| time >= self.at - 1e-15) {
            self.token.cancel();
        }
        self.records.push(record.clone());
    }
}

/// The optimizations of one bench.
struct LibrarySearch;

impl LibrarySearch {
    /// The search of `vary` under `objective`, for at most `max_iterations`, `objectives` to be made large.
    fn optimize(vary: &str, objectives: &[&str], objective: Objective, max_iterations: u32) -> Optimize {
        Optimize {
            vary: vec![vary.to_string()],
            objectives: objectives.iter().map(|name| name.to_string()).collect(),
            constraints: Vec::new(),
            combine: Combine::default(),
            method: Method::default(),
            objective,
            max_iterations,
        }
    }

    /// The transient search of the largest `high` in `x`, under the condition `limit` of a `require`.
    fn under(limit: &str) -> Result<OptimizeReport, Failure> {
        let source = format!(
            "module Top() {{ x: f64 = 0.2 where x >= 0.0 && x <= 1.0; }}\n\
             digital for Top {{ on at(1u) {{ target(\"high\", x); require(\"limit\", {limit}); }} }}\n"
        );
        let bench = LibraryBench::of(&source, LibraryBench::transient(2e-6, 1e-6));
        let search = LibrarySearch::optimize("x", &["high"], Objective::default(), 0);
        search.run(&bench.design(), &bench.spec, &BatchOptions::default(), &mut Unwatched)
    }
}

#[test]
fn a_monitor_output_turns_a_violation_into_x() {
    // §22.5.1 rule 4. `d` changes at 38 ns and `clk` rises at 40 ns, inside the 5 ns of `Setup`: `q` is X until the next
    // edge that passes, at 60 ns. At 25 ns `d` never moved (q is L); at 65 ns it has been 1 for 22 ns (q is H).
    let bench = LibraryBench::of(
        "module Top() {\n signal clk: Bit = false;\n signal d: Bit = false;\n signal viol: Bit;\n signal q: Bit<Logic>;\n \
         let setup = Setup(clk, d, viol) { ts: 5n };\n q = if viol { Logic::X } else { Logic::from(d) };\n}\n\
         digital for Top {\n on viol.changed() { emit(\"viol\", v: viol); }\n on at(20n) { clk <- true; }\n on at(25n) { emit(\"q\", isx: q.at(0) == LogicState::X, isone: q.at(0) == LogicState::H); }\n \
         on at(30n) { clk <- false; }\n on at(38n) { d <- true; }\n on at(40n) { clk <- true; }\n \
         on at(45n) { emit(\"q\", isx: q.at(0) == LogicState::X, isone: q.at(0) == LogicState::H); }\n on at(50n) { clk <- false; }\n \
         on at(60n) { clk <- true; }\n on at(65n) { emit(\"q\", isx: q.at(0) == LogicState::X, isone: q.at(0) == LogicState::H); }\n}\n",
        LibraryBench::transient(70e-9, 1e-9),
    );
    let records = bench.records();
    let read: Vec<(bool, bool)> = LibraryReading::on(&records, "q").iter().map(|r| (LibraryReading::flag(r, "isx"), LibraryReading::flag(r, "isone"))).collect();
    assert_eq!(read, [(false, false), (true, false), (false, true)]);
    // §22.5.5 rule 3: the edge of 40 ns is at microstep 1 and `viol` is high from the next one; low again one microstep after
    // the clean edge of 60 ns
    let changes: Vec<(f64, u32, bool)> = LibraryReading::on(&records, "viol")
        .iter()
        .map(|record| (record.time.expect("a time"), record.microstep, LibraryReading::flag(record, "v")))
        .filter(|(time, _, _)| *time > 0.0)
        .collect();
    assert_eq!(changes.len(), 2, "{changes:?}");
    for (found, wanted) in changes.iter().zip([(40e-9, true), (60e-9, false)]) {
        assert!((found.0 - wanted.0).abs() <= 1e-15 && found.1 == 2 && found.2 == wanted.1, "{changes:?}");
    }
}

#[test]
fn a_monitor_runs_at_the_points_of_a_dc_sweep_and_not_at_a_frequency() {
    // §22.5.1 rule 7. `A2D` rises past 0.625 V, so of the points 0, 0.25, 0.5, 0.75 and 1 V the clock rises at 0.75 V alone,
    // and `Never` fails there, once. In `ac` the clock rises once, at the operating point of 1 V; none of the three
    // frequencies writes a check.
    let source = "module Top() {\n signal x: Electrical;\n signal clk: Bit;\n signal bad: Bit = true;\n \
         let v1 = Vsource(x, gnd) { dc: 1.0 };\n let a2d = A2D(x, clk);\n let never = Never(clk, bad);\n}\n";
    let swept = RequestOverrides {
        analysis: Some("dc".into()),
        sweep: Some("v1.dc".into()),
        from: Some(0.0),
        to: Some(1.0),
        step: Some(0.25),
        ..RequestOverrides::default()
    };
    let records = LibraryBench::of(source, swept).records();
    let checks = LibraryReading::on(&records, "checks");
    assert_eq!(checks.len(), 1, "{checks:?}");
    assert_eq!(checks[0].point.as_ref().map(|point| point.value), Some(0.75));
    assert!(!LibraryReading::flag(checks[0], "pass"));

    let small_signal = RequestOverrides {
        analysis: Some("ac".into()),
        from: Some(1e3),
        to: Some(1e5),
        points: Some(3),
        print: vec!["x".into()],
        ..RequestOverrides::default()
    };
    let records = LibraryBench::of(source, small_signal).records();
    let checks = LibraryReading::on(&records, "checks");
    assert_eq!(checks.len(), 1, "{checks:?}");
    assert!(!LibraryReading::flag(checks[0], "pass"));
}

#[test]
fn the_margin_a_target_keeps_is_its_last() {
    // §22.6.3 rule 4: the margins written are 0 (the initial value), 3, 7 and 5; the run keeps 5, not the largest (7), the
    // smallest (0) or the first.
    let bench = LibraryBench::of(
        "module Top() { signal level: Bit<u8> = 0; }\ndigital for Top {\n on at(1u) { level <- 3u8; }\n on at(2u) { level <- 7u8; }\n \
         on at(3u) { level <- 5u8; }\n on level.changed() { target(\"level\", level as f64); }\n}\n",
        LibraryBench::transient(5e-6, 1e-6),
    );
    let mut session = bench.session();
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let verdict = session.verdict();
    assert_eq!(verdict.targets().len(), 1, "{:?}", verdict.targets());
    assert_eq!(TargetMargin::worst(verdict.targets(), "level"), Some(5.0));
}

#[test]
fn a_diode_off_gives_the_table_a_diode_on_gives() {
    // §22.13 rule 12: `off` moves the first iterate and never the answer. A diode behind 1 kOhm from 1 V sits near 0.63 V;
    // held off it would leave the node at 1 V.
    let node = |off: bool| {
        let source = format!(
            "use std::spice::diode::diode::Diode;\nmodule Top() {{\n signal a: Electrical;\n signal mid: Electrical;\n \
             let v1 = Vsource(a, gnd) {{ dc: 1.0 }};\n let r1 = Resistor(a, mid) {{ r: 1k }};\n let d = Diode(mid, gnd) {{ off: {off} }};\n}}\n"
        );
        let bench = LibraryBench::of(&source, LibraryBench::operating_point("mid"));
        let mut session = bench.session();
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        LibraryReading::real(&table.rows[0][table.columns.len() - 1])
    };
    let (on, off) = (node(false), node(true));
    assert!(on > 0.55 && on < 0.7, "{on}");
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("a diode held off", "v(mid)", Coordinate::OperatingPoint), on, off);
}

#[test]
fn a_drive_before_the_analysis_is_an_initial_value() {
    // §23.1 rule 11, "otherwise": with no transient to act in, the host's drive is where the port starts. `changed()` sees
    // one value, `true`; a commit would show `false` first. A session runs one analysis, so a `set` after it is refused.
    let bench = LibraryBench::of(
        "module Watch(in enable: Bit) {}\ndigital for Watch { on enable.changed() { emit(\"saw\", v: enable); } }\n\
         module Top(in enable: Bit) {\n signal mid: Electrical;\n let v1 = Vsource(mid, gnd);\n let r1 = Resistor(mid, gnd) { r: 1k };\n \
         let watch = Watch(enable);\n}\n",
        LibraryBench::operating_point("mid"),
    );
    let mut session = bench.session();
    session.drive("enable", HostValue::Bool(true), At::Now).unwrap_or_else(|f| panic!("{f}"));
    let mut kept = Kept::default();
    session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
    let saw: Vec<bool> = LibraryReading::on(&kept.0, "saw").iter().map(|record| LibraryReading::flag(record, "v")).collect();
    assert_eq!(saw, [true]);
    match session.set("r1.r", HostValue::Real(2e3), At::Now) {
        Err(Failure::Host { code: "P0012", .. }) => {}
        other => panic!("P0012, found {other:?}"),
    }
}

#[test]
fn a_wait_for_a_change_makes_no_time_point() {
    // §23.1 W4. `clk` toggles at 50, 100 and 150 ns, which nothing analog reads; the analog steps are 20 ns, so 50 and 150 ns
    // are no time points and `settle` runs at neither. Waiting for the change suspends there and adds no settle; a wait for
    // the time 50 ns does add one.
    let bench = LibraryBench::of(
        "pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 = 1n; }\n\
         analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\n\
         module Osc(out clk: Bit = false) {}\ndigital for Osc { on clk.changed() { clk <- !clk after 50n; } }\n\
         module Watch() {}\ndigital for Watch { on settle() { emit(\"settled\", t: now()); } }\n\
         module Top() {\n signal a: Electrical;\n signal mid: Electrical;\n signal clk: Bit;\n let v1 = Vsource(a, gnd);\n \
         let r1 = Resistor(a, mid) { r: 1k };\n let c1 = Capacitor(mid, gnd);\n let osc = Osc(clk);\n let watch = Watch();\n}\n",
        LibraryBench::transient(180e-9, 20e-9),
    );
    let uninterrupted = bench.records();
    let uninterrupted = LibraryReading::times(&LibraryReading::on(&uninterrupted, "settled"));
    assert!(!LibraryReading::has_time(&uninterrupted, 50e-9), "{uninterrupted:?}");

    let waits = [Wait::Change("clk".into())];
    let (mut session, mut kept, mut suspended) = (bench.session(), Kept::default(), Vec::new());
    loop {
        let stop = session.run_until(&waits, None, &mut kept).unwrap_or_else(|f| panic!("{f}"));
        match stop.reason {
            StopReason::Wait { .. } => suspended.push(stop.at.time),
            _ => break,
        }
    }
    for edge in [50e-9, 100e-9, 150e-9] {
        assert!(LibraryReading::has_time(&suspended, edge), "{edge} in {suspended:?}");
    }
    // the solver lands on each edge (W4), so the steps after one are its own to choose; no edge is a settle
    let waited = LibraryReading::times(&LibraryReading::on(&kept.0, "settled"));
    for edge in [50e-9, 100e-9, 150e-9] {
        assert!(!LibraryReading::has_time(&waited, edge), "{edge} in {waited:?}");
    }
    assert!(LibraryReading::has_time(&waited, 180e-9), "the end settles: {waited:?}");

    let (mut session, mut kept) = (bench.session(), Kept::default());
    session.run_until(&[Wait::Time(50e-9)], None, &mut kept).unwrap_or_else(|f| panic!("{f}"));
    session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
    let timed = LibraryReading::times(&LibraryReading::on(&kept.0, "settled"));
    assert!(LibraryReading::has_time(&timed, 50e-9), "{timed:?}");
}

#[test]
fn a_host_action_comes_after_the_reaction_of_the_same_microstep() {
    // §23.1 W6. `go` rises at (1 us, 1), where the reaction commits 3 to `level` for (1 us, 2). Suspended there, the host
    // forces 9, due at (1 us, 2) too: the value `level` takes is the host's, and 3 is never seen.
    let bench = LibraryBench::of(
        "module Top() {\n signal go: Bit = false;\n signal level: Bit<u8> = 0;\n}\ndigital for Top {\n on at(1u) { go <- true; }\n \
         on go.rise() { level <- 3u8; }\n on level.changed() { emit(\"saw\", v: level); }\n}\n",
        LibraryBench::transient(2e-6, 1e-6),
    );
    let (mut session, mut kept) = (bench.session(), Kept::default());
    let stop = session.run_until(&[Wait::Rise("go".into())], None, &mut kept).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(stop.at.microstep, 1, "{stop:?}");
    session.force("level", HostValue::Integer(9), At::Now).unwrap_or_else(|f| panic!("{f}"));
    session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
    let saw: Vec<i128> = LibraryReading::on(&kept.0, "saw").iter().map(|record| LibraryReading::integer(record, "v")).collect();
    assert_eq!(saw, [0, 9]);
}

#[test]
fn a_require_bounds_an_optimization() {
    // §23.2 rule 1: the objective alone would take `x` to 1; the `require` holds it at 0.6 or below.
    let report = LibrarySearch::under("x <= 0.6").unwrap_or_else(|f| panic!("{f}"));
    let x = report.best[0].1;
    assert!(x > 0.55 && x <= 0.6, "{x}");

    // a `require` no candidate passes leaves no design
    match LibrarySearch::under("x < 0.0") {
        Err(Failure::Infeasible { constraint, .. }) => assert!(constraint.ends_with("limit"), "{constraint}"),
        other => panic!("an infeasible search, found {other:?}"),
    }
}

#[test]
fn a_search_whose_best_yield_is_zero_fails() {
    // §23.2 rule 7. The trip level `vth` plus an offset of 10 mV sigma must lie within 15 mV of 0.5 V, and `vth` is held at
    // 0.8 or above: 29 sigma away, so no draw of any candidate passes.
    let bench = LibraryBench::of(
        "pub module Comparator(out trip: Bit<f64> = 0.0) { vth: f64 = 0.5; offset: f64 = 0.0; }\n\
         digital for Comparator { on at(1u) { trip <- vth + offset; require(\"trip_window\", (vth + offset - 0.5).abs() < 0.015); } }\n\
         module Top() {\n vth: f64 = 0.9 where vth >= 0.8 && vth <= 1.0;\n signal trip: Bit<f64>;\n let cmp = Comparator(trip) { vth: vth };\n}\n",
        LibraryBench::transient(2e-6, 1e-6),
    );
    let offsets = MonteCarlo {
        draws: 8,
        seed: 11,
        vary: vec![Vary { param: "cmp.offset".into(), distribution: Distribution::Normal { spread: Spread::Absolute(0.01) }, per: DrawScope::Instance }],
        constraints: Vec::new(),
    };
    let search = LibrarySearch::optimize("vth", &[], Objective::Yield, 1);
    let found = search.run_yield(&offsets, &bench.design(), &bench.spec, &BatchOptions::default(), &mut Unwatched);
    match found {
        Err(Failure::Infeasible { constraint, margin, .. }) => assert_eq!((constraint.as_str(), margin), ("yield", 0.0)),
        other => panic!("a search with no design fails, found {other:?}"),
    }
}

#[test]
fn a_d2a_passes_the_small_signal_of_its_supply_by_the_level_of_its_input() {
    // §22.4.1, the table: in a small-signal sweep the output is `1/rout` at `a` with the gain `ramp` from `v(vdd)`. Behind the
    // default 100 ohms into 100 kOhm, 1 V of stimulus on `vdd` reaches `a` as 100/100.1 V with `d` high and as 0 with `d` low.
    for (level, wanted) in [("true", 100.0e3 / 100.1e3), ("false", 0.0)] {
        let source = format!(
            "pub module Stimulus(p: Electrical, n: Electrical) {{}}\nanalog for Stimulus {{ v(p, n) +> 1.8 + ac_stim(1.0); }}\n\
             module Top() {{\n signal vdd: Electrical;\n signal a: Electrical;\n signal d: Bit = {level};\n \
             let supply = Stimulus(vdd, gnd);\n let drive = D2A(d, a, vdd);\n let load = Resistor(a, gnd) {{ r: 100.0e3 }};\n}}\n"
        );
        let request = RequestOverrides { analysis: Some("ac".into()), from: Some(1e3), to: Some(1e3), points: Some(1), print: vec!["a".into()], ..RequestOverrides::default() };
        let table = LibraryBench::of(&source, request).session().run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        let magnitude = LibraryReading::real(&table.rows[0][1]);
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new("a d2a", "mag(a)", Coordinate::Frequency(1e3)), wanted, magnitude);
    }
}

#[test]
fn an_inertial_delay_starts_at_its_default_and_follows_a_sweep() {
    // §22.5.8 rules 6 and 7. `x` is `Mid` below 0.625 V and `High` above it; `Level` starts at `Low`. At `init` the result is
    // still the default; at each point of the sweep, where no time passes to wait `tpd` out, it has followed `x`.
    let source = "#[derive(Repr, PartialEq)]\nenum Level { Low, Mid, High }\nimpl Default for Level { fn default() -> Level { Level::Low } }\n\
         module Top() {\n signal s: Electrical;\n signal q: Bit;\n signal x: Bit<Level>;\n let v1 = Vsource(s, gnd);\n \
         let read = A2D(s, q);\n x = if q { Level::High } else { Level::Mid };\n let y = inertial(x, 5n);\n}\n\
         digital for Top {\n on init() { emit(\"start\", low: y == Level::Low); }\n \
         on settle() { emit(\"y\", high: y == Level::High, mid: y == Level::Mid); }\n}\n";
    let swept = RequestOverrides { analysis: Some("dc".into()), sweep: Some("v1.dc".into()), from: Some(0.0), to: Some(1.0), step: Some(0.5), ..RequestOverrides::default() };
    let records = LibraryBench::of(source, swept).records();
    let start = LibraryReading::on(&records, "start");
    assert!(!start.is_empty() && start.iter().take(1).all(|record| LibraryReading::flag(record, "low")), "{start:?}");
    let seen: Vec<(bool, bool)> = LibraryReading::on(&records, "y").iter().map(|r| (LibraryReading::flag(r, "high"), LibraryReading::flag(r, "mid"))).collect();
    assert_eq!(seen, [(false, true), (false, true), (true, false)]);
}

#[test]
fn a_dc_sweep_ends_where_a_value_makes_a_where_false() {
    // §23.1 rule 5: a `Dc` sweep is one run, so the point `r = 0` of the sweep from 1 to -1 ends it, against `r > 0`
    let swept = RequestOverrides { analysis: Some("dc".into()), sweep: Some("r".into()), from: Some(1.0), to: Some(-1.0), step: Some(-1.0), ..RequestOverrides::default() };
    let bench = LibraryBench::of(
        "module Top() {\n r: f64 = 1.0 where r > 0.0;\n signal a: Electrical;\n let v1 = Vsource(a, gnd);\n let r1 = Resistor(a, gnd) { r: r };\n}\n",
        swept,
    );
    match bench.session().run(&mut Ignore) {
        Err(Failure::Host { code: "E0802", .. }) => {}
        other => panic!("E0802, found {other:?}"),
    }
}

#[test]
fn an_action_after_an_instant_ended_makes_no_second_settle_phase() {
    // §23.1 W6. Stopped at 1 us the instant has ended, its settle phase included. The force opens it again at its next
    // microstep: the reaction sees 9 there, and 1 us has still one settle record and one row.
    let bench = LibraryBench::of(
        "module Top() { signal level: Bit<u8> = 0; }\ndigital for Top {\n on level.changed() { emit(\"saw\", v: level); }\n \
         on settle() { emit(\"settled\", t: now()); }\n}\n",
        LibraryBench::transient(2e-6, 1e-6),
    );
    let (mut session, mut kept) = (bench.session(), Kept::default());
    session.run_until(&[], Some(1e-6), &mut kept).unwrap_or_else(|f| panic!("{f}"));
    session.force("level", HostValue::Integer(9), At::Now).unwrap_or_else(|f| panic!("{f}"));
    let table = session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
    let saw: Vec<(bool, i128)> = LibraryReading::on(&kept.0, "saw")
        .iter()
        .map(|record| (record.microstep > 0 && (record.time.expect("a time") - 1e-6).abs() <= 1e-15, LibraryReading::integer(record, "v")))
        .collect();
    assert_eq!(saw.last(), Some(&(true, 9)), "{saw:?}");
    let settled = LibraryReading::times(&LibraryReading::on(&kept.0, "settled"));
    assert_eq!(settled.iter().filter(|time| (**time - 1e-6).abs() <= 1e-15).count(), 1, "{settled:?}");
    let rows = table.rows.iter().filter(|row| (LibraryReading::real(&row[0]) - 1e-6).abs() <= 1e-15).count();
    assert_eq!(rows, 1, "{table:?}");
}

#[test]
fn a_refused_wait_is_no_failure_and_a_where_refused_at_the_start_of_a_run_is_one() {
    // §23.1 W9. A wait for a time already past is refused and the run goes on.
    let source = "module Top() {\n lo: f64 = 1.0;\n hi: f64 = 2.0 where hi > lo;\n signal a: Electrical;\n let v1 = Vsource(a, gnd);\n \
         let r1 = Resistor(a, gnd) { r: hi };\n}\n";
    let bench = LibraryBench::of(source, LibraryBench::transient(2e-6, 5e-7));
    let mut session = bench.session();
    session.run_until(&[], Some(1e-6), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let state = session.state();
    match session.run_until(&[Wait::Time(5e-7)], None, &mut Ignore) {
        Err(Failure::Host { code: "E0806", .. }) => {}
        other => panic!("E0806, found {other:?}"),
    }
    assert_eq!(session.state(), state);
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));

    // `hi = 1.5` at 1 us holds over `lo = 1`; `lo = 1.8` at the start holds over `hi = 2`. Together they do not, which only the
    // run shows: it fails, and the session with it
    let mut session = bench.session();
    session.set("hi", HostValue::Real(1.5), At::Time(1e-6)).unwrap_or_else(|f| panic!("{f}"));
    session.set("lo", HostValue::Real(1.8), At::Start).unwrap_or_else(|f| panic!("{f}"));
    match session.run(&mut Ignore) {
        Err(Failure::Host { code: "E0802", .. }) => {}
        other => panic!("E0802, found {other:?}"),
    }
    assert_eq!(session.state(), SessionState::Failed);
}

#[test]
fn a_design_with_no_analog_unknown_is_suspended_after_an_instant() {
    // §23.1 W8. Asked at the record of 2 us, the run of a design that is all discrete is suspended after that instant or the
    // next one that runs, and goes on to give every record once.
    let token = CancelToken::new();
    let mut bench = LibraryBench::of(
        "module Top() {}\ndigital for Top {\n on at(1u) { emit(\"tick\", n: 1u8); }\n on at(2u) { emit(\"tick\", n: 2u8); }\n \
         on at(3u) { emit(\"tick\", n: 3u8); }\n on at(4u) { emit(\"tick\", n: 4u8); }\n on at(5u) { emit(\"tick\", n: 5u8); }\n}\n",
        LibraryBench::transient(6e-6, 1e-6),
    );
    bench.spec.options.cancel = Some(token.clone());
    let mut session = bench.session();
    let mut sink = CancellingSink { token: token.clone(), at: 2e-6, records: Vec::new() };
    assert!(matches!(session.run(&mut sink), Err(Failure::Cancelled)));
    match session.state() {
        SessionState::Suspended(at) => assert!(at.time >= 2e-6 - 1e-15 && at.time <= 3e-6 + 1e-15, "{at:?}"),
        other => panic!("suspended, found {other:?}"),
    }
    token.reset();
    sink.at = f64::INFINITY;
    session.run(&mut sink).unwrap_or_else(|f| panic!("{f}"));
    let ticks: Vec<i128> = LibraryReading::on(&sink.records, "tick").iter().map(|record| LibraryReading::integer(record, "n")).collect();
    assert_eq!(ticks, [1, 2, 3, 4, 5]);
}

#[test]
fn a_cancel_ends_an_analysis_at_the_last_instant_and_the_transient_goes_on() {
    // §23.1 W8, the last sentence
    let token = CancelToken::new();
    let mut bench = LibraryBench::of(
        "module Top() {\n signal a: Electrical;\n let v1 = Vsource(a, gnd);\n let r1 = Resistor(a, gnd) { r: 1k };\n}\n",
        LibraryBench::transient(1e-6, 5e-7),
    );
    bench.spec.options.cancel = Some(token.clone());
    let mut session = bench.session();
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let state = session.state();
    token.cancel();
    assert!(matches!(session.analyze_here(RequestAnalysis::Op, &[], &mut Ignore), Err(Failure::Cancelled)));
    assert_eq!(session.state(), state);
    token.reset();
    session.analyze_here(RequestAnalysis::Op, &[], &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    session.continue_to(2e-6).and_then(|()| session.run(&mut Ignore)).unwrap_or_else(|f| panic!("{f}"));
}

#[test]
fn a_let_is_given_at_the_last_instant_only_when_the_run_prints_it() {
    // §23.1 W10: the divider puts 0.5 V on `mid`, so `doubled` is 1 V
    let source = "module Top() {\n signal a: Electrical;\n signal mid: Electrical;\n let v1 = Vsource(a, gnd);\n \
         let r1 = Resistor(a, mid) { r: 1k };\n let r2 = Resistor(mid, gnd) { r: 1k };\n let doubled = v(mid) * 2.0;\n}\n";
    let finished = |print: &str| {
        let request = RequestOverrides { print: vec![print.into()], ..LibraryBench::transient(1e-6, 5e-7) };
        let bench = LibraryBench::of(source, request);
        let mut session = bench.session();
        session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        session
    };
    let entry = vec!["doubled".to_string()];
    let table = finished("doubled").analyze_here(RequestAnalysis::Op, &entry, &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let value = LibraryReading::real(&table.rows[0][table.columns.len() - 1]);
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("a printed let", "doubled", Coordinate::OperatingPoint), 1.0, value);
    match finished("mid").analyze_here(RequestAnalysis::Op, &entry, &mut Ignore) {
        Err(Failure::Host { code: "E0801", .. }) => {}
        other => panic!("E0801, found {other:?}"),
    }
}
