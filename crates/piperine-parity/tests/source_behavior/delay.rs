//! `delay` run from MSL source (Part IV §14.6): each
//! module is written in `tests/operators/delay.msl`, elaborated by the front end, compiled
//! and run on the solver. Every expected value is written from the criterion
//! it cites: the input is a ramp, so its value `td` ago is a closed form.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext, NodeIdentifier};

use piperine_parity::mixed_design::BuiltDesign;

/// The project of `tests/operators/delay.msl`, and the runs the tests make of it.
struct Delayed;

impl Delayed {
    fn project() -> ParityProject {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/operators/delay.msl");
        ParityProject::new(&path)
    }

    /// The node `<top>.<name>`.
    fn node(ir: &piperine_ir::Ir, top: &str, name: &str) -> NodeIdentifier {
        NodeIdentifier::Anonymous(ir.node_at(&format!("{top}.{name}")).expect("a node").id().index())
    }

    /// `(frequency, v(o))` of the AC sweep of `top` over `frequencies` (a point each, in hertz), as `(re, im)`.
    fn sweep(top: &str, frequencies: &[f64]) -> Vec<(f64, (f64, f64))> {
        let mut running = Self::project().compile(top).unwrap_or_else(|r| panic!("{r}"));
        let o = Self::node(&running.ir, top, "o");
        let mut ac = running.circuit.ac(AnalysisContext::default()).expect("ac");
        let mut rows = Vec::new();
        for frequency in frequencies {
            let options = AcSweepAnalysisOptions { start_frequency: *frequency, stop_frequency: *frequency, steps: 1, logarithmic: true };
            let solved = ac.solve_sweep(options).unwrap_or_else(|e| panic!("the sweep does not solve: {e}"));
            let step = solved.iter().next().expect("a point");
            let value = step.get_node(&o).expect("v(o)");
            rows.push((*frequency, (value.re, value.im)));
        }
        rows
    }

    /// `(time, v(o))` of every accepted point of the transient of `top` to `stop`, steps of at most `step`.
    fn output(top: &str, stop: f64, step: f64) -> Vec<(f64, f64)> {
        let built = BuiltDesign::of(&Self::project(), top);
        let o = Self::node(&built.ir, top, "o");
        let (_, result) = built.run_with(stop, step);
        result.iter().map(|point| (point.time(), point.get_node(&o).expect("v(o)"))).collect()
    }
}

#[test]
fn before_delay_the_delay_reads_the_operating_point() {
    // AO-02 AC 2: `delay(x, 1 ms)` of `x = 1 + 1000 t` is the operating point's 1 V until 1 ms, then
    // `x` as it was 1 ms ago, `1 + 1000 (t - 1 ms)`: 1.5 V at 1.5 ms.
    let points = Delayed::output("ConstantDelayBench", 2e-3, 20e-6);
    assert!(points.len() > 20, "the transient takes steps");
    for (t, v) in points {
        let wanted = if t <= 1e-3 { 1.0 } else { 1.0 + 1000.0 * (t - 1e-3) };
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("delay 1 ms", "v(o)", Coordinate::Time(t)), wanted, v);
    }
}

#[test]
fn a_let_reading_a_limit_is_a_delay_input() {
    // AO-02 AC 2 (design mechanism 2): a `let` that reads a `limit` and is the input of a `delay` is read
    // at a solution, where the limited iterate is the unlimited one: the delay gives what the plain input
    // gives, the operating point's 1 V until 1 ms, `1 + 1000 (t - 1 ms)` after.
    let points = Delayed::output("LimitedDelayBench", 2e-3, 20e-6);
    assert!(points.len() > 20, "the transient takes steps");
    for (t, v) in points {
        let wanted = if t <= 1e-3 { 1.0 } else { 1.0 + 1000.0 * (t - 1e-3) };
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("delay of a limit", "v(o)", Coordinate::Time(t)), wanted, v);
    }
}

#[test]
fn an_operating_point_and_a_zero_delay_give_the_input() {
    // AO-02 AC 3: in an equilibrium solve `delay(x, td)` is `x`: 1 V at the operating point of the
    // 1 ms bench; and `td = 0` gives `x` in every solve: `1 + 1000 t` along the transient.
    let mut running = Delayed::project().compile("ConstantDelayBench").unwrap_or_else(|r| panic!("{r}"));
    let o = Delayed::node(&running.ir, "ConstantDelayBench", "o");
    let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("delay op", "v(o)", Coordinate::OperatingPoint), 1.0, solved.get_node(&o).expect("v(o)"));
    for (t, v) in Delayed::output("ZeroDelayBench", 1e-3, 20e-6) {
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("delay 0", "v(o)", Coordinate::Time(t)), 1.0 + 1000.0 * t, v);
    }
}

#[test]
fn a_varying_delay_reads_back_delay_and_max_while_delay_exceeds_it() {
    // AO-02 AC 4: a potential `1000 t` delayed by `0.5 t`, at most 0.1 ms: until 0.2 ms `td = 0.5 t` reads `x` as it was `0.5 t`
    // ago, `500 t`; from there `td` exceeds `max` and reads `max` ago, `1000 (t - 0.1 ms)`. At
    // exactly `td = max` (0.2 ms) both give 0.1 V.
    let points = Delayed::output("VaryingDelayBench", 0.6e-3, 5e-6);
    assert!(points.len() > 20, "the transient takes steps");
    for (t, v) in points {
        let wanted = if t <= 0.2e-3 { 500.0 * t } else { 1000.0 * (t - 0.1e-3) };
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("delay varying", "v(o)", Coordinate::Time(t)), wanted, v);
    }
}

