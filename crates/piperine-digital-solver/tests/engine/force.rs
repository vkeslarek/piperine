//! A force of the host's over a net of the engine: its writers, a rewind, an element, a cycle (feature `host-iii`).

use piperine_abi::layout::{HIGH, LOW};
use piperine_device_fixtures::digital::{And2, CallCounts, Counter, DataFlipFlop, DriveDisjunction, Inverter, Setter};
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::error::DigitalError;
use piperine_digital_solver::landing::TimePointRule;
use piperine_digital_solver::limits::DigitalLimits;
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};
use piperine_digital_solver::observe::ObserveObservation;
use piperine_digital_solver::pin_tables::PinTables;
use piperine_digital_solver::plan::{DigitalBinding, DigitalInstancePlan, DigitalPlan};
use piperine_digital_solver::store::Store;
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

use super::engine_binding::EngineBinding;

/// A net of two bytes.
const PAIR: DigitalNetId = DigitalNetId(0);
/// An array net of four elements of one byte, each 5 at first.
const LINES: DigitalNetId = DigitalNetId(1);

/// The stores the tests of the overlay write.
struct ForcedStore;

impl ForcedStore {
    /// A store of `PAIR`, holding `[1, 2]`, and `LINES`, in the microstep after.
    fn store() -> Store {
        let lines = DigitalNetSpec { initial_value: vec![5], ..DigitalNetSpec::array("lines", 1, 1, 4) };
        let mut store = Store::new(&[DigitalNetSpec::discrete("pair", 2, 1), lines]);
        assert!(store.write(PAIR, 0, &[1, 2]));
        store.begin_microstep();
        store
    }

    /// Forces `net`, or its `element`, to `bytes`, over what its writers gave it.
    fn force(store: &mut Store, net: DigitalNetId, element: Option<u64>, bytes: &[u8]) {
        let under = store.lift_force(net, element).unwrap_or_else(|| store.value_at(net, element).to_vec());
        match element {
            Some(element) => store.write_element(net, element, 0, bytes),
            None => store.write(net, 0, bytes),
        };
        store.lay_force(net, element, under);
    }
}

#[test]
fn a_write_under_a_force_reports_no_change() {
    let mut store = ForcedStore::store();
    ForcedStore::force(&mut store, PAIR, None, &[8, 9]);
    assert_eq!((store.value(PAIR), store.previous(PAIR)), (&[8u8, 9][..], &[1u8, 2][..]), "the force is a change of the net");
    assert_eq!(store.written(PAIR, None), [1, 2], "what the writers gave is under it");

    store.begin_microstep();
    assert!(!store.write(PAIR, 1, &[7]), "a write under the force is no change");
    assert!(!store.changed(PAIR));
    assert_eq!(store.value(PAIR), [8, 9], "nor is it read");
    assert_eq!(store.written(PAIR, None), [1, 7], "the byte not written keeps the writers' value, not the forced one");

    assert_eq!(store.lift_force(PAIR, None), Some(vec![1, 7]));
    assert_eq!(store.lift_force(PAIR, None), None, "one release ends the force");
    assert!(store.write(PAIR, 0, &[1, 7]), "and a write is a change again");
    assert_eq!(store.previous(PAIR), [8, 9]);
}

#[test]
fn a_rewind_takes_back_a_force() {
    let mut store = ForcedStore::store();
    let clean = store.clone();
    // a force and a write under it
    let mark = store.mark();
    ForcedStore::force(&mut store, PAIR, None, &[8, 9]);
    store.write(PAIR, 0, &[3]);
    store.rewind(&mark);
    store.release(mark);
    assert_eq!(store, clean, "no force is left");
    assert!(store.write(PAIR, 0, &[4]), "a write is seen");

    // a write under a force made before the mark, a second force and the release
    ForcedStore::force(&mut store, PAIR, None, &[8, 9]);
    let forced = store.clone();
    let mark = store.mark();
    store.begin_microstep();
    store.write(PAIR, 0, &[3]);
    ForcedStore::force(&mut store, PAIR, None, &[6, 6]);
    assert_eq!(store.lift_force(PAIR, None), Some(vec![3, 2]));
    store.rewind(&mark);
    store.release(mark);
    assert_eq!(store, forced, "the first force lies over the net again");
    assert_eq!((store.value(PAIR), store.written(PAIR, None)), (&[8u8, 9][..], &[4u8, 2][..]));
}

