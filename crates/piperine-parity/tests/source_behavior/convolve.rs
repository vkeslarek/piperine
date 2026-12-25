//! `convolve` run from MSL source on the Rust backend (Part IV §14.14): each module is written in
//! `tests/operators/convolve.msl`, elaborated by the front end, compiled on the transpiled backend and run on
//! the solver. The low-pass is held to the RC network it stands for and to the closed form of a ramp through
//! it; the late impulse to `delay`; the elaborated design round-trips through the IR's serialized form; a param's
//! derivative through it is the closed form, by `sens` and by the adjoint, which names the instance it differenced.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AdjointOptions, AdjointParam, AnalogVariable, AnalysisContext, NodeIdentifier, ParamValue, SensitivityAnalysisOptions};

/// The project of `tests/operators/convolve.msl`, and the runs the tests make of it.
struct Convolved;

impl Convolved {
    fn project() -> ParityProject {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/operators/convolve.msl");
        ParityProject::new(&path)
    }

    /// The node `<top>.<name>`.
    fn node(ir: &piperine_ir::Ir, top: &str, name: &str) -> NodeIdentifier {
        NodeIdentifier::Anonymous(ir.node_at(&format!("{top}.{name}")).expect("a node").id().index())
    }

    /// `(time, v(first), v(second))` of every accepted point of the transient of `top` to `stop`, steps of at most `step`.
    fn transient(top: &str, nodes: [&str; 2], stop: f64, step: f64) -> Vec<(f64, f64, f64)> {
        let built = BuiltDesign::of(&Self::project(), top);
        let [first, second] = nodes.map(|n| Self::node(&built.ir, top, n));
        let (_, result) = built.run_with(stop, step);
        result.iter().map(|point| (point.time(), point.get_node(&first).expect("first"), point.get_node(&second).expect("second"))).collect()
    }

    /// The operating-point `v(o)` of `GainBench` with its low-pass's `gain` set to `gain`.
    fn gained_output(gain: f64) -> f64 {
        let mut running = Self::project().compile("GainBench").unwrap_or_else(|r| panic!("{r}"));
        let output = Self::node(&running.ir, "GainBench", "o");
        running.circuit.set("GainBench.low", "gain", ParamValue::Real(gain)).expect("the gain is a param of the low-pass");
        running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves").get_node(&output).expect("v(o)")
    }

    /// The operating-point `v(o)` of `top`.
    fn operating_output(top: &str) -> f64 {
        let mut running = Self::project().compile(top).unwrap_or_else(|r| panic!("{r}"));
        let output = Self::node(&running.ir, top, "o");
        running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves").get_node(&output).expect("v(o)")
    }

    /// `(frequency, v(first), v(second))` of the AC sweep of `top` at each of `frequencies`, as `(re, im)`.
    fn sweep(top: &str, nodes: [&str; 2], frequencies: &[f64]) -> Vec<(f64, (f64, f64), (f64, f64))> {
        let mut running = Self::project().compile(top).unwrap_or_else(|r| panic!("{r}"));
        let [first, second] = nodes.map(|n| Self::node(&running.ir, top, n));
        let mut ac = running.circuit.ac(AnalysisContext::default()).expect("ac");
        let mut rows = Vec::new();
        for frequency in frequencies {
            let options = AcSweepAnalysisOptions { start_frequency: *frequency, stop_frequency: *frequency, steps: 1, logarithmic: true };
            let solved = ac.solve_sweep(options).unwrap_or_else(|e| panic!("the sweep does not solve: {e}"));
            let step = solved.iter().next().expect("a point");
            let (a, b) = (step.get_node(&first).expect("first"), step.get_node(&second).expect("second"));
            rows.push((*frequency, (a.re, a.im), (b.re, b.im)));
        }
        rows
    }
}

#[test]
fn a_convolve_low_pass_equals_its_rc_network_in_a_transient() {
    // §14.14.6: the ramp `1000 t` through the kernel `exp(-t/tau)/tau` is `1000 (t - tau (1 - exp(-t/tau)))`, exact
    // for a piecewise linear input; the RC network of the same `tau` gives it to its integrator's accuracy
    let tau = 1e-3;
    let points = Convolved::transient("LowpassBench", ["o", "rc"], 3e-3, 20e-6);
    assert!(points.len() > 100, "the transient takes steps");
    for (t, convolved, network) in points {
        let at = |quantity: &'static str| Point::new("convolve low-pass", quantity, Coordinate::Time(t));
        ToleranceContract::TRAN_VOLTAGE.assert(&at("v(o) against the RC network"), network, convolved);
        ToleranceContract::TRAN_VOLTAGE.assert(&at("v(o) against the closed form"), 1000.0 * (t - tau * (1.0 - (-t / tau).exp())), convolved);
    }
}

