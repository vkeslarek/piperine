//! Running the reactions of one microstep and taking their commits (ABI §8.5, §8.6, §4.3): once per fired event, one snapshot, a commit due at
//! the next microstep or at a tick, a commit that breaks its statement's range
//! or `LATER` bound is a fault, `FINISH`, and a device fault with its site.

use piperine_device_fixtures::digital::{CallCounts, ClockWatch, DataFlipFlop, Lagged, Odd, Rogue, Stub, Timer};
use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_abi::layout::{HIGH, LOW};
use piperine_digital_solver::net::DigitalNetId;
use piperine_digital_solver::observe::{ObservationBuffer, ObserveObservation};
use piperine_digital_solver::plan::DigitalPlan;
use piperine_digital_solver::queue::Queue;
use piperine_digital_solver::settle::SettleCommits;
use piperine_digital_solver::run::{InstantEnvironment, DirtyOrder, Fired, FunctionRun, Phase, ReactionRun};
use piperine_digital_solver::store::Store;
use piperine_digital_solver::tick::{TickResolution, DigitalTick};
use piperine_digital_solver::error::DigitalError;

/// One microstep, (tick 5, step 0), of a bound plan.
struct ReactionEnvironment {
    plan: DigitalPlan,
    store: Store,
    dirty: DirtyOrder,
    queue: Queue,
    observation: ObservationBuffer,
    calls: u32,
}

const AT: (DigitalTick, u32) = (DigitalTick(5), 0);

impl ReactionEnvironment {
    fn new(devices: Vec<Placed<'_>>) -> ReactionEnvironment {
        let plan = PlanBinding::bind_by_name(devices, TickResolution::default()).expect("the fixture plan binds");
        let store = Store::new(&plan.nets);
        let dirty = DirtyOrder::none(&plan);
        ReactionEnvironment { plan, store, dirty, queue: Queue::new(), observation: ObservationBuffer::new(), calls: 0 }
    }

    fn net(&self, name: &str) -> DigitalNetId {
        PlanBinding::net_named(&self.plan, name)
    }

    fn set(&mut self, name: &str, bytes: &[u8]) {
        let id = self.net(name);
        FunctionRun::new(&self.plan, &mut self.store, &mut self.dirty, &mut self.observation).write_net(id, 0, bytes, AT);
    }

    fn fire(&mut self, name: &str) {
        let id = self.net(name);
        FunctionRun::new(&self.plan, &mut self.store, &mut self.dirty, &mut self.observation).fire_net(id, AT);
    }

    fn react(&mut self) -> Result<Fired, DigitalError> {
        self.react_with_horizon(AT.0)
    }

    /// The reactions of the microstep, called with `HORIZON` `horizon` before the other reactions' commits cut it.
    fn react_with_horizon(&mut self, horizon: DigitalTick) -> Result<Fired, DigitalError> {
        let amb = InstantEnvironment { horizon, ..InstantEnvironment::at(AT.0, 1e-15) };
        let r = ReactionRun { plan: &mut self.plan, store: &self.store, samples: &[], ambient: &amb, at: AT, queue: &mut self.queue, observer: &mut self.observation, call: &mut self.calls, settle_commits: &mut SettleCommits::default() }.run(Phase::Microstep);
        self.observation.flush();
        r
    }

    /// Every pending commit as (net name, bytes, due), in due order.
    fn pending(&mut self) -> Vec<(String, Vec<u8>, (DigitalTick, u32))> {
        let mut out = Vec::new();
        while let Some(due) = self.queue.next_due() {
            for p in self.queue.take_due(due) {
                out.push((self.plan.nets[p.net.0 as usize].name.clone(), p.bytes.to_vec(), p.due));
            }
        }
        out
    }
}

#[test]
fn a_reaction_runs_once_when_its_event_fired() {
    // C19
    CallCounts::reset();
    let mut e = ReactionEnvironment::new(vec![("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")])]);
    e.set("d", &HIGH);
    let fired = e.react().unwrap();
    assert_eq!((CallCounts::of("dff").1, fired.ran), (0, 0), "no event fired, no reaction");
    e.fire("ff.rise");
    let fired = e.react().unwrap();
    assert_eq!((CallCounts::of("dff").1, fired.ran), (1, 1));
    assert_eq!(e.pending(), [("q".to_string(), HIGH.to_vec(), (DigitalTick(5), 1))]);

    // two of its events in one microstep still run the reaction once
    CallCounts::reset();
    let mut e = ReactionEnvironment::new(vec![("t", Timer::handle(), vec![("out", "clk")])]);
    e.set("t.half", &1e-8f64.to_le_bytes());
    e.fire("global:11");
    e.fire("t.tick");
    e.react().unwrap();
    assert_eq!(CallCounts::of("timer").1, 1, "start and tick fired together: one run");
}

