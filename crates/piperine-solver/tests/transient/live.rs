//! A transient that lives between two calls: paused and gone on with, cancelled, failed, continued to a later stop
//! (feature `host-iii`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use piperine_abi::layout::LOW;
use piperine_device_fixtures::circuit;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::digital;
use piperine_device_fixtures::mixed_design;
use piperine_solver::prelude::NetKey;
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{
    ActAt, AnalogError, AnalysisContext, CircuitBuilder, CircuitInstance,
    GradientParam, GradientRequest, HostHands, HostPlace, HostWait, LiveAction, LiveOptions, LiveReason, LiveStop, LiveTransient, NetId, ParamTangent, SetOutcome, Solver,
    TransientAnalysisOptions, TransientAnalysisResult, Until,
};
use piperine_solver::protocol::{ObservationKind, SideObservation, Sink, StepObserver, StepView, Tick};

use super::host_crossing::NoHands;

/// Half the period of the clock, seconds.
const HALF: f64 = 1.0e-4;
/// The stop of the clocked runs, seconds.
const STOP: f64 = 1.0e-3;

/// Keeps every observation.
struct Tape(Rc<RefCell<Vec<SideObservation>>>);

impl Sink for Tape {
    fn observe(&mut self, o: &SideObservation) {
        self.0.borrow_mut().push(o.clone());
    }
}

/// Keeps every observation, and sets a flag with the commit the clock makes at the tick `at`.
struct CancellingTape {
    /// The observations.
    tape: Rc<RefCell<Vec<SideObservation>>>,
    /// The flag.
    flag: Arc<AtomicBool>,
    /// The tick of the edge that sets it.
    at: Tick,
}

impl Sink for CancellingTape {
    fn observe(&mut self, o: &SideObservation) {
        self.tape.borrow_mut().push(o.clone());
        if matches!(o.kind, ObservationKind::Commit { made, .. } if made == self.at) {
            self.flag.store(true, Ordering::Relaxed);
        }
    }
}

/// Sets a flag in the call of the step numbered `at`.
struct CancelAt {
    /// The flag.
    flag: Arc<AtomicBool>,
    /// The steps seen.
    calls: Rc<RefCell<usize>>,
    /// The step that sets it.
    at: usize,
}

impl StepObserver for CancelAt {
    fn step(&mut self, _: &StepView<'_>) {
        *self.calls.borrow_mut() += 1;
        if *self.calls.borrow() == self.at {
            self.flag.store(true, Ordering::Relaxed);
        }
    }
}

/// Keeps the time and the current of the capacitor `c1` of the first step it sees.
struct FirstCurrent(Rc<RefCell<Option<(f64, Option<f64>)>>>);

impl StepObserver for FirstCurrent {
    fn step(&mut self, step: &StepView<'_>) {
        if self.0.borrow().is_none() {
            self.0.replace(Some((step.time(), step.term_value("c1", "q"))));
        }
    }
}

/// The circuits of this file and their runs.
struct Live;

