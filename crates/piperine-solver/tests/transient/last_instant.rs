//! The analyses at the last instant of a transient, and the transient left as it was (feature `host-iii`).
//!
//! The circuit of most tests is a clock that drives a converter into an RC, and a diode beside it. At the pause the
//! converter is high and the capacitor half charged, so an equilibrium there (`v(c)` at the converter's level), an
//! equilibrium from initial values (the clock low, `v(c) = 0`) and the state of the run are three different things.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use piperine_abi::layout::{HIGH, LOW};
use piperine_device_fixtures::analog::{FixtureModules, RecordedCall};
use piperine_device_fixtures::analyses::Bias;
use piperine_device_fixtures::circuit;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::digital;
use piperine_device_fixtures::mixed_design::{self, MixedParts, SettleTime};
use piperine_solver::prelude::{
    AcAnalysisResult, AcSweepAnalysisOptions, ActAt, AnalogError, AnalogReference, AnalysisContext, BindPort, CircuitBuilder, CircuitInstance, FlowTerm, HostHands, HostPlace, HostWait, InstantAnalysis, InstantResult,
    LiveAction, LiveOptions, LiveReason, LiveTransient, NetId, NodeIdentifier, NoiseAnalysisOptions, ParamValue, ParamWrite, Policy, Result, Sink, StepObserver, StepView,
    Tolerances, TransientAnalysisOptions, TransientAnalysisResult, Until,
};
use piperine_solver::protocol::SideObservation;

/// Half the period of the clock: its edges are at the multiples of it, the first one rising.
const HALF: f64 = 1.0e-4;
/// Where most runs pause: the clock is high, and has risen twice.
const PAUSE: f64 = 3.5e-4;
/// Where the runs that go on end.
const STOP: f64 = 1.0e-3;

#[test]
fn an_operating_point_keeps_the_time_and_the_queue() {
    // AC 48: the capacitor is open in an equilibrium, so v(c) is the converter's 1 V, with the clock as the instant
    // has it. The clock's next edge, 50 us later, does not come due: the clock is high and has risen twice.
    let mut run = InstantBench::clocked(PAUSE);
    assert_eq!(run.advance(None), LiveReason::End);
    let charged = run.voltage("c");
    assert!(charged < 0.999, "the capacitor is still charging: {charged}");
    let (before, settles) = (run.live.at(), SettleTime::times().len());
    let log = HandLog::default();
    let InstantResult::OperatingPoint(solved) = run.analyze(&InstantAnalysis::OperatingPoint, &log).expect("an operating point") else {
        panic!("an operating point gives one");
    };
    let v = solved.get_node(&CircuitBuilding::node_id(run.node("c"))).expect("v(c)");
    assert!((v - 1.0).abs() < 1.0e-9, "v(c) = {v}");
    let points = log.points.borrow();
    assert_eq!(points.len(), 1, "the observer sees the one point");
    assert_eq!(points[0].time, before.time);
    assert_eq!(points[0].net("code"), HIGH);
    assert_eq!(MixedParts::count_of(points[0].net("n")), 2);
    // the ramp source, 1 kV/s, reads `now()`
    assert!((points[0].unknown(run.node("ramp")) - 1.0e3 * PAUSE).abs() < 1.0e-9);
    // one settle phase ran, at the same time
    assert_eq!(SettleTime::times().split_at(settles).1, [before.time]);
    assert!(log.observations.borrow().iter().all(|observation| observation.time == before.time), "nothing is observed at another time");
    assert_eq!(run.live.at(), before);
}

#[test]
fn a_sweep_starts_from_the_discrete_state() {
    // AC 49: v(c) = vref * code with the clock high; a sweep from initial values starts with the clock low, at 0 V
    let mut run = InstantBench::clocked(PAUSE);
    run.advance(None);
    let points = vec![0.5, 2.0, 3.0];
    let log = HandLog::default();
    let sweep = InstantAnalysis::Dc { path: "dac".into(), param: "vref".into(), points: points.clone() };
    let InstantResult::Dc(solved) = run.analyze(&sweep, &log).expect("a sweep") else { panic!("a sweep gives one") };
    let solved: Vec<f64> = solved.iter().map(|point| point.get_node(&CircuitBuilding::node_id(run.node("c"))).expect("v(c)")).collect();
    assert_eq!(solved.len(), points.len());
    for (v, vref) in solved.iter().zip(&points) {
        assert!((v - vref).abs() < 1.0e-9, "v(c) = {v} at vref = {vref}");
    }
    let seen = log.points.borrow();
    assert_eq!(seen.len(), points.len(), "the observer sees each point");
    for point in seen.iter() {
        assert_eq!((point.net("code"), MixedParts::count_of(point.net("n"))), (&HIGH[..], 2), "the discrete state of the instant");
        assert_eq!(point.time, run.live.at().time);
    }
}

#[test]
fn a_sweep_point_starts_from_the_one_before() {
    // §16.1 rule 5: v1 through 2 Ohm into i = v^3 - v, so v1 = 2 v^3 - v, with one equilibrium at 1 V, v = 1, and three
    // at 0 V, v = 0 and v = +-1/sqrt(2). The run ends at v1 = -1 V, v = -1: the first point starts there and takes the
    // lower branch at 0 V; after the point at 1 V, the point at 0 V takes the upper one
    let mut b = CircuitBuilder::new("bistable");
    let gnd = b.ground();
    let (top, mid) = (b.node("top"), b.node("mid"));
    CircuitBuilding::add_voltage_source(&mut b, "v1", -1.0, &top, &gnd);
    CircuitBuilding::add_resistor(&mut b, "r1", 2.0, &top, &mid);
    b.device(FixtureModules::all().cubic, "cube", &[("k", ParamValue::Real(1.0))], &[BindPort::Node(mid.clone()), BindPort::Node(gnd.clone())]);
    CircuitBuilding::add_resistor(&mut b, "negative", -1.0, &mid, &gnd);
    let mut run = InstantBench::over(b.build().expect("build"), 1.0e-6, AnalysisContext::default());
    run.advance(None);
    assert!((run.voltage("mid") + 1.0).abs() < 1.0e-6, "the run ends on the lower branch: {}", run.voltage("mid"));
    let before = run.bytes();
    let branch = std::f64::consts::FRAC_1_SQRT_2;
    // the last sweep is the first again: nothing of the one between is left to start from
    for (points, want) in [(vec![0.0], vec![-branch]), (vec![1.0, 0.0], vec![1.0, branch]), (vec![0.0], vec![-branch])] {
        let log = HandLog::default();
        run.analyze(&InstantAnalysis::Dc { path: "v1".into(), param: "dc".into(), points }, &log).expect("a sweep");
        let got: Vec<f64> = log.points.borrow().iter().map(|point| point.unknown(&mid)).collect();
        assert_eq!(got.len(), want.len());
        assert!(got.iter().zip(&want).all(|(got, want)| (got - want).abs() < 1.0e-6), "{got:?} against {want:?}");
        assert!(run.bytes() == before);
    }
}

