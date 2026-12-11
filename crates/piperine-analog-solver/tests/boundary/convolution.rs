//! `CONVOLUTION` terms (ABI §6.1.1, Annex D): a hand-written device whose output is its input
//! convolved with the impulse response of a first- or second-order low-pass equals that low-pass in
//! a transient driven through the real Newton engine, in an equilibrium and in a small-signal sweep;
//! a rejected step and a restore leave the history as it was; compaction moves a result by less
//! than its tolerance and keeps the history of a constant signal to two samples; a kernel value
//! that is not finite fails the solve with `E0507` naming the term; a kernel function that reads a
//! discrete slot outside the parameter cone is refused at bind, naming the function; a parameter's
//! derivative through a convolution is computed (a steady gain that reads no listed pin adds none).

use std::f64::consts::PI;

use num_complex::Complex64;
use piperine_analog_solver::device::AnalogBinding::{Discrete, Ground};
use piperine_analog_solver::device::{AnalogPlan, Assembly, DdtStage, JumpPosition};
use piperine_analog_solver::error::RunCode;
use piperine_analog_solver::math::initial_value::InitialValue;
use piperine_analog_solver::math::integration::{TrBdf2, TrBdf2Phase};
use piperine_analog_solver::netlist::{AnalogNetlist, AnalogReference};
use piperine_device_fixtures::analog::{ExponentialKernel, FixtureModules};
use piperine_device_fixtures::assembly::{AssemblySolves, Circuits, Solver, Tran};

/// The time constant of every filter of these tests.
const TAU: f64 = 1e-3;

#[test]
fn an_exponential_kernel_equals_the_rc_filter_it_is_in_a_transient() {
    let run = ConvolutionCircuits::cascade(None, [0.0, 0.0]);
    let mut worst = [0.0_f64; 3];
    for (t, x) in &run.rows {
        let s = t / TAU;
        let (first, second, rc) = (x[run.first], x[run.second], x[run.rc]);
        // The input is the RC step response 1 − e^(−s): one more order of low-pass gives the
        // second- and third-order step responses.
        let second_order = 1.0 - (-s).exp() * (1.0 + s);
        let third_order = 1.0 - (-s).exp() * (1.0 + s + s * s / 2.0);
        worst[0] = worst[0].max((first - rc).abs());
        worst[1] = worst[1].max((first - second_order).abs());
        worst[2] = worst[2].max((second - third_order).abs());
    }
    assert!(worst[0] <= 1e-4, "the first-order kernel against the RC it is: {}", worst[0]);
    assert!(worst[1] <= 1e-4, "the first-order kernel against the second-order step response: {}", worst[1]);
    assert!(worst[2] <= 1e-4, "the second-order kernel against the third-order step response: {}", worst[2]);
    let last = run.rows.last().expect("rows").1[run.first];
    assert!(last > 0.8, "the output rose to {last}: the run reached the steady part of the response");
}

#[test]
fn an_exponential_kernel_is_its_steady_gain_in_an_equilibrium() {
    let circuit = ConvolutionCircuits::build([0.0, 0.0], 1.0);
    let mut assembly = circuit.assembly;
    let x = AssemblySolves::solve_dc(&mut assembly, &circuit.net, &vec![0.0; AssemblySolves::size(&circuit.net)]);
    for (what, index) in [("rc", circuit.rc), ("first order", circuit.first), ("second order", circuit.second)] {
        assert!((x[index] - 1.0).abs() <= 1e-9, "{what}: {} vs the full-scale input 1", x[index]);
    }
}

