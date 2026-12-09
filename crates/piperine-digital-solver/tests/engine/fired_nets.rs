//! The reactions of a microstep come from the readers of the event nets that fired (DP-P4 AC 3): no instance
//! whose events did not fire is looked at, a reaction on two events that both fire runs once, and the settle phase
//! lists its reactions the same way.

use piperine_device_fixtures::binding::Placed;
use piperine_device_fixtures::digital::{CallCounts, Settler, Setter, Timer};
use piperine_digital_solver::run::{Fired, Phase};
use crate::microstep_environment::MicrostepEnvironment;

/// The designs and the readings of these tests.
struct FiringMicrostep;

impl FiringMicrostep {
    /// Three setters on `a` and five on `b`, each committing its own `out`.
    fn devices_on_two_nets() -> Vec<Placed<'static>> {
        let mut devices: Vec<Placed<'static>> = Vec::new();
        for (name, net) in [("a0", "a"), ("b0", "b"), ("a1", "a"), ("b1", "b"), ("b2", "b"), ("a2", "a"), ("b3", "b"), ("b4", "b")] {
            devices.push((name, Setter::handle(), vec![("up", net), ("out", OUTS[devices.len()])]));
        }
        devices
    }

    /// Runs the reactions of `microstep` in `phase`.
    fn react(microstep: &mut MicrostepEnvironment, phase: Phase) -> Fired {
        microstep.react_in(phase, MicrostepEnvironment::TICK).expect("the fixture reactions run")
    }

    /// The names of the nets the queued commits of `microstep` go to, in the order they are due.
    fn queued_nets(microstep: &mut MicrostepEnvironment) -> Vec<String> {
        microstep.pending().into_iter().map(|(net, _, _)| net).collect()
    }
}

/// The output net of each setter of `devices_on_two_nets`, in instance order.
const OUTS: [&str; 8] = ["out_a0", "out_b0", "out_a1", "out_b1", "out_b2", "out_a2", "out_b3", "out_b4"];

#[test]
fn the_reactions_of_a_microstep_come_from_the_fired_nets() {
    CallCounts::reset();
    let mut microstep = MicrostepEnvironment::of_devices(FiringMicrostep::devices_on_two_nets());
    microstep.fire("a");
    let fired = FiringMicrostep::react(&mut microstep, Phase::Microstep);
    assert_eq!(fired.ran, 3, "the three setters on `a` ran, none of the five on `b`");
    assert_eq!(CallCounts::of("setter").1, 3);
    assert_eq!(microstep.plan.readers_visited(), 3, "only the readers of `a` were visited, not the eight instances");
    assert_eq!(FiringMicrostep::queued_nets(&mut microstep), ["out_a0", "out_a1", "out_a2"], "in instance order");
}

#[test]
fn every_reader_of_every_fired_net_runs_in_instance_order() {
    CallCounts::reset();
    let mut microstep = MicrostepEnvironment::of_devices(FiringMicrostep::devices_on_two_nets());
    microstep.fire("b");
    microstep.fire("a");
    let fired = FiringMicrostep::react(&mut microstep, Phase::Microstep);
    assert_eq!(fired.ran, 8);
    assert_eq!(microstep.plan.readers_visited(), 8);
    assert_eq!(FiringMicrostep::queued_nets(&mut microstep), OUTS, "the order of the instances, not the order the nets fired in");
}

#[test]
fn a_reaction_on_two_events_that_both_fire_runs_once() {
    // the timer's reaction listens to `START` and to its own `tick`
    CallCounts::reset();
    let mut microstep = MicrostepEnvironment::of_devices(vec![("clock", Timer::handle(), vec![("out", "clk")])]);
    microstep.fire("global:11");
    microstep.fire("clock.tick");
    let fired = FiringMicrostep::react(&mut microstep, Phase::Microstep);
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
    let mut microstep = MicrostepEnvironment::of_devices(devices);
    microstep.fire("global:12");
    microstep.fire("a");
    let fired = FiringMicrostep::react(&mut microstep, Phase::Settle);
    assert_eq!(fired.ran, 5, "two settlers and three setters");
    assert_eq!(microstep.plan.readers_visited(), 5);
    assert_eq!(CallCounts::of("setter").1, 3);
    assert!(FiringMicrostep::queued_nets(&mut microstep).is_empty(), "nothing is queued: every commit of the phase is held");
    assert!(!microstep.settle_commits.is_empty());
}