#[test]
fn a_point_of_a_sweep_writes_several_params() {
    // v(c) = vref whatever the resistor, and the diode's branch reads the second write: with r2 = 1 MOhm it takes
    // less current than with the 1 kOhm it is built with
    let mut run = InstantBench::clocked(PAUSE);
    run.advance(None);
    let write = |path: &str, param: &str, value: f64| ParamWrite { path: path.into(), param: param.into(), value: ParamValue::Real(value) };
    let points = vec![vec![write("dac", "vref", 2.0)], vec![write("dac", "vref", 1.5), write("r2", "r", 1.0e6)]];
    let log = HandLog::default();
    run.analyze(&InstantAnalysis::Sweep { points }, &log).expect("a sweep");
    let seen = log.points.borrow();
    let level = |index: usize| seen[index].unknown(run.node("c"));
    assert!((level(0) - 2.0).abs() < 1.0e-9 && (level(1) - 1.5).abs() < 1.0e-9);
    let current = |index: usize, r: f64| (level(index) - seen[index].unknown(run.node("d"))) / r;
    assert!(current(1, 1.0e6) < 2.0e-3 * current(0, 1.0e3), "the second write of the point is read");
}

#[test]
fn the_state_is_restored_byte_for_byte() {
    // AC 54: every byte of the assembly, the host's writes, the recipe's values, the nets and the solution
    let mut run = InstantBench::clocked(PAUSE);
    run.advance(None);
    let before = run.bytes();
    for analysis in InstantBench::analyses() {
        run.analyze(&analysis, &HandLog::default()).expect("the analysis runs");
        assert!(run.bytes() == before, "an analysis leaves the run as it was");
    }
    let sweep = InstantAnalysis::Dc { path: "dac".into(), param: "vref".into(), points: vec![0.5, 2.0] };
    run.analyze(&sweep, &HandLog::default()).expect("a sweep");
    assert!(run.bytes() == before, "so does a sweep, whose last value was 2 V");
    assert_eq!(run.live.circuit().given("dac").expect("the converter")[0].1, ParamValue::Real(1.0));
}

#[test]
fn a_run_analyzed_at_every_step_is_the_one_never_paused() {
    // AC 54: a cancel flag that is up pauses after each accepted step and asks for no time point, so a run paused by it
    // has the steps of one that never was; the observer sets it, for one up before the operating point ends the run there. Every analysis at each of those pauses, against the transient of the solver
    // that no host pauses, bit for bit, and against a live run gone through in one call, observation by observation
    let whole = InstantBench::clocked_circuit().transient(InstantBench::options(STOP), AnalysisContext::default()).expect("a transient").solve().expect("the run ends");
    let mut straight = InstantBench::clocked(STOP);
    let straight_log = HandLog::default();
    assert_eq!(straight.advance_into(None, &straight_log), LiveReason::End);
    let straight = straight.live.finish().expect("the result");
    InstantBench::assert_same_bits(&straight, &whole);

    let flag = Arc::new(AtomicBool::new(false));
    let mut run = InstantBench::with(InstantBench::clocked_circuit(), InstantBench::options(STOP).with_cancel(Arc::clone(&flag)), AnalysisContext::default());
    let log = HandLog { cancels: Some(Arc::clone(&flag)), ..HandLog::default() };
    let mut pauses = 0;
    while run.advance_into(None, &log) == LiveReason::Cancelled {
        pauses += 1;
        flag.store(false, Ordering::Relaxed);
        run.analyze_all(&InstantBench::analyses());
        flag.store(true, Ordering::Relaxed);
        // the flag of the run cancels its analyses too, and that leaves nothing either
        let cancelled = run.analyze(&InstantAnalysis::OperatingPoint, &HandLog::default());
        assert!(matches!(cancelled, Err(AnalogError::Cancelled { .. })));
    }
    assert!(pauses > 20, "{pauses} pauses");
    assert!(*log.points.borrow() == *straight_log.points.borrow(), "the observer sees the same steps");
    assert!(*log.observations.borrow() == *straight_log.observations.borrow(), "the sink hears the same");
    InstantBench::assert_same_bits(&run.live.finish().expect("the result"), &whole);
}

#[test]
fn a_force_stays_in_effect_in_an_analysis() {
    // the clock is high at the pause, and the host forces `code` low; the node `c` is held at 0.25 V, where neither the
    // converter nor the capacitor would leave it. Both hold in every analysis and after it, until the host lets go
    let bench = |analyses: &[InstantAnalysis]| {
        let mut circuit = InstantBench::clocked_circuit();
        circuit.forceable("c").expect("a node of the circuit");
        let mut run = InstantBench::over(circuit, STOP, AnalysisContext::default());
        let code = run.place("code");
        let force = LiveAction::Force { place: code, bytes: LOW.to_vec() };
        run.live.act(&force, ActAt::Time(2.5e-4)).expect("the net is forced");
        run.live.act(&LiveAction::ForceNode { node: "c".into(), value: 0.25 }, ActAt::Time(2.5e-4)).expect("the node is held");
        assert_eq!(run.advance(Some(PAUSE)), LiveReason::Stop);
        let before = run.bytes();
        for analysis in analyses {
            let log = HandLog::default();
            run.analyze(analysis, &log).expect("the analysis runs");
            for point in log.points.borrow().iter() {
                assert_eq!(point.net("code"), LOW);
                assert!((point.unknown(run.node("c")) - 0.25).abs() < 1.0e-6, "held at {} V", point.unknown(run.node("c")));
                assert!(point.unknown(run.node("o")).abs() < 1.0e-6, "the converter reads the forced net");
            }
            assert!(run.bytes() == before);
        }
        run.live.act(&LiveAction::Release { place: code }, ActAt::Time(5.5e-4)).expect("the net is let go");
        run.live.act(&LiveAction::ReleaseNode { node: "c".into() }, ActAt::Time(5.5e-4)).expect("the node is let go");
        run.advance(None);
        run.live.finish().expect("the result")
    };
    InstantBench::assert_same_bits(&bench(&InstantBench::analyses()), &bench(&[]));
}

