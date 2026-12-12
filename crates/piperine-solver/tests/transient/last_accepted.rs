//! `LAST_ACCEPTED` terms through the transient driver (ABI §6.1.2): a device that holds on `out` the potential
//! its input had at the last accepted solution reads, at each time point `n ≥ 1`, the input of point `n − 1`, the
//! operating point being point 0; and neither a rejected step nor the internal TR stage of TR-BDF2 reaches the value
//! it holds, nor does reading it make a jump or change a step of the run.

use piperine_device_fixtures::circuit::SineSource;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::solver_devices::last_accepted::LastAcceptedSampler;
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{AnalysisContext, CircuitBuilder, TransientAnalysisOptions, TransientAnalysisResult, TransientStep};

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
        let sine = [("amp", ParamValue::Real(1.0)), ("freq", ParamValue::Real(1000.0))];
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
            .transient(TransientAnalysisOptions::new(1.0e-4, 1.0e-5), AnalysisContext::default())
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
