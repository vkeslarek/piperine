//! The operating point of the protocol (ABI §10): on scripted stubs it starts the discrete side,
//! solves the equilibrium, runs the instant, solves again while the instant
//! changes a value the analog side reads, then settles once; rounds beyond the
//! bound fail with `E0506` naming the nets; with no unknown only the instant runs.

use piperine_device_fixtures::scripted::Call;
use piperine_device_fixtures::scripted::Log;
use piperine_device_fixtures::scripted::ScriptedAnalog;
use piperine_device_fixtures::scripted::ScriptedDiscrete;
use piperine_device_fixtures::scripted::ScriptedLog;
use piperine_solver::protocol::{AnalogCopySlot, EventNetId, AcceptedSolution, DeliveredChange, Ended, InstantMode, InstantOutcome, Protocol, ProtocolOptions, Restart};

const QUIET: InstantMode = InstantMode { is_static: true, settle: false };
const SETTLE: InstantMode = InstantMode { is_static: true, settle: true };

#[test]
fn the_operating_point_follows_the_call_sequence() {
    let log = ScriptedLog::new();
    let mut d = ScriptedDiscrete::new(&log);
    let mut a = ScriptedAnalog::new(&log);
    d.instants.push_back(OperatingPointSequences::changing());
    a.equilibria.push_back(AcceptedSolution { fired: vec![], samples: vec![0.5], ..AcceptedSolution::default() });
    a.equilibria.push_back(AcceptedSolution { fired: vec![EventNetId(9)], samples: vec![0.75], ..AcceptedSolution::default() });
    let mut p = Protocol::new(d, a, ProtocolOptions::new(1e-12));
    p.operating_point().unwrap();
    assert_eq!(
        OperatingPointSequences::sequence(&log),
        [
            Call::Start,
            Call::Equilibrium,
            Call::RunInstant { at: 0, samples: vec![0.5], limit: ScriptedLog::horizon(0, 0), mode: QUIET },
            Call::Deliver(vec![DeliveredChange { slot: AnalogCopySlot(7), bytes: vec![1] }], Restart::None),
            Call::Equilibrium,
            // A crossing between rounds is due at the next microstep.
            Call::Fire(9, 0),
            Call::RunInstant { at: 0, samples: vec![0.75], limit: ScriptedLog::horizon(0, 0), mode: QUIET },
            Call::RunInstant { at: 0, samples: vec![0.75], limit: ScriptedLog::horizon(0, 0), mode: SETTLE },
        ]
    );
}

#[test]
fn core01_ac2_operating_point_computed_definitions_settle_before_first() {
    // §16 step 2: the definitions settle after the initial commits and before the first equilibrium solve, and
    // what they changed that the analog side reads is delivered to it first, so no first solve reads an unsettled
    // value and no second round corrects it.
    let log = ScriptedLog::new();
    let mut d = ScriptedDiscrete::new(&log);
    let a = ScriptedAnalog::new(&log);
    d.definitions.push_back(vec![DeliveredChange { slot: AnalogCopySlot(7), bytes: vec![1] }]);
    let mut p = Protocol::new(d, a, ProtocolOptions::new(1e-12));
    p.operating_point().unwrap();
    assert_eq!(
        ScriptedLog::calls(&log, |c| {
            matches!(c, Call::Start | Call::SettleDefinitions(_) | Call::Equilibrium | Call::RunInstant { .. } | Call::Deliver(..))
        }),
        [
            Call::Start,
            Call::SettleDefinitions(0),
            Call::Deliver(vec![DeliveredChange { slot: AnalogCopySlot(7), bytes: vec![1] }], Restart::None),
            Call::Equilibrium,
            Call::RunInstant { at: 0, samples: vec![], limit: ScriptedLog::horizon(0, 0), mode: QUIET },
            Call::RunInstant { at: 0, samples: vec![], limit: ScriptedLog::horizon(0, 0), mode: SETTLE },
        ]
    );
}

#[test]
fn core01_ac3_dc_sweep_runs_discrete_side_start_once() {
    // §16.1 rule 2: the first point of a sweep starts the discrete side; a later one, on the same protocol or on
    // one told that it continues the sweep, goes on from the state the last left
    let log = ScriptedLog::new();
    let mut p = Protocol::new(ScriptedDiscrete::new(&log), ScriptedAnalog::new(&log), ProtocolOptions::new(1e-12));
    p.operating_point().unwrap();
    p.operating_point().unwrap();
    let (d, a) = p.into_sides();
    let mut third = Protocol::new(d, a, ProtocolOptions::new(1e-12)).continue_sweep();
    third.operating_point().unwrap();
    assert_eq!(
        ScriptedLog::calls(&log, |c| matches!(c, Call::Start | Call::ContinuePoint(_))),
        [Call::Start, Call::ContinuePoint(0), Call::ContinuePoint(0)]
    );
}