#[test]
fn an_exponential_kernel_is_its_response_in_a_small_signal_sweep() {
    let m = FixtureModules::all();
    let (net, n) = Circuits::netlist(4, &["v1.f"]);
    let (input, rc, first, second, f) = (&n[0], &n[1], &n[2], &n[3], &n[4]);
    let v = Circuits::instance("v1", m.ac_voltage_source, vec![Circuits::at(input), Ground, Circuits::at(f)], vec![Discrete(0), Discrete(1), Discrete(2)]);
    let r1 = Circuits::instance("r1", m.resistor, vec![Circuits::at(input), Circuits::at(rc)], vec![Discrete(3)]);
    let c1 = Circuits::instance("c1", m.capacitor, vec![Circuits::at(rc), Ground], vec![Discrete(4)]);
    let kernels = ConvolutionCircuits::kernels(input, first, second);
    let mut assembly = Assembly::new(AnalogPlan::bind([vec![v, r1, c1], kernels].into_iter().flatten().collect(), &net).expect("bind"));
    for (slot, value) in [(0, 0.0), (1, 1.0), (2, 0.0), (3, 1e3), (4, TAU / 1e3)] {
        assembly.set_discrete(slot, &Circuits::real_bytes(value));
    }
    ConvolutionCircuits::set_kernels(&mut assembly, [0.0, 0.0]);
    let corner = 1.0 / (2.0 * PI * TAU);
    for frequency in [0.1 * corner, corner, 10.0 * corner] {
        let (matrix, rhs) = assembly.assemble_ac(&vec![0.0; AssemblySolves::size(&net)], AssemblySolves::at_frequency(frequency)).expect("assemble");
        let x = AssemblySolves::solve_complex(AssemblySolves::size(&net), matrix, rhs);
        let at = |r: &AnalogReference| x[r.index().expect("an unknown")];
        let low_pass = Complex64::new(1.0, 2.0 * PI * frequency * TAU).inv();
        assert!((at(first) - at(rc)).norm() <= 1e-9, "first order at {frequency} Hz: {} vs the RC's {}", at(first), at(rc));
        assert!((at(first) - low_pass).norm() <= 1e-9, "first order at {frequency} Hz: {} vs 1/(1 + jωτ) = {low_pass}", at(first));
        assert!((at(second) - low_pass * low_pass).norm() <= 1e-9, "second order at {frequency} Hz: {} vs {}", at(second), low_pass * low_pass);
    }
}

#[test]
fn a_rejected_step_and_a_restore_leave_the_history_as_it_was() {
    let run = ConvolutionCircuits::cascade(None, [0.0, 0.0]);
    for reject in [0, 7, 40] {
        let again = ConvolutionCircuits::cascade(Some(reject), [0.0, 0.0]);
        assert_eq!(again.rows, run.rows, "a step rejected at {reject} and retried leaves the run bit for bit unchanged");
        assert_eq!(again.history, run.history, "and the kept samples");
    }
}

#[test]
fn compaction_moves_a_result_by_less_than_its_tolerance() {
    let exact = ConvolutionCircuits::cascade(None, [0.0, 0.0]);
    let (relative, absolute) = (1e-3, 1e-6);
    let compacted = ConvolutionCircuits::cascade(None, [relative, absolute]);
    assert!(
        compacted.history.len() < exact.history.len() / 2,
        "compaction keeps {} of {} samples",
        compacted.history.len(),
        exact.history.len()
    );
    let largest_input = exact.rows.iter().map(|(_, x)| x[exact.input].abs()).fold(0.0, f64::max);
    let allowed = relative * largest_input + absolute;
    for ((t, x), (_, y)) in exact.rows.iter().zip(&compacted.rows) {
        let moved = (x[exact.first] - y[exact.first]).abs();
        assert!(moved <= allowed, "at {t}: compaction moved the output by {moved}, more than {allowed}");
    }
}

#[test]
fn compaction_keeps_a_constant_signal_to_two_samples() {
    // A relative tolerance of 1e-9 absorbs the last bits a Newton solve moves a constant value by.
    let circuit = ConvolutionCircuits::build([1e-9, 0.0], 1.0);
    let run = ConvolutionCircuits::run(circuit, None, 1.0);
    assert_eq!(run.history.len(), 2, "the operating point and the newest sample: {:?}", run.history);
    assert_eq!(run.history[0], (0.0, -1.0), "the operating point's sample stays (the term's value is −v(a))");
    for (_, x) in &run.rows {
        assert!((x[run.first] - 1.0).abs() <= 1e-12, "a constant input passes at its steady gain: {}", x[run.first]);
    }
}

