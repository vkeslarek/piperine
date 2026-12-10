//! `convolve` run from MSL source on the Rust backend (Part IV §14.14): each module is written in
//! `tests/operators/convolve.msl`, elaborated by the front end, compiled on the transpiled backend and run on
//! the solver. The low-pass is held to the RC network it stands for and to the closed form of a ramp through
//! it; the late impulse to `delay`; the elaborated design round-trips through the IR's serialized form. The
//! interpreter refuses `convolve` by name (compiled only, per MD-92 of interpreter-removal).
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext, NodeIdentifier};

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
fn the_interpreter_refuses_convolve_by_name() {
    // compiled only, per MD-92 of interpreter-removal: the interpreter names the form instead of running it wrong
    let running = Convolved::project().compile("LowpassBench").unwrap_or_else(|r| panic!("{r}"));
    let Err(rejected) = piperine_interpreter::Interpreter::new(Arc::clone(&running.ir)) else { panic!("the interpreter accepted a convolve") };
    assert!(rejected.entries.iter().any(|e| e.what.contains("holds convolve")), "{:?}", rejected.entries.iter().map(|e| &e.what).collect::<Vec<_>>());
}
