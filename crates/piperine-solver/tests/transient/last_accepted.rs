//! `LAST_ACCEPTED` terms through the transient driver (ABI §6.1.2): a device that holds on `out` the potential
//! its input had at the last accepted solution reads, at each time point `n ≥ 1`, the input of point `n − 1`, the
//! operating point being point 0; and neither a rejected step nor the internal TR stage of TR-BDF2 reaches the value
//! it holds, nor does reading it make a jump or change a step of the run. Where no time precedes (`op`, a `dc` sweep,
//! `ac`, `noise`, `sens` and the operating point of a transient) the owner's `ANALYSIS_TRANSIENT` and `EQUILIBRIUM`
//! make `last_accepted(x)` `None`, and the term adds nothing.

use piperine_device_fixtures::circuit::SineSource;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::solver_devices::last_accepted::{LastAcceptedPresence, LastAcceptedSampler, PRESENCE};
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{
    AcSweepAnalysisOptions, AnalysisContext, AnalogReference, CircuitBuilder, CircuitInstance, CircuitNet, NodeIdentifier, NoiseAnalysisOptions,
    SensitivityAnalysisOptions, TransientAnalysisOptions, TransientAnalysisResult, TransientStep,
};

/// One accepted time point of a run: its time, the sampler's input and what the sampler holds.
#[derive(Clone, Copy, Debug)]
struct Point {
    time: f64,
    input: f64,
    held: f64,
}

/// The circuit of this target: a 1 kHz, 1 V sine on an offset at `top`, driving an RC low-pass (1 kOhm, 100 nF), with
/// or without a sampler of `top`. With no offset the RC starts at rest and its first step lies far over the truncation
/// tolerance.
struct SampledSine;

impl SampledSine {
    /// The transient to 100 us with a first step of 10 us, the sine on `offset` volts; the sampler of `top` holds on
    /// `out` when `sampled`.
    fn run(offset: f64, sampled: bool) -> (TransientAnalysisResult, Vec<Point>) {
        let mut builder = CircuitBuilder::new("sampled sine");
        let ground = builder.ground();
        let (base, top, mid, out) = (builder.node("base"), builder.node("top"), builder.node("mid"), builder.node("out"));
        CircuitBuilding::add_voltage_source(&mut builder, "offset", offset, &base, &ground);
        // 20 kHz, so that the first step of 10 us is a fifth of the period and far over the truncation tolerance
        let sine = [("amp", ParamValue::Real(1.0)), ("freq", ParamValue::Real(2.0e4))];
        builder.device(SineSource::module(), "vsin", &sine, &[BindPort::Node(top.clone()), BindPort::Node(base.clone())]);
        CircuitBuilding::add_resistor(&mut builder, "r1", 1.0e3, &top, &mid);
        CircuitBuilding::add_capacitor(&mut builder, "c1", 1.0e-7, &mid, &ground);
        if sampled {
            builder.device(LastAcceptedSampler::module(), "hold", &[], &[BindPort::Node(top.clone()), BindPort::Node(out.clone())]);
        } else {
            CircuitBuilding::add_resistor(&mut builder, "rout", 1.0, &out, &ground);
        }
        let mut circuit = builder.build().expect("build");
        let result = circuit
            .transient(TransientAnalysisOptions::new(1.0e-4, 1.0e-5).with_max_time_step(1.0e-5), AnalysisContext::default())
            .expect("tran")
            .solve()
            .expect("solve");
        let read = |step: &TransientStep, node| step.get_node(&CircuitBuilding::node_id(node)).expect("a node");
        let points = result.iter().map(|step| Point { time: step.time(), input: read(step, &top), held: read(step, &out) }).collect();
        (result, points)
    }

    /// The largest distance, over every point `n ≥ 1`, between what the sampler holds and the input of point `n − 1`.
    fn largest_lag_error(points: &[Point]) -> f64 {
        points.windows(2).map(|pair| (pair[1].held - pair[0].input).abs()).fold(0.0, f64::max)
    }
}

