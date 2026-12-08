//! The reactions of a microstep come from the readers of the event nets that fired (DP-P4 AC 3): no instance
//! whose events did not fire is looked at, a reaction on two events that both fire runs once, and the settle phase
//! lists its reactions the same way.

use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_device_fixtures::digital::{CallCounts, Settler, Setter, Timer};
use piperine_digital_solver::observe::ObservationBuffer;
use piperine_digital_solver::plan::DigitalPlan;
use piperine_digital_solver::queue::Queue;
use piperine_digital_solver::run::{DirtyOrder, Fired, FunctionRun, InstantEnvironment, Phase, ReactionRun};
use piperine_digital_solver::settle::SettleCommits;
use piperine_digital_solver::store::Store;
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

/// The instant of every microstep these tests run.
const AT: (DigitalTick, u32) = (DigitalTick(5), 0);

/// One microstep of a bound plan: the nets fired in it, then its reactions.
struct FiringMicrostep {
    plan: DigitalPlan,
    store: Store,
    dirty: DirtyOrder,
    queue: Queue,
    observation: ObservationBuffer,
    settle_commits: SettleCommits,
    calls: u32,
}

impl FiringMicrostep {
    /// The microstep of the plan `devices` bind into.
    fn new(devices: Vec<Placed<'_>>) -> FiringMicrostep {
        let plan = PlanBinding::bind_by_name(devices, TickResolution::default()).expect("the fixture plan binds");
        let store = Store::new(&plan.nets);
        let dirty = DirtyOrder::none(&plan);
        FiringMicrostep { plan, store, dirty, queue: Queue::new(), observation: ObservationBuffer::new(), settle_commits: SettleCommits::default(), calls: 0 }
    }

    /// Fires the event net called `name`.
    fn fire(&mut self, name: &str) {
        let net = PlanBinding::net_named(&self.plan, name);
        FunctionRun::new(&self.plan, &mut self.store, &mut self.dirty, &mut self.observation).fire_net(net, AT);
    }

    /// Runs the reactions of the microstep in `phase`.
    fn react(&mut self, phase: Phase) -> Fired {
        let ambient = InstantEnvironment::at(AT.0, 1e-15);
        let mut run = ReactionRun {
            plan: &mut self.plan,
            store: &self.store,
            samples: &[],
            ambient: &ambient,
            at: AT,
            queue: &mut self.queue,
            observer: &mut self.observation,
            call: &mut self.calls,
            settle_commits: &mut self.settle_commits,
        };
        run.run(phase).expect("the fixture reactions run")
    }

    /// Three setters on `a` and five on `b`, each committing its own `out`.
    fn devices_on_two_nets() -> Vec<Placed<'static>> {
        let mut devices: Vec<Placed<'static>> = Vec::new();
        for (name, net) in [("a0", "a"), ("b0", "b"), ("a1", "a"), ("b1", "b"), ("b2", "b"), ("a2", "a"), ("b3", "b"), ("b4", "b")] {
            devices.push((name, Setter::handle(), vec![("up", net), ("out", OUTS[devices.len()])]));
        }
        devices
    }

    /// The names of the nets the queued commits go to, in the order they are due.
    fn queued_nets(&mut self) -> Vec<String> {
        let mut nets = Vec::new();
        while let Some(due) = self.queue.next_due() {
            nets.extend(self.queue.take_due(due).into_iter().map(|pending| self.plan.nets[pending.net.0 as usize].name.clone()));
        }
        nets
    }
}

/// The output net of each setter of `devices_on_two_nets`, in instance order.
const OUTS: [&str; 8] = ["out_a0", "out_b0", "out_a1", "out_b1", "out_b2", "out_a2", "out_b3", "out_b4"];

#[test]
fn the_reactions_of_a_microstep_come_from_the_fired_nets() {
    CallCounts::reset();
    let mut microstep = FiringMicrostep::new(FiringMicrostep::devices_on_two_nets());
    microstep.fire("a");
    let fired = microstep.react(Phase::Microstep);
    assert_eq!(fired.ran, 3, "the three setters on `a` ran, none of the five on `b`");
    assert_eq!(CallCounts::of("setter").1, 3);
    assert_eq!(microstep.plan.readers_visited(), 3, "only the readers of `a` were visited, not the eight instances");
    assert_eq!(microstep.queued_nets(), ["out_a0", "out_a1", "out_a2"], "in instance order");
}

#[test]
fn every_reader_of_every_fired_net_runs_in_instance_order() {
    CallCounts::reset();
    let mut microstep = FiringMicrostep::new(FiringMicrostep::devices_on_two_nets());
    microstep.fire("b");
    microstep.fire("a");
    let fired = microstep.react(Phase::Microstep);
    assert_eq!(fired.ran, 8);
    assert_eq!(microstep.plan.readers_visited(), 8);
    assert_eq!(microstep.queued_nets(), OUTS, "the order of the instances, not the order the nets fired in");
}

#[test]
fn a_reaction_on_two_events_that_both_fire_runs_once() {
    // the timer's reaction listens to `START` and to its own `tick`
    CallCounts::reset();
    let mut microstep = FiringMicrostep::new(vec![("clock", Timer::handle(), vec![("out", "clk")])]);
    microstep.fire("global:11");
    microstep.fire("clock.tick");
    let fired = microstep.react(Phase::Microstep);
    assert_eq!(microstep.plan.readers_visited(), 2, "a reader of each of the two nets");
    assert_eq!(fired.ran, 1, "one call for the two events");
    assert_eq!(CallCounts::of("timer").1, 1);
}

#[test]
fn the_settle_phase_lists_its_reactions_the_same_way() {
    // §13 rule 14: in the settle phase every reaction that runs is `on_settle`, so a commit with no advancing delay is
    // held as a settle commit, the setters' included; the settlers on `SETTLE` and the setters on `a` are listed from
    // the two nets that fired, and the setters on `b` are not
    CallCounts::reset();
    let mut devices = FiringMicrostep::devices_on_two_nets();
    devices.push(("s0", Settler::handle(), vec![("out", "settled0")]));
    devices.push(("s1", Settler::handle(), vec![("out", "settled1")]));
    let mut microstep = FiringMicrostep::new(devices);
    microstep.fire("global:12");
    microstep.fire("a");
    let fired = microstep.react(Phase::Settle);
    assert_eq!(fired.ran, 5, "two settlers and three setters");
    assert_eq!(microstep.plan.readers_visited(), 5);
    assert_eq!(CallCounts::of("setter").1, 3);
    assert!(microstep.queued_nets().is_empty(), "nothing is queued: every commit of the phase is held");
    assert!(!microstep.settle_commits.is_empty());
}
