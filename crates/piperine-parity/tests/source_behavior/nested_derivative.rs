//! A `ddt` of a `ddt` run from MSL source (Part IV §14.5.1: the argument of `ddt` is any `f64` expression): inline, summed
//! over a `for` of constant trip count, under and around `ddx`, and on a still node, each against the closed form
//! `d²x/dt²` of its argument, and `RampBench` and `ParabolaBench` against ngspice-47's cascade of two ideal
//! differentiators. The twin is `tests/structure/nested_derivative.msl`, the deck `tests/structure/nested_derivative.cir`;
//! the tolerance is the existing `TRAN_VOLTAGE`, never a new one.
//!
//! The operating point holds every derivative at 0 (§16.2), so the first step reads the start of the motion: on the ramp
//! the inner rate steps from 0 to its moving value and the outer one reads that step, on the parabola the first stage is
//! first order. That step is the integrator's and no value of the closed form; every point after it is compared.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_parity::project::ParityProject;
use piperine_parity::waveform::Waveform;
use piperine_solver::prelude::NodeIdentifier;

/// The twin `tests/structure/nested_derivative.msl` and its deck.
struct NestedDerivative;

impl NestedDerivative {
    /// The end of every transient, the deck's.
    const STOP: f64 = 1e-3;
    /// The step cap of every transient, the deck's.
    const STEP: f64 = 10e-6;
    /// The name the deck's run is reported under.
    const FIXTURE: &'static str = "nested_derivative";

    /// The file `name` under `tests/structure/`.
    fn path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/structure").join(name)
    }

    /// `(time, v(o))` at every accepted point of the transient of `top`, the operating point first.
    fn output(top: &str) -> Vec<(f64, f64)> {
        let built = BuiltDesign::of(&ParityProject::new(&Self::path("nested_derivative.msl")), top);
        let o = NodeIdentifier::Anonymous(built.ir.node_at(&format!("{top}.o")).expect("the node o").id().index());
        let (_, result) = built.run_with(Self::STOP, Self::STEP);
        result.iter().map(|point| (point.time(), point.get_node(&o).expect("v(o)"))).collect()
    }

    /// Asserts that every point of `top` after the first step is `wanted` volts, and returns the points.
    fn holds(top: &str, wanted: f64) -> Vec<(f64, f64)> {
        let points = Self::output(top);
        assert!(points.len() > 10, "{top}: the transient takes steps: {points:?}");
        for (time, value) in points.iter().skip(2) {
            ToleranceContract::TRAN_VOLTAGE.assert(&Point::new(top, "v(o)", Coordinate::Time(*time)), wanted, *value);
        }
        points
    }

    /// `(time, value)` of the deck's export `name`, with the ngspice version line.
    fn reference(name: &str) -> (Vec<(f64, f64)>, String) {
        let reference = Ngspice::from_environment().run_file(Self::FIXTURE, &Self::path("nested_derivative.cir"));
        let NgspiceReference::Golden(golden) = &reference else { panic!("ngspice is required for this comparison, it is not skipped") };
        let export = format!("{}_{name}", Self::FIXTURE);
        (golden.real(&export), golden.version().to_string())
    }

    /// Asserts that `top` follows the deck's export `name` at every exported time from the end of the twin's second step
    /// on, where the twin's first step, the start of the motion, no longer enters the interpolation (ngspice's own start
    /// of the motion is over within its first 0.2 µs).
    fn follows_ngspice(top: &str, name: &str) {
        let points = Self::output(top);
        let twin = Waveform::new(points.iter().map(|point| point.0).collect(), points.iter().map(|point| point.1).collect());
        let (rows, version) = Self::reference(name);
        let settled = points[2].0;
        let compared: Vec<(f64, f64)> = rows.into_iter().filter(|(time, _)| *time >= settled).collect();
        assert!(compared.len() > 50, "{name}: the deck exports the run: {compared:?}");
        for (time, wanted) in compared {
            let actual = twin.at(time).unwrap_or_else(|| panic!("the time {time:e} s lies outside the twin's result"));
            ToleranceContract::TRAN_VOLTAGE.assert(&Point::new(name, "v(o)", Coordinate::Time(time)).with_ngspice(&version), wanted, actual);
        }
    }
}

#[test]
fn a_derivative_of_a_derivative_is_the_second_derivative_of_its_argument() {
    // §14.5.1: `ddt(ddt(1µ·v(a)²))` on `v(a) = 1 + 1000·t` is 1µ·2·1000² = 2 V; `ddt(ddt(1µ·v(a)))` on `v(a) = 1 + 1e6·t²`
    // is 1µ·2e6 = 2 V; on a node held at 1 V it is 0.
    NestedDerivative::holds("RampBench", 2.0);
    NestedDerivative::holds("ParabolaBench", 2.0);
    NestedDerivative::holds("StillBench", 0.0);
}

#[test]
fn a_derivative_of_a_derivative_follows_ngspice() {
    // the cascade of two ideal differentiators of the deck gives 2 V on both drives once the motion has started; the twin
    // follows it at every exported time after its first step, to 1 ms.
    NestedDerivative::follows_ngspice("RampBench", "square");
    NestedDerivative::follows_ngspice("ParabolaBench", "line");
}

#[test]
fn a_derivative_of_a_derivative_in_an_unrolled_loop_is_the_sum_written_out() {
    // §11 rule 12: the `for` over `0..2` of `ddt(ddt(1µ·v(a)²·(j + 1)))` is unrolled, one pair of sites per iteration: on the
    // ramp it is 2 + 4 = 6 V, and the two terms written out take the same steps to the same values (the loop adds to
    // `0.0` first, so the sums may part in the last bits).
    let summed = NestedDerivative::holds("SummedBench", 6.0);
    let written = NestedDerivative::holds("WrittenBench", 6.0);
    let times = |points: &[(f64, f64)]| points.iter().map(|point| point.0).collect::<Vec<f64>>();
    assert_eq!(times(&summed), times(&written), "the unrolled loop takes the steps of the sum written out");
    for ((time, looped), (_, inline)) in summed.iter().zip(&written) {
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("SummedBench", "v(o)", Coordinate::Time(*time)), *inline, *looped);
    }
}

#[test]
fn ddx_reads_a_derivative_of_a_derivative_as_a_leaf_and_differentiates_under_one() {
    // §14.2.3: the result of an instance is a constant leaf, so `ddx(ddt(ddt(1µ·v(a)²))·v(a), v(a))` is the second
    // derivative itself, 2 V on the ramp; `ddt(ddt(ddx(1µ·v(a)², v(a))))` is d²(2µ·v(a))/dt² = 2µ·2e6 = 4 V on the parabola.
    NestedDerivative::holds("PartialBench", 2.0);
    NestedDerivative::holds("OfPartialBench", 4.0);
}