#[test]
fn one_element_is_forced_alone() {
    let mut store = ForcedStore::store();
    ForcedStore::force(&mut store, LINES, Some(2), &[1]);
    assert_eq!(store.element_value(LINES, 2), [1]);
    assert_eq!(store.written(LINES, Some(2)), [5], "the element's initial value is under it");
    store.begin_microstep();
    assert!(!store.write_element(LINES, 2, 0, &[7]), "the forced element does not move");
    assert!(!store.element_changed(LINES, 2));
    assert!(store.write_element(LINES, 1, 0, &[7]), "its neighbour does");
    assert_eq!([0, 1, 2, 3].map(|element| store.element_value(LINES, element)[0]), [5, 7, 1, 5]);
    assert_eq!(store.lift_force(LINES, Some(2)), Some(vec![7]));
}

/// An engine whose nets the host forces by name.
struct ForcedEngine(EngineDigital);

impl ForcedEngine {
    /// The engine, started, its instant 0 run and its observations drained.
    fn started(engine: EngineDigital) -> ForcedEngine {
        let mut engine = EngineBinding::started(engine);
        engine.drain_observations();
        ForcedEngine(engine)
    }

    /// Forces `name` to `bytes` at `at` and runs that instant: the event nets that fired.
    fn force(&mut self, name: &str, bytes: &[u8], at: i64) -> Vec<DigitalNetId> {
        let net = EngineBinding::net(&self.0, name);
        self.0.host_force(net, None, bytes, DigitalTick(at)).expect("the net may be forced");
        EngineBinding::instant(&mut self.0, DigitalTick(at)).fired
    }

    /// Releases `name` at `at` and runs that instant.
    fn release(&mut self, name: &str, at: i64) {
        let net = EngineBinding::net(&self.0, name);
        self.0.host_release(net, None, DigitalTick(at)).expect("the net is forced");
        EngineBinding::instant(&mut self.0, DigitalTick(at));
    }

    /// Commits `bytes` at `offset` of `name` at `at` and runs that instant.
    fn commit(&mut self, name: &str, offset: u32, bytes: &[u8], at: i64) {
        let net = EngineBinding::net(&self.0, name);
        self.0.host_commit(net, offset, bytes, DigitalTick(at)).expect("the host may write the net");
        EngineBinding::instant(&mut self.0, DigitalTick(at));
    }

    /// The bytes of `name`.
    fn value(&self, name: &str) -> &[u8] {
        self.0.read(EngineBinding::net(&self.0, name))
    }

    /// The changes, the forces and the releases of `name` since the last call, in order.
    fn seen(&mut self, name: &str) -> Vec<ObserveObservation> {
        let named = |o: &ObserveObservation| {
            matches!(o, ObserveObservation::Change { net, .. } | ObserveObservation::Force { net, .. } | ObserveObservation::Release { net, .. } if net == name)
        };
        self.0.drain_observations().into_iter().filter(named).collect()
    }

    /// The change of `name` to `bytes` at microstep 0 of `at`.
    fn change(name: &str, bytes: &[u8], at: i64) -> ObserveObservation {
        ObserveObservation::Change { net: name.to_string(), at: (DigitalTick(at), 0), bytes: bytes.to_vec() }
    }
}

#[test]
fn a_forced_carrier_holds_and_its_change_fires() {
    // HIII-01 AC 1 and AC 2: from microstep 0 of the force the net has the value, `changed()` fires, and no write moves it
    let mut e = ForcedEngine::started(EngineBinding::engine(vec![
        ("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")]),
        ("inv", Inverter::handle(), vec![("a", "clk"), ("y", "low")]),
    ]));
    let rise = EngineBinding::net(&e.0, "ff.rise");
    assert!(e.force("clk", &HIGH, 5).contains(&rise), "a force that moves the net is an edge of it");
    assert_eq!((e.value("clk"), e.value("low")), (&HIGH[..], &LOW[..]), "its readers read the forced value");
    let forced = ObserveObservation::Force { net: "clk".into(), at: (DigitalTick(5), 0), bytes: HIGH.to_vec() };
    assert_eq!(e.seen("clk"), [ForcedEngine::change("clk", &HIGH, 5), forced]);

    e.commit("clk", 0, &LOW, 7);
    assert_eq!((e.value("clk"), e.value("low")), (&HIGH[..], &LOW[..]), "a commit does not move it");
    assert_eq!(e.seen("clk"), [], "and is no change of it");
}