impl Live {
    /// A clock of half period `half` that drives a DAC into an RC of 100 us.
    fn clocked(half: f64) -> CircuitInstance {
        let net = |name: &str| BindPort::Net(name.to_string());
        let mut b = CircuitBuilder::new("clock -> dac -> rc");
        let (gnd, o, c) = (b.ground(), b.node("o"), b.node("c"));
        b.device(digital::Timer::module(), "clk", &[("half", ParamValue::Real(half))], &[net("code")]);
        b.device(mixed_design::BitDigitalToAnalog::module(), "dac", &[("vref", ParamValue::Real(1.0))], &[net("code"), BindPort::Node(o.clone())]);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &o, &c);
        CircuitBuilding::add_capacitor(&mut b, "c1", 1.0e-7, &c, &gnd);
        b.build().expect("build")
    }

    /// A clock of half period `HALF` and nothing analog.
    fn clock_alone() -> CircuitInstance {
        let mut b = CircuitBuilder::new("clock");
        b.device(digital::Timer::module(), "clk", &[("half", ParamValue::Real(HALF))], &[BindPort::Net("code".to_string())]);
        b.build().expect("build")
    }

    /// A source of 0 V over 1 kOhm into 1 uF.
    fn low_pass() -> CircuitInstance {
        let mut b = CircuitBuilder::new("low pass");
        let (gnd, input, output) = (b.ground(), b.node("in"), b.node("out"));
        CircuitBuilding::add_voltage_source(&mut b, "v1", 0.0, &input, &gnd);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &input, &output);
        CircuitBuilding::add_capacitor(&mut b, "c1", 1.0e-6, &output, &gnd);
        b.build().expect("build")
    }

    /// A net `set` that goes high at time 0, in the first round of the operating point, drives a DAC of 1 V, and a comparator
    /// with 0.5 V writes `above`: low in the first round, high from the second on. A trip wire lies across the DAC's output.
    fn settling_in_two_rounds() -> CircuitInstance {
        let net = |name: &str| BindPort::Net(name.to_string());
        let mut b = CircuitBuilder::new("two rounds");
        let (gnd, level, reference) = (b.ground(), b.node("level"), b.node("reference"));
        b.device(mixed_design::Delay::module(), "kick", &[("at", ParamValue::Real(0.0))], &[net("go")]);
        b.device(digital::Setter::module(), "setter", &[], &[net("go"), net("set")]);
        b.device(mixed_design::BitDigitalToAnalog::module(), "dac", &[], &[net("set"), BindPort::Node(level.clone())]);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &level, &gnd);
        CircuitBuilding::add_voltage_source(&mut b, "vr", 0.5, &reference, &gnd);
        b.device(circuit::TripWire::module(), "wire", &[], &[BindPort::Node(level.clone()), BindPort::Node(gnd)]);
        b.device(mixed_design::Comparator::module(), "cmp", &[], &[BindPort::Node(level), BindPort::Node(reference), net("above")]);
        b.build().expect("build")
    }

    /// The options of the clocked runs.
    fn options() -> TransientAnalysisOptions {
        TransientAnalysisOptions::new(STOP, 1.0e-5)
    }

    /// A run of `circuit` that has not begun.
    fn of(circuit: CircuitInstance, options: TransientAnalysisOptions) -> LiveTransient {
        LiveTransient::new(circuit, LiveOptions { options, context: AnalysisContext::default() }).expect("the options are taken")
    }

    /// Runs `live` to `stop`, or to its end, with every observation on `tape`.
    fn run_to(live: &mut LiveTransient, stop: Option<f64>, tape: &Rc<RefCell<Vec<SideObservation>>>) -> LiveStop {
        let hands = HostHands { sink: Box::new(Tape(Rc::clone(tape))), observer: Box::new(NoHands) };
        live.advance(&Until { waits: Vec::new(), stop }, hands).expect("the run goes on")
    }

    /// The low pass whose source steps to 1 V at 100 us, to run to 500 us in steps of at most 1 us.
    fn charging() -> LiveTransient {
        Live::charging_as(TransientAnalysisOptions::new(5.0e-4, 1.0e-6).with_max_time_step(1.0e-6))
    }

    /// The same with `options`.
    fn charging_as(options: TransientAnalysisOptions) -> LiveTransient {
        let mut live = Live::of(Live::low_pass(), options);
        let step = LiveAction::Set { path: "v1".to_string(), param: "dc".to_string(), value: ParamValue::Real(1.0) };
        assert_eq!(live.act(&step, ActAt::Time(1.0e-4)).expect("the source takes a step"), SetOutcome::Committed);
        live
    }

    /// A DAC of 1 V whose code is the net `drive`, a second one driven by a clock on `code`, a node `held` over 1 kOhm from a
    /// source of 1 V, and a resistor `x` of a structural shape.
    fn spoken_to() -> CircuitInstance {
        let net = |name: &str| BindPort::Net(name.to_string());
        let mut b = CircuitBuilder::new("spoken to before the run");
        let (gnd, driven, forced, top, held) = (b.ground(), b.node("driven"), b.node("forced"), b.node("top"), b.node("held"));
        b.device(mixed_design::BitDigitalToAnalog::module(), "d1", &[], &[net("drive"), BindPort::Node(driven.clone())]);
        b.device(digital::Timer::module(), "clk", &[("half", ParamValue::Real(HALF))], &[net("code")]);
        b.device(mixed_design::BitDigitalToAnalog::module(), "d2", &[], &[net("code"), BindPort::Node(forced.clone())]);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &driven, &gnd);
        CircuitBuilding::add_resistor(&mut b, "r2", 1.0e3, &forced, &gnd);
        CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &top, &gnd);
        CircuitBuilding::add_resistor(&mut b, "r3", 1.0e3, &top, &held);
        b.device(circuit::OptionalResistor::module(), "x", &[], &[BindPort::Node(top), BindPort::Node(gnd)]);
        let mut circuit = b.build().expect("build");
        circuit.forceable("held").expect("a node of the circuit");
        circuit
    }

    /// The voltage of the node `name` where `live` is.
    fn voltage(live: &LiveTransient, name: &str) -> f64 {
        let unknown = live.circuit().node(name).and_then(|node| node.index()).expect("an unknown");
        live.view().unknown(unknown).expect("a voltage")
    }

    /// Asserts that `current` is the one of the low pass at `time`, `1 mA * exp(-(time - 100 us) / 1 ms)`, in the class of
    /// the transient tests of this crate: 1 nA and one thousandth.
    fn assert_charging_current(time: f64, current: Option<f64>) {
        let expected = 1.0e-3 * (-(time - 1.0e-4) / 1.0e-3).exp();
        let current = current.expect("the flow of the term is there");
        assert!((current - expected).abs() <= 1.0e-9 + 1.0e-3 * expected, "{current:e} A at {time:e} s, not {expected:e}");
    }

    /// The derivative of the capacitor's voltage in the low pass by the param `param` of the request, where `live` is.
    fn charge_gradient(live: &LiveTransient, param: usize) -> f64 {
        let output = live.circuit().node("out").and_then(|node| node.index()).expect("an unknown");
        let view = live.view();
        view.gradients().expect("the run carries derivatives").unknown(param, output).expect("given").expect("not missing")
    }

    /// The bits of every unknown of the last step of `result`, by index.
    fn last_solution(result: &TransientAnalysisResult) -> Vec<(usize, u64)> {
        let step = result.last().expect("a step");
        let circuit = Live::clocked(HALF);
        let references = circuit.netlist().all_references();
        let mut solution: Vec<(usize, u64)> =
            references.into_iter().filter_map(|r| Some((r.index()?, step.get(r.variable().clone())?.to_bits()))).collect();
        solution.sort_unstable();
        solution
    }

    /// The ticks the clock committed its next edge at.
    fn edges(tape: &[SideObservation]) -> Vec<Tick> {
        let made = tape.iter().filter_map(|o| match o.kind {
            ObservationKind::Commit { made, .. } => Some(made),
            _ => None,
        });
        let mut ticks: Vec<Tick> = made.collect();
        ticks.dedup();
        ticks
    }

    /// Whether a run may be sent to another thread.
    fn is_send<T: Send>(_: &T) -> bool {
        true
    }
}