#[test]
fn a_refused_action_leaves_the_instant_over() {
    // AC 6: at a stop the instant is over, and an action taken there opens it again; a refused one does not, so an
    // analysis is taken there and the run goes on as if nothing had been asked
    let bench = |refused: bool| {
        let mut run = InstantBench::clocked(STOP);
        let log = HandLog::default();
        assert_eq!(run.advance_into(Some(PAUSE), &log), LiveReason::Stop);
        if refused {
            let (before, code) = (run.bytes(), run.place("code"));
            let error = run.live.act(&LiveAction::Release { place: code }, ActAt::Now).expect_err("nothing forces the net").to_string();
            assert!(error.contains("`code`") && error.contains("not forced"), "{error}");
            run.live.act(&LiveAction::Force { place: code, bytes: vec![0; 2] }, ActAt::Now).expect_err("the net has one byte");
            assert!(run.bytes() == before);
            run.analyze(&InstantAnalysis::OperatingPoint, &HandLog::default()).expect("the instant is over");
        }
        assert_eq!(run.advance_into(None, &log), LiveReason::End);
        (run.live.finish().expect("the result"), log)
    };
    let ((plain, plain_log), (refused, refused_log)) = (bench(false), bench(true));
    InstantBench::assert_same_bits(&refused, &plain);
    assert!(*refused_log.observations.borrow() == *plain_log.observations.borrow(), "the sink hears the same");
}

#[test]
fn a_continued_run_is_the_one_no_analysis_was_run_in() {
    // AC 54: the same transient, paused at the same places and continued to the same stop, with and without the
    // analyses: every step at the same time with the same bits, and the same observations
    let bench = |analyses: &[InstantAnalysis]| {
        let mut run = InstantBench::clocked(6.5e-4);
        let log = HandLog::default();
        for pause in [0.5 * HALF, HALF, 2.3 * HALF, PAUSE, 6.0 * HALF] {
            assert_eq!(run.advance_into(Some(pause), &log), LiveReason::Stop);
            run.analyze_all(analyses);
        }
        assert_eq!(run.advance_into(None, &log), LiveReason::End);
        run.analyze_all(analyses);
        run.live.extend(STOP, Some(1.0e-5)).expect("a later stop");
        run.analyze_all(analyses);
        assert_eq!(run.advance_into(None, &log), LiveReason::End);
        (run.live.finish().expect("the result"), log)
    };
    let (alone, alone_log) = bench(&[]);
    let (analyzed, analyzed_log) = bench(&InstantBench::analyses());
    assert!(alone.len() > 20, "{} steps", alone.len());
    InstantBench::assert_same_bits(&analyzed, &alone);
    assert!(*analyzed_log.points.borrow() == *alone_log.points.borrow(), "the observer of the run sees the same steps");
    assert!(*analyzed_log.observations.borrow() == *alone_log.observations.borrow(), "the sink of the run hears the same");
}

#[test]
fn an_analysis_after_the_run_leaves_its_result() {
    // the run nobody paused, against the same run with the analyses after its end
    let run = |analyses: &[InstantAnalysis]| {
        let mut run = InstantBench::clocked(PAUSE);
        run.advance(None);
        run.analyze_all(analyses);
        run.live.finish().expect("the result")
    };
    InstantBench::assert_same_bits(&run(&InstantBench::analyses()), &run(&[]));
}

#[test]
fn a_failed_analysis_restores_too() {
    let mut run = InstantBench::clocked(PAUSE);
    run.advance(None);
    let before = run.bytes();
    // the first point is solved; at the second the resistor of 0 Ohm has no finite current
    let failing = InstantAnalysis::Dc { path: "r1".into(), param: "r".into(), points: vec![2.0e3, 0.0] };
    let log = HandLog::default();
    let error = run.analyze(&failing, &log).err().expect("a resistor of 0 Ohm fails").to_string();
    assert!(error.contains("not finite"), "{error}");
    assert_eq!(log.points.borrow().len(), 1, "the first point was solved");
    assert!(run.bytes() == before);
    let unknown = InstantAnalysis::Dc { path: "dac".into(), param: "level".into(), points: vec![1.0] };
    let error = run.analyze(&unknown, &HandLog::default()).err().expect("no such param").to_string();
    assert!(error.contains("level"), "{error}");
    assert!(run.bytes() == before);
    // and the run goes on as one nothing was tried in
    let mut control = InstantBench::clocked(PAUSE);
    control.advance(None);
    for run in [&mut run, &mut control] {
        run.live.extend(STOP, Some(1.0e-5)).expect("a later stop");
        run.advance(None);
    }
    InstantBench::assert_same_bits(&run.live.finish().expect("the result"), &control.live.finish().expect("the result"));
}

#[test]
fn a_cancelled_analysis_restores_too() {
    let flag = Arc::new(AtomicBool::new(false));
    let context = AnalysisContext { cancel: Some(Arc::clone(&flag).into()), ..AnalysisContext::default() };
    let mut run = InstantBench::over(InstantBench::clocked_circuit(), PAUSE, context);
    run.advance(None);
    let (at, before) = (run.live.at(), run.bytes());
    flag.store(true, Ordering::Relaxed);
    for analysis in InstantBench::analyses() {
        match run.analyze(&analysis, &HandLog::default()) {
            Err(AnalogError::Cancelled { time }) => assert_eq!(time, at.time, "cancelled at the instant"),
            Err(other) => panic!("the analysis is cancelled: {other}"),
            Ok(_) => panic!("the analysis is cancelled"),
        }
        assert!(run.bytes() == before);
    }
    flag.store(false, Ordering::Relaxed);
    run.analyze(&InstantAnalysis::OperatingPoint, &HandLog::default()).expect("the flag is down: it runs");
}

#[test]
fn the_flows_survive_an_analysis() {
    // the current of the capacitor is a companion current of the run's last stage: 0 in the equilibrium, and
    // (v(o) - v(c)) / R in the run, which one resistor carries into it
    let mut run = InstantBench::clocked(PAUSE);
    run.advance(None);
    let flows = |run: &InstantBench| [run.flow("c1", "q"), run.flow("r1", "i"), run.flow("d1", "i")];
    let before = flows(&run);
    let charging = (run.voltage("o") - run.voltage("c")) / 1.0e3;
    assert!(charging > 1.0e-6 && (before[0] - charging).abs() < 1.0e-6 * charging, "{:e} against {charging:e}", before[0]);
    let log = HandLog::default();
    run.analyze(&InstantAnalysis::OperatingPoint, &log).expect("an operating point");
    assert_eq!(log.points.borrow()[0].capacitor, Some(0.0), "no current in the equilibrium");
    assert_eq!(flows(&run).map(f64::to_bits), before.map(f64::to_bits));
}

