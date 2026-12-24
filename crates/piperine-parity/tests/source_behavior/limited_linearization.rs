//! The linearization of an operating point whose junction is limited: `.tf`, `.pz` and the adjoint take it at the solution, and
//! not at the seed the limit starts a new solve from. Each is held to the slope of the operating points themselves.
#![cfg(unix)]

use std::path::Path;

use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_solver::prelude::{AdjointOptions, AdjointParam, AnalogVariable, AnalysisContext, PoleZeroOptions, TransferFunctionAnalysisOptions};

/// The runs of a bench of `tests/fixes`: 5 V and 1 kOhm into a limited junction with 1 uF beside it, measured at `k`.
struct LimitedJunction {
    /// The bench, the name of its file.
    bench: &'static str,
}

impl LimitedJunction {
    /// The junction of the library's diode.
    const DIODE: LimitedJunction = LimitedJunction { bench: "limited_linearization" };
    /// A junction with a param that reaches its current through the limit alone, beside one that does not.
    const EMISSION: LimitedJunction = LimitedJunction { bench: "limited_emission" };

    /// The compiled bench.
    fn bench(&self) -> Bench {
        Bench::load_file(self.bench, Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixes/{}.msl", self.bench)))
    }

    /// Operating points solved far below the bound the slope is held to.
    fn context() -> AnalysisContext {
        let mut context = AnalysisContext::default();
        context.tolerances.reltol = 1e-10;
        context.tolerances.vntol = 1e-12;
        context
    }

    /// `d v(k) / d param` of the operating point, by two of them `step` to each side of `value`. The junction moves by 6e-3 of a
    /// step of the source, so 1 mV leaves a curvature of 1e-8 of the slope.
    fn slope(&self, instance: &str, param: &str, value: f64, step: f64) -> f64 {
        let at = |value: f64| {
            let mut bench = self.bench();
            bench.set(instance, param, value);
            let node = bench.node("k");
            let solved = bench.circuit().dc(Self::context()).and_then(|mut dc| dc.solve()).unwrap_or_else(|error| panic!("the operating point does not solve: {error}"));
            solved.get_node(&node).expect("v(k)")
        };
        (at(value + step) - at(value - step)) / (2.0 * step)
    }

    /// Holds `found` to `wanted` under the contract of a transfer ratio.
    fn assert(quantity: &str, wanted: f64, found: f64) {
        ToleranceContract::TF_RATIO.assert(&Point::new("limited linearization", quantity, Coordinate::OperatingPoint), wanted, found);
    }
}

#[test]
fn the_transfer_function_of_a_limited_junction_is_the_slope_of_its_operating_points() {
    let mut bench = LimitedJunction::DIODE.bench();
    let options = TransferFunctionAnalysisOptions { output: AnalogVariable::Node(bench.node("k")), output_ref: None, input: bench.stimulus("v1") };
    let found = bench.circuit().transfer_function(options, LimitedJunction::context()).and_then(|mut solver| solver.solve()).unwrap_or_else(|error| panic!("{error}"));
    LimitedJunction::assert("gain", LimitedJunction::DIODE.slope("v1", "dc", 5.0, 1e-3), found.gain);
}

#[test]
fn the_pole_of_a_limited_junction_is_that_of_its_operating_point() {
    // the gain is (1/r) / (1/r + g) and the pole -(1/r + g) / c, so the pole is -1 / (r c gain)
    let mut bench = LimitedJunction::DIODE.bench();
    let options = PoleZeroOptions { input: bench.stimulus("v1"), output: AnalogVariable::Node(bench.node("k")), output_ref: None };
    let poles = bench.circuit().pz(options, LimitedJunction::context()).and_then(|solver| solver.poles()).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(poles.len(), 1, "one capacitance: {poles:?}");
    LimitedJunction::assert("pole", -1.0 / (1e3 * 1e-6 * LimitedJunction::DIODE.slope("v1", "dc", 5.0, 1e-3)), poles[0].re);
}

#[test]
fn the_adjoint_of_a_limited_junction_is_the_slope_of_its_operating_points() {
    for finite_difference_only in [false, true] {
        let mut bench = LimitedJunction::DIODE.bench();
        let node = AnalogVariable::Node(bench.node("k"));
        let output = bench.circuit().nets().into_iter().find(|net| net.analog_variable().is_some_and(|variable| **variable == node)).expect("a net for v(k)");
        let (label, instance) = (output.label().to_string(), bench.path("r1"));
        let mut options = AdjointOptions::new(output, vec![AdjointParam::alone(&instance, "r")]);
        options.finite_difference_only = finite_difference_only;
        let result = bench.circuit().adjoint(options, LimitedJunction::context()).and_then(|solver| solver.solve()).unwrap_or_else(|error| panic!("{error}"));
        LimitedJunction::assert("d v(k) / d r", LimitedJunction::DIODE.slope("r1", "r", 1e3, 1.0), result.get(&label, &instance, "r").expect("d v(k) / d r"));
    }
}

#[test]
fn a_param_differenced_first_leaves_the_next_one_at_the_solution() {
    // `emission` reaches the current through the limit alone; `saturation` has a declared partial, which reads the limited
    // exponent: a difference over the one leaves the limit at the moved param
    let junction = LimitedJunction::EMISSION;
    let mut bench = junction.bench();
    let node = AnalogVariable::Node(bench.node("k"));
    let output = bench.circuit().nets().into_iter().find(|net| net.analog_variable().is_some_and(|variable| **variable == node)).expect("a net for v(k)");
    let (label, instance) = (output.label().to_string(), bench.path("d1"));
    let options = AdjointOptions::new(output, ["emission", "saturation"].map(|param| AdjointParam::alone(&instance, param)).to_vec());
    let result = bench.circuit().adjoint(options, LimitedJunction::context()).and_then(|solver| solver.solve()).unwrap_or_else(|error| panic!("{error}"));
    for (param, value, step) in [("emission", 1.0, 1e-4), ("saturation", 1e-14, 1e-18)] {
        let quantity = format!("d v(k) / d {param}");
        let found = result.get(&label, &instance, param).unwrap_or_else(|| panic!("{quantity} is not listed"));
        LimitedJunction::assert(&quantity, junction.slope("d1", param, value, step), found);
    }
}