#[test]
fn a_kernel_value_that_is_not_finite_fails_the_solve_naming_the_term() {
    let circuit = ConvolutionCircuits::build([0.0, 0.0], 1.0);
    let mut assembly = circuit.assembly;
    assembly.set_discrete(6, &Circuits::real_bytes(f64::NAN));
    let op = AssemblySolves::solve_dc(&mut assembly, &circuit.net, &vec![0.0; AssemblySolves::size(&circuit.net)]).to_vec();
    assembly.accept(&op, AssemblySolves::at_rest()).expect("the equilibrium reads the steady gain only");
    let stage = DdtStage { phase: TrBdf2Phase::Trapezoidal, time_step: TAU / 50.0, prev_time_step: 0.0, jump: JumpPosition::None };
    let error = assembly.assemble_tran(&op, AssemblySolves::at_time(TAU / 100.0), stage).expect_err("a NaN kernel value");
    assert_eq!(error.code(), Some(RunCode::E0507), "{error}");
    let text = error.to_string();
    for part in ["first", "term `y`", "fixture:convolution:T1", "kernel value"] {
        assert!(text.contains(part), "`{text}` does not name {part}");
    }
}

#[test]
fn a_kernel_function_that_reads_a_slot_outside_the_parameter_cone_is_refused_naming_it() {
    let circuit = ConvolutionCircuits::build([0.0, 0.0], 1.0);
    let plan = circuit.assembly.plan();
    let mut constant = vec![true; 11];
    plan.refuse_kernel_reads(&constant).expect("every slot a kernel function reads is constant");
    constant[6] = false;
    let text = plan.refuse_kernel_reads(&constant).expect_err("tau is no parameter").to_string();
    for part in ["first", "function `kernel`", "discrete slot 6", "condition 4"] {
        assert!(text.contains(part), "`{text}` does not name {part}");
    }
    constant[6] = true;
    constant[2] = false;
    plan.refuse_kernel_reads(&constant).expect("the resistor's slot is read by no kernel function");
}

#[test]
fn a_parameter_derivative_through_a_convolution_is_computed_not_refused() {
    let circuit = ConvolutionCircuits::build([0.0, 0.0], 1.0);
    let mut assembly = circuit.assembly;
    let x = vec![0.0; AssemblySolves::size(&circuit.net)];
    let stamps = assembly.param_stamps(5, &[], &x, AssemblySolves::at_rest()).expect("the derivative through a convolution is computed");
    assert!(stamps.is_empty(), "no listed pin reaches the steady gain or the value: {stamps:?}");
    assert!(!assembly.differences_steady_gain(5, &[]), "no listed pin reaches the steady gain: nothing is differenced");
    assembly.param_stamps(1, &[], &x, AssemblySolves::at_rest()).expect("a resistor's derivative is computed");
}

/// One transient run: the solution after each accepted step, the positions of the unknowns the tests
/// read, and the samples the first-order kernel keeps at the end.
struct ConvolutionRun {
    rows: Vec<(f64, Vec<f64>)>,
    history: Vec<(f64, f64)>,
    input: usize,
    rc: usize,
    first: usize,
    second: usize,
}

/// A built circuit and the positions of its unknowns.
struct ConvolutionCircuit {
    assembly: Assembly,
    net: AnalogNetlist,
    references: Vec<AnalogReference>,
    input: usize,
    rc: usize,
    first: usize,
    second: usize,
}

/// The circuits the convolution tests build.
struct ConvolutionCircuits;