#[test]
fn no_equilibrium_there_is_static() {
    // AC 51: 1 V through 1 GOhm into a node whose 1 nS to ground exists while `STATIC` is true: 0.5 V when it reads
    // true, as in the operating point the run starts from, and 1 V when it reads false
    let mut b = CircuitBuilder::new("static");
    let gnd = b.ground();
    let (top, x) = (b.node("top"), b.node("x"));
    CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &top, &gnd);
    CircuitBuilding::add_resistor(&mut b, "r1", 1.0e9, &top, &x);
    b.device(Bias::module(), "bias", &[], &[BindPort::Node(x.clone())]);
    let mut circuit = b.build().expect("build");
    let id = CircuitBuilding::node_id(&x);
    let alone = circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("an operating point").get_node(&id).expect("v(x)");
    assert!((alone - 0.5).abs() < 1.0e-6, "from initial values: {alone}");
    let mut run = InstantBench::over(circuit, 1.0e-6, AnalysisContext::default());
    run.advance(None);
    let analyses = [InstantAnalysis::OperatingPoint, InstantAnalysis::Dc { path: "v1".into(), param: "dc".into(), points: vec![1.0] }];
    for analysis in analyses {
        let log = HandLog::default();
        run.analyze(&analysis, &log).expect("the analysis");
        let v = log.points.borrow()[0].unknown(&x);
        assert!((v - 1.0).abs() < 1.0e-6, "at the last instant: {v}");
    }
}

#[test]
fn a_continued_transient_is_not_static() {
    // AC 40: the 1 nS of the test above is not there after the old stop, so the node is at 1 V at every step
    let mut b = CircuitBuilder::new("static");
    let gnd = b.ground();
    let (top, x) = (b.node("top"), b.node("x"));
    CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &top, &gnd);
    CircuitBuilding::add_resistor(&mut b, "r1", 1.0e9, &top, &x);
    b.device(Bias::module(), "bias", &[], &[BindPort::Node(x.clone())]);
    let mut run = InstantBench::over(b.build().expect("build"), 1.0e-6, AnalysisContext::default());
    assert_eq!(run.advance(None), LiveReason::End);
    run.live.extend(2.0e-6, None).expect("a later stop");
    let log = HandLog::default();
    assert_eq!(run.advance_into(None, &log), LiveReason::End);
    let points = log.points.borrow();
    assert!(!points.is_empty());
    for point in points.iter() {
        assert!((point.unknown(&x) - 1.0).abs() < 1.0e-6, "{} V at {:e} s", point.unknown(&x), point.time);
    }
}

#[test]
fn a_continued_run_is_one_run_with_the_old_stop_a_time_point() {
    // AC 45: continued from 350 us to 1 ms, against a run to 1 ms that stops at 350 us; the first part of the one has
    // smaller steps, 3.5 us against 10 us; the clocked RC is read at stops they share, within a thousandth and 1 uV
    let read = |mut run: InstantBench, continued: bool| {
        let log = HandLog::default();
        if continued {
            assert_eq!(run.advance_into(None, &log), LiveReason::End);
            run.live.extend(STOP, None).expect("a later stop");
        } else {
            assert_eq!(run.advance_into(Some(PAUSE), &log), LiveReason::Stop);
        }
        let mut read = Vec::new();
        for stop in [4.5e-4, 5.5e-4, 7.5e-4, 9.5e-4] {
            assert_eq!(run.advance_into(Some(stop), &log), LiveReason::Stop);
            read.push((run.net("code"), run.net("n"), run.voltage("c")));
        }
        run.advance_into(None, &log);
        // the settle phase is recorded at every step, and the steps of the two differ; both settle at the old stop
        let (settles, others): (Vec<_>, Vec<_>) = log.observations.take().into_iter().partition(|seen| seen.path == "$settle");
        assert!(settles.iter().any(|seen| (seen.time - PAUSE).abs() < 1.0e-15), "the old stop is a time point");
        (read, others)
    };
    let ((got, got_observations), (want, want_observations)) = (read(InstantBench::clocked(PAUSE), true), read(InstantBench::clocked(STOP), false));
    assert!(got_observations == want_observations, "every change and record at the same tick");
    for ((code, count, v), (want_code, want_count, want_v)) in got.iter().zip(&want) {
        assert_eq!((code, count), (want_code, want_count));
        assert!((v - want_v).abs() <= 1.0e-6 + 1.0e-3 * want_v.abs(), "{v} V against {want_v} V");
    }
}

#[test]
fn the_largest_step_of_a_continuation_follows_its_stop() {
    // AC 46: nothing moves in a divider, so the step grows to its bound: the stop over 100, 10 us and then 100 us
    let mut b = CircuitBuilder::new("divider");
    let gnd = b.ground();
    let (top, mid) = (b.node("top"), b.node("mid"));
    CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &top, &gnd);
    CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &top, &mid);
    CircuitBuilding::add_resistor(&mut b, "r2", 1.0e3, &mid, &gnd);
    let mut run = InstantBench::over(b.build().expect("build"), 1.0e-3, AnalysisContext::default());
    let mut largest = Vec::new();
    for (start, later) in [(0.0, Some(1.0e-2)), (1.0e-3, None)] {
        let log = HandLog::default();
        assert_eq!(run.advance_into(None, &log), LiveReason::End);
        let times: Vec<f64> = std::iter::once(start).chain(log.points.borrow().iter().map(|point| point.time)).collect();
        largest.push(times.windows(2).map(|pair| pair[1] - pair[0]).fold(0.0, f64::max));
        if let Some(stop) = later {
            run.live.extend(stop, None).expect("a later stop");
        }
    }
    // to two ticks of 1 fs, one for each end of a step
    for (step, bound) in largest.into_iter().zip([1.0e-5, 1.0e-4]) {
        assert!(step > 0.5 * bound && step <= bound + 2.0e-15, "{step:e} s against {bound:e} s");
    }
}

