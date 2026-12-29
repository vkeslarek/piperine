//! The protocol's sink (ABI §4.2, §6.6):
//! observations of the discrete side reach the host's sink only after the
//! acceptance that makes them final, in instant order, stamped with their
//! path, analysis kind and time; an undone instant delivers nothing; a trace
//! record of a rejected attempt is delivered with its Newton iteration; traces
//! and observations reach the sink in time order; with no sink nothing is kept.

use piperine_device_fixtures::scripted::Call;
use piperine_device_fixtures::scripted::Log;
use piperine_device_fixtures::scripted::ScriptedAnalog;
use piperine_device_fixtures::scripted::ScriptedDiscrete;
use piperine_device_fixtures::scripted::ScriptedLog;
use std::cell::RefCell;
use std::rc::Rc;

use piperine_solver::protocol::{
    AdvanceOutcome, Ended, SideAnalysisKind, SideLandingCause, AttemptOutcome, SideObservation, ObservationKind, Protocol, ProtocolOptions, Sink,
};

const SPT: f64 = 0.5;

/// Each observation with how many calls the log held when it arrived.
type Seen = Rc<RefCell<Vec<(usize, SideObservation)>>>;

/// A sink that keeps what it sees.
struct Collect {
    log: Log,
    seen: Seen,
}

impl Sink for Collect {
    fn observe(&mut self, o: &SideObservation) {
        self.seen.borrow_mut().push((self.log.borrow().len(), o.clone()));
    }
}

#[test]
fn observations_reach_the_sink_after_acceptance_in_instant_order() {
    let log = ScriptedLog::new();
    let (d, a) = SinkObservations::two_landings(&log);
    let (sink, seen) = SinkObservations::collecting(&log);
    let mut p = Protocol::new(d, a, ProtocolOptions::new(SPT)).with_sink(sink);
    p.operating_point().unwrap();
    p.transient(2.0).unwrap();

    let got: Vec<(String, SideAnalysisKind, f64)> =
        seen.borrow().iter().map(|(_, o)| (o.path.clone(), o.analysis, o.time)).collect();
    assert_eq!(
        got,
        [
            ("top.op".to_string(), SideAnalysisKind::OperatingPoint, 0.0),
            ("top.a".to_string(), SideAnalysisKind::Transient, 0.5),
            ("top.b".to_string(), SideAnalysisKind::Transient, 1.0),
            ("top.c".to_string(), SideAnalysisKind::Transient, 2.0),
        ]
    );
    // `top.a` and `top.b` arrive only after the first acceptance, `top.c` after the second.
    let first_accept = SinkObservations::position(&log, 0, |c| matches!(c, Call::Accept));
    let second_accept = SinkObservations::position(&log, 1, |c| matches!(c, Call::Accept));
    let at = |path: &str| seen.borrow().iter().find(|(_, o)| o.path == path).map(|(i, _)| *i).unwrap();
    assert!(at("top.a") > first_accept && at("top.b") > first_accept);
    assert!(at("top.c") > second_accept);
}

#[test]
fn an_undone_instant_delivers_nothing() {
    let log = ScriptedLog::new();
    let mut d = ScriptedDiscrete::new(&log);
    let mut a = ScriptedAnalog::new(&log);
    // Each advance observes one instant; the first two are undone.
    d.advance_observations.extend([vec![SinkObservations::observation("undone.rejected", 1.0)], vec![SinkObservations::observation("undone.earlier", 1.5)], vec![SinkObservations::observation("kept", 0.5)]]);
    d.advances.extend([AdvanceOutcome::Reached, AdvanceOutcome::Reached, AdvanceOutcome::Reached]);
    a.proposals.extend([2.0, 2.0, 2.0]);
    a.attempts.extend([AttemptOutcome::Rejected, AttemptOutcome::LandedEarlier(0.5)]);
    let (sink, seen) = SinkObservations::collecting(&log);
    let mut p = Protocol::new(d, a, ProtocolOptions::new(SPT)).with_sink(sink);
    p.transient(1.0).unwrap();
    let paths: Vec<String> = seen.borrow().iter().map(|(_, o)| o.path.clone()).collect();
    assert_eq!(paths, ["kept"], "only the instant of the accepted step is delivered");
    assert_eq!(p.buffered(), 0);
}