#[test]
fn sm18_ac3_transient_solves_time_point_n_1_last() {
    let (_, points) = SampledSine::run(1.0, true);
    assert!(points.len() >= 10, "the run takes steps: {}", points.len());
    let (operating_point, first) = (points[0], points[1]);
    assert_eq!(operating_point.time, 0.0, "point 0 is the operating point");
    assert!((operating_point.input - 1.0).abs() <= 1e-12, "the sine is 0 on its 1 V offset at the operating point: {}", operating_point.input);
    assert_eq!(operating_point.held, 0.0, "no solution is accepted while the operating point is solved");
    assert!((first.held - 1.0).abs() <= 1e-12, "the first step reads the operating point's input: {}", first.held);
    let error = SampledSine::largest_lag_error(&points);
    assert!(error <= 1e-12, "each point holds the input of the point before it: {error}");
}

#[test]
fn sm18_ac4_step_rejected_retried_integrator_takes_internal_tr() {
    let (sampled, points) = SampledSine::run(0.0, true);
    let (plain, plain_points) = SampledSine::run(0.0, false);
    assert!(sampled.stats.rejected_truncation >= 1, "the first step fails the tolerance and is retried");
    // the input moves within every step, so the internal TR stage, at `t_n + γh`, and every rejected attempt solve at
    // inputs other than that of the accepted point before them
    let moved = points.windows(2).map(|pair| (pair[1].input - pair[0].input).abs()).fold(f64::INFINITY, f64::min);
    assert!(moved > 0.0, "the input moves between accepted points");
    let error = SampledSine::largest_lag_error(&points);
    assert!(error <= 1e-12, "a rejected step and the TR stage keep the value of the last accepted point: {error}");
    // reading the term makes no jump and restarts nothing: the run takes the steps of the same circuit without it
    assert_eq!(sampled.stats.jump_steps, 0, "no step reads a jump");
    assert_eq!((sampled.stats.steps_accepted, sampled.stats.steps_rejected), (plain.stats.steps_accepted, plain.stats.steps_rejected));
    let times: Vec<f64> = points.iter().map(|point| point.time).collect();
    let plain_times: Vec<f64> = plain_points.iter().map(|point| point.time).collect();
    assert_eq!(times, plain_times, "the sampler moves no time point");
}

/// A 1 V source at `top` over a 1 kOhm load, sampled by `LastAcceptedPresence` into `held` and `present`.
struct PresenceCircuit {
    circuit: CircuitInstance,
    top: AnalogReference,
    held: AnalogReference,
    present: AnalogReference,
}

impl PresenceCircuit {
    /// The circuit, built.
    fn build() -> PresenceCircuit {
        let mut builder = CircuitBuilder::new("presence");
        let ground = builder.ground();
        let (top, held, present) = (builder.node("top"), builder.node("held"), builder.node("present"));
        CircuitBuilding::add_voltage_source(&mut builder, "v1", 1.0, &top, &ground);
        CircuitBuilding::add_resistor(&mut builder, "r1", 1.0e3, &top, &ground);
        let ports = [BindPort::Node(top.clone()), BindPort::Node(held.clone()), BindPort::Node(present.clone())];
        builder.device(LastAcceptedPresence::module(), "x1", &[], &ports);
        PresenceCircuit { circuit: builder.build().expect("build"), top, held, present }
    }

    /// Empties the log of what the device read, and returns what it held before.
    fn take_log() -> Vec<(bool, bool)> {
        PRESENCE.with(|log| std::mem::take(&mut *log.borrow_mut()))
    }

    /// The log of an analysis: not empty, and `None` at every call.
    fn assert_none_at_every_call(analysis: &str) -> Vec<(bool, bool)> {
        let log = PresenceCircuit::take_log();
        assert!(!log.is_empty(), "{analysis}: the device was called");
        assert!(log.iter().all(|(_, some)| !some), "{analysis}: last_accepted is None at every call: {log:?}");
        log
    }

    /// The solved net of `reference`.
    fn net(&self, reference: &AnalogReference) -> CircuitNet {
        let variable = reference.variable().clone();
        self.circuit.nets().into_iter().find(|net| net.analog_variable().is_some_and(|v| **v == *variable)).expect("a solved net")
    }

