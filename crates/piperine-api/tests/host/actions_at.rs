//! `set` and `drive` with a value and a time: before the run, at a time, and where a suspended run is (T18).
#![cfg(unix)]

use piperine_api::{At, Failure, HostValue, NodeSource, Project, RequestOverrides, Session, SessionState, Stop, StopReason, TableCell, Wait};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::{Ignore, Kept};

/// The design of this module: a source, a switch whose body a param selects, and a counter of the rises of `go`.
const DESIGN: &str = "\
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
pub module Sw(a: Electrical, b: Electrical) { short: f64 = 1.0; }
analog for Sw { if short > 0.5 { v(a, b) +> 0.25; } else { i(a, b) +> 0.0; } }
module Counter(in go: Bit, out count: Bit<u8> = 0) {}
digital for Counter { on go.rise() { count <- count + 1; emit(\"edge\", t: now(), count: count); } }
module Top(in go: Bit = false, out count: Bit<u8>) {
    signal a: Electrical;
    signal b: Electrical;
    let v1 = Vsource(a, gnd) { dc: 1.0 };
    let r1 = Resistor(a, b) { r: 1k };
    let m = Sw(b, gnd);
    let ctr = Counter(go, count);
}
";

/// A top with a port and a param of each kind the four older calls wrote, and a node port the host sources.
const KINDS: &str = "\
module Load(p: Electrical) { g: f64 = 1m where g > 0.0; }
analog for Load { i(p, gnd) +> v(p, gnd) * g; }
module Top(in level: Bit<u8> = 0, in bus: Bit<Logic<4>> = logic(\"0000\"), out held: Bit<u32>, out kept: Bit<Logic<4>>, p: Electrical) {
    n: u32 = 4;
    pat: Logic<4> = logic(\"0000\");
    held = n;
    kept = pat;
    let load = Load(p);
}
";

/// The sessions of this module and what the tests read of them.
struct Actions;

impl Actions {
    /// A session of `design` for `analysis`.
    fn session(design: &str, analysis: &str, extra: RequestOverrides) -> Session {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("bench.msl");
        std::fs::write(&file, design).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some(analysis.into()), ..extra };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }

    /// A transient of 1 us of `DESIGN` that prints `a` and `count` every 100 ns.
    fn transient() -> Session {
        let print = vec!["a".to_string(), "count".to_string()];
        Actions::session(DESIGN, "transient", RequestOverrides { stop: Some(1e-6), max_step: Some(5e-8), print_step: Some(1e-7), print, ..RequestOverrides::default() })
    }

    /// Runs `session` until the first of `waits`.
    fn until(session: &mut Session, waits: &[Wait]) -> Stop {
        session.run_until(waits, None, &mut Ignore).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The code and the message of a refusal.
    fn refusal(refused: Result<(), Failure>) -> (&'static str, String) {
        match refused {
            Err(Failure::Host { code, message }) => (code, message),
            other => panic!("a refusal with a code, found {other:?}"),
        }
    }

    /// The value of the signal `name` of an operating point.
    fn value(session: &mut Session, name: &str) -> TableCell {
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        table.rows.iter().find(|row| row[0] == TableCell::Text(name.to_string())).unwrap_or_else(|| panic!("no {name} in {table:?}"))[1].clone()
    }

    /// The real `cell` holds.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }
}

#[test]
fn an_action_now_lands_at_the_next_microstep() {
    // HIII-09, AC 34: suspended at (400 ns, 0), a drive now is a change at (400 ns, 1), and a set now holds from the next step on
    let mut session = Actions::transient();
    let paused = Actions::until(&mut session, &[Wait::Time(4e-7)]);
    assert_eq!(session.state(), SessionState::Suspended(paused.at));
    session.drive("go", HostValue::Bool(true), At::Now).expect("a drive now");
    session.set("v1.dc", HostValue::Real(2.0), At::Now).expect("a set now");
    let risen = Actions::until(&mut session, &[Wait::Rise("go".into())]);
    assert_eq!(risen.reason, StopReason::Wait { index: 0, record: None });
    assert_eq!((risen.at.time, risen.at.microstep), (paused.at.time, paused.at.microstep + 1));
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    for row in &table.rows {
        let (time, volts) = (Actions::real(&row[0]), Actions::real(&row[1]));
        if time < 3.5e-7 {
            assert!((volts - 1.0).abs() < 1e-9, "the old value at {time:e} s: {volts}");
        } else if time > 4.5e-7 {
            assert!((volts - 2.0).abs() < 1e-9, "the new value at {time:e} s: {volts}");
        }
    }
    assert_eq!(table.rows.last().expect("a row")[2], TableCell::Integer(1), "one rise was counted");
}

#[test]
fn an_action_later_lands_as_one_given_before_the_run() {
    // HIII-09, AC 35: the same drive and the same set at 600 ns, given before the run and while suspended at 200 ns, land at
    // microstep 0 of 600 ns and give the same records
    let act = |session: &mut Session| {
        session.drive("go", HostValue::Bool(true), At::Time(6e-7)).expect("a drive later");
        session.set("v1.dc", HostValue::Real(2.0), At::Time(6e-7)).expect("a set later");
    };
    let finish = |session: &mut Session| {
        let risen = Actions::until(session, &[Wait::Rise("go".into())]);
        let mut kept = Kept::default();
        let table = session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        (risen, table, kept.0)
    };
    let mut before = Actions::transient();
    act(&mut before);
    let (risen_before, table_before, _) = finish(&mut before);
    let mut suspended = Actions::transient();
    Actions::until(&mut suspended, &[Wait::Time(2e-7)]);
    act(&mut suspended);
    let (risen_suspended, table_suspended, _) = finish(&mut suspended);
    assert_eq!(risen_before.at.microstep, 0);
    assert!((risen_before.at.time - 6e-7).abs() <= 1e-15, "{risen_before:?}");
    assert_eq!(risen_suspended.at, risen_before.at);
    assert_eq!(table_before.rows.len(), table_suspended.rows.len());
    for (one, other) in table_before.rows.iter().zip(&table_suspended.rows) {
        assert_eq!(one[2], other[2], "the count at {:?}", one[0]);
        assert!((Actions::real(&one[1]) - Actions::real(&other[1])).abs() < 1e-9, "{one:?} and {other:?}");
    }
    // a time before the instant the run is at, and one after its stop, are refused and change nothing
    let mut session = Actions::transient();
    Actions::until(&mut session, &[Wait::Time(4e-7)]);
    for at in [At::Start, At::Time(1e-7), At::Time(2e-6)] {
        let (code, message) = Actions::refusal(session.drive("go", HostValue::Bool(true), at));
        assert_eq!(code, "E0806", "{at:?}");
        assert!(message.contains("`go`"), "{message}");
    }
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.last().expect("a row")[2], TableCell::Integer(0), "no refused drive landed");
}

#[test]
fn a_structural_set_while_suspended_is_e0803() {
    // HIII-09, AC 36: `short` selects the body of the switch
    let mut session = Actions::transient();
    let paused = Actions::until(&mut session, &[Wait::Time(4e-7)]);
    for at in [At::Now, At::Time(6e-7)] {
        let (code, message) = Actions::refusal(session.set("m.short", HostValue::Real(0.0), at));
        assert_eq!(code, "E0803", "{at:?}");
        assert!(message.contains("Top.m.short"), "{message}");
    }
    assert_eq!(session.state(), SessionState::Suspended(paused.at), "a refusal changes nothing");
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
}

#[test]
fn one_set_and_one_drive_replace_four_calls() {
    // HIII-16, AC 56: what `set_at`, `set_text`, `drive_pattern` and `source_at` wrote, and the code of each refusal they had
    let open = |analysis: &str| {
        let transient = analysis == "transient";
        let extra = RequestOverrides { stop: transient.then_some(1e-6), max_step: transient.then_some(5e-8), print_step: transient.then_some(1e-7), print: vec![], ..RequestOverrides::default() };
        let mut session = Actions::session(KINDS, analysis, extra);
        session.source("p", NodeSource::dc(1.0)).expect("a source");
        session
    };
    let mut session = open("op");
    session.set("load.g", HostValue::Real(2e-3), At::Start).expect("a real");
    session.set("Top.n", HostValue::Integer(9), At::Start).expect("an integer, exact");
    session.set("Top.pat", HostValue::Pattern("10xz".into()), At::Now).expect("a pattern; now is before the run");
    session.drive("level", HostValue::Integer(7), At::Start).expect("an integer port");
    session.drive("bus", HostValue::Pattern("z01x".into()), At::Start).expect("a four-state port");
    session.drive("p", HostValue::Real(3.0), At::Start).expect("a sourced node port");
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let cell = |name: &str| table.rows.iter().find(|row| row[0] == TableCell::Text(name.to_string())).unwrap_or_else(|| panic!("no {name} in {table:?}"))[1].clone();
    assert_eq!(cell("Top.held"), TableCell::Integer(9));
    assert_eq!(cell("Top.kept"), TableCell::Text("10xz".into()));
    assert_eq!(cell("Top.level"), TableCell::Integer(7));
    assert_eq!(cell("Top.bus"), TableCell::Text("z01x".into()));
    assert!((Actions::real(&cell("Top.p")) - 3.0).abs() < 1e-9, "{table:?}");

    let mut session = open("transient");
    let sets = [
        ("Top.nothing", HostValue::Real(1.0), At::Start, "E0801"),
        ("Top.n", HostValue::Text("six".into()), At::Start, "E0802"),
        ("Top.n", HostValue::Pattern("1010".into()), At::Start, "E0802"),
        ("load.g", HostValue::Real(-1.0), At::Time(5e-7), "E0802"),
        ("Top.pat", HostValue::Pattern("10".into()), At::Start, "E0702"),
        ("load.g", HostValue::Real(1.0), At::Time(-1e-9), "E0806"),
        ("load.g", HostValue::Real(1.0), At::Time(2e-6), "E0806"),
    ];
    for (path, value, at, wanted) in sets {
        assert_eq!(Actions::refusal(session.set(path, value.clone(), at)).0, wanted, "the set of {path} to {value:?} at {at:?}");
    }
    let drives = [
        ("nothing", HostValue::Bool(true), At::Start, "E0801"),
        ("held", HostValue::Integer(1), At::Start, "E0804"),
        ("level", HostValue::Integer(300), At::Start, "E0802"),
        ("level", HostValue::Pattern("1010".into()), At::Start, "E0802"),
        ("bus", HostValue::Pattern("10xq".into()), At::Start, "E0702"),
        ("p", HostValue::Real(f64::NAN), At::Start, "E0802"),
        ("p", HostValue::Bool(true), At::Start, "E0802"),
        ("p", HostValue::Real(1.0), At::Time(-1.0), "E0806"),
        ("level", HostValue::Integer(1), At::Time(2e-6), "E0806"),
    ];
    for (port, value, at, wanted) in drives {
        assert_eq!(Actions::refusal(session.drive(port, value.clone(), at)).0, wanted, "the drive of {port} to {value:?} at {at:?}");
    }
    let mut refused = open("op");
    assert_eq!(Actions::refusal(refused.drive("level", HostValue::Integer(1), At::Time(1e-7))).0, "P0010", "an operating point has no time to land on");
    assert_eq!(Actions::value(&mut refused, "Top.level"), TableCell::Integer(0), "the refusal changed nothing");
}