#[test]
fn reactions_of_one_microstep_read_one_snapshot() {
    // C20: a ring of two flip-flops swaps its values
    let mut e = ReactionEnvironment::new(vec![
        ("a", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "qb"), ("q", "qa")]),
        ("b", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "qa"), ("q", "qb")]),
    ]);
    e.set("qa", &HIGH);
    e.set("qb", &LOW);
    e.fire("a.rise");
    e.fire("b.rise");
    e.react().unwrap();
    let mut got = e.pending();
    got.sort();
    assert_eq!(
        got,
        [("qa".to_string(), LOW.to_vec(), (DigitalTick(5), 1)), ("qb".to_string(), HIGH.to_vec(), (DigitalTick(5), 1))],
        "each read the other's value from before the microstep"
    );
}

#[test]
fn a_zero_delay_commit_applies_at_the_next_microstep() {
    // C21: after <= 0, and a delay that rounds to no advance
    for half in [0.0f64, -1e-9, 0.4e-15] {
        let mut e = ReactionEnvironment::new(vec![("t", Timer::handle(), vec![("out", "clk")])]);
        e.set("t.half", &half.to_le_bytes());
        e.fire("t.tick");
        e.react().unwrap();
        let due: Vec<_> = e.pending().into_iter().map(|p| p.2).collect();
        assert_eq!(due, [(DigitalTick(5), 1), (DigitalTick(5), 1)], "half = {half}");
    }
    // a positive delay is due at the nearest tick, at microstep 0
    let mut e = ReactionEnvironment::new(vec![("t", Timer::handle(), vec![("out", "clk")])]);
    e.set("t.half", &3e-9f64.to_le_bytes());
    e.fire("t.tick");
    e.react().unwrap();
    let due: Vec<_> = e.pending().into_iter().map(|p| p.2).collect();
    assert_eq!(due, [(DigitalTick(5 + 3_000_000), 0), (DigitalTick(5 + 3_000_000), 0)]);
}

#[test]
fn an_infinite_delay_is_never_stored_and_a_nan_delay_is_e0435() {
    let mut e = ReactionEnvironment::new(vec![("t", Timer::handle(), vec![("out", "clk")])]);
    e.set("t.half", &f64::INFINITY.to_le_bytes());
    e.fire("t.tick");
    e.react().unwrap();
    assert!(e.queue.is_empty(), "+inf never comes due");
    let commits = e.observation.list().iter().filter(|o| matches!(o, ObserveObservation::Commit { due: None, .. })).count();
    assert_eq!(commits, 2, "but the commits were made, and observed");

    let mut e = ReactionEnvironment::new(vec![("t", Timer::handle(), vec![("out", "clk")])]);
    e.set("t.half", &f64::NAN.to_le_bytes());
    e.fire("t.tick");
    match e.react() {
        Err(DigitalError::NanDelay { code, instance, statement }) => assert_eq!((code, instance.as_str(), statement), ("E0435", "t", 0)),
        other => panic!("expected E0435, got {other:?}"),
    }
}

#[test]
fn a_commit_outside_its_statement_range_is_a_fault() {
    // C22: three bytes through a two-byte statement
    let mut e = ReactionEnvironment::new(vec![("o", Rogue::handle(), vec![])]);
    e.fire("o.go0");
    match e.react() {
        Err(DigitalError::Fault { message, instance, tick, .. }) => {
            assert_eq!((instance.as_str(), tick), ("o", 5));
            assert!(message.contains("statement 0") && message.contains("reaction 0"), "{message}");
        }
        other => panic!("expected a fault, got {other:?}"),
    }
    // a statement the reaction does not have
    let mut e = ReactionEnvironment::new(vec![("o", Rogue::handle(), vec![])]);
    e.fire("o.go1");
    match e.react() {
        Err(DigitalError::Fault { message, .. }) => assert!(message.contains("statement 9"), "{message}"),
        other => panic!("expected a fault, got {other:?}"),
    }
}

#[test]
fn a_later_commit_below_its_bound_is_a_fault() {
    // C22: the statement promised 1 ns and committed after 0.5 ns
    let mut e = ReactionEnvironment::new(vec![("o", Odd::handle(), vec![])]);
    e.fire("o.e0");
    match e.react() {
        Err(DigitalError::Fault { message, instance, .. }) => {
            assert_eq!(instance, "o");
            assert!(message.contains("statement 0") && message.contains("LATER"), "{message}");
        }
        other => panic!("expected a fault, got {other:?}"),
    }
    // at a resolution of 1 us the flag is dropped at bind, and the same commit is no fault
    let plan = PlanBinding::bind_by_name(vec![("o", Odd::handle(), vec![])], TickResolution { seconds_per_tick: 1e-6 }).unwrap();
    let mut store = Store::new(&plan.nets);
    let (mut queue, mut obs, mut dirty, mut calls) = (Queue::new(), ObservationBuffer::new(), DirtyOrder::none(&plan), 0);
    let mut plan = plan;
    let id = PlanBinding::net_named(&plan, "o.e0");
    FunctionRun::new(&plan, &mut store, &mut dirty, &mut obs).fire_net(id, AT);
    let amb = InstantEnvironment::at(AT.0, 1e-6);
    ReactionRun { plan: &mut plan, store: &store, samples: &[], ambient: &amb, at: AT, queue: &mut queue, observer: &mut obs, call: &mut calls, settle_commits: &mut SettleCommits::default() }.run(Phase::Microstep).expect("no LATER, no bound");
}