#[test]
fn reads_of_a_transient_change_nothing() {
    // AC 33: a run read at each stop any number of times is the one that is not read
    let bench = |reads: usize| {
        let mut run = InstantBench::clocked(STOP);
        let log = HandLog::default();
        for stop in [0.5e-4, PAUSE, 6.5e-4] {
            assert_eq!(run.advance_into(Some(stop), &log), LiveReason::Stop);
            let before = run.bytes();
            for _ in 0..reads {
                let _ = (run.voltage("c"), run.flow("r1", "i"), run.flow("c1", "q"), run.net("code"));
                assert!(run.bytes() == before);
            }
        }
        run.advance_into(None, &log);
        (run.live.finish().expect("the result"), log)
    };
    let ((plain, plain_log), (read, read_log)) = (bench(0), bench(5));
    InstantBench::assert_same_bits(&read, &plain);
    assert!(*read_log.observations.borrow() == *plain_log.observations.borrow(), "the sink hears the same");
}

#[test]
fn the_analysis_global_is_that_of_the_analysis() {
    // §11.1.1: `analysis(Analysis::Dc)` is true during the whole of a `Dc`, this one too, and false again after it
    let mut b = CircuitBuilder::new("globals");
    let gnd = b.ground();
    let n = b.node("n");
    CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &n, &gnd);
    CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &n, &gnd);
    b.session_param("vdd", ParamValue::Real(1.8));
    b.device(mixed_design::Globals::module(), "probe", &[], &[]);
    let mut run = InstantBench::over(b.build().expect("build"), 1.0e-6, AnalysisContext::default());
    run.advance(None);
    let read = |view: &StepView<'_>| view.operating_point_variable("probe", "dc").map(<[u8]>::to_vec);
    assert_eq!(read(&run.live.view()), Some(MixedParts::real(0.0).to_vec()));
    let log = HandLog::default();
    run.analyze(&InstantAnalysis::OperatingPoint, &log).expect("an operating point");
    assert_eq!(log.points.borrow()[0].dc_global, Some(MixedParts::real(1.0).to_vec()));
    assert_eq!(read(&run.live.view()), Some(MixedParts::real(0.0).to_vec()));
}

#[test]
fn a_settle_commit_of_the_stop_waits_for_the_next_time_point() {
    // §15 S1: `out` is raised in the settle phase of the clock's first edge, where the run ends, so it is due at the
    // next time point and an analysis at the stop still reads it low, though the step after the stop was already told.
    // The settle phase of the sweep's first point raises it again, for the second point (§15 S6).
    let build = || {
        let mut b = CircuitBuilder::new("settle commit");
        let gnd = b.ground();
        let o = b.node("c");
        let net = |name: &str| BindPort::Net(name.into());
        b.device(digital::Timer::module(), "clk", &[("half", ParamValue::Real(HALF))], &[net("code")]);
        b.device(digital::SettleEvent::module(), "raise", &[("delay", ParamValue::Real(0.0))], &[net("code"), net("out")]);
        b.device(mixed_design::BitDigitalToAnalog::module(), "dac", &[("vref", ParamValue::Real(1.0))], &[net("out"), BindPort::Node(o.clone())]);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &o, &gnd);
        let mut run = InstantBench::over(b.build().expect("build"), HALF, AnalysisContext::default());
        run.advance(None);
        (run, o)
    };
    let (mut run, o) = build();
    let log = HandLog::default();
    run.analyze(&InstantAnalysis::Dc { path: "dac".into(), param: "vref".into(), points: vec![1.0, 2.0] }, &log).expect("a sweep");
    let seen: Vec<(f64, Vec<u8>)> = log.points.borrow().iter().map(|point| (point.unknown(&o), point.net("out").to_vec())).collect();
    assert_eq!((&seen[0].1[..], &seen[1].1[..]), (&LOW[..], &HIGH[..]));
    assert!(seen[0].0.abs() < 1.0e-9 && (seen[1].0 - 2.0).abs() < 1.0e-9, "{seen:?}");
    let (mut control, _) = build();
    for run in [&mut run, &mut control] {
        run.live.extend(2.0 * HALF, Some(1.0e-5)).expect("a later stop");
        run.advance(None);
        assert_eq!(run.net("out"), HIGH, "the commit landed in the continued run");
    }
    InstantBench::assert_same_bits(&run.live.finish().expect("the result"), &control.live.finish().expect("the result"));
}

#[test]
fn what_cannot_be_undone_is_refused() {
    let refusal = |run: &mut InstantBench, analysis: &InstantAnalysis| run.analyze(analysis, &HandLog::default()).err().expect("a refusal").to_string();
    // before the first call there is no instant
    let mut run = InstantBench::clocked(PAUSE);
    assert!(refusal(&mut run, &InstantAnalysis::OperatingPoint).contains("has not begun"));
    // paused inside an instant: the counter's commit of the edge is due at its next microstep
    let code = run.place("code");
    let until = Until { waits: vec![HostWait::Rise(code)], stop: None };
    let stop = run.live.advance(&until, HandLog::default().hands()).expect("the clock rises");
    assert!(matches!(stop.reason, LiveReason::Wait { index: 0, .. }), "{:?}", stop.reason);
    assert!(refusal(&mut run, &InstantAnalysis::OperatingPoint).contains("the instant is not over"));
    assert_eq!(run.advance(None), LiveReason::End, "the run goes on");
    // an instance is bound again for a structural param
    let mut b = CircuitBuilder::new("structural");
    let gnd = b.ground();
    let n = b.node("n");
    CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &n, &gnd);
    b.device(circuit::OptionalResistor::module(), "r1", &[], &[BindPort::Node(n), BindPort::Node(gnd)]);
    let mut run = InstantBench::over(b.build().expect("build"), 1.0e-6, AnalysisContext::default());
    run.advance(None);
    let before = run.bytes();
    let refused = refusal(&mut run, &InstantAnalysis::Dc { path: "r1".into(), param: "w".into(), points: vec![2.0e-3] });
    assert!(refused.contains("`r1.w` is a structural param"), "{refused}");
    assert!(run.bytes() == before);
    // what an IRREVERSIBLE reaction does is outside the simulator
    let mut b = CircuitBuilder::new("irreversible");
    let gnd = b.ground();
    let n = b.node("n");
    CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &n, &gnd);
    CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &n, &gnd);
    b.device(mixed_design::Delay::module(), "kick", &[("at", ParamValue::Real(5.0e-7))], &[BindPort::Net("go".into())]);
    b.device(digital::Stub::module(), "firmware", &[], &[BindPort::Net("go".into()), BindPort::Net("out".into())]);
    let mut run = InstantBench::over(b.build().expect("build"), 1.0e-6, AnalysisContext::default());
    run.advance(None);
    let refused = refusal(&mut run, &InstantAnalysis::OperatingPoint);
    assert!(refused.contains("`firmware`") && refused.contains("IRREVERSIBLE"), "{refused}");
    // no reaction runs in a small-signal sweep, so it is not refused
    assert_eq!(run.small_signal().len(), 3);
}

