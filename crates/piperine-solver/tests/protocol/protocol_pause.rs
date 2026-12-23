//! A run that pauses for its host, over scripted sides: a pause inside each stage of an instant, at time 0, at the
//! stop, at a cancel, and the calls both sides get (feature `host-iii`).

use piperine_device_fixtures::scripted::{Call, Log, ScriptedAnalog, ScriptedDiscrete, ScriptedLog};
use piperine_solver::protocol::{
    AcceptedSolution, AnalogCopySlot, DeliveredChange, DigitalWaits, DigitalWatch, DigitalWatchCondition, Ended, EventNetId, HostPlace, HostStop, InstantMode, InstantOutcome,
    NetId, PauseReason, PausedAt, Protocol, ProtocolOptions, ProtocolWaits, Restart, Tick,
};

/// Half a second per tick: every time below is exact in binary.
const SPT: f64 = 0.5;

/// A run of two steps, to 1 s and to 2 s, in which the second goes through every stage of an instant: the first
/// instant changes a value the analog side reads, so the second step reads a jump; that step makes crossing 9, whose
/// reactions change the value again, so it is retaken; the retaken step makes crossing 8, whose reactions change
/// nothing; and the settle phase follows.
struct FourInstants;

impl FourInstants {
    /// The instants of the script: that of 1 s, and the three parts of that of 2 s.
    const ROUNDS: usize = 1;
    /// The round after the retake.
    const RETAKE: usize = 2;
    /// The settle phase.
    const SETTLE: usize = 3;

    /// The value the analog side reads, changed to `byte`.
    fn change(byte: u8) -> DeliveredChange {
        DeliveredChange { slot: AnalogCopySlot(4), bytes: vec![byte] }
    }

    /// The run; with `pause` its instant of that place suspends after microstep 5 for the wait 3, and what the instant
    /// changed is in the part before the pause.
    fn run(pause: Option<usize>) -> (Log, Protocol<'static, ScriptedDiscrete, ScriptedAnalog>) {
        let log = ScriptedLog::new();
        let (mut discrete, mut analog) = (ScriptedDiscrete::new(&log), ScriptedAnalog::new(&log));
        for (place, changed) in [Some(1), Some(2), None, None].into_iter().enumerate() {
            let boundary = changed.map(FourInstants::change).into_iter().collect();
            let suspended = pause == Some(place);
            let host_stop = suspended.then(|| HostStop { fired: vec![3], microstep: 5 });
            discrete.instants.push_back(InstantOutcome { boundary, host_stop, ..InstantOutcome::default() });
            if suspended {
                discrete.instants.push_back(InstantOutcome::default());
            }
        }
        analog.proposals.extend([1.0, 2.0]);
        for (fired, sample) in [(vec![], 0.1), (vec![EventNetId(9)], 0.2), (vec![EventNetId(8)], 0.3)] {
            analog.accepts.push_back(AcceptedSolution { fired, samples: vec![sample], ..AcceptedSolution::default() });
        }
        (log, Protocol::new(discrete, analog, ProtocolOptions::new(SPT)))
    }

    /// One wait on a change of net 7, of index 3.
    fn waits() -> ProtocolWaits {
        let place = HostPlace { net: NetId(7), element: None };
        ProtocolWaits { watches: vec![(3, DigitalWatch { place, condition: DigitalWatchCondition::Change })], ..ProtocolWaits::default() }
    }

    /// Where every pause of the run is.
    fn paused() -> Ended {
        Ended::Paused(PausedAt { time: 2.0, tick: 4, microstep: 5, reason: PauseReason::Wait(3) })
    }

    /// The instant of 2 s run on `sample`, while a wait on a net is armed.
    fn instant(sample: f64, settle: bool) -> Call {
        Call::RunInstant { at: 4, samples: vec![sample], limit: ScriptedLog::horizon(4, 4), mode: InstantMode { is_static: false, settle } }
    }

    /// The calls from the attempt of the second step to its end, with `parts` runs of each of its three instants.
    fn second_step(parts: [usize; 3]) -> Vec<Call> {
        let mut calls = vec![Call::Attempt { to: 2.0, landing: false }, Call::Accept, Call::Fire(9, 4), Call::LandSettleCommits(4)];
        calls.extend(std::iter::repeat_n(FourInstants::instant(0.2, false), parts[0]));
        calls.extend([
            Call::AnalogRestore(1),
            Call::Deliver(vec![FourInstants::change(2)], Restart::Integrator),
            Call::Attempt { to: 2.0, landing: true },
            Call::Accept,
            Call::Fire(8, 4),
        ]);
        calls.extend(std::iter::repeat_n(FourInstants::instant(0.3, false), parts[1]));
        calls.extend(std::iter::repeat_n(FourInstants::instant(0.3, true), parts[2]));
        calls
    }