#[test]
fn finish_marks_the_instant_final() {
    // C26
    let mut e = ReactionEnvironment::new(vec![("o", Odd::handle(), vec![])]);
    e.fire("o.e1");
    let fired = e.react().unwrap();
    assert!(fired.finish);
    let mut e = ReactionEnvironment::new(vec![("o", Odd::handle(), vec![])]);
    assert!(!e.react().unwrap().finish, "nothing fired");
}

#[test]
fn a_reaction_fault_carries_code_tick_and_instance() {
    let mut e = ReactionEnvironment::new(vec![("o", Odd::handle(), vec![])]);
    e.fire("o.e2");
    match e.react() {
        Err(DigitalError::Fault { code, message, tick, instance }) => {
            assert_eq!((code, message.as_str(), tick, instance.as_str()), (9, "bang", 5, "o"));
        }
        other => panic!("expected a fault, got {other:?}"),
    }
}

#[test]
fn an_irreversible_reaction_is_reported() {
    let mut e = ReactionEnvironment::new(vec![("s", Stub::handle(), vec![])]);
    e.fire("s.go");
    let fired = e.react().unwrap();
    assert!(fired.irreversible);
    assert_eq!(e.pending(), [("s.out".to_string(), HIGH.to_vec(), (DigitalTick(5), 1))]);
}

/// `count` reactions of `Lagged` listening to one net `go`, each committing its own net `out<k>` 2 ns on: a group of reactions on one event.
struct LaggedGroup;

/// A horizon far past every commit the group makes.
const FAR: DigitalTick = DigitalTick(1_000_000_000);

impl LaggedGroup {
    /// The names of the instances and the nets they are placed on.
    fn names(count: usize) -> Vec<(String, String)> {
        (0..count).map(|k| (format!("l{k}"), format!("out{k}"))).collect()
    }

    /// A reaction environment of `count` lagged devices on `go`, `go` fired, and with a clockwatch on `go` when `reader` is set.
    fn environment(names: &[(String, String)], reader: bool) -> ReactionEnvironment {
        let mut devices: Vec<Placed<'_>> =
            names.iter().map(|(instance, out)| (instance.as_str(), Lagged::handle(), vec![("go", "go"), ("out", out.as_str())])).collect();
        if reader {
            devices.push(("cw", ClockWatch::handle(), vec![("go", "go")]));
        }
        let mut e = ReactionEnvironment::new(devices);
        e.fire("go");
        e
    }
}

#[test]
fn only_the_reactions_that_read_horizon_are_called_again() {
    // DP-P2 AC 9: J reactions that do not read HORIZON are called J times, whatever commits are due before their horizon
    let names = LaggedGroup::names(6);
    CallCounts::reset();
    let mut e = LaggedGroup::environment(&names, false);
    assert_eq!(e.react_with_horizon(FAR).unwrap().ran, 6);
    assert_eq!(CallCounts::of("lagged").1, 6, "no reader: one call each");

    // one reader: the J reactions once, the reader once more for each cut of its horizon (the first call, then the cap the scan gave)
    CallCounts::reset();
    let mut e = LaggedGroup::environment(&names, true);
    assert_eq!(e.react_with_horizon(FAR).unwrap().ran, 7);
    assert_eq!((CallCounts::of("lagged").1, CallCounts::of("clockwatch").1), (6, 2), "J calls, and the reader's one re-call");
}

#[test]
fn a_reader_reads_the_cap_the_scan_gave() {
    let names = LaggedGroup::names(3);
    let mut e = LaggedGroup::environment(&names, true);
    e.react_with_horizon(FAR).unwrap();
    let pending = e.pending();
    let due = pending.iter().find(|(net, ..)| net == "out0").expect("a lagged commit is pending").2;
    let seen = &pending.iter().find(|(net, ..)| net == "cw.seen").expect("the reader committed").1;
    assert_eq!(i64::from_le_bytes(seen[8..].try_into().unwrap()), due.0.0 - 1, "the tick before the earliest commit of the others");
}
