//! The linearization of an operating point whose junction is limited: `.tf`, `.pz` and the adjoint take it at the solution, and
//! not at the seed the limit starts a new solve from. Each is held to the slope of the operating points themselves.
#![cfg(unix)]

use std::path::Path;

use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_solver::prelude::{AdjointOptions, AnalogVariable, AnalysisContext, PoleZeroOptions, TransferFunctionAnalysisOptions, TransferInput};

/// The runs of `tests/fixes/limited_linearization.msl`: 5 V and 1 kOhm into a junction with 1 uF beside it, measured at `k`.
struct LimitedJunction;

impl LimitedJunction {
    /// The compiled bench.
    fn bench() -> Bench {
        Bench::load_file("limited_linearization", Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixes/limited_linearization.msl"))
    }

    /// Operating points solved far below the bound the slope is held to.
    fn context() -> AnalysisContext {
        let mut context = AnalysisContext::default();
        context.tolerances.reltol = 1e-10;
        context.tolerances.vntol = 1e-12;
        context
    }

    /// `d v(k) / d param` of the operating point, by two of them `step` to each side of `value`.
    fn slope(instance: &str, param: &str, value: f64, step: f64) -> f64 {
        let at = |value: f64| {
            let mut bench = Self::bench();
            bench.set(instance, param, value);
            let node = bench.node("k");
            let solved = bench.circuit().dc(Self::context()).and_then(|mut dc| dc.solve()).unwrap_or_else(|error| panic!("the operating point does not solve: {error}"));
            solved.get_node(&node).expect("v(k)")
        };
        (at(value + step) - at(value - step)) / (2.0 * step)
    }

    /// `d v(k) / d v1`, the gain of the bench.
    fn gain() -> f64 {
        Self::slope("v1", "dc", 5.0, 1e-3)
    }

    /// Holds `found` to `wanted` under the contract of a transfer ratio.
    fn assert(quantity: &str, wanted: f64, found: f64) {
        ToleranceContract::TF_RATIO.assert(&Point::new("limited linearization", quantity, Coordinate::OperatingPoint), wanted, found);
    }

    /// Holds the adjoint of `v(k)` against the params `wanted` names, collected in that order, to the slope given with each.
    fn assert_adjoint(wanted: &[(&str, &str, f64)], finite_difference_only: bool) {
        let mut bench = Self::bench();
        let node = AnalogVariable::Node(bench.node("k"));
        let output = bench.circuit().nets().into_iter().find(|net| net.analog_variable().is_some_and(|variable| **variable == node)).expect("a net for v(k)");
        let label = output.label().to_string();
        let params = wanted.iter().map(|(instance, param, _)| (bench.path(instance), param.to_string())).collect();
        let mut options = AdjointOptions::new(output, params);
        options.finite_difference_only = finite_difference_only;
        let result = bench.circuit().adjoint(options, Self::context()).and_then(|solver| solver.solve()).unwrap_or_else(|error| panic!("{error}"));
        for (instance, param, slope) in wanted {
            let quantity = format!("d v(k) / d {instance}.{param}");
            Self::assert(&quantity, *slope, result.get(&label, &bench.path(instance), param).unwrap_or_else(|| panic!("{quantity} is not listed")));
        }
    }
}

#[test]
fn the_transfer_function_of_a_limited_junction_is_the_slope_of_its_operating_points() {
    let mut bench = LimitedJunction::bench();
    let options = TransferFunctionAnalysisOptions { output: AnalogVariable::Node(bench.node("k")), output_ref: None, input: TransferInput::Voltage(bench.source("v1")) };
    let found = bench.circuit().transfer_function(options, LimitedJunction::context()).and_then(|mut solver| solver.solve()).unwrap_or_else(|error| panic!("{error}"));
    LimitedJunction::assert("gain", LimitedJunction::gain(), found.gain);
}

#[test]
fn the_pole_of_a_limited_junction_is_that_of_its_operating_point() {
    // the gain is (1/r) / (1/r + g) and the pole -(1/r + g) / c, so the pole is -1 / (r c gain)
    let mut bench = LimitedJunction::bench();
    let options = PoleZeroOptions { input: TransferInput::Voltage(bench.source("v1")), output: AnalogVariable::Node(bench.node("k")), output_ref: None };
    let poles = bench.circuit().pz(options, LimitedJunction::context()).and_then(|solver| solver.poles()).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(poles.len(), 1, "one capacitance: {poles:?}");
    LimitedJunction::assert("pole", -1.0 / (1e3 * 1e-6 * LimitedJunction::gain()), poles[0].re);
}

#[test]
fn the_adjoint_of_a_limited_junction_is_the_slope_of_its_operating_points() {
    let wanted = [("r1", "r", LimitedJunction::slope("r1", "r", 1e3, 0.1))];
    for finite_difference_only in [false, true] {
        LimitedJunction::assert_adjoint(&wanted, finite_difference_only);
    }
}

#[test]
fn a_param_differenced_first_leaves_the_next_one_at_the_solution() {
    // `emission` reaches the current through the limit alone, so it is differenced; `saturation` has a declared partial, which
    // reads the limited exponent
    let emission = LimitedJunction::slope("d1", "emission", 1.0, 1e-4);
    let saturation = LimitedJunction::slope("d1", "saturation", 1e-14, 1e-18);
    LimitedJunction::assert_adjoint(&[("d1", "emission", emission), ("d1", "saturation", saturation)], false);
}
