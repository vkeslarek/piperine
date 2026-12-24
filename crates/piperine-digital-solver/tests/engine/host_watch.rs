//! The watches of the host's that suspend an instant of the engine, and where a look-ahead lands for them (feature
//! `host-iii`).

use piperine_abi::layout::{HIGH, LOW};
use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_device_fixtures::digital::{BitFaulty, CallCounts, Counter, DataFlipFlop, Inverter, MultiRecorder, PulseGenerator, Setter, SettleRecorder, Timer};
use piperine_digital_solver::advance::DigitalAdvance;
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::host_watch::{EngineHostStop, HostWatch, WatchCondition};
use piperine_digital_solver::landing::{DigitalLandingCause, TimePointRule};
use piperine_digital_solver::limits::DigitalLimits;
use piperine_digital_solver::error::DigitalError;
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};
use piperine_digital_solver::observe::ObserveObservation;
use piperine_digital_solver::plan::DigitalPlan;
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

use super::engine_binding::EngineBinding;

/// An engine a host watches, by the names of its nets.
struct WatchedEngine(EngineDigital);

impl WatchedEngine {
    /// The engine, started and its instant 0 run.
    fn started(engine: EngineDigital) -> WatchedEngine {
        WatchedEngine(EngineBinding::started(engine))
    }

    /// Watches each net of `watches` for its condition, the wait of each its position, and stops at `stop`.
    fn watch(&mut self, watches: &[(&str, WatchCondition)], stop: Option<i64>) {
        let named = watches.iter().enumerate().map(|(wait, (name, condition))| {
            (wait as u32, HostWatch { place: (EngineBinding::net(&self.0, name), None), condition: condition.clone() })
        });
        let named = named.collect();
        self.0.watch_host(named, stop.map(DigitalTick));
    }

    /// Runs one part of the instant `at`: where it suspended for the host, `None` when it ended.
    fn part(&mut self, at: i64, mode: EngineMode) -> Option<EngineHostStop> {
        self.0.run_instant(DigitalTick(at), &[], EngineHorizon::uniform(DigitalTick(i64::MAX)), mode).expect("the instant runs").host_stop
    }

    /// Runs the instant `at` to its end, resumed each time it suspends: each microstep it suspended after, and the waits
    /// that fired there.
    fn instant(&mut self, at: i64) -> Vec<(u32, Vec<u32>)> {
        let mut stops = Vec::new();
        while let Some(stop) = self.part(at, EngineMode::default()) {
            stops.push((stop.microstep, stop.fired));
        }
        stops
    }

    /// Fires the event net `name` at `at`.
    fn fire(&mut self, name: &str, at: i64) {
        let net = EngineBinding::net(&self.0, name);
        self.0.fire(net, DigitalTick(at)).expect("an event net");
    }

    /// Commits `bytes` to `name` at `at`.
    fn commit(&mut self, name: &str, bytes: &[u8], at: i64) {
        let net = EngineBinding::net(&self.0, name);
        self.0.host_commit(net, 0, bytes, DigitalTick(at)).expect("the host may write the net");
    }
}

#[test]
fn a_watch_pending_before_an_analysis_is_pending_after_it() {
    // an analysis at the last instant of a paused run works on a copy of the engine's state: `up` fires and `out` rises
    // there and neither suspends it; put back, the watches and the stop are those the host gave
    let mut e = WatchedEngine::started(EngineBinding::engine(vec![("pulse", PulseGenerator::handle(), vec![("up", "up"), ("out", "out")])]));
    e.watch(&[("up", WatchCondition::Change), ("out", WatchCondition::Rise)], Some(9));
    let aside = e.0.set_aside();
    assert_eq!(e.0.next_due(), None, "the host's stop is not the analysis's");
    e.fire("up", 0);
    assert_eq!(e.instant(0), [], "no watch of the host's suspends the analysis");
    e.0.put_back(aside);
    assert_eq!(e.0.next_due(), Some(DigitalTick(9)), "the stop is waited for again");
    e.fire("up", 5);
    assert_eq!(e.instant(5), [(0, vec![0]), (1, vec![1])], "each watch fires, with the index of its wait");
    assert_eq!(e.instant(9), [(0, vec![])], "the stop suspends its instant");
}