#[test]
fn a_release_gives_what_the_drives_resolve_to() {
    // HIII-01 AC 2 and AC 3: the net takes the value its writers last gave it, not the one it had when it was forced
    let mut e = ForcedEngine::started(EngineBinding::engine(vec![
        ("first", Inverter::handle(), vec![("a", "a"), ("y", "m")]),
        ("second", Inverter::handle(), vec![("a", "m"), ("y", "y")]),
    ]));
    assert_eq!(e.value("m"), HIGH);
    e.force("m", &HIGH, 5);
    assert_eq!(e.seen("m").len(), 1, "a force to the value the net has is observed and is no change");
    e.commit("a", 0, &HIGH, 6);
    assert_eq!((e.value("m"), e.value("y")), (&HIGH[..], &LOW[..]), "its driver now gives low, and the net holds");
    assert_eq!(e.seen("m"), []);
    e.release("m", 8);
    assert_eq!((e.value("m"), e.value("y")), (&LOW[..], &HIGH[..]), "released, it is what its driver gives");
    let released = ObserveObservation::Release { net: "m".into(), at: (DigitalTick(8), 0) };
    assert_eq!(e.seen("m"), [ForcedEngine::change("m", &LOW, 8), released], "the release is a change of the net");
}

#[test]
fn a_second_force_replaces_and_one_release_ends() {
    // HIII-01 AC 4, HIII-04 AC 6
    let mut e = ForcedEngine::started(EngineBinding::engine(vec![("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")])]));
    let y = EngineBinding::net(&e.0, "y");
    e.force("y", &LOW, 5);
    e.force("y", &[7], 6);
    assert_eq!(e.value("y"), [7], "the second force replaces the first");
    e.release("y", 7);
    assert_eq!(e.value("y"), HIGH, "one release ends both");
    let refused = e.0.host_release(y, None, DigitalTick(8)).expect_err("nothing forces the net");
    assert!(matches!(&refused, DigitalError::HostWrite { net, reason } if net == "y" && reason.contains("not forced")), "{refused:?}");
    assert_eq!(e.0.next_due(), None, "a refused release queues nothing");

    // two actions of one instant: the last decides, and the net changes once
    e.seen("y");
    e.0.host_force(y, None, &[7], DigitalTick(9)).unwrap();
    e.0.host_force(y, None, &LOW, DigitalTick(9)).unwrap();
    EngineBinding::instant(&mut e.0, DigitalTick(9));
    assert_eq!(e.value("y"), LOW);
    let seen = e.seen("y");
    assert_eq!(seen.iter().filter(|o| matches!(o, ObserveObservation::Change { .. })).count(), 1, "{seen:?}");
    assert_eq!(seen.iter().filter(|o| matches!(o, ObserveObservation::Force { .. })).count(), 2, "each force is observed: {seen:?}");
    // a force not yet due is one a later release ends, and no earlier one
    e.release("y", 10);
    e.0.host_force(y, None, &LOW, DigitalTick(20)).unwrap();
    assert!(e.0.host_release(y, None, DigitalTick(15)).is_err());
    assert!(e.0.host_release(y, None, DigitalTick(25)).is_ok());
}

#[test]
fn a_partial_commit_under_a_force_keeps_the_drives_value() {
    let mut e = ForcedEngine::started(EngineBinding::engine(vec![("count", Counter::handle(), vec![("clk", "clk"), ("n", "n")])]));
    e.commit("n", 0, &[1, 2, 3, 4], 4);
    e.force("n", &[9; 4], 5);
    e.commit("n", 1, &[7], 6);
    assert_eq!(e.value("n"), [9; 4]);
    e.release("n", 7);
    assert_eq!(e.value("n"), [1, 7, 3, 4], "the bytes not committed are the writers', not the forced ones");
    // a commit in the microstep of the force goes under it too
    e.0.host_commit(EngineBinding::net(&e.0, "n"), 0, &[5], DigitalTick(8)).unwrap();
    e.force("n", &[9; 4], 8);
    assert_eq!(e.value("n"), [9; 4]);
    e.release("n", 9);
    assert_eq!(e.value("n"), [5, 7, 3, 4]);
}

