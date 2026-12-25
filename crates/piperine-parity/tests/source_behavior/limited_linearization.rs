//! The linearization of an operating point whose junction is limited: `.tf`, `.pz` and `.sens` take it at the solution, and
//! not at the seed the limit starts a new solve from. Each is held to the slope of the operating points themselves.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::bench::Bench;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::host::HostRun;
use piperine_solver::prelude::{AnalogVariable, AnalysisContext, PoleZeroOptions, TransferFunctionAnalysisOptions};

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
        Bench::load_file(self.bench, self.path())
    }

    /// The source of the bench.
    fn path(&self) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixes/{}.msl", self.bench))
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

    /// `d v(k)` by each of `params`, paths under the top `top`, as a `sens` run of a session gives it at the tolerances of [`Self::context`].
    fn sensitivities(&self, top: &str, params: &[&str]) -> Vec<f64> {
        let table = HostRun::of(&self.path(), self.bench, "sens")
            .keys(|keys| {
                keys.top = Some(top.into());
                keys.with_respect_to = params.iter().map(|param| param.to_string()).collect();
                keys.print = vec!["k".into()];
                keys.reltol = Some(Self::context().tolerances.reltol);
                keys.vntol = Some(Self::context().tolerances.vntol);
            })
            .table();
        params.iter().map(|param| HostRun::real(&HostRun::row(&table, &format!("{top}.{param}"))[1])).collect()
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
fn the_sensitivity_of_a_limited_junction_is_the_slope_of_its_operating_points() {
    let junction = LimitedJunction::DIODE;
    LimitedJunction::assert("d v(k) / d r", junction.slope("r1", "r", 1e3, 1.0), junction.sensitivities("LimitedJunctionBench", &["r1.r"])[0]);
}

#[test]
fn a_param_differenced_first_leaves_the_next_one_at_the_solution() {
    // `emission` reaches the current through the limit alone; `saturation` has a declared partial, which reads the limited
    // exponent: a difference over the one leaves the limit at the moved param
    let junction = LimitedJunction::EMISSION;
    let found = junction.sensitivities("LimitedJunctionBench", &["d1.emission", "d1.saturation"]);
    for ((param, value, step), found) in [("emission", 1.0, 1e-4), ("saturation", 1e-14, 1e-18)].into_iter().zip(found) {
        LimitedJunction::assert(&format!("d v(k) / d {param}"), junction.slope("d1", param, value, step), found);
    }
}