    /// The calls of the log after the second step was proposed, without the draining of the observations.
    fn after_the_second_advance(log: &Log) -> Vec<Call> {
        let calls = ScriptedLog::calls(log, |call| !matches!(call, Call::Drain | Call::DrainTraces | Call::WatchHost(_) | Call::WatchCrossings(_)));
        let advanced = calls.iter().rposition(|call| matches!(call, Call::Advance(_))).expect("a step was planned");
        calls[advanced + 1..].to_vec()
    }

    /// Runs to the pause in the instant `place` and on to the stop: the calls of the second step, the pause aside.
    fn paused_in(place: usize) -> Vec<Call> {
        let (log, mut protocol) = FourInstants::run(Some(place));
        protocol.wait_for(&FourInstants::waits()).unwrap();
        assert_eq!(protocol.advance_until(2.0).unwrap(), FourInstants::paused());
        assert_eq!(protocol.now(), 1.0, "the step is not over at the pause");
        let at_the_pause = log.borrow().len();
        assert_eq!(protocol.advance_until(2.0).unwrap(), Ended::StopTime);
        assert_eq!(protocol.now(), 2.0);
        assert!(matches!(log.borrow()[at_the_pause], Call::RunInstant { at: 4, .. }), "the run goes on inside the instant");
        FourInstants::after_the_second_advance(&log)
    }
}

/// The calls that touch the host's waits aside, and the drop of the settle commits a run that is over makes.
struct WithoutTheHost;

impl WithoutTheHost {
    /// The calls of the log a run has with or without a host.
    fn calls(log: &Log) -> Vec<Call> {
        ScriptedLog::calls(log, |call| !matches!(call, Call::WatchHost(_) | Call::WatchCrossings(_) | Call::DropSettleCommits))
    }
}

#[test]
fn a_pause_in_the_rounds_resumes_at_the_next_microstep() {
    assert_eq!(FourInstants::paused_in(FourInstants::ROUNDS), FourInstants::second_step([2, 1, 1]));
}

#[test]
fn a_pause_in_a_retake_resumes() {
    assert_eq!(FourInstants::paused_in(FourInstants::RETAKE), FourInstants::second_step([1, 2, 1]));
}

#[test]
fn a_pause_in_the_settle_phase_resumes() {
    assert_eq!(FourInstants::paused_in(FourInstants::SETTLE), FourInstants::second_step([1, 1, 2]));
}

#[test]
fn the_calls_to_both_sides_are_those_of_an_unpaused_run() {
    let (whole, mut protocol) = FourInstants::run(None);
    assert_eq!(protocol.transient(2.0).unwrap(), Ended::StopTime);
    let statistics = protocol.statistics().clone();

    // a run a host may pause and does not: the same calls, in the same order, with the same numbers
    let (log, mut protocol) = FourInstants::run(None);
    protocol.wait_for(&ProtocolWaits::default()).unwrap();
    assert_eq!(protocol.advance_until(2.0).unwrap(), Ended::StopTime);
    assert_eq!(WithoutTheHost::calls(&log), WithoutTheHost::calls(&whole));
    assert_eq!(protocol.statistics(), &statistics);
    assert_eq!(
        ScriptedLog::calls(&log, |call| matches!(call, Call::WatchHost(_) | Call::WatchCrossings(_))),
        [Call::WatchHost(DigitalWaits::default()), Call::WatchCrossings(Vec::new())]
    );

    // a run that pauses in every stage solves, accepts and delivers what the unpaused one does
    let solves = |log: &Log| {
        ScriptedLog::calls(log, |call| {
            !matches!(call, Call::WatchHost(_) | Call::WatchCrossings(_) | Call::DropSettleCommits | Call::RunInstant { .. } | Call::Drain)
        })
    };
    for place in [FourInstants::ROUNDS, FourInstants::RETAKE, FourInstants::SETTLE] {
        let (log, mut protocol) = FourInstants::run(Some(place));
        protocol.wait_for(&FourInstants::waits()).unwrap();
        assert_eq!(protocol.advance_until(2.0).unwrap(), FourInstants::paused());
        assert_eq!(protocol.advance_until(2.0).unwrap(), Ended::StopTime);
        assert_eq!(solves(&log), solves(&whole), "a pause in instant {place}");
        assert_eq!(protocol.statistics(), &statistics);
    }
}