#[test]
fn a_relaxing_cycle_settles_on_the_forced_net() {
    // v = d | e, d = not v never settles; with v forced it does, and released it is E0511 again
    let mut engine = EngineBinding::engine(vec![
        ("res", DriveDisjunction::handle(), vec![("d0", "d"), ("d1", "e"), ("v", "v")]),
        ("inv", Inverter::handle(), vec![("a", "v"), ("y", "d")]),
    ]);
    engine.start().unwrap();
    let v = EngineBinding::net(&engine, "v");
    engine.host_force(v, None, &HIGH, DigitalTick(0)).unwrap();
    EngineBinding::instant(&mut engine, DigitalTick(0));
    let mut e = ForcedEngine(engine);
    assert_eq!((e.value("v"), e.value("d")), (&HIGH[..], &LOW[..]), "the cycle settles on the forced level");
    e.force("v", &LOW, 1);
    assert_eq!((e.value("v"), e.value("d")), (&LOW[..], &HIGH[..]), "and follows it");
    e.0.host_release(v, None, DigitalTick(2)).unwrap();
    let error = e.0.run_instant(DigitalTick(2), &[], EngineHorizon::uniform(DigitalTick(i64::MAX)), EngineMode::default()).expect_err("released, it moves for ever");
    assert!(matches!(error, DigitalError::Unsettled { code: "E0511", .. }), "{error}");
}

#[test]
fn the_level_order_is_unchanged() {
    // m = not a, y = a and m: with m forced, each function still runs once, in the order of the design
    let mut e = ForcedEngine::started(EngineBinding::engine(vec![
        ("and", And2::handle(), vec![("a", "a"), ("b", "m"), ("y", "y")]),
        ("inv", Inverter::handle(), vec![("a", "a"), ("y", "m")]),
    ]));
    e.force("m", &HIGH, 5);
    CallCounts::reset();
    e.commit("a", 0, &HIGH, 6);
    assert_eq!((CallCounts::of("inverter").0, CallCounts::of("and2").0), (1, 1), "the driver of the forced net runs, and its reader once");
    assert_eq!(e.value("y"), HIGH, "over the forced value");
    e.release("m", 7);
    assert_eq!((CallCounts::of("inverter").0, CallCounts::of("and2").0), (1, 2), "a release runs the readers alone");
    assert_eq!(e.value("y"), LOW);
}

#[test]
fn a_force_the_engine_cannot_hold_is_refused() {
    let mut e = ForcedEngine::started(EngineBinding::engine(vec![("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")])]));
    let (clock, rise) = (EngineBinding::net(&e.0, "clk"), EngineBinding::net(&e.0, "ff.rise"));
    let cases: [(DigitalNetId, Option<u64>, &[u8], &str); 5] = [
        (rise, None, &[], "event"),
        (clock, None, &[0, 0], "whole value"),
        (clock, None, &[], "whole value"),
        (clock, Some(0), &HIGH, "no such element"),
        (DigitalNetId(999), None, &HIGH, "no such net"),
    ];
    for (net, element, bytes, reason) in cases {
        let refused = e.0.host_force(net, element, bytes, DigitalTick(5)).expect_err(reason).to_string();
        assert!(refused.contains(reason), "{refused}");
    }
    assert_eq!(e.0.next_due(), None, "nothing is queued");
}

/// An array net `lines` of four elements: a setter on the event `go` drives element 1, and an inverter reads it into `y`.
struct ForcedLines;

impl ForcedLines {
    /// The engine, started, its instant 0 run and its observations drained.
    fn started() -> ForcedEngine {
        let nets = vec![DigitalNetSpec::array("lines", 1, 1, 4), DigitalNetSpec::event("go"), DigitalNetSpec::discrete("y", 1, 1)];
        let line = DigitalBinding::ArrayElement { net: DigitalNetId(0), element: 1 };
        let setter = DigitalInstancePlan {
            path: "set".into(),
            handle: Setter::handle(),
            pins: PinTables { continuous: Vec::new(), discrete: vec![line], event: vec![DigitalBinding::Net(DigitalNetId(1))] },
        };
        let inverter = DigitalInstancePlan {
            path: "inv".into(),
            handle: Inverter::handle(),
            pins: PinTables { continuous: Vec::new(), discrete: vec![line, DigitalBinding::Net(DigitalNetId(2))], event: Vec::new() },
        };
        let plan = DigitalPlan::bind(nets, vec![setter, inverter], TickResolution::default()).expect("binds");
        ForcedEngine::started(EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default()))
    }
}

