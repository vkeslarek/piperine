//! The epoch of the transient protocol: past 2^52 ticks an
//! `f64` count of seconds cannot tell neighbouring ticks apart, so the owner counts the analog
//! side's times from an epoch it moves to every accepted tick, on scripted sides: every time the
//! analog side is given is a small, exact number of seconds since the epoch, a step of one tick is
//! one tick long, and a run below 2^52 ticks never moves its epoch.

use piperine_device_fixtures::scripted::Log;
use piperine_device_fixtures::scripted::Call;
use piperine_device_fixtures::scripted::ScriptedAnalog;
use piperine_device_fixtures::scripted::ScriptedDiscrete;
use piperine_device_fixtures::scripted::ScriptedLog;
use piperine_solver::protocol::{AttemptOutcome, Ended, SideOrigin, Protocol, ProtocolOptions};

/// One second per tick: a time and its tick are the same number.
const SPT: f64 = 1.0;

/// The first tick an `f64` second cannot tell from its neighbour.
const BEYOND: i64 = 1 << 52;

/// A protocol over scripted sides, resumed past the first tick an `f64` second cannot tell apart.
struct Epoch;

impl Epoch {
    /// A protocol resumed at tick `start` over scripted sides, and the log they write.
    fn resumed_at(start: i64, analog: impl FnOnce(&mut ScriptedAnalog)) -> (Protocol<'static, ScriptedDiscrete, ScriptedAnalog>, Log) {
        let log = ScriptedLog::new();
        let mut scripted = ScriptedAnalog::new(&log);
        analog(&mut scripted);
        let mut protocol = Protocol::new(ScriptedDiscrete::new(&log), scripted, ProtocolOptions::new(SPT));
        protocol.resume(start as f64, Vec::new());
        (protocol, log)
    }

    /// The `ChangeOrigin` calls of a log.
    fn rebases(log: &Log) -> Vec<SideOrigin> {
        ScriptedLog::calls(log, |call| matches!(call, Call::ChangeOrigin(_))).into_iter().map(|call| match call {
            Call::ChangeOrigin(origin) => origin,
            other => unreachable!("{other:?}"),
        }).collect()
    }
}

#[test]
fn past_2_52_ticks_the_analog_side_is_told_small_times_since_the_epoch() {
    let start = BEYOND + 7;
    let (mut protocol, log) = Epoch::resumed_at(start, |analog| analog.proposals.extend([10.0, 10.0, 10.0]));

    let ended = protocol.transient((start + 1000) as f64).expect("the run");

    assert_eq!(ended, Ended::StopTime);
    let proposed = ScriptedLog::calls(&log, |call| matches!(call, Call::Propose(..)));
    // the stop is its own tick (§15 T2), and the resume floored the start one tick up (below)
    assert_eq!(proposed[0], Call::Propose(0.0, 999.0), "the stop is 999 ticks after the accepted tick");
    assert_eq!(proposed[1], Call::Propose(0.0, 989.0), "after a step of 10 ticks the origin moved there");
    let attempts = ScriptedLog::calls(&log, |call| matches!(call, Call::Attempt { .. }));
    assert_eq!(attempts[..3], vec![Call::Attempt { to: 10.0, landing: false }; 3], "every step is 10 ticks from its own origin");
    let moves = Epoch::rebases(&log);
    // the resume floors the start to a tick, which at 2^52 can round one tick up
    assert!((moves[0].moved - start as f64).abs() <= 1.0, "the first move brings the origin from tick 0 to the start: {}", moves[0].moved);
    assert_eq!(moves[1..4].iter().map(|origin| origin.moved).collect::<Vec<_>>(), [10.0; 3]);
    assert_eq!(moves[1].stop, 989.0);
}

#[test]
fn a_step_of_one_tick_is_one_tick_long_past_2_52_ticks() {
    let (mut protocol, log) = Epoch::resumed_at(BEYOND + 7, |analog| {
        analog.proposals.push_back(10.0);
        analog.attempts.push_back(AttemptOutcome::LandedEarlier(1.0));
    });

    protocol.transient((BEYOND + 20) as f64).expect("the run");

    let attempts = ScriptedLog::calls(&log, |call| matches!(call, Call::Attempt { .. }));
    assert_eq!(attempts[0], Call::Attempt { to: 10.0, landing: false });
    assert_eq!(attempts[1], Call::Attempt { to: 1.0, landing: false }, "the retake lands one tick after the accepted tick");
}

#[test]
fn a_run_under_2_52_ticks_never_moves_its_epoch() {
    let (mut protocol, log) = Epoch::resumed_at(BEYOND - 2000, |analog| analog.proposals.extend([10.0; 5]));

    protocol.transient((BEYOND - 1000) as f64).expect("the run");

    assert!(Epoch::rebases(&log).is_empty(), "no move below 2^52 ticks: {:?}", Epoch::rebases(&log));
    let proposed = ScriptedLog::calls(&log, |call| matches!(call, Call::Propose(..)));
    assert_eq!(proposed[0], Call::Propose((BEYOND - 2000) as f64, (BEYOND - 1000) as f64), "absolute times, as before");
}
