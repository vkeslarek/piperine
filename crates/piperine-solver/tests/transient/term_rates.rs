//! The rate of a `TIME_DERIVATIVE` term read by a reaction (ABI §6.1, §7.3): the pin whose equation is `rate - d/dt(x) = 0` holds, at
//! every accepted point of a transient, the derivative the integrator formed there, and a reaction reads it as any continuous pin.
//! Neither a rejected step nor the internal TR stage of TR-BDF2 leaves its own rate in it.

use piperine_device_fixtures::circuit::SineSource;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::solver_devices::term_rates::{OutputRateWatch, RateWatch, ReadRate, SelfReadingRate};
use piperine_abi::raw::RawDeviceType;
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{AnalysisContext, CircuitBuilder, CircuitInstance, TransientAnalysisOptions, TransientAnalysisResult, TransientStep};

/// The resistance of the RC low-pass, in ohms.
const RESISTANCE: f64 = 1.0e3;
/// The capacitance of the RC low-pass, in farads.
const CAPACITANCE: f64 = 1.0e-7;

/// An RC low-pass driven by a sine, with a watch on its middle node.
struct WatchedFilter;

impl WatchedFilter {
    /// The filter watched by `watch`.
    fn build(watch: &'static RawDeviceType) -> CircuitInstance {
        // a 20 kHz, 1 V sine into an RC at rest: the first step of 10 us lies far over the truncation tolerance and is retried
        let mut builder = CircuitBuilder::new("watched rate");
        let ground = builder.ground();
        let (top, mid) = (builder.node("top"), builder.node("mid"));
        let sine = [("amp", ParamValue::Real(1.0)), ("freq", ParamValue::Real(2.0e4))];
        builder.device(SineSource::module(), "vsin", &sine, &[BindPort::Node(top.clone()), BindPort::Node(ground.clone())]);
        CircuitBuilding::add_resistor(&mut builder, "r1", RESISTANCE, &top, &mid);
        CircuitBuilding::add_capacitor(&mut builder, "c1", CAPACITANCE, &mid, &ground);
        builder.device(watch, "watch", &[], &[BindPort::Node(mid.clone())]);
        builder.build().expect("build")
    }

    /// The transient of the filter watched by `watch`, and what its reaction read.
    fn run(watch: &'static RawDeviceType) -> (TransientAnalysisResult, Vec<ReadRate>) {
        let mut circuit = Self::build(watch);
        RateWatch::take_log();
        let result = circuit.transient(TransientAnalysisOptions::new(1.0e-4, 1.0e-5).with_max_time_step(1.0e-5), AnalysisContext::default()).expect("tran").solve().expect("solve");
        (result, RateWatch::take_log())
    }
}

#[test]
fn a_rate_read_as_an_output_is_the_rate_of_the_private_pin() {
    // the output is taken out of the matrix and the pin is not, so the two differ by the rounding of the solve alone
    let (pinned, pinned_log) = WatchedFilter::run(RateWatch::module());
    let (defined, defined_log) = WatchedFilter::run(OutputRateWatch::module());
    let columns = |log: &[ReadRate]| [0, 1, 2].map(|at| log.iter().map(|read| [read.time, read.input, read.rate][at]).collect::<Vec<_>>());
    for (pinned, defined) in columns(&pinned_log).iter().zip(&columns(&defined_log)) {
        assert_eq!(pinned.len(), defined.len());
        let largest = pinned.iter().map(|value| value.abs()).fold(0.0, f64::max);
        for (pinned, defined) in pinned.iter().zip(defined) {
            assert!((pinned - defined).abs() <= 1e-12 * largest, "{pinned} and {defined}");
        }
    }
    assert_eq!(pinned.stats.newton_iterations, defined.stats.newton_iterations);
    assert_eq!(pinned.stats.steps_accepted, defined.stats.steps_accepted);
    assert_eq!(pinned.stats.rejected_truncation, defined.stats.rejected_truncation);
}

#[test]
fn the_output_of_a_term_is_defined_and_is_no_unknown_of_the_matrix_factored() {
    let pinned = WatchedFilter::build(RateWatch::module()).linear_system_counts().expect("the assembly stamps");
    let defined = WatchedFilter::build(OutputRateWatch::module()).linear_system_counts().expect("the assembly stamps");
    // the same unknowns, the rate left out of the update test by both (§17.1 rule 1); only the output leaves the matrix
    assert_eq!((pinned.unknowns, pinned.defined, pinned.solved), (defined.unknowns, 1, pinned.unknowns));
    assert_eq!((defined.defined, defined.solved), (1, defined.unknowns - 1));
}

#[test]
fn a_term_whose_value_reads_its_own_output_is_refused_at_bind_by_name() {
    let mut builder = CircuitBuilder::new("self read");
    let ground = builder.ground();
    let node = builder.node("in");
    CircuitBuilding::add_resistor(&mut builder, "r1", RESISTANCE, &node, &ground);
    builder.device(SelfReadingRate::module(), "loop", &[], &[BindPort::Node(node.clone())]);
    let refused = builder.build().err().expect("the value reads its own output").to_string();
    assert!(refused.contains("d0.rate") && refused.contains("reads its own output"), "{refused}");
}

#[test]
fn a_rejected_step_and_a_tr_stage_leave_the_rate_of_the_accepted_point() {
    let mut names = CircuitBuilder::new("names");
    let (top, mid) = (names.node("top"), names.node("mid"));
    let (result, log) = WatchedFilter::run(RateWatch::module());
    assert!(result.stats.rejected_truncation >= 1, "the first step fails the tolerance and is retried");

    let points: Vec<&TransientStep> = result.iter().collect();
    assert_eq!(log.len(), points.len(), "the reaction runs once per accepted point, never at a rejected step or an internal stage");
    let read = |step: &TransientStep, node| step.get_node(&CircuitBuilding::node_id(node)).expect("a node");
    for (point, seen) in points.iter().zip(&log) {
        assert!((point.time() - seen.time).abs() <= 1e-14, "the instant of the accepted point: {} and {}", point.time(), seen.time);
        assert_eq!(seen.input, read(point, &mid), "the accepted solution at {}", seen.time);
        // the capacitor beside the watch integrates the same voltage with the same formula, so the current of the resistor is
        // `C` times the rate; the two sums differ by the rounding of the solve alone
        let expected = (read(point, &top) - read(point, &mid)) / (RESISTANCE * CAPACITANCE);
        assert!((seen.rate - expected).abs() <= 1e-3, "at {}: read {}, the circuit {expected}", seen.time, seen.rate);
    }
    assert_eq!(log[0].rate, 0.0, "an equilibrium differentiates nothing");
    // the rate moves by far more than the bound above between points, so a rate left by another solve would show
    let moved = log.windows(2).map(|pair| (pair[1].rate - pair[0].rate).abs()).fold(0.0, f64::max);
    assert!(moved >= 10.0, "the rate moves between accepted points: {moved}");
}