impl ConvolutionCircuits {
    /// The two kernels, first order from `input` to `first` and second order from `input` to `second`;
    /// slots 6 (tau), 7 (order 1), 8 (reltol), 9 (abstol) and 10 (order 2).
    fn kernels(input: &AnalogReference, first: &AnalogReference, second: &AnalogReference) -> Vec<piperine_analog_solver::device::AnalogInstance> {
        let m = FixtureModules::all();
        let one = Circuits::instance("first", m.exponential_kernel, vec![Circuits::at(input), Circuits::at(first)], vec![Discrete(6), Discrete(7), Discrete(8), Discrete(9)]);
        let two = Circuits::instance("second", m.exponential_kernel, vec![Circuits::at(input), Circuits::at(second)], vec![Discrete(6), Discrete(10), Discrete(8), Discrete(9)]);
        vec![one, two]
    }

    /// Writes the kernels' slots: `TAU`, the two orders and the compaction `tolerances`.
    fn set_kernels(assembly: &mut Assembly, tolerances: [f64; 2]) {
        for (slot, value) in [(6, TAU), (7, 1.0), (8, tolerances[0]), (9, tolerances[1]), (10, 2.0)] {
            assembly.set_discrete(slot, &Circuits::real_bytes(value));
        }
    }

    /// A DAC at `code_scale` of full scale (1 V) drives an RC of time constant `TAU` to `m`; `m` drives
    /// a second RC of the same time constant through 1 GΩ, which loads `m` by a millionth, and the two
    /// kernels.
    fn build(tolerances: [f64; 2], code_scale: f64) -> ConvolutionCircuit {
        let m = FixtureModules::all();
        let (net, n) = Circuits::netlist(5, &["dac.f"]);
        let (out, input, rc, first, second, f) = (&n[0], &n[1], &n[2], &n[3], &n[4], &n[5]);
        let dac = Circuits::instance("dac", m.digital_to_analog, vec![Circuits::at(out), Circuits::at(f)], vec![Discrete(0), Discrete(1)]);
        let r1 = Circuits::instance("r1", m.resistor, vec![Circuits::at(out), Circuits::at(input)], vec![Discrete(2)]);
        let c1 = Circuits::instance("c1", m.capacitor, vec![Circuits::at(input), Ground], vec![Discrete(3)]);
        let r2 = Circuits::instance("r2", m.resistor, vec![Circuits::at(input), Circuits::at(rc)], vec![Discrete(4)]);
        let c2 = Circuits::instance("c2", m.capacitor, vec![Circuits::at(rc), Ground], vec![Discrete(5)]);
        let instances = [vec![dac, r1, c1, r2, c2], Self::kernels(input, first, second)].into_iter().flatten().collect();
        let mut assembly = Assembly::new(AnalogPlan::bind(instances, &net).expect("bind"));
        for (slot, value) in [(0, 1.0), (2, 1e3), (3, TAU / 1e3), (4, 1e9), (5, TAU / 1e9)] {
            assembly.set_discrete(slot, &Circuits::real_bytes(value));
        }
        assembly.set_discrete(1, &[(255.0 * code_scale) as u8]);
        Self::set_kernels(&mut assembly, tolerances);
        let index = |r: &AnalogReference| r.index().expect("an unknown");
        let (input, rc, first, second) = (index(input), index(rc), index(first), index(second));
        ConvolutionCircuit { assembly, net, references: n, input, rc, first, second }
    }

    /// The circuit at rest, then the DAC stepped to full scale at `t = 0`, run over three time
    /// constants in 150 steps; the step `reject` (if any) is solved, rejected, restored and solved again.
    fn cascade(reject: Option<usize>, tolerances: [f64; 2]) -> ConvolutionRun {
        Self::run(Self::build(tolerances, 0.0), reject, 1.0)
    }