#[test]
fn a_trace_of_a_rejected_attempt_is_delivered_with_its_iteration() {
    let log = ScriptedLog::new();
    let d = ScriptedDiscrete::new(&log);
    let mut a = ScriptedAnalog::new(&log);
    let trace = SideObservation {
        path: "top.d1.trace".into(),
        analysis: SideAnalysisKind::OperatingPoint,
        time: 1.0, microstep: 0,
        kind: ObservationKind::Trace { iteration: 3, bytes: vec![0] },
    };
    a.traces.push_back(vec![trace.clone()]);
    a.attempts.push_back(AttemptOutcome::Rejected);
    a.proposals.extend([1.0, 1.0]);
    let (sink, seen) = SinkObservations::collecting(&log);
    let mut p = Protocol::new(d, a, ProtocolOptions::new(SPT)).with_sink(sink);
    p.transient(1.0).unwrap();
    let got: Vec<SideObservation> = seen.borrow().iter().map(|(_, o)| o.clone()).collect();
    assert_eq!(got, [SideObservation { analysis: SideAnalysisKind::Transient, ..trace }]);
    // It arrived after the rejected attempt, at the acceptance that reached its
    // time (traces are delivered in time order, F13), though its step was undone.
    let index = seen.borrow()[0].0;
    assert!(index > SinkObservations::position(&log, 0, |c| matches!(c, Call::DiscreteRestore(_))));
    assert!(index > SinkObservations::position(&log, 0, |c| matches!(c, Call::Accept)));
}

/// A digital-only transient to tick 10 whose look-ahead finishes instants 2, 4 and 6, each observing one net.
struct DigitalOnlyRun;

impl DigitalOnlyRun {
    /// The sides: the three instants of the first advance, then `outcome` for it.
    fn sides(log: &Log, outcome: AdvanceOutcome) -> (ScriptedDiscrete, ScriptedAnalog) {
        let mut d = ScriptedDiscrete::new(log);
        let mut a = ScriptedAnalog::new(log);
        a.unknowns = false;
        d.advance_instants.push_back(
            [(2, "top.a", 1.0), (4, "top.b", 2.0), (6, "top.c", 3.0)].into_iter().map(|(tick, path, time)| (tick, vec![SinkObservations::observation(path, time)])).collect(),
        );
        d.advances.push_back(outcome);
        (d, a)
    }

    /// Runs to 5 s and returns what the sink saw with the log position it arrived at.
    fn run(log: &Log, d: ScriptedDiscrete, a: ScriptedAnalog) -> Vec<(usize, SideObservation)> {
        let (sink, seen) = SinkObservations::collecting(log);
        let mut p = Protocol::new(d, a, ProtocolOptions::new(SPT)).with_sink(sink);
        p.transient(5.0).unwrap();
        let got = seen.borrow().clone();
        got
    }
}

#[test]
fn a_digital_only_run_delivers_each_instant_before_the_next() {
    // DP-08: at each observation at most one finished instant has not been delivered
    let log = ScriptedLog::new();
    let (d, a) = DigitalOnlyRun::sides(&log, AdvanceOutcome::Reached);
    let seen = DigitalOnlyRun::run(&log, d, a);
    assert_eq!(seen.len(), 3);
    for (index, (arrived, _)) in seen.iter().enumerate() {
        let finished = SinkObservations::position(&log, index, |c| matches!(c, Call::InstantFinished(_)));
        assert!(*arrived > finished, "instant {index} arrived before it finished");
        if index + 1 < seen.len() {
            let next = SinkObservations::position(&log, index + 1, |c| matches!(c, Call::InstantFinished(_)));
            assert!(*arrived <= next, "instant {index} waited for the next instant to finish");
        }
    }
}

#[test]
fn the_sequence_at_the_sink_is_the_sequence_of_one_flush() {
    // DP-08: streamed per instant, the sink sees the list the one flush at the end of the step gave
    let log = ScriptedLog::new();
    let (d, a) = DigitalOnlyRun::sides(&log, AdvanceOutcome::Reached);
    let streamed: Vec<(String, f64)> = DigitalOnlyRun::run(&log, d, a).iter().map(|(_, o)| (o.path.clone(), o.time)).collect();
    let pinned = [("top.a".to_string(), 1.0), ("top.b".to_string(), 2.0), ("top.c".to_string(), 3.0)];
    assert_eq!(streamed, pinned);
    // the same observations as one buffer, flushed once at the acceptance (a step with an unknown only collects)
    let log = ScriptedLog::new();
    let (mut d, mut a) = DigitalOnlyRun::sides(&log, AdvanceOutcome::Reached);
    d.advance_instants.clear();
    d.advance_observations.push_back(pinned.iter().map(|(path, time)| SinkObservations::observation(path, *time)).collect());
    a.unknowns = true;
    let whole: Vec<(String, f64)> = DigitalOnlyRun::run(&log, d, a).iter().map(|(_, o)| (o.path.clone(), o.time)).collect();
    assert_eq!(whole, pinned);
}