#[test]
fn ac_linearizes_around_the_last_solution() {
    // AC 50, 52: a diode fed by the ramp through 1 kOhm, 100 nF beside it, 1 A of small signal into the node. Around
    // the run's last solution v(d), V = 1/(1/R + g + jwC) with g = Is/vt*exp(v/vt); around an operating point, where
    // the ramp is at 0 V, g is nearly nothing
    let mut b = CircuitBuilder::new("ramped diode");
    let gnd = b.ground();
    let (ramp, d) = (b.node("ramp"), b.node("d"));
    b.device(circuit::RampSource::module(), "slope", &[], &[BindPort::Node(ramp.clone()), BindPort::Node(gnd.clone())]);
    CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &ramp, &d);
    CircuitBuilding::add_diode(&mut b, "d1", 1.0e-14, &d, &gnd);
    CircuitBuilding::add_capacitor(&mut b, "c1", 1.0e-7, &d, &gnd);
    b.device(circuit::AcCurrentSource::module(), "i1", &[("i", ParamValue::Real(1.0))], &[BindPort::Node(d.clone())]);
    let mut run = InstantBench::over(b.build().expect("build"), 2.0e-3, AnalysisContext::default());
    run.advance(None);
    let v = run.voltage("d");
    let conductance = 1.0e-3 + 1.0e-14 / 0.02585 * (v / 0.02585).exp();
    assert!(conductance > 2.0e-3, "the diode conducts at {v} V");
    let before = run.bytes();
    for step in run.small_signal().iter() {
        let got = step.get_node(&CircuitBuilding::node_id(&d)).expect("v(d)");
        let susceptance = 2.0 * std::f64::consts::PI * step.frequency * 1.0e-7;
        let squared = conductance * conductance + susceptance * susceptance;
        let (re, im) = (conductance / squared, -susceptance / squared);
        let error = (got.re - re).hypot(got.im - im) * squared.sqrt();
        assert!(error < 1.0e-6, "at {} Hz: {got} against {re} + {im}j", step.frequency);
    }
    assert!(run.bytes() == before);
}

#[test]
fn ac_at_an_instant_gives_the_phasor_of_a_flow_term() {
    // the current of r1 is no unknown: 1 A of small signal into `d`, which r1 and r2 join to ground (the source holds
    // `top`), so v(d) = 750 V and i(r1), from `top` to `d`, is -0.75 A at every frequency
    let mut b = CircuitBuilder::new("term");
    let gnd = b.ground();
    let (top, d) = (b.node("top"), b.node("d"));
    CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &top, &gnd);
    CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &top, &d);
    CircuitBuilding::add_resistor(&mut b, "r2", 3.0e3, &d, &gnd);
    b.device(circuit::AcCurrentSource::module(), "i1", &[("i", ParamValue::Real(1.0))], &[BindPort::Node(d)]);
    let mut run = InstantBench::over(b.build().expect("build"), 1.0e-6, AnalysisContext::default());
    run.advance(None);
    let before = run.bytes();
    let term = FlowTerm { instance: "r1".into(), term: "i".into() };
    let analysis = InstantAnalysis::AcWithTerms { options: InstantBench::frequencies(), terms: vec![term.clone()] };
    let InstantResult::Ac(result) = run.analyze(&analysis, &HandLog::default()).expect("a small-signal sweep") else {
        panic!("a small-signal sweep gives one");
    };
    let steps: Vec<_> = result.iter().map(|step| step.term_phasor(&term).expect("the term asked for")).collect();
    assert_eq!(steps.len(), 3);
    for current in steps {
        assert!((current.re + 0.75).abs() < 1.0e-9 && current.im.abs() < 1.0e-9, "i(r1) = {current}");
    }
    assert!(run.bytes() == before);
}

#[test]
fn a_small_signal_sweep_reads_the_time_of_the_instant() {
    // §16.2 rule 3, §16.4 rule 2: every call of the device in the sweep reads `now()` as the instant and `STATIC` as
    // false, and no operating point is solved before it: every call has the run's solution, 1 V
    const TAG: f64 = 160_401.0;
    let mut b = CircuitBuilder::new("recorded");
    let gnd = b.ground();
    let n = b.node("n");
    CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &n, &gnd);
    b.device(FixtureModules::all().probe, "load", &[("tag", ParamValue::Real(TAG))], &[BindPort::Node(n)]);
    let mut run = InstantBench::over(b.build().expect("build"), 1.0e-6, AnalysisContext::default());
    run.advance(None);
    let time = run.live.at().time;
    let earlier = RecordedCall::recorded(TAG as u64).len();
    run.small_signal();
    let calls = RecordedCall::recorded(TAG as u64);
    let sweep = &calls[earlier..];
    assert!(!sweep.is_empty());
    let real = |bytes: &[u8]| f64::from_le_bytes(bytes[..8].try_into().expect("eight bytes"));
    for call in sweep {
        assert_eq!((real(&call.reads[1]), call.reads[3][0]), (time, 0));
        assert!((real(&call.reads[0]) - 1.0).abs() < 1.0e-9, "{}", real(&call.reads[0]));
    }
}

#[test]
fn noise_at_an_instant_of_a_divider_is_the_closed_form() {
    // AC 53: 1 kOhm over 3 kOhm with 1 nF at the output, S = 4kT*Rp/(1 + (w*Rp*C)^2), Rp = R1*R2/(R1 + R2)
    let mut b = CircuitBuilder::new("divider");
    let gnd = b.ground();
    let (ramp, mid) = (b.node("ramp"), b.node("mid"));
    b.device(circuit::RampSource::module(), "slope", &[], &[BindPort::Node(ramp.clone()), BindPort::Node(gnd.clone())]);
    for (path, r, p, n) in [("r1", 1.0e3, &ramp, &mid), ("r2", 3.0e3, &mid, &gnd)] {
        b.device(circuit::NoisyResistor::module(), path, &[("r", ParamValue::Real(r))], &[BindPort::Node(p.clone()), BindPort::Node(n.clone())]);
    }
    CircuitBuilding::add_capacitor(&mut b, "c1", 1.0e-9, &mid, &gnd);
    let mut run = InstantBench::over(b.build().expect("build"), 1.0e-4, AnalysisContext::default());
    run.advance(None);
    let before = run.bytes();
    let analysis = InstantAnalysis::Noise(InstantBench::noise_at(CircuitBuilding::node_id(&mid)));
    let InstantResult::Noise(noise) = run.analyze(&analysis, &HandLog::default()).expect("a noise run") else { panic!("a noise run gives one") };
    assert_eq!(noise.frequencies.len(), 3);
    for (frequency, got) in noise.frequencies.iter().zip(&noise.out_noise_squared) {
        let pole = 2.0 * std::f64::consts::PI * frequency * 750.0 * 1.0e-9;
        let want = 4.0 * circuit::K_B * Tolerances::default().temperature * 750.0 / (1.0 + pole * pole);
        assert!((got - want).abs() < 1.0e-9 * want, "at {frequency} Hz: {got:e} against {want:e}");
    }
    assert!(run.bytes() == before);
}