    /// Runs `circuit` from its operating point with the DAC's code set to `code_scale` of full scale
    /// at `t = 0`, over three time constants in 150 TR-BDF2 steps.
    fn run(circuit: ConvolutionCircuit, reject: Option<usize>, code_scale: f64) -> ConvolutionRun {
        let ConvolutionCircuit { mut assembly, net, references, input, rc, first, second } = circuit;
        let op = AssemblySolves::solve_dc(&mut assembly, &net, &vec![0.0; AssemblySolves::size(&net)]).to_vec();
        assembly.accept(&op, AssemblySolves::at_rest()).expect("accept the operating point");
        assembly.push_stage(&op, AssemblySolves::at_rest()).expect("the operating point's row");
        assembly.set_discrete(1, &[(255.0 * code_scale) as u8]);
        let dt = TAU / 50.0;
        let first_stage = DdtStage { phase: TrBdf2Phase::Trapezoidal, time_step: dt, prev_time_step: 0.0, jump: JumpPosition::None };
        let tran = &mut Tran { assembly: &mut assembly, net: &net, ambient: AssemblySolves::at_time(0.0), stage: first_stage };
        let mut solver = Solver::new(tran, AssemblySolves::size(&net), 4).expect("dry run");
        solver.push_initial_conditions(references.iter().zip(&op).map(|(r, v)| InitialValue { reference: r.clone(), value: *v }).collect());
        let (mut t, mut previous) = (0.0, 0.0);
        let mut rows = Vec::new();
        for k in 0..150 {
            let (mark, state) = (assembly.snapshot(), solver.state_snapshot());
            let mut x = Self::step(&mut solver, &mut assembly, &net, t, dt, previous);
            if reject == Some(k) {
                assembly.restore(&mark);
                solver.restore_state(state);
                assert_eq!(assembly.snapshot(), mark, "restore returns every history");
                x = Self::step(&mut solver, &mut assembly, &net, t, dt, previous);
            }
            assembly.accept(&x, AssemblySolves::at_time(t + dt)).expect("accept");
            t += dt;
            previous = dt;
            rows.push((t, x));
        }
        let history = assembly.convolution_history("first", "y").expect("the first kernel's history").to_vec();
        ConvolutionRun { rows, history, input, rc, first, second }
    }

    /// One TR-BDF2 step of `dt` from `t`: both stages through the Newton loop, each recorded.
    fn step(solver: &mut Solver, assembly: &mut Assembly, net: &AnalogNetlist, t: f64, dt: f64, previous: f64) -> Vec<f64> {
        let trapezoidal = DdtStage { phase: TrBdf2Phase::Trapezoidal, time_step: dt, prev_time_step: previous, jump: JumpPosition::None };
        AssemblySolves::solve_stage(solver, assembly, net, AssemblySolves::at_time(t + TrBdf2::GAMMA * dt), trapezoidal);
        let bdf2 = DdtStage { phase: TrBdf2Phase::Bdf2, time_step: dt, prev_time_step: previous, jump: JumpPosition::None };
        AssemblySolves::solve_stage(solver, assembly, net, AssemblySolves::at_time(t + dt), bdf2).to_vec()
    }
}

#[test]
fn the_fixture_kernel_is_the_second_integral_of_its_impulse_response() {
    // K'' = k with K(0) = K'(0) = 0, checked by central differences at a few lags.
    for order in [1.0, 2.0] {
        for lag in [0.1 * TAU, TAU, 4.0 * TAU] {
            let d = 1e-3 * TAU;
            let k = |t: f64| ExponentialKernel::second_integral(t, TAU, order);
            let second = (k(lag + d) - 2.0 * k(lag) + k(lag - d)) / (d * d);
            let impulse = if order == 1.0 { (-lag / TAU).exp() / TAU } else { lag * (-lag / TAU).exp() / (TAU * TAU) };
            assert!((second - impulse).abs() <= 1e-4 * impulse, "order {order} at {lag}: K'' = {second} vs k = {impulse}");
        }
        assert_eq!(ExponentialKernel::second_integral(0.0, TAU, order), 0.0);
        let [real, imaginary] = ExponentialKernel::response(0.0, TAU, order);
        assert_eq!((real, imaginary), (1.0, 0.0), "the response at 0 Hz is the steady gain");
    }
}