#[test]
fn a_run_paused_at_every_step_keeps_its_discrete_state() {
    let whole = Rc::new(RefCell::new(Vec::new()));
    let mut solver = Solver::new(Live::clocked(HALF)).with_tran_opts(Live::options()).with_sink(Box::new(Tape(Rc::clone(&whole))));
    let reference = solver.tran().expect("tran").solve().expect("solve");

    // a cancel flag set at the first step, and left so, pauses after every accepted step and changes none
    let pieces = Rc::new(RefCell::new(Vec::new()));
    let flag = Arc::new(AtomicBool::new(false));
    let mut live = Live::of(Live::clocked(HALF), Live::options().with_cancel(Arc::clone(&flag)));
    let observer = CancelAt { flag, calls: Rc::default(), at: 1 };
    let first = live.advance(&Until::default(), HostHands { sink: Box::new(Tape(Rc::clone(&pieces))), observer: Box::new(observer) });
    assert_eq!(first.expect("the operating point settled").reason, LiveReason::Cancelled);
    let mut pauses = 1;
    while Live::run_to(&mut live, None, &pieces).reason == LiveReason::Cancelled {
        pauses += 1;
    }
    let result = live.finish().expect("the run ends");
    assert!(pauses > 10, "{pauses} pauses");
    assert_eq!(result.stats.steps_accepted, reference.stats.steps_accepted);
    assert_eq!(Live::last_solution(&result), Live::last_solution(&reference), "a pause takes no step again");
    assert_eq!(*pieces.borrow(), *whole.borrow());

    // a pause at a stop makes a step of the analog side, and changes nothing of the discrete one
    let stops = Rc::new(RefCell::new(Vec::new()));
    let mut live = Live::of(Live::clocked(HALF), Live::options());
    for index in 1..30 {
        assert_eq!(Live::run_to(&mut live, Some(f64::from(index) * 3.3e-5), &stops).reason, LiveReason::Stop);
    }
    assert_eq!(Live::run_to(&mut live, None, &stops).reason, LiveReason::End);
    assert_eq!(*stops.borrow(), *whole.borrow());
}

