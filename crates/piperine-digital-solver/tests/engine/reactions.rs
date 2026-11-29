//! Running the reactions of one microstep and taking their commits (feature
//! `solver-abi-digital`, SAD-08, SAD-09 AC 8, SAD-10 and SAD-13; abi.md §5 R1
//! to R3, §6 C1 and C4): once per fired event, one snapshot, a commit due at
//! the next microstep or at a tick, a commit that breaks its statement's range
//! or `LATER` bound is a fault, `FINISH`, and a device fault with its site.

use piperine_device_fixtures::digital::{CallCounts, DataFlipFlop, Odd, Rogue, Stub, Timer};
use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_abi::layout::{HIGH, LOW};
use piperine_digital_solver::net::DigitalNetId;
use piperine_digital_solver::observe::{ObservationBuffer, ObserveObservation};
use piperine_digital_solver::plan::DigitalPlan;
use piperine_digital_solver::queue::Queue;
use piperine_digital_solver::settle::SettleCommits;
use piperine_digital_solver::run::{RunAmbient, DirtySet, Fired, FunctionRun, Phase, ReactionRun};
use piperine_digital_solver::store::Store;
use piperine_digital_solver::tick::{TickResolution, DigitalTick};
use piperine_digital_solver::error::DigitalError;

/// One microstep, (tick 5, step 0), of a bound plan.
struct ReactionEnvironment {
    plan: DigitalPlan,
    store: Store,
    dirty: DirtySet,
    queue: Queue,
    observation: ObservationBuffer,
    calls: u32,
}

const AT: (DigitalTick, u32) = (DigitalTick(5), 0);

impl ReactionEnvironment {
    fn new(devices: Vec<Placed<'_>>) -> ReactionEnvironment {
        let plan = PlanBinding::bind_by_name(devices, TickResolution::default()).expect("the fixture plan binds");
        let store = Store::new(&plan.nets);
        let dirty = DirtySet::none(&plan);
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
        let amb = RunAmbient::at(AT.0, 1e-15);
        let r = ReactionRun { plan: &mut self.plan, store: &self.store, samples: &[], ambient: &amb, at: AT, queue: &mut self.queue, observer: &mut self.observation, call: &mut self.calls, settle_commits: &mut SettleCommits::default() }.run(Phase::Microstep);
        self.observation.flush();
        r
    }

    /// Every pending commit as (net name, bytes, due), in due order.
    fn pending(&mut self) -> Vec<(String, Vec<u8>, (DigitalTick, u32))> {
        let mut out = Vec::new();
        while let Some(due) = self.queue.next_due() {
            for p in self.queue.take_due(due) {
                out.push((self.plan.nets[p.net.0 as usize].name.clone(), p.bytes, p.due));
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
    e.fire("global:7");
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
    let (mut queue, mut obs, mut dirty, mut calls) = (Queue::new(), ObservationBuffer::new(), DirtySet::none(&plan), 0);
    let mut plan = plan;
    let id = PlanBinding::net_named(&plan, "o.e0");
    FunctionRun::new(&plan, &mut store, &mut dirty, &mut obs).fire_net(id, AT);
    let amb = RunAmbient::at(AT.0, 1e-6);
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
