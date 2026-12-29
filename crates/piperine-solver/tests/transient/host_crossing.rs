//! A crossing a host waits for is located as a crossing of the design is (feature `host-iii`): the RC of 1 ms steps to
//! 1 V at 100 us, so its voltage passes `v` at `100 us - 1 ms * ln(1 - v)`.

use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::mixed_design;
use piperine_solver::prelude::NetKey;
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{
    ActAt, AnalysisContext, CircuitBuilder, CrossDirection, CrossingSide, HostHands, HostPlace, HostWait, LiveAction, LiveOptions, LiveReason, LiveStop, LiveTransient, NetId, 
    TransientAnalysisOptions, Until,
};
use piperine_solver::protocol::{SideObservation, Sink, StepObserver, StepView};

/// When the source steps, seconds.
const STEP_AT: f64 = 1.0e-4;
/// The time constant of the RC, seconds.
const TIME_CONSTANT: f64 = 1.0e-3;
/// The largest step, seconds: a thousandth of the time constant.
const LARGEST_STEP: f64 = 1.0e-6;
/// How far a crossing of the run may lie from the one of the closed form, seconds: the error of a second-order
/// integrator over steps of a thousandth of the time constant is a millionth of the waveform, so a thousandth of a step.
const WITHIN: f64 = LARGEST_STEP * 1.0e-3;

/// Hands that keep nothing.
pub(crate) struct NoHands;

impl Sink for NoHands {
    fn observe(&mut self, _: &SideObservation) {}
}

impl StepObserver for NoHands {
    fn step(&mut self, _: &StepView<'_>) {}
}

impl NoHands {
    /// The hands of a call whose observations and steps no one reads.
    pub(crate) fn lend() -> HostHands<'static> {
        HostHands { sink: Box::new(NoHands), observer: Box::new(NoHands) }
    }
}

/// The RC charged from 0 V to 1 V, with or without a comparator that writes `above` when it passes 0.5 V.
struct StepResponse {
    /// The run, before its first step.
    live: LiveTransient,
    /// The unknown of the capacitor.
    capacitor: usize,
    /// The net `above`, with the comparator.
    above: Option<NetId>,
}

impl StepResponse {
    /// The run, with the comparator when `compared`.
    fn new(compared: bool) -> StepResponse {
        let mut builder = CircuitBuilder::new("step response");
        let (ground, input, output, reference) = (builder.ground(), builder.node("in"), builder.node("out"), builder.node("ref"));
        CircuitBuilding::add_voltage_source(&mut builder, "v1", 0.0, &input, &ground);
        CircuitBuilding::add_resistor(&mut builder, "r1", 1.0e3, &input, &output);
        CircuitBuilding::add_capacitor(&mut builder, "c1", TIME_CONSTANT * 1.0e-3, &output, &ground);
        CircuitBuilding::add_voltage_source(&mut builder, "vr", 0.5, &reference, &ground);
        if compared {
            let above = BindPort::Net("above".to_string());
            builder.device(mixed_design::Comparator::module(), "cmp", &[], &[BindPort::Node(output), BindPort::Node(reference), above]);
        }
        let circuit = builder.build().expect("build");
        let capacitor = circuit.node("out").and_then(|node| node.index()).expect("`out` is an unknown");
        let above = circuit.bound().names.nets.get(&NetKey::Wire("above".into())).map(|net| NetId(net.0));
        let options = LiveOptions {
            options: TransientAnalysisOptions::new(3.0e-3, LARGEST_STEP).with_max_time_step(LARGEST_STEP),
            context: AnalysisContext::default()
        };
        let mut live = LiveTransient::new(circuit, options).expect("the options are taken");
        let step = LiveAction::Set { path: "v1".to_string(), param: "dc".to_string(), value: ParamValue::Real(1.0) };
        live.act(&step, ActAt::Time(STEP_AT)).expect("the source takes a step");
        StepResponse { live, capacitor, above }
    }