#[test]
fn a_paused_run_goes_on_with_its_derivatives() {
    // u = (t - 100 us) / (R C) after the step of the source: x = V (1 - exp(-u)), so R dx/dR = C dx/dC = -V u exp(-u)
    let alone = |label: &str, param: &str, value: f64| GradientParam {
        name: format!("{label}.{param}"),
        value,
        moves: vec![ParamTangent { label: label.to_string(), param: param.to_string(), leaf: 0, value: 1.0 }],
    };
    let params = [alone("r1", "r", 1.0e3), alone("c1", "c", 1.0e-6)];
    let options = || {
        let request = GradientRequest { params: params.to_vec(), observed: Vec::new(), rounded: Vec::new(), described: Vec::new(), immediate: Vec::new() };
        TransientAnalysisOptions::new(5.0e-4, 1.0e-6).with_max_time_step(1.0e-6).with_gradients(request)
    };
    let assert_charging = |live: &LiveTransient| {
        let time = live.at().time;
        let u = ((time - 1.0e-4) / 1.0e-3).max(0.0);
        for (index, param) in params.iter().enumerate() {
            let (given, expected) = (Live::charge_gradient(live, index) * param.value, -u * (-u).exp());
            // steps of a thousandth of the time constant: of second order, far under 1e-4 of a volt
            assert!((given - expected).abs() < 1.0e-4, "by {} at {time:e} s: {given} V, not {expected}", param.name);
        }
    };
    let tape = Rc::new(RefCell::new(Vec::new()));
    let mut stopped = Live::charging_as(options());
    for stop in [0.5e-4, 1.5e-4, 2.345e-4, 4.0e-4] {
        assert_eq!(Live::run_to(&mut stopped, Some(stop), &tape).reason, LiveReason::Stop);
        assert_charging(&stopped);
    }
    assert_eq!(Live::run_to(&mut stopped, None, &tape).reason, LiveReason::End);
    assert_charging(&stopped);

    // a pause after every accepted step takes none again, so nothing of the derivatives differs from a run without a pause
    let mut whole = Live::charging_as(options());
    assert_eq!(Live::run_to(&mut whole, None, &tape).reason, LiveReason::End);
    let flag = Arc::new(AtomicBool::new(false));
    let mut paused = Live::charging_as(options().with_cancel(Arc::clone(&flag)));
    let observer = CancelAt { flag, calls: Rc::default(), at: 1 };
    let first = paused.advance(&Until::default(), HostHands { sink: Box::new(Tape(Rc::clone(&tape))), observer: Box::new(observer) });
    assert_eq!(first.expect("the operating point settled").reason, LiveReason::Cancelled);
    while Live::run_to(&mut paused, None, &tape).reason == LiveReason::Cancelled {}
    for param in 0..2 {
        assert_eq!(Live::charge_gradient(&paused, param).to_bits(), Live::charge_gradient(&whole, param).to_bits(), "param {param}");
    }
}

#[test]
fn nothing_said_before_a_run_is_lost() {
    // a drive, a force of a net a clock drives and a held node, then a write that binds the circuit again
    let mut live = Live::of(Live::spoken_to(), Live::options());
    let code = HostPlace { net: NetId(live.circuit().bound().names.nets[&NetKey::Wire("code".into())].0), element: None };
    let said = [
        LiveAction::Write { net: "drive".to_string(), value: ParamValue::Bool(true) },
        LiveAction::Force { place: code, bytes: vec![1] },
        LiveAction::ForceNode { node: "held".to_string(), value: 0.25 },
        LiveAction::Set { path: "x".to_string(), param: "w".to_string(), value: ParamValue::Real(2.0e-3) },
    ];
    for action in &said {
        assert_eq!(live.act(action, ActAt::Now).expect("taken"), SetOutcome::Committed);
    }
    live.act(&LiveAction::Release { place: code }, ActAt::Time(3.5e-4)).expect("the net is forced by then");
    live.act(&LiveAction::ReleaseNode { node: "held".to_string() }, ActAt::Time(3.5e-4)).expect("a held node is let go");
    // the solver of the crate meets a voltage a source sets to its `vntol`
    let read = |live: &LiveTransient, name: &str, volts: f64| {
        let voltage = Live::voltage(live, name);
        assert!((voltage - volts).abs() <= 1.0e-6, "{name}: {voltage:e} V, not {volts}");
    };
    for stop in [0.5e-4, 1.5e-4] {
        live.advance(&Until { waits: Vec::new(), stop: Some(stop) }, NoHands::lend()).expect("the run goes on");
        read(&live, "driven", 1.0);
        read(&live, "forced", 1.0);
        read(&live, "held", 0.25);
    }
    // the clock is low between 400 us and 500 us
    live.advance(&Until { waits: Vec::new(), stop: Some(4.5e-4) }, NoHands::lend()).expect("the run goes on");
    read(&live, "driven", 1.0);
    read(&live, "forced", 0.0);
    read(&live, "held", 1.0);
}

#[test]
fn a_force_refused_before_a_run_changes_nothing() {
    let mut live = Live::of(Live::spoken_to(), Live::options());
    let names = &live.circuit().bound().names;
    let half = HostPlace { net: NetId(names.params[&("clk".to_string(), "half".to_string())].0), element: None };
    let code = HostPlace { net: NetId(names.nets[&NetKey::Wire("code".into())].0), element: None };
    live.act(&LiveAction::Force { place: half, bytes: vec![0; 8] }, ActAt::Now).expect_err("a param is not forced");
    live.act(&LiveAction::Release { place: code }, ActAt::Now).expect_err("the net is not forced");
    live.act(&LiveAction::ForceNode { node: "top".to_string(), value: 0.0 }, ActAt::Now).expect_err("the node is not forceable");
    let refused = live.act(&LiveAction::ReleaseNode { node: "held".to_string() }, ActAt::Now).expect_err("the node is not held").to_string();
    assert!(refused.contains("node `held`") && refused.contains("not forced"), "{refused}");
    let stop = live.advance(&Until::default(), NoHands::lend()).expect("the run begins");
    assert_eq!(stop.reason, LiveReason::End);
}