#[test]
fn a_change_an_edge_and_a_value_fire_at_their_microstep() {
    // `out` goes high at microstep 1 of the instant `up` fires in, and low again at microstep 2
    let mut e = WatchedEngine::started(EngineBinding::engine(vec![("pulse", PulseGenerator::handle(), vec![("up", "up"), ("out", "out")])]));
    let watches = [
        ("out", WatchCondition::Change),
        ("out", WatchCondition::Rise),
        ("out", WatchCondition::Fall),
        ("out", WatchCondition::Equals(HIGH.to_vec())),
        ("up", WatchCondition::Change),
    ];
    e.watch(&watches, None);
    e.fire("up", 5);
    assert_eq!(e.instant(5), [(0, vec![4]), (1, vec![0, 1, 3]), (2, vec![0, 2])], "each at the microstep of its change and at no other");
    e.commit("out", &LOW, 6);
    assert_eq!(e.instant(6), [], "a commit of the bytes the net holds is no change");
    // the last call's watches are gone
    e.watch(&[("out", WatchCondition::Fall)], None);
    e.fire("up", 7);
    assert_eq!(e.instant(7), [(2, vec![0])]);

    // the initial value at the start is a change, and no edge
    let mut e = WatchedEngine(EngineBinding::engine(vec![("pulse", PulseGenerator::handle(), vec![("up", "up"), ("out", "out")])]));
    e.0.start().unwrap();
    e.watch(&watches[..4], None);
    assert_eq!(e.instant(0), [(0, vec![0])]);
}

#[test]
fn a_force_and_a_release_fire_the_waits_for_them() {
    // `out` is low and is forced low: nothing changes, and the wait fires at the microstep the force takes effect in
    let mut e = WatchedEngine::started(EngineBinding::engine(vec![("pulse", PulseGenerator::handle(), vec![("up", "up"), ("out", "out")])]));
    let out = EngineBinding::net(&e.0, "out");
    e.watch(&[("out", WatchCondition::Change)], None);
    e.0.watch_forces(vec![7]);
    e.0.host_force(out, None, &LOW, DigitalTick(5)).expect("the net is forced");
    assert_eq!(e.instant(5), [(0, vec![7])]);
    e.0.host_release(out, None, DigitalTick(6)).expect("the net is forced");
    assert_eq!(e.instant(6), [(0, vec![7])]);
    // the waits of the last call are gone
    e.watch(&[], None);
    e.0.host_force(out, None, &LOW, DigitalTick(7)).expect("the net is forced");
    assert_eq!(e.instant(7), []);
}

#[test]
fn a_record_watch_fires_after_the_reactions() {
    let mut e = WatchedEngine::started(EngineBinding::engine(vec![("rec", MultiRecorder::handle(), vec![("go", "go"), ("log", "log")])]));
    CallCounts::reset();
    e.watch(&[("log", WatchCondition::Record)], None);
    e.fire("go", 3);
    assert_eq!(e.part(3, EngineMode::default()), Some(EngineHostStop { fired: vec![0], microstep: 0 }), "at the microstep that emits, once");
    assert_eq!(CallCounts::of("recorder").1, 1, "its reactions ran");
    assert_eq!(e.part(3, EngineMode::default()), None, "the records applied fire nothing more");
    assert_eq!(CallCounts::of("recorder").1, 1, "and no reaction runs again");
    assert_eq!(e.instant(4), [], "nor does a later instant");

    // one emitted in the settle phase, which a resumed instant does not run again
    let settles = EngineMode { settle: true, ..EngineMode::default() };
    let mut e = WatchedEngine::started(EngineBinding::engine(vec![("rec", SettleRecorder::handle(), vec![("log", "log")])]));
    e.0.drain_observations();
    e.watch(&[("log", WatchCondition::Record)], None);
    assert_eq!(e.part(5, settles), Some(EngineHostStop { fired: vec![0], microstep: 0 }));
    assert_eq!(e.part(5, settles), None);
    let records = e.0.drain_observations().into_iter().filter(|o| matches!(o, ObserveObservation::Record { .. })).count();
    assert_eq!(records, 1, "one settle phase, one record");
}