    /// The time the capacitor passes `level` volts.
    fn passes(level: f64) -> f64 {
        STEP_AT - TIME_CONSTANT * (1.0 - level).ln()
    }

    /// A wait on the capacitor passing `level` volts upwards.
    fn rises_to(&self, level: f64) -> HostWait {
        HostWait::Cross { plus: Some(CrossingSide::Unknown(self.capacitor)), minus: None, level, direction: CrossDirection::Rising }
    }

    /// Runs to the first of `waits`.
    fn run_to(&mut self, waits: Vec<HostWait>) -> LiveStop {
        self.live.advance(&Until { waits, stop: None }, NoHands::lend()).expect("the run goes on")
    }

    /// The voltage of the capacitor where the run is.
    fn voltage(&self) -> f64 {
        self.live.view().unknown(self.capacitor).expect("the capacitor has a voltage")
    }
}

#[test]
fn an_rc_crosses_half_a_volt_at_ln_two() {
    let mut run = StepResponse::new(false);
    let wait = run.rises_to(0.5);
    let stop = run.run_to(vec![wait]);
    assert_eq!(stop.reason, LiveReason::Wait { index: 0, record: None });
    // 1 ms * ln 2 = 693.14718056 us after the step
    let late = stop.at.time - (STEP_AT + 693.147_180_56e-6);
    assert!(late.abs() < WITHIN, "{late:e} s from the closed form");
    // past the level, by no more than the locator's own tolerance: 1 ps and a tick at 500 V/s, or 1 uV
    let past = run.voltage() - 0.5;
    assert!(past > 0.0 && past <= 1.0e-6, "{past:e} V past the level");
}

#[test]
fn a_falling_crossing_is_located() {
    let mut run = StepResponse::new(false);
    // v(gnd) - v(out) falls through -0.5 V where v(out) rises through 0.5 V; a rise of it never comes
    let watch = |direction| HostWait::Cross { plus: None, minus: Some(CrossingSide::Unknown(run.capacitor)), level: -0.5, direction };
    let waits = vec![watch(CrossDirection::Rising), watch(CrossDirection::Falling)];
    let stop = run.run_to(waits);
    assert_eq!(stop.reason, LiveReason::Wait { index: 1, record: None });
    assert!((stop.at.time - StepResponse::passes(0.5)).abs() < WITHIN, "{:e} s", stop.at.time);

    // either direction takes the first
    let mut run = StepResponse::new(false);
    let either = HostWait::Cross { plus: None, minus: Some(CrossingSide::Unknown(run.capacitor)), level: -0.5, direction: CrossDirection::Either };
    let again = run.run_to(vec![either]);
    assert_eq!(again.at, stop.at);
}

#[test]
fn the_earlier_of_two_crossings_lands() {
    // the host's at 0.25 V comes before the comparator's at 0.5 V, and that one before the host's at 0.75 V
    let mut run = StepResponse::new(true);
    let above = HostWait::Rise(HostPlace { net: run.above.expect("the comparator writes it"), element: None });
    let first = run.rises_to(0.25);
    let stop = run.run_to(vec![above.clone(), first]);
    assert_eq!(stop.reason, LiveReason::Wait { index: 1, record: None });
    assert!((stop.at.time - StepResponse::passes(0.25)).abs() < WITHIN, "{:e} s", stop.at.time);
    let last = run.rises_to(0.75);
    let waits = vec![last, above];
    let stop = run.run_to(waits.clone());
    assert_eq!(stop.reason, LiveReason::Wait { index: 1, record: None });
    assert!((stop.at.time - StepResponse::passes(0.5)).abs() < WITHIN, "{:e} s", stop.at.time);
    let stop = run.run_to(waits);
    assert_eq!(stop.reason, LiveReason::Wait { index: 0, record: None });
    assert!((stop.at.time - StepResponse::passes(0.75)).abs() < WITHIN, "{:e} s", stop.at.time);
}