#[test]
fn a_force_and_a_release_end_a_wait_for_them() {
    // the clock holds `code` low up to 100 us, so the force changes nothing: it fires all the same, and so do the two that
    // are given at a pause
    let mut live = Live::of(Live::spoken_to(), Live::options());
    let code = HostPlace { net: NetId(live.circuit().bound().names.nets[&NetKey::Wire("code".into())].0), element: None };
    let name = live.digital_plan().nets[code.net.0 as usize].name.clone();
    let force = LiveAction::Force { place: code, bytes: LOW.to_vec() };
    assert_eq!(live.act(&force, ActAt::Time(5.0e-5)).expect("the net is forced"), SetOutcome::Committed);
    let until = Until { waits: vec![HostWait::Time(9.0e-4), HostWait::RecordOrForce(Vec::new())], stop: None };
    let next = |live: &mut LiveTransient| {
        let stop = live.advance(&until, NoHands::lend()).expect("the run goes on");
        let LiveReason::Wait { index: 1, record: Some(record) } = stop.reason else { panic!("a force ends the call, found {:?}", stop.reason) };
        (stop.at.tick, stop.at.microstep, record.path, record.kind)
    };
    let at = 50_000_000_000;
    assert_eq!(next(&mut live), (at, 0, name.clone(), ObservationKind::Force { bytes: LOW.to_vec() }));
    live.act(&LiveAction::Release { place: code }, ActAt::Now).expect("the net is forced");
    assert_eq!(next(&mut live), (at, 1, name, ObservationKind::Release));
    live.act(&LiveAction::ForceNode { node: "held".to_string(), value: 0.25 }, ActAt::Now).expect("the node is forceable");
    assert_eq!(next(&mut live), (at, 2, "held".to_string(), ObservationKind::Force { bytes: 0.25f64.to_le_bytes().to_vec() }));
    let stop = live.advance(&until, NoHands::lend()).expect("the run goes on");
    assert_eq!(stop.reason, LiveReason::Wait { index: 0, record: None }, "nothing else is forced");
}

#[test]
fn a_wait_at_time_zero_is_judged_on_the_settled_operating_point() {
    // `above` has its initial 0 in the first round and goes to 1 in the second, whose solve is the settled one: it was
    // never 0 for the host, and what it had between the rounds makes no edge
    let mut live = Live::of(Live::settling_in_two_rounds(), Live::options());
    let above = HostPlace { net: NetId(live.circuit().bound().names.nets[&NetKey::Wire("above".into())].0), element: None };
    let waits = vec![HostWait::Rise(above), HostWait::Equals(above, vec![0]), HostWait::Equals(above, vec![1]), HostWait::Change(above)];
    let stop = live.advance(&Until { waits: waits.clone(), stop: None }, NoHands::lend()).expect("the run begins");
    assert_eq!((stop.reason, stop.at.tick), (LiveReason::Wait { index: 2, record: None }, 0));
    assert_eq!(live.view().net(above.net), Some(&[1][..]), "the host reads the value it waited for");
    let stop = live.advance(&Until { waits, stop: None }, NoHands::lend()).expect("the run goes on");
    assert_eq!(stop.reason, LiveReason::End, "it is told once");

    // alone, neither the edge nor the value of the first round fires
    let mut live = Live::of(Live::settling_in_two_rounds(), Live::options());
    let waits = vec![HostWait::Rise(above), HostWait::Equals(above, vec![0])];
    let stop = live.advance(&Until { waits, stop: None }, NoHands::lend()).expect("the run goes on");
    assert_eq!(stop.reason, LiveReason::End);
}

#[test]
fn a_paused_run_reads_the_flow_of_a_term() {
    let mut live = Live::charging();
    assert_eq!(live.view().term_value("c1", "q"), None, "nothing is solved before the first call");
    let stop = live.advance(&Until { waits: Vec::new(), stop: Some(3.0e-4) }, NoHands::lend()).expect("the run goes on");
    assert_eq!((stop.reason, stop.at.tick), (LiveReason::Stop, 300_000_000_000));
    Live::assert_charging_current(3.0e-4, live.view().term_value("c1", "q"));
    assert_eq!(live.view().term_value("c1", "nothing"), None);
}