#[test]
fn a_negative_delay_or_a_non_positive_max_fails_with_e0453() {
    // AO-02 AC 6: a negative `td`, or a `max` that is not positive, fails the run with `E0453`
    // naming the instance.
    for top in ["NegativeDelayBench", "NonPositiveMaxBench"] {
        let mut running = Delayed::project().compile(top).unwrap_or_else(|r| panic!("{r}"));
        let error = match running.circuit.dc(AnalysisContext::default()) {
            Err(error) => error.to_string(),
            Ok(mut dc) => dc.solve().expect_err(top).to_string(),
        };
        assert!(error.contains("E0453"), "{top}: {error}");
        assert!(error.contains(top), "{top} names the instance: {error}");
    }
}

#[test]
fn a_delayed_stimulus_is_the_phasor_turned_by_the_delay() {
    // AO-02 AC 1 (§14.3.1, §11.1.5): a signal that holds `ac_stim(2, 0.5)`, delayed by 1 us, is `2 exp(j (0.5 - 2 pi f td))` in the sweep,
    // closed form at each frequency; a stimulus the delay dropped would give 0, one it did not turn the phasor of
    // `2 exp(0.5 j)` at every frequency.
    for (frequency, (re, im)) in Delayed::sweep("DelayedStimulusBench", &[1e3, 1e5, 1e6]) {
        let phase = 0.5 - std::f64::consts::TAU * frequency * 1e-6;
        let at = |quantity: &'static str| Point::new("delayed ac_stim", quantity, Coordinate::Frequency(frequency));
        ToleranceContract::AC_MAGNITUDE.assert(&at("re v(o)"), 2.0 * phase.cos(), re);
        ToleranceContract::AC_MAGNITUDE.assert(&at("im v(o)"), 2.0 * phase.sin(), im);
    }
}

#[test]
fn a_ddx_reads_a_delay_by_zero_as_its_operand_and_a_longer_one_as_a_constant() {
    // §14.2.3: with `F = 1 + 1000 t`, `d(delay(F, 0) F)/dF` is `2 F`; with a delay of 1 ms it is the delayed value, `1 + 1000 (t - 1 ms)`
    for (t, v) in Delayed::output("ZeroDelayDdxBench", 1e-3, 20e-6) {
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("ddx of a delay by 0", "v(o)", Coordinate::Time(t)), 2.0 * (1.0 + 1000.0 * t), v);
    }
    let points = Delayed::output("LateDelayDdxBench", 2e-3, 20e-6);
    assert!(points.iter().any(|(t, _)| *t < 1e-3) && points.iter().any(|(t, _)| *t > 1e-3), "both delays are met");
    for (t, v) in points {
        let wanted = if t < 1e-3 { 2.0 * (1.0 + 1000.0 * t) } else { 1.0 + 1000.0 * (t - 1e-3) };
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("ddx of a late delay", "v(o)", Coordinate::Time(t)), wanted, v);
    }
}

#[test]
fn a_block_a_closure_or_an_option_binding_in_a_delay_input_gives_what_the_inline_form_gives() {
    // §14.6.1: the input is any `f64` expression. The ramp is `F = 1 + 1000 t`; a block with a `let`, a closure bound by a `let` and an
    // `Option` bound by a `match` each make the input `3 F`, `2 F` and `2 F`, so the delay is the operating point's multiple of
    // `F(0) = 1` until 1 ms, then the multiple of `F` as it was 1 ms ago.
    for (top, factor) in [("BlockLetDelayBench", 3.0), ("ClosureDelayBench", 2.0), ("OptionDelayBench", 2.0)] {
        let points = Delayed::output(top, 2e-3, 20e-6);
        assert!(points.len() > 20, "{top}: the transient takes steps");
        for (t, v) in points {
            let wanted = factor * if t <= 1e-3 { 1.0 } else { 1.0 + 1000.0 * (t - 1e-3) };
            ToleranceContract::TRAN_VOLTAGE.assert(&Point::new(top, "v(o)", Coordinate::Time(t)), wanted, v);
        }
    }
}

#[test]
fn an_option_comparison_an_array_sum_or_an_option_map_in_a_delay_input_gives_what_the_inline_form_gives() {
    // §14.6.1: the input is any `f64` expression, however many locals it binds. The ramp is `F = 1 + 1000 t`; `Some(F) == None` makes the
    // input `F`, `[F, 2].iter().sum()` makes `F + 2`, `Some(F).map(|y| 2 y)` makes `2 F`, and the three together under a `ddx` of the
    // delayed value (held constant) make `4 F + 2`: the operating point's value until 1 ms, then the value as it was 1 ms ago.
    for (top, factor, offset) in [("OptionComparedDelayBench", 1.0, 0.0), ("ArraySumDelayBench", 1.0, 2.0), ("OptionMapDelayBench", 2.0, 0.0), ("MixedDelayDdxBench", 4.0, 2.0)] {
        let points = Delayed::output(top, 2e-3, 20e-6);
        assert!(points.len() > 20, "{top}: the transient takes steps");
        for (t, v) in points {
            let wanted = factor * if t <= 1e-3 { 1.0 } else { 1.0 + 1000.0 * (t - 1e-3) } + offset;
            ToleranceContract::TRAN_VOLTAGE.assert(&Point::new(top, "v(o)", Coordinate::Time(t)), wanted, v);
        }
    }
}