#[test]
fn the_instants_before_a_landing_are_delivered_when_it_runs() {
    // DP-08: two instants finish, the third is a landing the owner runs whole; the first two reached the sink before it ran
    let log = ScriptedLog::new();
    let (mut d, a) = DigitalOnlyRun::sides(&log, AdvanceOutcome::Landing { tick: 8, cause: SideLandingCause::Irreversible });
    d.advance_instants[0].pop();
    d.instant_observations.push_back(vec![SinkObservations::observation("top.landing", 4.0)]);
    let seen = DigitalOnlyRun::run(&log, d, a);
    let paths: Vec<&str> = seen.iter().map(|(_, o)| o.path.as_str()).collect();
    assert_eq!(&paths[..3], ["top.a", "top.b", "top.landing"]);
    let run_instant = SinkObservations::position(&log, 0, |c| matches!(c, Call::RunInstant { at: 8, .. }));
    assert!(seen[0].0 < run_instant && seen[1].0 < run_instant, "the instants before the landing wait for it");
    assert!(seen[2].0 > run_instant);
}

#[test]
fn a_stopped_digital_only_run_has_delivered_every_finished_instant() {
    // DP-08: the run ends on a FINISH at tick 8; the instants before it were delivered, in order
    let log = ScriptedLog::new();
    let (d, a) = DigitalOnlyRun::sides(&log, AdvanceOutcome::Final(8));
    let (sink, seen) = SinkObservations::collecting(&log);
    let mut p = Protocol::new(d, a, ProtocolOptions::new(SPT)).with_sink(sink);
    assert!(matches!(p.transient(5.0).unwrap(), Ended::Finish(_)));
    let paths: Vec<String> = seen.borrow().iter().map(|(_, o)| o.path.clone()).collect();
    assert_eq!(&paths[..3], ["top.a", "top.b", "top.c"]);
    assert_eq!(p.buffered(), 0, "nothing finished is left waiting");
}

#[test]
fn a_horizon_reader_in_a_digital_only_run_reads_the_steps_end() {
    // DP-08: the cap of a look-ahead stays the end of the step, which with no unknown is the stop tick
    let log = ScriptedLog::new();
    let (d, a) = DigitalOnlyRun::sides(&log, AdvanceOutcome::Reached);
    DigitalOnlyRun::run(&log, d, a);
    assert_eq!(ScriptedLog::calls(&log, |c| matches!(c, Call::Advance(_))), [Call::Advance(10)]);
}

#[test]
fn no_sink_means_observations_are_dropped_not_kept() {
    let log = ScriptedLog::new();
    let mut d = ScriptedDiscrete::new(&log);
    let mut a = ScriptedAnalog::new(&log);
    d.advance_observations.extend((0..50).map(|i| vec![SinkObservations::observation("x", i as f64)]));
    d.instant_observations.extend((0..50).map(|i| vec![SinkObservations::observation("y", i as f64)]));
    a.traces.extend((0..50).map(|_| vec![SinkObservations::observation("t", 0.0)]));
    a.proposals.extend((1..=50).map(|i| i as f64 * SPT));
    let mut p = Protocol::new(d, a, ProtocolOptions::new(SPT));
    p.operating_point().unwrap();
    p.transient(25.0).unwrap();
    assert_eq!(p.buffered(), 0, "nothing is kept without a sink");
    // The sides are still drained, so their own buffers do not grow either.
    assert!(ScriptedLog::calls(&log, |c| matches!(c, Call::Drain)).len() >= 100);
    // One drain of traces after the equilibrium, one after each of the 50 attempts.
    assert_eq!(ScriptedLog::calls(&log, |c| matches!(c, Call::DrainTraces)).len(), 51);
}