#[test]
fn a_cancelled_run_goes_on() {
    let plain = Rc::new(RefCell::new(Vec::new()));
    let mut live = Live::of(Live::clocked(HALF), Live::options());
    Live::run_to(&mut live, None, &plain);
    let reference = live.finish().expect("the run ends");

    let (flag, calls, tape) = (Arc::new(AtomicBool::new(false)), Rc::new(RefCell::new(0)), Rc::new(RefCell::new(Vec::new())));
    let mut live = Live::of(Live::clocked(HALF), Live::options().with_cancel(Arc::clone(&flag)));
    let observer = CancelAt { flag: Arc::clone(&flag), calls: Rc::clone(&calls), at: 3 };
    let hands = HostHands { sink: Box::new(Tape(Rc::clone(&tape))), observer: Box::new(observer) };
    let stop = live.advance(&Until::default(), hands).expect("a cancel is no failure");
    assert_eq!((stop.reason, *calls.borrow()), (LiveReason::Cancelled, 3));
    assert!(stop.at.time > 0.0 && stop.at.time < STOP);
    flag.store(false, Ordering::Relaxed);
    assert_eq!(Live::run_to(&mut live, None, &tape).reason, LiveReason::End);
    let result = live.finish().expect("the run ends");
    assert_eq!(Live::last_solution(&result), Live::last_solution(&reference));
    assert_eq!(*tape.borrow(), *plain.borrow());
}

#[test]
fn a_cancel_inside_the_operating_point_leaves_a_run_that_never_began() {
    // the first solve of the operating point raises the flag; the DAC it settles then asks for a second round, whose first
    // Newton attempt sees it
    let (flag, tape) = (Arc::new(AtomicBool::new(false)), Rc::new(RefCell::new(Vec::new())));
    circuit::TripWire::arm(Arc::clone(&flag), 0.0);
    let mut live = Live::of(Live::settling_in_two_rounds(), Live::options().with_cancel(Arc::clone(&flag)));
    let hands = HostHands { sink: Box::new(Tape(Rc::clone(&tape))), observer: Box::new(NoHands) };
    let cancelled = live.advance(&Until { waits: Vec::new(), stop: Some(2.0e-4) }, hands);
    assert!(matches!(cancelled, Err(AnalogError::Cancelled { time }) if time == 0.0), "{cancelled:?}");
    assert!(!live.has_begun());
    assert!(tape.borrow().is_empty(), "nothing of the run was observed");
    assert!(!live.circuit().bound().digital.plan().nets.is_empty(), "the circuit holds its engine again");
    let after = live.advance(&Until::default(), NoHands::lend()).expect_err("the run is over").to_string();
    assert!(after.contains("cancelled"), "{after}");
}

#[test]
fn a_design_with_no_analog_unknown_is_cancelled_at_the_next_instant() {
    let whole = Rc::new(RefCell::new(Vec::new()));
    let mut live = Live::of(Live::clock_alone(), Live::options());
    Live::run_to(&mut live, None, &whole);

    // the whole run is one step: the edge at 300 us sets the flag, and the run stops at the one after it
    let half: Tick = 100_000_000_000;
    let (flag, tape) = (Arc::new(AtomicBool::new(false)), Rc::new(RefCell::new(Vec::new())));
    let sink = CancellingTape { tape: Rc::clone(&tape), flag: Arc::clone(&flag), at: 3 * half };
    let mut live = Live::of(Live::clock_alone(), Live::options().with_cancel(Arc::clone(&flag)));
    let stop = live.advance(&Until::default(), HostHands { sink: Box::new(sink), observer: Box::new(NoHands) }).expect("a cancel is no failure");
    assert_eq!((stop.reason, stop.at.tick), (LiveReason::Cancelled, 4 * half));
    flag.store(false, Ordering::Relaxed);
    assert_eq!(Live::run_to(&mut live, None, &tape).reason, LiveReason::End);
    assert_eq!(*tape.borrow(), *whole.borrow(), "the cancel changes nothing of the run");

    // a run no host pauses ends there
    let sink = CancellingTape { tape: Rc::default(), flag: Arc::clone(&flag), at: 3 * half };
    let mut solver = Solver::new(Live::clock_alone()).with_tran_opts(Live::options().with_cancel(flag)).with_sink(Box::new(sink));
    let error = solver.tran().expect("tran").solve().expect_err("the run is cancelled");
    assert!(matches!(error, AnalogError::Cancelled { time } if (time - 4.0e-4).abs() < 1.0e-15), "{error}");
}

#[test]
fn a_failed_run_stays_failed() {
    // a clock of no half period makes its edges at one instant for ever
    let mut live = Live::of(Live::clocked(0.0), Live::options());
    let failure = live.advance(&Until::default(), NoHands::lend()).expect_err("the instant does not end").to_string();
    assert!(failure.contains("E0501"), "{failure}");
    let force = LiveAction::Set { path: "clk".to_string(), param: "half".to_string(), value: ParamValue::Real(HALF) };
    let later = [
        live.advance(&Until::default(), NoHands::lend()).expect_err("the run failed").to_string(),
        live.act(&force, ActAt::Now).expect_err("the run failed").to_string(),
        live.extend(2.0 * STOP, None).expect_err("the run failed").to_string(),
        live.finish().expect_err("the run failed").to_string(),
    ];
    for error in later {
        assert!(error.contains("the run failed") && error.contains("E0501"), "{error}");
    }
}