#[test]
fn a_quiet_net_is_watched() {
    // nothing reads `n` for its changes, so the store keeps neither its stamp nor its previous bytes
    let mut e = WatchedEngine::started(EngineBinding::engine(vec![("count", Counter::handle(), vec![("clk", "clk"), ("n", "n")])]));
    let n = EngineBinding::net(&e.0, "n");
    assert!(e.0.plan().nets[n.0 as usize].is_quiet());
    e.watch(&[("n", WatchCondition::Change), ("n", WatchCondition::Equals(vec![2, 0, 0, 0]))], None);
    e.commit("clk", &HIGH, 5);
    assert_eq!(e.instant(5), [(1, vec![0])], "the commit applies at the microstep after the reaction's");
    e.commit("clk", &LOW, 6);
    assert_eq!(e.instant(6), [], "the count does not move at the falling edge");
    e.commit("clk", &HIGH, 7);
    assert_eq!(e.instant(7), [(1, vec![0, 1])]);
    assert_eq!(e.0.read(n), [2, 0, 0, 0]);
}

/// A design whose instants have several microsteps, run watched and not.
struct ResumedRun;

impl ResumedRun {
    /// A clock, the pulses and the flip-flop it drives, and what is observed over six instants of them.
    fn observed(watches: &[(&str, WatchCondition)]) -> (usize, Vec<ObserveObservation>, Vec<Vec<u8>>) {
        let mut e = WatchedEngine::started(EngineBinding::engine(vec![
            ("clock", Timer::handle(), vec![("out", "clk")]),
            ("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "low"), ("q", "q")]),
            ("inv", Inverter::handle(), vec![("a", "q"), ("y", "low")]),
            ("count", Counter::handle(), vec![("clk", "clk"), ("n", "n")]),
        ]));
        e.watch(watches, None);
        let mut stops = 0;
        for _ in 0..6 {
            let at = e.0.next_due().expect("the clock runs");
            stops += e.instant(at.0).len();
        }
        let values = (0..e.0.plan().nets.len()).map(|net| e.0.read(DigitalNetId(net as u32)).to_vec()).collect();
        (stops, e.0.drain_observations(), values)
    }
}

#[test]
fn a_suspended_instant_resumed_gives_the_same_commits() {
    let (none, observed, values) = ResumedRun::observed(&[]);
    let watches = ["clk", "q", "low", "n"].map(|net| (net, WatchCondition::Change));
    let (stops, watched, watched_values) = ResumedRun::observed(&watches);
    assert_eq!(none, 0);
    assert!(stops > 6, "the watched run suspended: {stops}");
    assert_eq!(watched, observed, "the same changes, firings and commits at the same microsteps");
    assert_eq!(watched_values, values);
}

#[test]
fn a_suspended_instant_says_the_microstep_it_stopped_after() {
    // the clock rises at microstep 0 and the count follows at 1: at each stop the engine names the microstep that ran last, and
    // the instant resumed with nothing to do keeps it
    let mut e = WatchedEngine::started(EngineBinding::engine(vec![("count", Counter::handle(), vec![("clk", "clk"), ("n", "n")])]));
    e.watch(&[("clk", WatchCondition::Change), ("n", WatchCondition::Change)], None);
    e.commit("clk", &HIGH, 5);
    for microstep in [0, 1] {
        let stop = e.part(5, EngineMode::default()).expect("a watch fires");
        assert_eq!((stop.microstep, e.0.last_microstep()), (microstep, microstep));
    }
    assert_eq!(e.part(5, EngineMode::default()), None);
    assert_eq!(e.0.last_microstep(), 1);
}

#[test]
fn a_stop_tick_suspends_after_microstep_0_once() {
    let mut e = WatchedEngine::started(EngineBinding::engine(vec![("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")])]));
    e.watch(&[], Some(20));
    assert_eq!(e.0.next_due(), Some(DigitalTick(20)), "the time waited for is due, though nothing else is");
    assert!(!e.0.is_idle_at(DigitalTick(20)) && e.0.is_idle_at(DigitalTick(19)));
    assert_eq!(e.part(20, EngineMode::default()), Some(EngineHostStop { fired: vec![], microstep: 0 }));
    // what the host commits there is due at the microstep the instant goes on at
    e.commit("a", &HIGH, 20);
    assert_eq!(e.part(20, EngineMode::default()), None, "it suspends once");
    let a = ObserveObservation::Change { net: "a".into(), at: (DigitalTick(20), 1), bytes: HIGH.to_vec() };
    assert!(e.0.drain_observations().contains(&a));
    assert_eq!(e.0.next_due(), None, "the time is past");

    // an instant the owner asks to stop at, for a crossing it found there
    e.0.stop_first_microstep(DigitalTick(30));
    assert_eq!(e.instant(30), [(0, vec![])]);
    assert_eq!(e.instant(31), []);
}