#[test]
fn an_element_is_forced_through_the_engine() {
    // HIII-01 on one element of an array net: its driver goes under the force, its reader reads it, its neighbours move
    let mut e = ForcedLines::started();
    let (lines, go) = (EngineBinding::net(&e.0, "lines"), EngineBinding::net(&e.0, "go"));
    for (element, reason) in [(None, "one element at a time"), (Some(4), "no such element")] {
        let refused = e.0.host_force(lines, element, &HIGH, DigitalTick(5)).expect_err(reason).to_string();
        assert!(refused.contains(reason), "{refused}");
    }
    e.0.host_force(lines, Some(1), &LOW, DigitalTick(5)).unwrap();
    EngineBinding::instant(&mut e.0, DigitalTick(5));
    e.0.fire(go, DigitalTick(6)).unwrap();
    e.0.host_commit_element(lines, 2, 0, &HIGH, DigitalTick(6)).unwrap();
    EngineBinding::instant(&mut e.0, DigitalTick(6));
    let elements = |e: &ForcedEngine| [0, 1, 2, 3].map(|element| e.0.read_element(lines, element)[0]);
    assert_eq!((elements(&e), e.value("y")), ([0, 0, 1, 0], &HIGH[..]), "the driven element holds, its neighbour does not");

    assert!(e.0.host_release(lines, Some(2), DigitalTick(7)).is_err(), "the neighbour is not forced");
    e.0.host_release(lines, Some(1), DigitalTick(7)).unwrap();
    EngineBinding::instant(&mut e.0, DigitalTick(7));
    assert_eq!((elements(&e), e.value("y")), ([0, 1, 1, 0], &LOW[..]), "released, it is what its driver gave");
    let expected = [
        ObserveObservation::Force { net: "lines[1]".into(), at: (DigitalTick(5), 0), bytes: LOW.to_vec() },
        ForcedEngine::change("lines[1]", &HIGH, 7),
        ObserveObservation::Release { net: "lines[1]".into(), at: (DigitalTick(7), 0) },
    ];
    assert_eq!(e.seen("lines[1]"), expected);
}

/// A setter whose event suspends the instant it fires in: its commit and what the host does meet at microstep 1.
struct MetCommits;

impl MetCommits {
    /// The setter, its event `up` due at tick 5 and waited for by the host.
    fn due() -> ForcedEngine {
        let mut e = ForcedEngine::started(EngineBinding::engine(vec![("set", Setter::handle(), vec![("up", "up"), ("out", "out")])]));
        let up = EngineBinding::net(&e.0, "up");
        EngineBinding::watch(&mut e.0, &[up]);
        e.0.fire(up, DigitalTick(5)).unwrap();
        e
    }

    /// Runs the instant until it suspends, after microstep 0, the setter's commit of high to `out` pending.
    fn suspend(e: &mut ForcedEngine) {
        assert_eq!(EngineBinding::suspended(&EngineBinding::instant(&mut e.0, DigitalTick(5))), [0]);
    }
}

#[test]
fn a_host_commit_in_a_suspended_instant_follows_the_reactions() {
    // both commits are due at (5, 1); the host made its own after the microstep the reaction ran in, so it is the later
    let mut e = MetCommits::due();
    MetCommits::suspend(&mut e);
    e.commit("out", 0, &LOW, 5);
    assert_eq!(e.value("out"), LOW, "the host's commit wins");
    assert_eq!(e.seen("out"), [], "and the net changes once at most: here not at all");

    // under a force the two meet in the same order, and the release gives the later
    let mut e = MetCommits::due();
    e.0.host_force(EngineBinding::net(&e.0, "out"), None, &[7], DigitalTick(5)).unwrap();
    MetCommits::suspend(&mut e);
    e.commit("out", 0, &[3], 5);
    assert_eq!(e.value("out"), [7], "neither moves the forced net");
    e.release("out", 6);
    assert_eq!(e.value("out"), [3], "the host's commit lies over the reaction's");

    // a force made there follows the reaction's commit too, which lies under it
    let mut e = MetCommits::due();
    MetCommits::suspend(&mut e);
    e.force("out", &LOW, 5);
    assert_eq!(e.value("out"), LOW);
    e.release("out", 6);
    assert_eq!(e.value("out"), HIGH, "the reaction's value was under the force");
}