    /// `(held, present)` of an operating point.
    fn operating_point(&mut self) -> (f64, f64) {
        let result = self.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point");
        let read = |node: &AnalogReference| result.get_node(&CircuitBuilding::node_id(node)).expect("a node");
        (read(&self.held), read(&self.present))
    }
}

#[test]
fn sm18_ac2_analysis_has_no_time_op_dc_ac() {
    let mut presence = PresenceCircuit::build();
    PresenceCircuit::take_log();
    // op
    assert_eq!(presence.operating_point(), (0.0, 0.0), "op: the term adds nothing and the read is None");
    PresenceCircuit::assert_none_at_every_call("op");
    // a dc sweep: every point is an operating point, the second after the first was accepted
    for level in [2.0, 3.0] {
        presence.circuit.set("v1", "dc", ParamValue::Real(level)).expect("the sweep's write");
        assert_eq!(presence.operating_point(), (0.0, 0.0), "dc at {level} V: nothing kept is added at an equilibrium");
    }
    PresenceCircuit::assert_none_at_every_call("dc");
    // ac and noise: their sweeps call the device outside an equilibrium, and the read is still None
    let sweep = AcSweepAnalysisOptions { start_frequency: 1.0e3, stop_frequency: 1.0e5, steps: 3, logarithmic: true };
    presence.circuit.ac(AnalysisContext::default()).expect("ac").solve_sweep(sweep.clone()).expect("the ac sweep");
    let log = PresenceCircuit::assert_none_at_every_call("ac");
    assert!(log.iter().any(|(equilibrium, _)| !equilibrium), "ac: the sweep calls the device: {log:?}");
    let output_node = CircuitBuilding::node_id(&presence.top);
    let noise = NoiseAnalysisOptions { sweep_options: sweep, output_node, reference_node: NodeIdentifier::Gnd, input_source_name: None, output_flow: None };
    presence.circuit.noise(noise, AnalysisContext::default()).expect("noise").solve().expect("the noise sweep");
    PresenceCircuit::assert_none_at_every_call("noise");
    // sens
    let options = SensitivityAnalysisOptions::new(vec![presence.net(&presence.held)], vec![("v1".into(), "dc".into())]);
    presence.circuit.sensitivity(options, AnalysisContext::default()).expect("sens").solve().expect("the sensitivity");
    PresenceCircuit::assert_none_at_every_call("sens");
    // a transient: None while it solves its operating point, Some at every time point after it
    let result = presence.circuit.transient(TransientAnalysisOptions::new(1.0e-5, 1.0e-6), AnalysisContext::default()).expect("tran").solve().expect("solve");
    let log = PresenceCircuit::take_log();
    // the solver's construction assembles once for the pattern, before the run sets `ANALYSIS_TRANSIENT`: None too
    let start = log.iter().position(|(equilibrium, _)| *equilibrium).expect("tran: the operating point is solved");
    assert!(log[..start].iter().all(|(_, some)| !some), "tran: None before the run: {log:?}");
    let (operating_point, time_points): (Vec<_>, Vec<_>) = log[start..].iter().partition(|(equilibrium, _)| *equilibrium);
    assert!(operating_point.iter().all(|(_, some)| !some), "tran: None while the operating point is solved: {log:?}");
    assert!(!time_points.is_empty() && time_points.iter().all(|(_, some)| *some), "tran: Some at every time point: {log:?}");
    let read = |step: &TransientStep, node: &AnalogReference| step.get_node(&CircuitBuilding::node_id(node)).expect("a node");
    let mut steps = result.iter();
    let operating_point = steps.next().expect("the operating point");
    assert_eq!((operating_point.time(), read(operating_point, &presence.present)), (0.0, 0.0), "tran: None at the operating point");
    for step in steps {
        assert!((read(step, &presence.present) - 1.0).abs() <= 1e-12, "tran: Some at {}", step.time());
        assert!((read(step, &presence.held) - 3.0).abs() <= 1e-12, "tran: the kept value of the operating point at {}", step.time());
    }
}
