//! The watches of the host's that suspend an instant of the engine, and where a look-ahead lands for them (feature
//! `host-iii`).

use piperine_abi::layout::{HIGH, LOW};
use piperine_device_fixtures::digital::{CallCounts, Counter, DataFlipFlop, Inverter, MultiRecorder, PulseGenerator, SettleRecorder, Timer};
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::host_watch::{EngineHostStop, HostWatch, WatchCondition};
use piperine_digital_solver::observe::ObserveObservation;
use piperine_digital_solver::tick::DigitalTick;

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
        let values = (0..e.0.plan().nets.len()).map(|net| e.0.read(piperine_digital_solver::net::DigitalNetId(net as u32)).to_vec()).collect();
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