#[test]
fn rounds_beyond_the_bound_are_e0506_naming_the_nets() {
    for bound in [None, Some(3u32)] {
        let log = ScriptedLog::new();
        let mut d = ScriptedDiscrete::new(&log);
        let a = ScriptedAnalog::new(&log);
        d.instants.extend((0..40).map(|_| OperatingPointSequences::changing()));
        d.names.push((7, "top.cmp.out".into()));
        let mut options = ProtocolOptions::new(1e-12);
        if let Some(b) = bound {
            options.max_rounds = b;
        }
        let want = bound.unwrap_or(20);
        let mut p = Protocol::new(d, a, options);
        let err = p.operating_point().expect_err("an instant that always changes never settles");
        let text = err.to_string();
        assert!(text.contains("E0506"), "{text}");
        assert!(text.contains(&format!("{want} rounds")), "{text}");
        assert!(text.contains("nets still changing: top.cmp.out"), "the error names the nets still changing: {text}");
        assert_eq!(ScriptedLog::calls(&log, |c| matches!(c, Call::Equilibrium)).len(), want as usize, "one solve per round");
        assert!(
            ScriptedLog::calls(&log, |c| matches!(c, Call::RunInstant { mode, .. } if mode.settle)).is_empty(),
            "no settle after a failed operating point"
        );
    }
    assert_eq!(ProtocolOptions::new(1e-12).max_rounds, 20, "the default bound");
}

#[test]
fn an_operating_point_without_unknowns_runs_the_instant_only() {
    let log = ScriptedLog::new();
    let mut d = ScriptedDiscrete::new(&log);
    let mut a = ScriptedAnalog::new(&log);
    a.unknowns = false;
    d.instants.push_back(OperatingPointSequences::changing());
    let mut p = Protocol::new(d, a, ProtocolOptions::new(1e-12));
    p.operating_point().unwrap();
    assert_eq!(
        OperatingPointSequences::sequence(&log),
        [
            Call::Start,
            Call::RunInstant { at: 0, samples: vec![], limit: ScriptedLog::horizon(0, 0), mode: QUIET },
            Call::RunInstant { at: 0, samples: vec![], limit: ScriptedLog::horizon(0, 0), mode: SETTLE },
        ]
    );
}

#[test]
fn finish_at_the_operating_point_ends_the_run() {
    let log = ScriptedLog::new();
    let mut d = ScriptedDiscrete::new(&log);
    let a = ScriptedAnalog::new(&log);
    d.instants.push_back(InstantOutcome { finish: true, ..InstantOutcome::default() });
    let mut p = Protocol::new(d, a, ProtocolOptions::new(0.5));
    assert_eq!(p.operating_point().unwrap(), Ended::Finish(0.0));
    assert_eq!(p.transient(2.0).unwrap(), Ended::Finish(0.0), "the run already ended");
    let after = ScriptedLog::calls(&log, |c| matches!(c, Call::Advance(_) | Call::Propose(..) | Call::Attempt { .. }));
    assert!(after.is_empty(), "nothing runs after a FINISH: {after:?}");

    // Without a FINISH the operating point completes and the transient runs.
    let log = ScriptedLog::new();
    let mut p = Protocol::new(ScriptedDiscrete::new(&log), ScriptedAnalog::new(&log), ProtocolOptions::new(0.5));
    assert_eq!(p.operating_point().unwrap(), Ended::StopTime);
    assert_eq!(p.transient(1.0).unwrap(), Ended::StopTime);
}

#[test]
fn a_finish_lets_the_rounds_and_the_settle_phase_complete() {
    // §19 rule 5, Resolution: the instant that finishes changed a value the analog side reads, so it is delivered and the
    // equilibrium solved again before the settle phase; the rounds are one instant, whose microsteps go on (§16 O2)
    let log = ScriptedLog::new();
    let mut d = ScriptedDiscrete::new(&log);
    let a = ScriptedAnalog::new(&log);
    d.instants.push_back(InstantOutcome { finish: true, ..OperatingPointSequences::changing() });
    let mut p = Protocol::new(d, a, ProtocolOptions::new(0.5));
    assert_eq!(p.operating_point().unwrap(), Ended::Finish(0.0));
    let run = |mode| Call::RunInstant { at: 0, samples: vec![], limit: ScriptedLog::horizon(0, 0), mode };
    let delivered = Call::Deliver(vec![DeliveredChange { slot: AnalogCopySlot(7), bytes: vec![1] }], Restart::None);
    assert_eq!(OperatingPointSequences::sequence(&log), [Call::Start, Call::Equilibrium, run(QUIET), delivered, Call::Equilibrium, run(QUIET), run(SETTLE)]);
    assert_eq!(p.discrete().reopens, [(0, true), (0, false)], "round 2 goes on at the next microstep, the settle phase at the last");
}

