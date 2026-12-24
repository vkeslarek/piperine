//! Force and release of a carrier and of a node, and every refusal of them (T19).
#![cfg(unix)]

use piperine_api::{At, Failure, HostValue, Project, RequestOverrides, Session, SessionState, Table, TableCell, Wait};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// A counter of a 100 ns clock whose enable the model holds true, a bank of flags, a four-state bus, and a port the host
/// drives.
const COUNTER: &str = "\
module Osc(out clk: Bit = false) { f: f64 = 10M where f > 0.0; }
digital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }
module Counter(in clk: Bit, in enable: Bit, out count: Bit<u8> = 0) {}
digital for Counter { on clk.rise() { if enable { count <- count + 1; } } }
module Top(in level: Bit<u8> = 0, out count: Bit<u8>) {
    signal clk: Bit;
    signal enable: Bit = true;
    signal flags: [Bit; 3] = [false; 3];
    signal wires: Bit<Logic<4>> = logic(\"0000\");
    let osc = Osc(clk);
    let ctr = Counter(clk, enable, count);
}
";

/// 1 V behind 1 kOhm on 1 uF: a time constant of 1 ms.
const FILTER: &str = "\
module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c > 0.0; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
module Top() {
    signal a: Electrical;
    signal r#out: Electrical;
    let v1 = Vsource(a, gnd);
    let r1 = Resistor(a, r#out) { r: 1k };
    let c1 = Capacitor(r#out, gnd) { c: 1u };
}
";

/// The sessions of this module and what the tests read of them.
struct Forces;

impl Forces {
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

    /// 3 us of the counter.
    fn counter() -> Session {
        let print = vec!["count".to_string(), "level".to_string()];
        Forces::session(COUNTER, "transient", RequestOverrides { stop: Some(3e-6), max_step: Some(1e-7), print, ..RequestOverrides::default() })
    }

    /// 4 ms of the filter, a step at most a hundredth of its time constant, every accepted step a row.
    fn filter() -> Session {
        let print = vec!["out".to_string()];
        Forces::session(FILTER, "transient", RequestOverrides { stop: Some(4e-3), max_step: Some(1e-5), print, ..RequestOverrides::default() })
    }

    /// The table of the rest of the run.
    fn run(session: &mut Session) -> Table {
        session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The code and the message of a refusal.
    fn refusal(refused: Result<(), Failure>) -> (&'static str, String) {
        match refused {
            Err(Failure::Host { code, message }) => (code, message),
            other => panic!("a refusal with a code, found {other:?}"),
        }
    }

    /// The rows of a table of one real column, `(time, value)`.
    fn waveform(table: &Table) -> Vec<(f64, f64)> {
        let real = |cell: &TableCell| match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        };
        table.rows.iter().map(|row| (real(&row[0]), real(&row[1]))).collect()
    }
}

#[test]
fn a_forced_carrier_holds_from_microstep_zero() {
    // HIII-01, AC 1: `level` is forced to 7 from 1 us; the host's own drive to 3 at 1.5 us goes on under the force and shows at
    // the release
    let mut session = Forces::counter();
    session.force("level", HostValue::Integer(7), At::Time(1e-6)).expect("a force");
    session.drive("level", HostValue::Integer(3), At::Time(1.5e-6)).expect("a drive under the force");
    let forced = session.run_until(&[Wait::Equals("level".into(), HostValue::Integer(7))], None, &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(forced.at.microstep, 0);
    assert!((forced.at.time - 1e-6).abs() <= 1e-15, "{forced:?}");
    session.run_until(&[], Some(2e-6), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(session.read("level").expect("a carrier"), TableCell::Integer(7), "the drive at 1.5 us did not show");
    session.release("Top.level", At::Now).expect("a release");
    let released = session.run_until(&[Wait::Change("level".into())], None, &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert!((released.at.time - 2e-6).abs() <= 1e-15, "{released:?}");
    assert_eq!(session.read("level").expect("a carrier"), TableCell::Integer(3), "what its drive gives");
}

#[test]
fn a_second_force_replaces_the_first_and_one_release_ends_it() {
    // HIII-01, AC 4: `level` is 0 undriven, forced to 7 at 1 us and to 9 at 1.5 us; the release at 2 us gives back the 0, and
    // there is no force left to release
    let mut session = Forces::counter();
    let level = |session: &Session| session.read("level").expect("a carrier");
    session.force("level", HostValue::Integer(7), At::Time(1e-6)).expect("a force");
    session.force("level", HostValue::Integer(9), At::Time(1.5e-6)).expect("a force of what is forced");
    for (stop, held) in [(1.2e-6, 7), (2e-6, 9)] {
        session.run_until(&[], Some(stop), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(level(&session), TableCell::Integer(held), "at {stop:e} s");
    }
    session.release("level", At::Now).expect("one release");
    session.run_until(&[], Some(2.5e-6), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(level(&session), TableCell::Integer(0), "the first force does not come back");
    assert_eq!(Forces::refusal(session.release("level", At::Now)).0, "P0010");
}

#[test]
fn a_force_and_a_release_at_every_stop_leave_what_is_still_to_come() {
    // the session forgets the forces of the past, never one it is still asked of: at each stop the host forces and schedules
    // the release, which ends that force and no other
    let mut session = Forces::counter();
    session.run_until(&[], Some(1e-7), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    for stop in 2..=20 {
        let (now, half, next) = (1e-7 * f64::from(stop - 1), 1e-7 * (f64::from(stop) - 0.5), 1e-7 * f64::from(stop));
        session.force("level", HostValue::Integer(i128::from(stop)), At::Now).unwrap_or_else(|f| panic!("at {now:e} s: {f}"));
        session.release("level", At::Time(half)).unwrap_or_else(|f| panic!("at {now:e} s: {f}"));
        session.force("level", HostValue::Integer(i128::from(stop) + 100), At::Now).unwrap_or_else(|f| panic!("at {now:e} s: {f}"));
        assert_eq!(Forces::refusal(session.release("level", At::Time(next))).0, "P0010", "the release at {half:e} s is still to come");
        session.run_until(&[], Some(half - 1e-9), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(session.read("level").expect("a carrier"), TableCell::Integer(i128::from(stop) + 100));
        session.run_until(&[], Some(next), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(session.read("level").expect("a carrier"), TableCell::Integer(0));
    }
    assert_eq!(Forces::refusal(session.release("level", At::Now)).0, "P0010");
}

#[test]
fn a_counter_held_by_its_enable_counts_twenty() {
    // HIII-01, AC 3: the clock rises at 50, 150, ... ns, 30 times in 3 us; the enable is forced low over 1 to 2 us, 10 rises
    let mut session = Forces::counter();
    session.force("enable", HostValue::Bool(false), At::Time(1e-6)).expect("a force");
    session.release("enable", At::Time(2e-6)).expect("a release");
    let table = Forces::run(&mut session);
    assert_eq!(table.rows.last().expect("a row")[1], TableCell::Integer(20));
}

#[test]
fn a_release_of_what_is_not_forced_is_p0010() {
    // HIII-04, AC 6: nothing is forced, then a force is scheduled at 1 us: a release before it is refused, one after it is not,
    // and a second one is
    let mut session = Forces::counter();
    let (code, message) = Forces::refusal(session.release("enable", At::Time(2e-6)));
    assert_eq!(code, "P0010");
    assert!(message.contains("`enable`"), "{message}");
    session.force("enable", HostValue::Bool(false), At::Time(1e-6)).expect("a force");
    assert_eq!(Forces::refusal(session.release("enable", At::Time(5e-7))).0, "P0010");
    session.release("enable", At::Time(2e-6)).expect("the force is before it");
    assert_eq!(Forces::refusal(session.release("enable", At::Time(2.5e-6))).0, "P0010");
    // the refusals changed nothing: the counter misses the ten rises of 1 to 2 us alone
    assert_eq!(Forces::run(&mut session).rows.last().expect("a row")[1], TableCell::Integer(20));
    // a forceable node nothing holds
    let mut session = Forces::filter();
    session.forceable("out").expect("named before the run");
    let (code, message) = Forces::refusal(session.release("out", At::Time(1e-3)));
    assert_eq!(code, "P0010");
    assert!(message.contains("`out`"), "{message}");
}

#[test]
fn a_path_that_names_nothing_is_e0801() {
    // HIII-04, AC 7: no carrier, and an element past the end of an array of carriers
    let mut session = Forces::counter();
    for path in ["nothing", "flags[3]"] {
        let (code, message) = Forces::refusal(session.force(path, HostValue::Bool(true), At::Start));
        assert_eq!(code, "E0801", "{path}");
        assert!(message.contains(&format!("`{path}`")), "{message}");
    }
    session.force("flags[2]", HostValue::Bool(true), At::Start).expect("one element");
}

#[test]
fn a_value_of_another_type_is_e0802() {
    // HIII-04, AC 8: the refusal names the carrier and the value
    let mut session = Forces::counter();
    for (path, value, shown) in [("enable", HostValue::Integer(1), "1"), ("count", HostValue::Integer(300), "300"), ("count", HostValue::Real(1.5), "1.5"), ("count", HostValue::Pattern("1010".into()), "1010")] {
        let (code, message) = Forces::refusal(session.force(path, value, At::Start));
        assert_eq!(code, "E0802", "{path}");
        assert!(message.contains(&format!("`{path}`")) && message.contains(shown), "{message}");
    }
    assert_eq!(Forces::run(&mut session).rows.last().expect("a row")[1], TableCell::Integer(30), "nothing was forced");
}

#[test]
fn a_text_is_the_pattern_of_a_four_state_carrier() {
    // §22.1.4: a `Logic<N>` reads its text as its pattern, so a text and a pattern force the same value, and a text of another
    // length or alphabet is the same `E0702`
    for value in [HostValue::Text("10xz".into()), HostValue::Pattern("10xz".into())] {
        let mut session = Forces::counter();
        session.force("wires", value.clone(), At::Start).expect("four levels");
        session.run_until(&[], Some(1e-6), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(session.read("wires").expect("a carrier"), TableCell::Text("10xz".into()), "{value:?}");
    }
    let mut session = Forces::counter();
    for value in [HostValue::Text("10x".into()), HostValue::Text("10xq".into()), HostValue::Pattern("10xq".into())] {
        assert_eq!(Forces::refusal(session.force("wires", value.clone(), At::Start)).0, "E0702", "{value:?}");
    }
}

#[test]
fn a_time_outside_the_run_is_e0806() {
    // HIII-04, AC 9: before the start, after the stop, and before the instant a suspended run is at
    let mut session = Forces::counter();
    for at in [At::Time(-1e-9), At::Time(4e-6)] {
        let (code, message) = Forces::refusal(session.force("enable", HostValue::Bool(false), at));
        assert_eq!(code, "E0806", "{at:?}");
        assert!(message.contains("the force of `enable`"), "{message}");
    }
    let paused = session.run_until(&[], Some(1e-6), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    session.force("enable", HostValue::Bool(false), At::Now).expect("a force now");
    for at in [At::Start, At::Time(5e-7), At::Time(4e-6)] {
        assert_eq!(Forces::refusal(session.release("enable", at)).0, "E0806", "{at:?}");
    }
    assert_eq!(session.state(), SessionState::Suspended(paused.at));
}

#[test]
fn a_forced_node_holds_and_recharges() {
    // HIII-02, AC 10: `out` is at 1 V, is held at 0 V over 1 to 2 ms and then recharges by 1 - exp(-(t - 2 ms) / 1 ms)
    let mut session = Forces::filter();
    session.forceable("out").expect("named before the run");
    session.force("out", HostValue::Real(0.0), At::Time(1e-3)).expect("a force");
    session.release("out", At::Time(2e-3)).expect("a release");
    let table = Forces::run(&mut session);
    // the jumps are at 1 ms and 2 ms: a row on one is of either side
    for (time, volts) in Forces::waveform(&table).into_iter().filter(|(time, _)| (time - 1e-3).abs() > 1e-9 && (time - 2e-3).abs() > 1e-9) {
        let wanted = match time {
            before if before < 1e-3 => 1.0,
            held if held < 2e-3 => 0.0,
            after => 1.0 - (-(after - 2e-3) / 1e-3).exp(),
        };
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("forced filter", "v(out)", Coordinate::Time(time)), wanted, volts);
    }
}

#[test]
fn a_node_force_is_a_time_point_and_a_jump() {
    // HIII-02, AC 11: times no step would land on are rows of the run, and the node has the old value before the force and the
    // forced one at the first step after it
    let (start, end) = (1.234_567e-3, 2.345_678e-3);
    let mut session = Forces::filter();
    session.forceable("Top.out").expect("named before the run");
    session.force("out", HostValue::Real(0.25), At::Time(start)).expect("a force");
    session.release("out", At::Time(end)).expect("a release");
    let rows = Forces::waveform(&Forces::run(&mut session));
    for time in [start, end] {
        assert!(rows.iter().any(|(at, _)| (at - time).abs() <= 1e-15), "{time:e} s is a time point");
    }
    let before = rows.iter().rfind(|(time, _)| *time < start - 1e-12).expect("a row before");
    let after = rows.iter().find(|(time, _)| *time > start + 1e-12).expect("a row after");
    ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("before the force", "v(out)", Coordinate::Time(before.0)), 1.0, before.1);
    ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("after the force", "v(out)", Coordinate::Time(after.0)), 0.25, after.1);
}

#[test]
fn a_force_across_a_source_is_e0503() {
    // HIII-02, AC 13: `a` is held by a potential source already, so the force closes a loop of two
    let mut session = Forces::filter();
    session.forceable("a").expect("named before the run");
    session.force("a", HostValue::Real(2.0), At::Time(1e-3)).expect("a force");
    let failure = session.run(&mut Ignore).expect_err("a loop of potentials").to_string();
    assert!(failure.contains("E0503") && failure.contains("Top.a"), "{failure}");
}

#[test]
fn a_node_not_named_is_p0013() {
    // HIII-04, AC 15
    let mut session = Forces::filter();
    let (code, message) = Forces::refusal(session.force("out", HostValue::Real(0.0), At::Time(1e-3)));
    assert_eq!(code, "P0013");
    assert!(message.contains("`out`") && message.contains("forceable"), "{message}");
}

#[test]
fn ground_and_unknown_nodes_are_not_forceable() {
    // HIII-04, AC 16: and a carrier is no node
    let mut session = Forces::filter();
    assert_eq!(Forces::refusal(session.forceable("gnd")).0, "P0010");
    let (code, message) = Forces::refusal(session.forceable("nothing"));
    assert_eq!(code, "E0801");
    assert!(message.contains("`nothing`"), "{message}");
    assert_eq!(Forces::refusal(Forces::counter().forceable("enable")).0, "E0801");
}
