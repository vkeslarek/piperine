//! A transient that lives between two calls: paused and gone on with, cancelled, failed, continued to a later stop
//! (feature `host-iii`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::digital;
use piperine_device_fixtures::mixed_design;
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{
    ActAt, AnalysisContext, CircuitBuilder, CircuitInstance, HostHands, LiveAction, LiveOptions, LiveReason, LiveStop, LiveTransient, Policy, SetOutcome, Solver,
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

/// Sets a flag in the call of the step numbered `at`.
struct CancelAt {
    /// The flag.
    flag: Arc<AtomicBool>,
    /// The steps seen.
    calls: Rc<Cell<usize>>,
    /// The step that sets it.
    at: usize,
}

impl StepObserver for CancelAt {
    fn step(&mut self, _: &StepView<'_>) {
        self.calls.set(self.calls.get() + 1);
        if self.calls.get() == self.at {
            self.flag.store(true, Ordering::Relaxed);
        }
    }
}

/// Keeps the time and the current of the capacitor `c1` of the first step it sees.
struct FirstCurrent(Rc<Cell<Option<(f64, Option<f64>)>>>);

impl StepObserver for FirstCurrent {
    fn step(&mut self, step: &StepView<'_>) {
        if self.0.get().is_none() {
            self.0.set(Some((step.time(), step.term_value("c1", "q"))));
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

    /// A source of 0 V over 1 kOhm into 1 uF.
    fn low_pass() -> CircuitInstance {
        let mut b = CircuitBuilder::new("low pass");
        let (gnd, input, output) = (b.ground(), b.node("in"), b.node("out"));
        CircuitBuilding::add_voltage_source(&mut b, "v1", 0.0, &input, &gnd);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &input, &output);
        CircuitBuilding::add_capacitor(&mut b, "c1", 1.0e-6, &output, &gnd);
        b.build().expect("build")
    }

    /// The options of the clocked runs.
    fn options() -> TransientAnalysisOptions {
        TransientAnalysisOptions::new(STOP, 1.0e-5)
    }

    /// A run of `circuit` that has not begun.
    fn of(circuit: CircuitInstance, options: TransientAnalysisOptions) -> LiveTransient {
        LiveTransient::new(circuit, LiveOptions { options, context: AnalysisContext::default(), policy: Policy::default() }).expect("the options are taken")
    }

    /// Runs `live` to `stop`, or to its end, with every observation on `tape`.
    fn run_to(live: &mut LiveTransient, stop: Option<f64>, tape: &Rc<RefCell<Vec<SideObservation>>>) -> LiveStop {
        let hands = HostHands { sink: Box::new(Tape(Rc::clone(tape))), observer: Box::new(NoHands) };
        live.advance(&Until { waits: Vec::new(), stop }, hands).expect("the run goes on")
    }

    /// The low pass whose source steps to 1 V at 100 us, to run to 500 us in steps of at most 1 us.
    fn charging() -> LiveTransient {
        let mut live = Live::of(Live::low_pass(), TransientAnalysisOptions::new(5.0e-4, 1.0e-6).with_max_time_step(1.0e-6));
        let step = LiveAction::Set { path: "v1".to_string(), param: "dc".to_string(), value: ParamValue::Real(1.0) };
        assert_eq!(live.act(&step, ActAt::Time(1.0e-4)).expect("the source takes a step"), SetOutcome::Committed);
        live
    }

    /// Asserts that `current` is the one of the low pass at `time`, `1 mA * exp(-(time - 100 us) / 1 ms)`, in the class of
    /// the transient tests of this crate: 1 nA and one thousandth.
    fn assert_charging_current(time: f64, current: Option<f64>) {
        let expected = 1.0e-3 * (-(time - 1.0e-4) / 1.0e-3).exp();
        let current = current.expect("the flow of the term is there");
        assert!((current - expected).abs() <= 1.0e-9 + 1.0e-3 * expected, "{current:e} A at {time:e} s, not {expected:e}");
    }

    /// The bits of every unknown of the last step of `result`, by index.
    fn last_solution(result: &TransientAnalysisResult) -> Vec<(usize, u64)> {
        let step = result.last().expect("a step");
        let references = Live::clocked(HALF).netlist().all_references();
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

    // a cancel flag that stays set pauses after every accepted step and changes none
    let pieces = Rc::new(RefCell::new(Vec::new()));
    let mut live = Live::of(Live::clocked(HALF), Live::options().with_cancel(Arc::new(AtomicBool::new(true))));
    let mut pauses = 0;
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

    let (flag, calls, tape) = (Arc::new(AtomicBool::new(false)), Rc::new(Cell::new(0)), Rc::new(RefCell::new(Vec::new())));
    let mut live = Live::of(Live::clocked(HALF), Live::options().with_cancel(Arc::clone(&flag)));
    let observer = CancelAt { flag: Arc::clone(&flag), calls: Rc::clone(&calls), at: 3 };
    let hands = HostHands { sink: Box::new(Tape(Rc::clone(&tape))), observer: Box::new(observer) };
    let stop = live.advance(&Until::default(), hands).expect("a cancel is no failure");
    assert_eq!((stop.reason, calls.get()), (LiveReason::Cancelled, 3));
    assert!(stop.at.time > 0.0 && stop.at.time < STOP);
    flag.store(false, Ordering::Relaxed);
    assert_eq!(Live::run_to(&mut live, None, &tape).reason, LiveReason::End);
    let result = live.finish().expect("the run ends");
    assert_eq!(Live::last_solution(&result), Live::last_solution(&reference));
    assert_eq!(*tape.borrow(), *plain.borrow());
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
    let first = Rc::new(Cell::new(None));
    let hands = HostHands { sink: Box::new(NoHands), observer: Box::new(FirstCurrent(Rc::clone(&first))) };
    live.advance(&Until::default(), hands).expect("the run goes on");
    let (time, current) = first.get().expect("a step");
    // the largest step the host wrote holds after the old stop, whose row is not made again
    assert!(time > 5.0e-4 && time <= 5.0e-4 + 1.0e-6 + 1.0e-15, "{time:e}");
    Live::assert_charging_current(time, current);
}
