//! Rules of the library and host chapters (§22.3 to §23.3) that only a run through the host library observes: a monitor's
//! output turned into X and monitors in a sweep, the margin a target keeps, a diode's `off`, the host's drives, actions and
//! waits on a running transient, and what an optimization does with a `require` and with a yield of 0. Every expected value
//! is worked out by hand from the source beside it.

use piperine_api::{
    At, BatchOptions, Combine, CompiledDesign, Distribution, DrawScope, Failure, HostValue, Method, MonteCarlo, Objective, Optimize,
    OptimizeReport, Project, Record, RecordField, RequestOverrides, RunSpec, Session, Spread, StopReason, TableCell, TargetMargin, Unwatched, Vary, Wait,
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

    /// The times of the records of `records`, seconds.
    fn times(records: &[&Record]) -> Vec<f64> {
        records.iter().map(|record| record.time.expect("a transient's record has a time")).collect()
    }

    /// Whether `times` has one at `wanted`, to the tick of 1 fs.
    fn has_time(times: &[f64], wanted: f64) -> bool {
        times.iter().any(|time| (time - wanted).abs() <= 1e-15)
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
         digital for Top {\n on at(20n) { clk <- true; }\n on at(25n) { emit(\"q\", isx: q.at(0) == LogicState::X, isone: q.at(0) == LogicState::H); }\n \
         on at(30n) { clk <- false; }\n on at(38n) { d <- true; }\n on at(40n) { clk <- true; }\n \
         on at(45n) { emit(\"q\", isx: q.at(0) == LogicState::X, isone: q.at(0) == LogicState::H); }\n on at(50n) { clk <- false; }\n \
         on at(60n) { clk <- true; }\n on at(65n) { emit(\"q\", isx: q.at(0) == LogicState::X, isone: q.at(0) == LogicState::H); }\n}\n",
        LibraryBench::transient(70e-9, 1e-9),
    );
    let records = bench.records();
    let read: Vec<(bool, bool)> = LibraryReading::on(&records, "q").iter().map(|r| (LibraryReading::flag(r, "isx"), LibraryReading::flag(r, "isone"))).collect();
    assert_eq!(read, [(false, false), (true, false), (false, true)]);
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
        match table.rows[0].last() {
            Some(TableCell::Real(value)) => *value,
            other => panic!("a potential, found {other:?}"),
        }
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
    session.drive("enable", HostValue::Integer(1), At::Now).unwrap_or_else(|f| panic!("{f}"));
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
    assert_eq!(LibraryReading::times(&LibraryReading::on(&kept.0, "settled")), uninterrupted);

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