#[test]
fn a_jump_elsewhere_in_the_design_leaves_a_convolution_as_it_is() {
    // §14.14.6: the ramp does not jump where the clock does, so the piecewise linear history is the ramp and the closed form
    // is exact at every point, those the clock makes among them
    let tau = 1e-3;
    let points = Convolved::transient("ClockedLowpassBench", ["o", "src"], 3e-3, 20e-6);
    assert!(points.len() > 100, "the transient takes steps");
    for (t, convolved, input) in points {
        let exact = 1000.0 * (t - tau * (1.0 - (-t / tau).exp()));
        assert!((convolved - exact).abs() <= 1e-9 * (1.0 + input), "{convolved} against {exact} at {t}");
    }
}

#[test]
fn a_convolution_steps_where_its_own_input_jumps() {
    // §14.14.6: 1 V from 100 us on, through the low-pass: 1 - exp(-(t - 100 us) / tau). The slope of the kernel at a jump is a
    // central difference of relative width 1e-4, so the value is good to 1e-7
    let points = Convolved::transient("SteppedLowpassBench", ["o", "o"], 190e-6, 10e-6);
    assert!(points.iter().filter(|(t, ..)| *t > 101e-6).count() > 3);
    for (t, convolved, _) in points {
        let exact = 1.0 - (-(t - 100e-6).max(0.0) / 1e-3).exp();
        assert!((convolved - exact).abs() <= 1e-7, "{convolved} against {exact} at {t}");
    }
}

#[test]
fn a_convolve_low_pass_equals_its_rc_network_in_a_sweep() {
    // §14.14.8: in a sweep the result is `response(f) · x`, `1/(1 + j w tau)` of the unit stimulus, as the RC network's
    for (frequency, (re, im), (rc_re, rc_im)) in Convolved::sweep("LowpassBench", ["o", "rc"], &[10.0, 159.15494309189535, 1e3, 1e5]) {
        let at = |quantity: &'static str| Point::new("convolve low-pass", quantity, Coordinate::Frequency(frequency));
        ToleranceContract::AC_MAGNITUDE.assert(&at("|v(o)|"), rc_re.hypot(rc_im), re.hypot(im));
        ToleranceContract::AC_PHASE.assert(&at("arg v(o)"), rc_im.atan2(rc_re), im.atan2(re));
        let wt = std::f64::consts::TAU * frequency * 1e-3;
        ToleranceContract::AC_MAGNITUDE.assert(&at("|v(o)| closed form"), 1.0 / (1.0 + wt * wt).sqrt(), re.hypot(im));
        ToleranceContract::AC_PHASE.assert(&at("arg v(o) closed form"), -wt.atan(), im.atan2(re));
    }
}

#[test]
fn a_kernel_zero_before_a_lag_is_a_delay() {
    // §14.14.10: `K(lag) = max(lag - T, 0)` is the impulse `T` late, so the result is `x` as it was `T` ago: the
    // operating point's 1 V until `T`, `1 + 1000 (t - T)` after, what `delay(x, T)` gives at the same points
    let late = 0.25e-3;
    let points = Convolved::transient("DelayKernelBench", ["o", "d"], 1e-3, 10e-6);
    assert!(points.len() > 50, "the transient takes steps");
    for (t, convolved, delayed) in points {
        let at = |quantity: &'static str| Point::new("convolve late impulse", quantity, Coordinate::Time(t));
        ToleranceContract::TRAN_VOLTAGE.assert(&at("v(o) against delay"), delayed, convolved);
        let wanted = if t <= late { 1.0 } else { 1.0 + 1000.0 * (t - late) };
        ToleranceContract::TRAN_VOLTAGE.assert(&at("v(o) against the closed form"), wanted, convolved);
    }
    // in a sweep it turns the phasor as the delay does
    for (frequency, (re, im), (d_re, d_im)) in Convolved::sweep("DelayKernelBench", ["o", "d"], &[1e3, 1e4]) {
        let at = |quantity: &'static str| Point::new("convolve late impulse", quantity, Coordinate::Frequency(frequency));
        ToleranceContract::AC_MAGNITUDE.assert(&at("re v(o)"), d_re, re);
        ToleranceContract::AC_MAGNITUDE.assert(&at("im v(o)"), d_im, im);
    }
}

#[test]
fn a_design_with_a_convolution_round_trips_through_the_serialized_ir() {
    // the IR's text form keeps the site, its closures and their own locals: the design read back is the design
    let running = Convolved::project().compile("LowpassBench").unwrap_or_else(|r| panic!("{r}"));
    let ir: &piperine_ir::Ir = &running.ir;
    let text = serde_json::to_string(ir).expect("serialize");
    let read: piperine_ir::Ir = serde_json::from_str(&text).expect("deserialize");
    // compared through its two texts: the compile filled the dependency cache that `PartialEq` sees
    assert_eq!(serde_json::to_string(&read).expect("serialize again"), text);
    assert_eq!(read.to_string(), ir.to_string());
    assert!(read.check().is_empty(), "{:?}", read.check());
    assert!(ir.bodies().any(|b| b.convolutions().len() == 1));
}