#[test]
fn what_the_host_does_after_an_idle_instant_is_at_microstep_1() {
    // the instant ran nothing, and its microstep 0 counts as run: the host acts at (t, n + 1) as after any instant
    let mut e = WatchedEngine::started(EngineBinding::engine(vec![("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")])]));
    e.0.drain_observations();
    assert!(e.0.is_idle_at(DigitalTick(20)));
    e.0.pass_instant(DigitalTick(20));
    assert_eq!(e.0.last_microstep(), 0);
    e.0.reopen(DigitalTick(20), true);
    e.commit("a", &HIGH, 20);
    assert_eq!(e.instant(20), []);
    let change = |net: &str, bytes: &[u8]| ObserveObservation::Change { net: net.into(), at: (DigitalTick(20), 1), bytes: bytes.to_vec() };
    let changes: Vec<ObserveObservation> = e.0.drain_observations().into_iter().filter(|o| matches!(o, ObserveObservation::Change { .. })).collect();
    assert_eq!(changes, [change("a", &HIGH), change("y", &LOW)]);
    assert_eq!(e.0.last_microstep(), 1);
}

/// The look-aheads of a watched engine.
struct WatchedAdvance;

impl WatchedAdvance {
    /// The engine of `devices`, started, whose net `out` the analog side reads.
    fn read_by_analog(devices: Vec<Placed<'_>>, out: &str) -> WatchedEngine {
        let plan = PlanBinding::bind_by_name_with(devices, TickResolution::default(), |nets| {
            nets.iter_mut().filter(|net| net.name == out).for_each(|net| net.analog_reads = true);
        });
        WatchedEngine::started(EngineDigital::new(plan.expect("binds"), DigitalLimits::default(), TimePointRule::default()))
    }

    /// A design whose instant at tick 5 fires `up` at microstep 0 and fails at microstep 1, where the setter's commit
    /// reaches a function that faults.
    fn failing() -> WatchedEngine {
        let mut engine = EngineBinding::engine(vec![("set", Setter::handle(), vec![("up", "up"), ("out", "m")]), ("bad", BitFaulty::handle(), vec![("a", "m"), ("y", "y")])]);
        engine.start().unwrap();
        // the function fails on 0 and on 1
        engine.host_commit(EngineBinding::net(&engine, "m"), 0, &[2], DigitalTick(0)).unwrap();
        EngineBinding::instant(&mut engine, DigitalTick(0));
        let mut e = WatchedEngine(engine);
        e.fire("up", 5);
        e
    }

    /// The landing at `tick` for `cause`.
    fn landing(tick: i64, cause: DigitalLandingCause) -> DigitalAdvance {
        DigitalAdvance::Landing { tick: DigitalTick(tick), cause }
    }
}

#[test]
fn a_look_ahead_lands_only_where_a_watch_fires() {
    let mut e = WatchedEngine::started(EngineBinding::engine(vec![
        ("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")]),
        ("rec", MultiRecorder::handle(), vec![("go", "go"), ("log", "log")]),
    ]));
    for (at, level) in [(5, HIGH), (6, LOW), (7, HIGH)] {
        e.commit("a", &level, at);
    }
    e.fire("go", 8);
    let end = DigitalTick(10);
    let watched = WatchedAdvance::landing(6, DigitalLandingCause::HostWaiter);
    e.watch(&[("a", WatchCondition::Fall), ("log", WatchCondition::Record)], None);
    assert_eq!(e.0.advance(end).unwrap(), watched, "the instant before it, which fires nothing, ran");
    assert_eq!((e.0.checkpoint().now(), e.0.next_due()), (DigitalTick(5), Some(DigitalTick(6))), "the landing is untouched");
    assert_eq!(e.0.read(EngineBinding::net(&e.0, "a")), HIGH, "no commit of it is made");
    assert_eq!(e.0.advance(end).unwrap(), watched, "nor is it lost");
    assert_eq!(e.instant(6), [(0, vec![0])], "run, it suspends where the watch fires");
    assert_eq!(e.0.advance(end).unwrap(), WatchedAdvance::landing(8, DigitalLandingCause::HostWaiter), "a record is known after the reactions");
    e.instant(8);
    assert_eq!(e.0.advance(end).unwrap(), DigitalAdvance::Reached);
    assert!(!DigitalLandingCause::HostWaiter.is_time_point(), "a watched instant is no time point");

    // the time the host waits for is a landing with nothing run, and a time point
    e.watch(&[], Some(12));
    assert_eq!(e.0.advance(DigitalTick(20)).unwrap(), WatchedAdvance::landing(12, DigitalLandingCause::HostStop));
    assert!(DigitalLandingCause::HostStop.is_time_point());
    assert_eq!(e.instant(12), [(0, vec![])]);
    assert_eq!(e.0.advance(DigitalTick(20)).unwrap(), DigitalAdvance::Reached, "it is passed once");
}