#[test]
fn a_live_transient_is_send() {
    let mut live = Live::of(Live::clocked(HALF), Live::options());
    assert!(Live::is_send(&live));
    live.advance(&Until { waits: Vec::new(), stop: Some(HALF) }, NoHands::lend()).expect("the run goes on");
    // it goes on in another thread, from where it is
    let stop = std::thread::spawn(move || live.advance(&Until::default(), NoHands::lend()).expect("the run goes on")).join().expect("the thread ends");
    assert_eq!((stop.reason, stop.at.tick), (LiveReason::End, 1_000_000_000_000));
}

#[test]
fn a_continued_run_commits_no_initial_value() {
    let whole = Rc::new(RefCell::new(Vec::new()));
    let mut live = Live::of(Live::clocked(HALF), Live::options());
    Live::run_to(&mut live, None, &whole);

    let pieces = Rc::new(RefCell::new(Vec::new()));
    let mut live = Live::of(Live::clocked(HALF), TransientAnalysisOptions::new(2.5e-4, 1.0e-5));
    let early = live.extend(STOP, None).expect_err("the run has not got to its stop").to_string();
    assert!(early.contains("its stop"), "{early}");
    assert_eq!(Live::run_to(&mut live, None, &pieces).reason, LiveReason::End);
    let before = pieces.borrow().len();
    let refused = live.extend(2.5e-4, None).expect_err("the stop is where the run is").to_string();
    assert!(refused.contains("2.5e-4"), "{refused}");
    live.extend(STOP, None).expect("a later stop");
    let stop = Live::run_to(&mut live, None, &pieces);
    assert_eq!((stop.reason, stop.at.tick), (LiveReason::End, 1_000_000_000_000));
    assert!(pieces.borrow()[before..].iter().all(|o| o.time > 2.5e-4), "nothing of the old stop runs again");
    assert_eq!(*pieces.borrow(), *whole.borrow());
}

#[test]
fn a_stop_moved_twice_is_the_last_one_given() {
    let mut live = Live::of(Live::clocked(HALF), TransientAnalysisOptions::new(2.5e-4, 1.0e-5));
    Live::run_to(&mut live, None, &Rc::default());
    for stop in [2.0 * STOP, STOP] {
        live.extend(stop, None).expect("nothing ran since the last stop");
        assert_eq!(live.stop().seconds(), stop);
    }
    let pause = Live::run_to(&mut live, Some(5.0e-4), &Rc::default());
    assert_eq!((pause.reason, pause.at.tick), (LiveReason::Stop, 500_000_000_000));
    live.extend(2.0 * STOP, None).expect_err("the run has left the old stop and not got to the new one");
    let end = Live::run_to(&mut live, None, &Rc::default());
    assert_eq!((end.reason, end.at.tick), (LiveReason::End, 1_000_000_000_000));
}

#[test]
fn a_paused_run_gives_its_counts_and_a_refusal_is_no_failure() {
    let mut live = Live::of(Live::clocked(HALF), Live::options());
    assert!(live.statistics().is_none(), "no step was taken");
    Live::run_to(&mut live, Some(2.5e-4), &Rc::default());
    let (steps, analog) = live.statistics().expect("the run has steps");
    assert!(steps.accepted() > 0);
    assert_eq!(steps.accepted(), analog.steps_accepted as u64);
    live.advance(&Until { waits: Vec::new(), stop: Some(1.0e-4) }, NoHands::lend()).expect_err("the stop has passed");
    assert_eq!(live.failure(), None);
    Live::run_to(&mut live, None, &Rc::default());
    let (whole, analog) = live.statistics().expect("the run has steps");
    let result = live.finish().expect("the run ends");
    assert_eq!((&whole, analog.newton_iterations), (result.statistics(), result.stats.newton_iterations), "they are those of the result");

    let mut live = Live::of(Live::clocked(0.0), Live::options());
    live.advance(&Until::default(), NoHands::lend()).expect_err("the instant does not end");
    assert!(live.failure().is_some_and(|failure| failure.contains("E0501")));
}