#[test]
fn traces_reach_the_sink_in_time_order() {
    let log = ScriptedLog::new();
    let mut d = ScriptedDiscrete::new(&log);
    let mut a = ScriptedAnalog::new(&log);
    // A step to 2 s is rejected (its trace stays, A5), a step to 1 s is accepted,
    // then a step to 2 s. Instants run before each landing and at it.
    d.advance_observations.extend([vec![SinkObservations::observation("undone", 1.5)], vec![SinkObservations::observation("before.1", 0.5)], vec![SinkObservations::observation("before.2", 1.5)]]);
    d.instant_observations.extend([vec![SinkObservations::observation("at.1", 1.0)], vec![SinkObservations::observation("at.2", 2.0)]]);
    a.traces.extend([vec![SinkObservations::trace("trace.rejected", 2.0, 1)], vec![SinkObservations::trace("trace.1", 1.0, 2)], vec![SinkObservations::trace("trace.2", 2.0, 3)]]);
    a.attempts.push_back(AttemptOutcome::Rejected);
    a.proposals.extend([2.0, 1.0, 2.0]);
    let (sink, seen) = SinkObservations::collecting(&log);
    let mut p = Protocol::new(d, a, ProtocolOptions::new(SPT)).with_sink(sink);
    p.transient(2.0).unwrap();
    let got: Vec<(String, f64)> = seen.borrow().iter().map(|(_, o)| (o.path.clone(), o.time)).collect();
    let want: Vec<(String, f64)> = [
        ("before.1", 0.5),
        ("trace.1", 1.0),
        ("at.1", 1.0),
        ("before.2", 1.5),
        ("trace.rejected", 2.0),
        ("trace.2", 2.0),
        ("at.2", 2.0),
    ]
    .iter()
    .map(|(p, t)| (p.to_string(), *t))
    .collect();
    assert_eq!(got, want, "one stream in time order; at one time the solve's traces precede its instant");
}

/// A sink that keeps what it sees in a list the host owns.
struct Lent<'v> {
    seen: &'v mut Vec<SideObservation>,
}

impl Sink for Lent<'_> {
    fn observe(&mut self, o: &SideObservation) {
        self.seen.push(o.clone());
    }
}

#[test]
fn smo18_a_sink_that_borrows_a_local_receives_each_record() {
    let log = ScriptedLog::new();
    let (d, a) = SinkObservations::two_landings(&log);
    let (sink, owned) = SinkObservations::collecting(&log);
    let mut p = Protocol::new(d, a, ProtocolOptions::new(SPT)).with_sink(sink);
    p.operating_point().unwrap();
    p.transient(2.0).unwrap();
    let owned: Vec<SideObservation> = owned.borrow().iter().map(|(_, o)| o.clone()).collect();

    let log = ScriptedLog::new();
    let (d, a) = SinkObservations::two_landings(&log);
    let mut lent = Vec::new();
    {
        let mut p = Protocol::new(d, a, ProtocolOptions::new(SPT)).with_sink(Box::new(Lent { seen: &mut lent }));
        p.operating_point().unwrap();
        p.transient(2.0).unwrap();
    }
    let paths: Vec<&str> = lent.iter().map(|o| o.path.as_str()).collect();
    assert_eq!(paths, ["top.op", "top.a", "top.b", "top.c"]);
    assert_eq!(lent, owned);
}

/// The observations a sink collects, in order.
struct SinkObservations;

impl SinkObservations {
    /// The obs helper `obs`.
    fn observation(path: &str, time: f64) -> SideObservation {
        SideObservation {
            path: path.into(),
            analysis: SideAnalysisKind::OperatingPoint,
            time, microstep: 0,
            kind: ObservationKind::Commit { reaction: 0, statement: 0, made: 0, due: 0, bytes: vec![1] },
        }
    }

    /// The sides of a run with an operating point and two transient landings, each instant observing one net.
    fn two_landings(log: &Log) -> (ScriptedDiscrete, ScriptedAnalog) {
        let mut d = ScriptedDiscrete::new(log);
        let mut a = ScriptedAnalog::new(log);
        // The operating point's quiet and settle instants, then two transient landings.
        d.instant_observations.extend([vec![SinkObservations::observation("top.op", 0.0)], vec![], vec![SinkObservations::observation("top.b", 1.0)], vec![SinkObservations::observation("top.c", 2.0)]]);
        // The first advance runs an instant at 0.5 s before the landing at 1 s.
        d.advance_observations.push_back(vec![SinkObservations::observation("top.a", 0.5)]);
        a.proposals.extend([1.0, 2.0]);
        (d, a)
    }

    /// The collecting helper `collecting`.
    fn collecting(log: &Log) -> (Box<dyn Sink>, Seen) {
        let seen = Rc::new(RefCell::new(Vec::new()));
        (Box::new(Collect { log: Rc::clone(log), seen: Rc::clone(&seen) }), seen)
    }

    /// The index in the log of the `n`-th call for which `keep` holds.
    fn position(log: &Log, n: usize, keep: impl Fn(&Call) -> bool) -> usize {
        log.borrow().iter().enumerate().filter(|(_, c)| keep(c)).nth(n).map(|(i, _)| i).expect("the call was made")
    }

    /// The trace helper `trace`.
    fn trace(path: &str, time: f64, iteration: u32) -> SideObservation {
        SideObservation { path: path.into(), analysis: SideAnalysisKind::OperatingPoint, time, microstep: 0, kind: ObservationKind::Trace { iteration, bytes: vec![] } }
    }
}