#[test]
fn a_watch_hides_no_time_point_and_makes_none() {
    // `up` fires at microstep 0 and the analog side's net changes at microstep 1: the later cause is the one reported
    let mut e = WatchedAdvance::read_by_analog(vec![("set", Setter::handle(), vec![("up", "up"), ("out", "out")]), ("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")])], "out");
    e.watch(&[("up", WatchCondition::Change)], None);
    e.fire("up", 5);
    assert_eq!(e.0.advance(DigitalTick(9)).unwrap(), WatchedAdvance::landing(5, DigitalLandingCause::AnalogReadChanged));
    assert_eq!(e.instant(5), [(0, vec![0])]);

    // a reaction that may reach the analog side and changes nothing there runs ahead, watched or not
    e.watch(&[("a", WatchCondition::Change)], None);
    e.fire("up", 10);
    assert_eq!(e.0.advance(DigitalTick(20)).unwrap(), DigitalAdvance::Reached, "a watch does not bring the declared rule");
}

#[test]
fn a_failure_after_a_watch_fired_lands_for_the_watch() {
    let unwatched = WatchedAdvance::failing().0.advance(DigitalTick(9)).expect_err("the instant fails");
    assert!(matches!(unwatched, DigitalError::Fault { code: 7, .. }), "{unwatched}");

    let mut e = WatchedAdvance::failing();
    e.watch(&[("up", WatchCondition::Change)], None);
    assert_eq!(e.0.advance(DigitalTick(9)).unwrap(), WatchedAdvance::landing(5, DigitalLandingCause::HostWaiter), "the host is told of the watch first");
    assert_eq!(e.part(5, EngineMode::default()), Some(EngineHostStop { fired: vec![0], microstep: 0 }), "the landing was untouched");
    let failed = e.0.run_instant(DigitalTick(5), &[], EngineHorizon::uniform(DigitalTick(i64::MAX)), EngineMode::default()).expect_err("resumed, the instant fails");
    assert_eq!(failed, unwatched, "as the unwatched one does");
}

#[test]
fn a_whole_array_is_watched() {
    // a net nothing tracks is watched the same way: the elements keep their own stamps
    for quiet in [false, true] {
        let lines = DigitalNetSpec { quiet, ..DigitalNetSpec::array("lines", 1, 1, 4) };
        let plan = DigitalPlan::bind(vec![lines], Vec::new(), TickResolution::default()).expect("binds");
        let mut e = WatchedEngine(EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default()));
        e.0.start().unwrap();
        let lines = DigitalNetId(0);
        let watches = [
            (None, WatchCondition::Change),
            (None, WatchCondition::Equals(vec![0, 0, 1, 0])),
            (Some(2), WatchCondition::Change),
            (Some(1), WatchCondition::Rise),
        ];
        let watches = watches.into_iter().enumerate().map(|(wait, (element, condition))| (wait as u32, HostWatch { place: (lines, element), condition }));
        e.0.watch_host(watches.collect(), None);
        assert_eq!(e.instant(0), [(0, vec![0, 2])], "the initial value is a change of every element, and no edge (quiet: {quiet})");
        e.0.host_commit_element(lines, 2, 0, &HIGH, DigitalTick(5)).unwrap();
        assert_eq!(e.instant(5), [(0, vec![0, 1, 2])], "one element changes the array (quiet: {quiet})");
        e.0.host_commit_element(lines, 1, 0, &HIGH, DigitalTick(6)).unwrap();
        assert_eq!(e.instant(6), [(0, vec![0, 3])], "and only the watches it concerns fire (quiet: {quiet})");
        e.0.host_commit_element(lines, 1, 0, &HIGH, DigitalTick(7)).unwrap();
        assert_eq!(e.instant(7), [], "the bytes it holds are no change (quiet: {quiet})");
    }
}