#[test]
fn sm07_ac1_sens_asks_derivative_param_through_instance_convolution() {
    // SM-07 AC 1: `v(o) = 3 gain²` at the operating point, so d v(o) / d gain = 6 gain = 12 at 2; `sens` asks it
    // through the `CONVOLUTION` term and the solver returns it, equal to the finite difference of two operating points
    let mut running = Convolved::project().compile("GainBench").unwrap_or_else(|r| panic!("{r}"));
    let node = AnalogVariable::Node(Convolved::node(&running.ir, "GainBench", "o"));
    let output = running.circuit.nets().into_iter().find(|net| net.analog_variable().is_some_and(|variable| **variable == node)).expect("a net for v(o)");
    let label = output.label().to_string();
    let options = SensitivityAnalysisOptions::new(vec![output], vec![("GainBench.low".to_string(), "gain".to_string())]);
    let result = running.circuit.sensitivity(options, AnalysisContext::default()).and_then(|solver| solver.solve()).unwrap_or_else(|error| panic!("the sensitivity does not solve: {error}"));
    let actual = result.get(&label, "GainBench.low", "gain").expect("d v(o) / d gain");
    let step = 1e-3;
    let difference = (Convolved::gained_output(2.0 + step) - Convolved::gained_output(2.0 - step)) / (2.0 * step);
    let at = Point::new("convolve gained low-pass", "d v(o) / d gain", Coordinate::OperatingPoint);
    ToleranceContract::SENSITIVITY.assert(&at, difference, actual);
    ToleranceContract::SENSITIVITY.assert(&at, 12.0, actual);
}

#[test]
fn the_adjoint_through_a_convolution_names_the_instance_whose_steady_gain_it_steps() {
    // the adjoint takes `∂F/∂gain` from the instance's own stamps: the kernel functions declare no partial (ABI §7.3,
    // condition 4), so the steady gain is a central difference, and the instance is named among the fallback users
    // rather than reported analytic; the derivative is the same 12
    let mut running = Convolved::project().compile("GainBench").unwrap_or_else(|r| panic!("{r}"));
    let node = AnalogVariable::Node(Convolved::node(&running.ir, "GainBench", "o"));
    let output = running.circuit.nets().into_iter().find(|net| net.analog_variable().is_some_and(|variable| **variable == node)).expect("a net for v(o)");
    let label = output.label().to_string();
    let options = AdjointOptions::new(output, vec![AdjointParam::alone("GainBench.low", "gain")]);
    let result = running.circuit.adjoint(options, AnalysisContext::default()).and_then(|solver| solver.solve()).unwrap_or_else(|error| panic!("the adjoint does not solve: {error}"));
    let actual = result.get(&label, "GainBench.low", "gain").expect("d v(o) / d gain");
    let at = Point::new("convolve gained low-pass, adjoint", "d v(o) / d gain", Coordinate::OperatingPoint);
    ToleranceContract::SENSITIVITY.assert(&at, 12.0, actual);
    assert!(result.fallback_users.contains("GainBench.low"), "the differenced instance is named: {:?}", result.fallback_users);
}

#[test]
fn sm08_ac1_a_closure_or_an_option_in_the_input_and_the_steady_gain_runs_as_the_inline_twin() {
    // §14.14.12: the input and the steady gain through a closure, and through an `Option` bound by a `match`, give what the
    // same expression written inline gives: 3 V * 2 through a steady gain of 2 * 1.5 is 18 V at the operating point
    let at = |top: &'static str| Point::new(top, "v(o)", Coordinate::OperatingPoint);
    let inline = Convolved::operating_output("InlineFormBench");
    ToleranceContract::DC_VOLTAGE.assert(&at("inline form"), 18.0, inline);
    for top in ["ClosureFormBench", "OptionFormBench"] {
        ToleranceContract::DC_VOLTAGE.assert(&at(top), inline, Convolved::operating_output(top));
    }
}

#[test]
fn an_option_comparison_an_array_sum_or_an_option_map_in_a_convolve_input_gives_what_the_inline_form_gives() {
    // §14.14.12: the input is any `f64` expression. A constant 3 V through a steady gain of 1 comes out as the input: `Some(F) == None`
    // makes it 3 V, `[F, 2].iter().sum()` 5 V, `Some(F).map(|y| 2 y)` 6 V, and the three together under a `ddx` of the convolved
    // value (held constant) `6 + 5 + 3 = 14` V
    for (top, wanted) in [("CompareOptionBench", 3.0), ("ArraySumBench", 5.0), ("OptionMapBench", 6.0), ("MixedBench", 14.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(o)", Coordinate::OperatingPoint), wanted, Convolved::operating_output(top));
    }
}