#[test]
fn an_action_for_a_time_that_passed_is_refused() {
    // AC 9: at the stop of 150 us, a time before it and the time of the instant itself, whose microstep 0 has run
    let mut live = Live::of(Live::spoken_to(), Live::options());
    live.advance(&Until { waits: Vec::new(), stop: Some(1.5e-4) }, NoHands::lend()).expect("the run begins");
    let code = HostPlace { net: NetId(live.circuit().bound().names.nets[&NetKey::Wire("code".into())].0), element: None };
    let actions = [
        LiveAction::Force { place: code, bytes: vec![0] },
        LiveAction::Release { place: code },
        LiveAction::ForceNode { node: "held".to_string(), value: 0.25 },
        LiveAction::ReleaseNode { node: "held".to_string() },
        LiveAction::Write { net: "drive".to_string(), value: ParamValue::Bool(true) },
    ];
    for action in &actions {
        for time in [1.0e-4, 1.5e-4] {
            let refused = live.act(action, ActAt::Time(time)).expect_err("the time has passed").to_string();
            assert!(refused.contains("the time of the action"), "{refused}");
        }
    }
    let tape = Rc::new(RefCell::new(Vec::new()));
    assert_eq!(Live::run_to(&mut live, Some(1.9e-4), &tape).reason, LiveReason::Stop);
    assert_eq!(*tape.borrow(), [], "none of them was taken");
}

#[test]
fn a_model_that_finishes_before_a_wait_fires_is_the_reason() {
    // AC 31: the model finishes at 200 us, before the time waited for
    let go = || BindPort::Net("go".to_string());
    let mut b = CircuitBuilder::new("finish");
    b.device(mixed_design::Delay::module(), "kick", &[("at", ParamValue::Real(2.0e-4))], &[go()]);
    b.device(mixed_design::Finisher::module(), "end", &[], &[go()]);
    let mut live = Live::of(b.build().expect("build"), Live::options());
    let until = Until { waits: vec![HostWait::Time(3.0e-4)], stop: None };
    let stop = live.advance(&until, NoHands::lend()).expect("the run ends");
    assert_eq!((stop.reason, stop.at.tick), (LiveReason::Finish, 200_000_000_000));
}

#[test]
fn a_drive_between_two_runs_is_a_commit_at_the_old_stop() {
    // AC 42: the port goes high at 250 us, once and there, and its DAC is at 1 V from then on
    let mut live = Live::of(Live::spoken_to(), TransientAnalysisOptions::new(2.5e-4, 1.0e-5));
    let first = Rc::new(RefCell::new(Vec::new()));
    assert_eq!(Live::run_to(&mut live, None, &first).reason, LiveReason::End);
    assert!(Live::voltage(&live, "driven").abs() <= 1.0e-6);
    live.extend(STOP, None).expect("a later stop");
    let drive = LiveAction::Write { net: "drive".to_string(), value: ParamValue::Bool(true) };
    assert_eq!(live.act(&drive, ActAt::Now).expect("the port is driven"), SetOutcome::Committed);
    let second = Rc::new(RefCell::new(Vec::new()));
    assert_eq!(Live::run_to(&mut live, Some(2.7e-4), &second).reason, LiveReason::Stop);
    let changes: Vec<(f64, ObservationKind)> = second.borrow().iter().filter(|o| o.path == "drive").map(|o| (o.time, o.kind.clone())).collect();
    assert_eq!(changes, [(2.5e-4, ObservationKind::Change { bytes: vec![1] })]);
    assert!((Live::voltage(&live, "driven") - 1.0).abs() <= 1.0e-6);
}

#[test]
fn a_continued_run_crosses_an_epoch() {
    // 2^52 ticks of 1 fs are 4.5 s: the first stop lies past them, and the edges are at whole seconds
    let tape = Rc::new(RefCell::new(Vec::new()));
    let mut live = Live::of(Live::clocked(1.0), TransientAnalysisOptions::new(4.0, 1.0e-3));
    for stop in [5.0, 7.0, 8.0] {
        assert_eq!(Live::run_to(&mut live, None, &tape).reason, LiveReason::End);
        live.extend(stop, None).expect("a later stop");
    }
    let stop = Live::run_to(&mut live, None, &tape);
    assert_eq!((stop.reason, stop.at.tick), (LiveReason::End, 8_000_000_000_000_000));
    let seconds: Vec<Tick> = (0..=8).map(|second| second * 1_000_000_000_000_000).collect();
    assert_eq!(Live::edges(&tape.borrow()), seconds);
}

#[test]
fn the_flow_of_a_term_is_there_at_the_first_new_step() {
    let mut live = Live::charging();
    live.advance(&Until::default(), NoHands::lend()).expect("the run goes on");
    live.extend(1.0e-3, None).expect("a later stop");
    let first = Rc::new(RefCell::new(None));
    let hands = HostHands { sink: Box::new(NoHands), observer: Box::new(FirstCurrent(Rc::clone(&first))) };
    live.advance(&Until::default(), hands).expect("the run goes on");
    let (time, current) = first.borrow().expect("a step");
    // the largest step the host wrote holds after the old stop, whose row is not made again
    assert!(time > 5.0e-4 && time <= 5.0e-4 + 1.0e-6 + 1.0e-15, "{time:e}");
    Live::assert_charging_current(time, current);
}