/// A solved point or an accepted step as the host's observer saw it.
#[derive(Clone, Debug, PartialEq)]
struct ObservedPoint {
    /// Its time, seconds.
    time: f64,
    /// The solution, by unknown index.
    solution: Vec<f64>,
    /// The bytes of each net, by net id.
    nets: Vec<Vec<u8>>,
    /// The name of each net, by net id.
    names: Vec<String>,
    /// The flow of the capacitor `c1`, in a circuit that has one.
    capacitor: Option<f64>,
    /// The variable `dc` of the instance `probe`, in a circuit that has one.
    dc_global: Option<Vec<u8>>,
}

impl ObservedPoint {
    /// The value of the unknown `reference`.
    fn unknown(&self, reference: &AnalogReference) -> f64 {
        self.solution[reference.index().expect("an unknown")]
    }

    /// The bytes of the net `name`.
    fn net(&self, name: &str) -> &[u8] {
        &self.nets[self.names.iter().position(|known| known == name).expect("a net")]
    }
}

/// What the host's sink and observer were given.
#[derive(Default)]
struct HandLog {
    /// The solved points or the accepted steps, in order.
    points: RefCell<Vec<ObservedPoint>>,
    /// The observations, in order.
    observations: RefCell<Vec<SideObservation>>,
    /// The name of each net, by net id.
    names: RefCell<Vec<String>>,
    /// A cancel flag the observer sets at every step it sees.
    cancels: Option<Arc<AtomicBool>>,
}

impl HandLog {
    /// The hands of one call, which write in this log.
    fn hands(&self) -> HostHands<'_> {
        HostHands { sink: Box::new(RecordingHand(self)), observer: Box::new(RecordingHand(self)) }
    }
}

/// A sink and an observer that write in a log.
struct RecordingHand<'l>(&'l HandLog);

impl Sink for RecordingHand<'_> {
    fn observe(&mut self, o: &SideObservation) {
        self.0.observations.borrow_mut().push(o.clone());
    }
}

impl StepObserver for RecordingHand<'_> {
    fn step(&mut self, step: &StepView<'_>) {
        if let Some(flag) = &self.0.cancels {
            flag.store(true, Ordering::Relaxed);
        }
        let names = self.0.names.borrow().clone();
        self.0.points.borrow_mut().push(ObservedPoint {
            time: step.time(),
            solution: (0..).map_while(|index| step.unknown(index)).collect(),
            nets: (0..names.len()).map(|id| step.net(NetId(id as u32)).expect("a net").to_vec()).collect(),
            names,
            capacitor: step.term_value("c1", "q"),
            dc_global: step.operating_point_variable("probe", "dc").map(<[u8]>::to_vec),
        });
    }
}

/// Everything a test can read of a paused run, byte for byte.
#[derive(Clone, Debug, PartialEq)]
struct RunBytes {
    /// The assembly whole: slots, evaluations, limits, histories, watches, stage. Its text writes every `f64` so that
    /// two different ones differ.
    assembly: String,
    /// The host's writes, those the next analysis commits, and where the next point of a sweep starts.
    writes: String,
    /// The values the converter is bound with.
    given: String,
    /// The instant the run is at.
    at: String,
    /// The solution.
    solution: Vec<u64>,
    /// Each net.
    nets: Vec<Vec<u8>>,
}

/// A live transient and the names a test reads it by.
struct InstantBench {
    /// The run.
    live: LiveTransient,
    /// The name of each net, by net id.
    names: Vec<String>,
}

impl InstantBench {
    /// The options of a run to `stop`.
    fn options(stop: f64) -> TransientAnalysisOptions {
        TransientAnalysisOptions::new(stop, stop.min(PAUSE) / 50.0)
    }

    /// A run of `circuit` to `stop` that has not begun.
    fn over(circuit: CircuitInstance, stop: f64, context: AnalysisContext) -> InstantBench {
        InstantBench::with(circuit, InstantBench::options(stop), context)
    }

    /// A run of `circuit` with `options` that has not begun.
    fn with(circuit: CircuitInstance, options: TransientAnalysisOptions, context: AnalysisContext) -> InstantBench {
        let mut nets: Vec<(u32, String)> = circuit.bound().digital.plan().nets.iter().enumerate().map(|(id, net)| (id as u32, net.name.clone())).collect();
        nets.sort_unstable();
        let options = LiveOptions { options, context, policy: Policy::default() };
        InstantBench { live: LiveTransient::new(circuit, options).expect("a live transient"), names: nets.into_iter().map(|(_, name)| name).collect() }
    }

    /// A run of the clocked circuit to `stop`.
    fn clocked(stop: f64) -> InstantBench {
        InstantBench::over(InstantBench::clocked_circuit(), stop, AnalysisContext::default())
    }

    /// The clock `code`, a counter `n` of its rises, a converter to 1 V at `o`, 1 kOhm and 100 nF at `c`, 1 kOhm and a
    /// diode at `d`, a ramp of 1 kV/s at `ramp`, and a device that writes down the time of each settle phase.
    fn clocked_circuit() -> CircuitInstance {
        let mut b = CircuitBuilder::new("clock, converter, rc and diode");
        let gnd = b.ground();
        let [o, c, d, ramp] = ["o", "c", "d", "ramp"].map(|name| b.node(name));
        let net = |name: &str| BindPort::Net(name.into());
        b.device(digital::Timer::module(), "clk", &[("half", ParamValue::Real(HALF))], &[net("code")]);
        b.device(digital::Counter::module(), "cnt", &[], &[net("code"), net("n")]);
        b.device(mixed_design::BitDigitalToAnalog::module(), "dac", &[("vref", ParamValue::Real(1.0))], &[net("code"), BindPort::Node(o.clone())]);
        b.device(circuit::NoisyResistor::module(), "r1", &[("r", ParamValue::Real(1.0e3))], &[BindPort::Node(o.clone()), BindPort::Node(c.clone())]);
        CircuitBuilding::add_capacitor(&mut b, "c1", 1.0e-7, &c, &gnd);
        CircuitBuilding::add_resistor(&mut b, "r2", 1.0e3, &o, &d);
        CircuitBuilding::add_diode(&mut b, "d1", 1.0e-14, &d, &gnd);
        b.device(circuit::RampSource::module(), "slope", &[], &[BindPort::Node(ramp.clone()), BindPort::Node(gnd.clone())]);
        CircuitBuilding::add_resistor(&mut b, "r3", 1.0e3, &ramp, &gnd);
        b.device(SettleTime::module(), "settles", &[], &[]);
        b.build().expect("build")
    }