#[test]
fn what_a_settle_phase_changed_reaches_the_analog_side_when_a_time_point_follows() {
    // §16.1 rule 4, §15 S3: a definition and a commit of the settle phase stay out of the analog side, which an analysis
    // linearizes as it was solved; the transient that follows delivers both before its first step, the commit with the restart
    let sides = || {
        let log = ScriptedLog::new();
        let mut d = ScriptedDiscrete::new(&log);
        let settled = InstantOutcome { settle_boundary: vec![DeliveredChange { slot: AnalogCopySlot(4), bytes: vec![1] }], ..OperatingPointSequences::changing() };
        d.instants.extend([InstantOutcome::default(), settled]);
        let a = ScriptedAnalog::new(&log);
        (log, d, a)
    };
    let delivered = |log: &Log| ScriptedLog::calls(log, |c| matches!(c, Call::Deliver(..) | Call::Attempt { .. }));
    let (log, d, a) = sides();
    let mut p = Protocol::new(d, a, ProtocolOptions::new(0.5));
    p.operating_point().unwrap();
    assert!(delivered(&log).is_empty(), "{:?}", delivered(&log));
    p.transient(1.0).unwrap();
    assert_eq!(
        delivered(&log),
        [
            Call::Deliver(vec![DeliveredChange { slot: AnalogCopySlot(7), bytes: vec![1] }], Restart::None),
            Call::Deliver(vec![DeliveredChange { slot: AnalogCopySlot(4), bytes: vec![1] }], Restart::Integrator),
            Call::Attempt { to: 1.0, landing: true },
        ]
    );
    // the last point of a sweep drops them
    let (log, d, a) = sides();
    let mut p = Protocol::new(d, a, ProtocolOptions::new(0.5));
    p.operating_point().unwrap();
    p.end_sweep();
    p.transient(1.0).unwrap();
    assert_eq!(delivered(&log), [Call::Attempt { to: 1.0, landing: false }]);
}

#[test]
fn a_settle_commit_of_a_dc_point_lands_at_the_next_point() {
    // §15 S6, §16 O4: the settle phase of a point holds a commit; the next point of the sweep, a new
    // `operating_point` on the same engine, lands it at microstep 0 of its first instant, right after
    // its start and before its first solve; nothing is dropped between the points
    let log = ScriptedLog::new();
    let mut d = ScriptedDiscrete::new(&log);
    let a = ScriptedAnalog::new(&log);
    d.instants.extend([InstantOutcome::default(), InstantOutcome { settle_boundary: vec![DeliveredChange { slot: AnalogCopySlot(4), bytes: vec![1] }], ..InstantOutcome::default() }]);
    let mut p = Protocol::new(d, a, ProtocolOptions::new(1e-12));
    p.operating_point().unwrap();
    p.operating_point().unwrap();
    let settle = |tick| Call::RunInstant { at: tick, samples: vec![], limit: ScriptedLog::horizon(0, 0), mode: SETTLE };
    assert_eq!(
        OperatingPointSequences::settle_sequence(&log),
        [
            Call::Start,
            Call::LandSettleCommits(0),
            settle(0),
            Call::Deliver(vec![DeliveredChange { slot: AnalogCopySlot(4), bytes: vec![1] }], Restart::IntegratorSettled),
            Call::ContinuePoint(0),
            Call::LandSettleCommits(0),
            settle(0),
        ],
        "the commit of the first point is delivered to the analog side and lands at the next one"
    );
}

#[test]
fn a_settle_commit_of_the_last_point_is_dropped() {
    // §15 S6: after the last point of a sweep the held commits are dropped; no point follows to read them
    let log = ScriptedLog::new();
    let mut d = ScriptedDiscrete::new(&log);
    let a = ScriptedAnalog::new(&log);
    d.instants.push_back(InstantOutcome { settle_boundary: vec![DeliveredChange { slot: AnalogCopySlot(4), bytes: vec![1] }], ..InstantOutcome::default() });
    let mut p = Protocol::new(d, a, ProtocolOptions::new(1e-12));
    p.operating_point().unwrap();
    p.end_sweep();
    assert_eq!(OperatingPointSequences::settle_sequence(&log).last(), Some(&Call::DropSettleCommits));
    assert_eq!(ScriptedLog::calls(&log, |c| matches!(c, Call::LandSettleCommits(_))), [Call::LandSettleCommits(0)], "only the point's own start landed any");
}

/// The sequences of changes and settles an operating point runs.
struct OperatingPointSequences;

impl OperatingPointSequences {
    /// The changing helper `changing`.
    fn changing() -> InstantOutcome {
        InstantOutcome { boundary: vec![DeliveredChange { slot: AnalogCopySlot(7), bytes: vec![1] }], ..InstantOutcome::default() }
    }

    /// The sequence helper `sequence`.
    fn sequence(log: &Log) -> Vec<Call> {
        ScriptedLog::calls(log, |c| {
            matches!(c, Call::Start | Call::Equilibrium | Call::RunInstant { .. } | Call::Deliver(..) | Call::Fire(..))
        })
    }

    /// The calls of the settle commit protocol and of the points, in order.
    fn settle_sequence(log: &Log) -> Vec<Call> {
        ScriptedLog::calls(log, |c| {
            matches!(c, Call::Start | Call::ContinuePoint(_) | Call::LandSettleCommits(_) | Call::DropSettleCommits | Call::Deliver(..))
                || matches!(c, Call::RunInstant { mode, .. } if mode.settle)
        })
    }
}