    /// Every analysis a run is interrupted with where its result does not matter.
    fn analyses() -> Vec<InstantAnalysis> {
        vec![
            InstantAnalysis::OperatingPoint,
            InstantAnalysis::Dc { path: "dac".into(), param: "vref".into(), points: vec![0.5, 2.0] },
            InstantAnalysis::Ac(InstantBench::frequencies()),
            InstantAnalysis::Noise(InstantBench::noise_at(NodeIdentifier::Gnd)),
        ]
    }

    /// Three frequencies from 100 Hz to 1 MHz.
    fn frequencies() -> AcSweepAnalysisOptions {
        AcSweepAnalysisOptions { start_frequency: 1.0e2, stop_frequency: 1.0e6, steps: 3, logarithmic: true }
    }

    /// The noise of the potential of `output` over those frequencies.
    fn noise_at(output: NodeIdentifier) -> NoiseAnalysisOptions {
        NoiseAnalysisOptions {
            sweep_options: InstantBench::frequencies(),
            output_node: output,
            reference_node: NodeIdentifier::Gnd,
            input_source_name: None,
            output_flow: None,
        }
    }

    /// Runs a small-signal sweep at the instant the run is at.
    fn small_signal(&mut self) -> AcAnalysisResult {
        match self.analyze(&InstantAnalysis::Ac(InstantBench::frequencies()), &HandLog::default()).expect("a small-signal sweep") {
            InstantResult::Ac(result) => result,
            _ => panic!("a small-signal sweep gives one"),
        }
    }

    /// Runs to `pause`, or to the stop of the run, and says why it ended.
    fn advance(&mut self, pause: Option<f64>) -> LiveReason {
        self.advance_into(pause, &HandLog::default())
    }

    /// Runs to `pause`, or to the stop of the run, with the hands of `log`.
    fn advance_into(&mut self, pause: Option<f64>, log: &HandLog) -> LiveReason {
        log.names.borrow_mut().clone_from(&self.names);
        self.live.advance(&Until { waits: Vec::new(), stop: pause }, log.hands()).expect("the run advances").reason
    }

    /// Runs `analysis` at the instant the run is at, with the hands of `log`.
    fn analyze(&mut self, analysis: &InstantAnalysis, log: &HandLog) -> Result<InstantResult> {
        log.names.borrow_mut().clone_from(&self.names);
        self.live.analyze(analysis, log.hands())
    }

    /// Runs each of `analyses`.
    fn analyze_all(&mut self, analyses: &[InstantAnalysis]) {
        for analysis in analyses {
            self.analyze(analysis, &HandLog::default()).expect("the analysis runs");
        }
    }

    /// The node `name`.
    fn node(&self, name: &str) -> &AnalogReference {
        self.live.circuit().node(name).expect("a node")
    }

    /// The voltage of the node `name` where the run is.
    fn voltage(&self, name: &str) -> f64 {
        self.live.view().unknown(self.node(name).index().expect("an unknown")).expect("a voltage")
    }

    /// The flow of term `term` of `instance` where the run is.
    fn flow(&self, instance: &str, term: &str) -> f64 {
        self.live.view().term_value(instance, term).expect("a flow")
    }

    /// The net `name` as a place a host waits on.
    fn place(&self, name: &str) -> HostPlace {
        let id = self.names.iter().position(|known| known == name).expect("a net");
        HostPlace { net: NetId(id as u32), element: None }
    }

    /// The bytes of the net `name` where the run is.
    fn net(&self, name: &str) -> Vec<u8> {
        self.live.view().net(self.place(name).net).expect("a net").to_vec()
    }

    /// Everything the run holds that a test can read.
    fn bytes(&self) -> RunBytes {
        let (circuit, view) = (self.live.circuit(), self.live.view());
        let bound = circuit.bound();
        RunBytes {
            assembly: InstantBench::state_text(&bound.analog),
            writes: format!("{:?} {:?} {:?}", bound.host_writes, bound.host_changes, bound.sweep_solution),
            given: format!("{:?}", circuit.given("dac")),
            at: format!("{:?}", self.live.at()),
            solution: (0..).map_while(|index| view.unknown(index)).map(f64::to_bits).collect(),
            nets: (0..self.names.len()).map(|id| view.net(NetId(id as u32)).expect("a net").to_vec()).collect(),
        }
    }

    /// The text of `assembly` without what the calls of a device leave in its handle and no run reads: the count of the
    /// times its lock was taken, and the pointers of the last call's buffers, stale once it returned (`CallBuffers`).
    fn state_text(assembly: &impl std::fmt::Debug) -> String {
        let text = format!("{assembly:#?}");
        let of_a_call = |line: &&str| line.trim_start().starts_with("0x") || line.trim_start().starts_with("locks: ");
        text.lines().filter(|line| !of_a_call(line)).collect::<Vec<_>>().join("\n")
    }

    /// Every step of `got` is the step of `want`: its time, every unknown and every net, bit for bit.
    fn assert_same_bits(got: &TransientAnalysisResult, want: &TransientAnalysisResult) {
        assert_eq!(got.len(), want.len(), "the same number of steps");
        for (got, want) in got.iter().zip(want.iter()) {
            let time = want.time();
            assert_eq!(got.time().to_bits(), time.to_bits(), "a step at {:e} s against {time:e} s", got.time());
            assert_eq!(got.digital_nets(), want.digital_nets(), "the nets at {time:e} s");
            assert_eq!(got.values().len(), want.values().len(), "the unknowns at {time:e} s");
            for (variable, want) in want.values() {
                let got = got.get(variable.clone()).unwrap_or_else(|| panic!("no {variable:?} at {time:e} s"));
                assert_eq!(got.to_bits(), want.to_bits(), "{variable:?} at {time:e} s: {got:e} against {want:e}");
            }
        }
    }
}
