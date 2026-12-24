//! Exits under a condition that reads a potential, in loops that are not unrolled, run from source (Part IV §14.2, §11 rule 12):
//! the design is in `tests/structure/loop_exits.msl`. What follows a `break`, a `continue`, a `while` that breaks or an early
//! `return` depends on the exit's condition, so its term is evaluated at the iterate, never as an affine sum taken at 0 V: the
//! value, its `ddx` and its `sens` are those of the iterations that ran, at two operating points.
#![cfg(unix)]

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::source::run::SourceRun;
use piperine_solver::prelude::{AnalogVariable, AnalysisContext, NodeIdentifier, SensitivityAnalysisOptions};

/// The model file of `tests/structure/`.
const RUN: SourceRun = SourceRun::in_directory("tests/structure");

/// The outputs of `Values`, each a form of exit.
const VALUES: [&str; 5] = ["o1", "o2", "o3", "o4", "o5"];

/// The two operating points: the top, and per output of `Values` its value (the `ddx` of `Slopes` is the slope).
const POINTS: [(&str, [f64; 5], [f64; 5]); 2] = [("ExitsHigh", [2.8, 2.8, 2.8, 2.8, 1.4], [4.0, 4.0, 4.0, 4.0, 2.0]), ("ExitsLow", [4.8, 4.8, 4.8, 4.8, 1.2], [16.0, 16.0, 16.0, 16.0, 4.0])];

/// The derivative of each output of `top` with respect to its source's `dc`, by `sens`.
struct ExitSensitivity;

impl ExitSensitivity {
    /// `d v(<top>.<name>) / d <top>.s.dc` for each name.
    fn of(top: &str, names: &[&str]) -> Vec<f64> {
        let mut running = RUN.project("loop_exits.msl").compile(top).unwrap_or_else(|r| panic!("{r}"));
        let outputs: Vec<_> = names
            .iter()
            .map(|name| {
                let node = running.ir.node_at(&format!("{top}.{name}")).unwrap_or_else(|| panic!("node {name}"));
                let variable = AnalogVariable::Node(NodeIdentifier::Anonymous(node.id().index()));
                running.circuit.nets().into_iter().find(|net| net.analog_variable().is_some_and(|v| **v == variable)).unwrap_or_else(|| panic!("a net for v({name})"))
            })
            .collect();
        let labels: Vec<String> = outputs.iter().map(|net| net.label().to_string()).collect();
        let source = format!("{top}.s");
        let options = SensitivityAnalysisOptions::new(outputs, vec![(source.clone(), "dc".to_string())]);
        let result = running.circuit.sensitivity(options, AnalysisContext::default()).and_then(|solver| solver.solve()).unwrap_or_else(|error| panic!("the sensitivity does not solve: {error}"));
        labels.iter().map(|label| result.get(label, &source, "dc").unwrap_or_else(|| panic!("d {label} / d dc"))).collect()
    }
}

/// The benches of `tests/structure/exit_tests.msl`: the loop's value at `o` and its `ddx` at `s`.
struct ExitTests;

impl ExitTests {
    /// The value `bench` gives.
    fn assert_value(bench: &str, value: f64) {
        let [actual] = RUN.operating_point("exit_tests.msl", bench, &["o"])[..] else { panic!("{bench}: one output") };
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(bench, "v(o)", Coordinate::OperatingPoint), value, actual);
    }

    /// The value `bench` gives and its slope.
    fn assert_value_and_slope(bench: &str, value: f64, slope: f64) {
        let seen = RUN.operating_point("exit_tests.msl", bench, &["o", "s"]);
        for ((name, wanted), actual) in [("v(o)", value), ("v(s)", slope)].into_iter().zip(seen) {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(bench, name, Coordinate::OperatingPoint), wanted, actual);
        }
    }
}

#[test]
fn a_break_a_continue_a_while_and_a_return_under_a_potential_give_the_value_of_the_iterations_that_ran() {
    // at 0.7 V `v(a) * k > 1` from k = 2 on: two doublings (2.8), two currents of 0.7 A into 1 Ω (1.4); at 0.3 V never: four
    // doublings (4.8), four currents of 0.3 A (1.2); an affine sum taken at 0 V would give 11.2 and 2.8 at 0.7 V
    for (top, values, _) in POINTS {
        let seen = RUN.operating_point("loop_exits.msl", top, &VALUES);
        for ((name, wanted), actual) in ["break", "continue", "while", "return", "contribution after a break"].into_iter().zip(values).zip(seen) {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, name, Coordinate::OperatingPoint), wanted, actual);
        }
    }
}

#[test]
fn the_ddx_and_the_sens_of_a_value_after_a_conditional_exit_are_the_slope_of_the_iterations_that_ran() {
    // `ddx` against `v(a)` (the loop it reads is unrolled) and `sens` against the source's `dc` (the loop is not): 4 at 0.7 V,
    // 16 at 0.3 V, and the summed currents 2 and 4
    for (top, _, slopes) in POINTS {
        let ddx = RUN.operating_point("loop_exits.msl", top, &["s1", "s2", "s4"]);
        for ((name, wanted), actual) in ["ddx after a break", "ddx after a continue", "ddx after a return"].into_iter().zip([slopes[0], slopes[1], slopes[3]]).zip(ddx) {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, name, Coordinate::OperatingPoint), wanted, actual);
        }
        let sens = ExitSensitivity::of(top, &VALUES);
        for ((name, wanted), actual) in ["sens after a break", "sens after a continue", "sens after a while", "sens after a return", "sens of the contribution after a break"].into_iter().zip(slopes).zip(sens) {
            ToleranceContract::SENSITIVITY.assert(&Point::new(top, name, Coordinate::OperatingPoint), wanted, actual);
        }
    }
}

#[test]
fn the_ddx_through_a_fn_that_ends_in_a_loop_left_by_a_return_compiles_and_is_its_slope() {
    // SM-05 AC 1 (spice-models SC5, the surface-potential solves of HiSIM): `newton_root` ends in a `loop` left only by a
    // `return`; its tangent function compiles (`rustc` refused the `let` of its pair, typed as never returning) and gives the
    // closed form: sqrt 4 = 2 and 1 / (2 sqrt 4) = 0.25 at 4 V
    let seen = RUN.operating_point("loop_exits.msl", "LoopReturn", &["o", "s"]);
    for ((name, wanted), actual) in ["newton_root", "ddx of newton_root"].into_iter().zip([2.0, 0.25]).zip(seen) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("LoopReturn", name, Coordinate::OperatingPoint), wanted, actual);
    }
}

#[test]
fn an_exit_that_ends_the_body_of_an_unrolled_loop_leaves_the_later_iterations() {
    // by hand at `v(x)` = 1.3: 2.6 then 1.6 and out; 2.3 and out; 1.17 and out; every iteration continues (1.3); 2.3 in a
    // `match` arm and in a nested block. At 0.5 V one current of 1 A. Each in an unrolled loop (`U`), a compiled one (`C`) and in a `fn` (`F`)
    for (bench, wanted) in [
        ("DoubledThenBreakUBench", 1.6),
        ("DoubledThenBreakCBench", 1.6),
        ("DoubledThenBreakFBench", 1.6),
        ("BreakAtTheEndUBench", 2.3),
        ("BreakAtTheEndCBench", 2.3),
        ("BreakAtTheEndFBench", 2.3),
        ("ScaledBreakAtTheEndUBench", 1.17),
        ("ScaledBreakAtTheEndCBench", 1.17),
        ("ScaledBreakAtTheEndFBench", 1.17),
        ("ContinueBeforeTheTailUBench", 1.3),
        ("ContinueBeforeTheTailCBench", 1.3),
        ("ContinueBeforeTheTailFBench", 1.3),
        ("MatchArmAtTheEndUBench", 2.3),
        ("MatchArmAtTheEndCBench", 2.3),
        ("MatchArmAtTheEndFBench", 2.3),
        ("NestedBlockAtTheEndUBench", 2.3),
        ("NestedBlockAtTheEndCBench", 2.3),
        ("NestedBlockAtTheEndFBench", 2.3),
        ("OneCurrentBench", 1.0),
    ] {
        let [actual] = RUN.operating_point("tail_exits.msl", bench, &["o"])[..] else { panic!("{bench}: one output") };
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(bench, "v(o)", Coordinate::OperatingPoint), wanted, actual);
    }
}

#[test]
fn an_exit_whose_test_cannot_be_read_again_leaves_the_loop_where_it_stands() {
    // by hand from `v(x)` = 1.3, the value and its slope: three iterations that `continue`; 2.3, where the doubled value passes 4;
    // 2.8 past 2; 3.3 past 3, doubled; 3.3; 3.3 then twice 100; doubled by each outer iteration. Each in an unrolled loop (`U`),
    // a compiled one (`C`, no slope) and in a `fn` (`F`)
    for (form, value, slope) in [
        ("ContinueThenBreak", 4.3, 1.0),
        ("LetOfTheBody", 2.3, 1.0),
        ("ComputedMatch", 2.8, 1.0),
        ("TwoExits", 6.6, 2.0),
        ("AssignedBreak", 3.3, 1.0),
        ("AssignedContinue", 203.3, 1.0),
        ("NestedLoops", 5.2, 4.0),
    ] {
        ExitTests::assert_value(&format!("{form}CBench"), value);
        for compiled_as in ["U", "F"] {
            ExitTests::assert_value_and_slope(&format!("{form}{compiled_as}Bench"), value, slope);
        }
    }
    // 1.8, 2.3, 2.7 and out of the inner loop, 3.1 and out of it, then twice that; 3.25 past 3, five halves of `v(x)`; one current per iteration
    ExitTests::assert_value_and_slope("ReturnOfTwoLoopsFBench", 6.2, 2.0);
    ExitTests::assert_value_and_slope("BreakAtTheHeadUBench", 3.25, 2.5);
    ExitTests::assert_value("ContinuedCurrentsBench", 3.0);
}

#[test]
fn an_exit_under_an_if_let_or_in_a_let_else_is_decided_in_the_run() {
    // by hand at `v(x)` = 1.3: 1 A and out, three times 1.1 A; 1 A and out, three times 1 + 1.3 A; 1.3 + 3, slope 1
    ExitTests::assert_value_and_slope("ExitUnderIfLetBench", 1.0, 3.3);
    ExitTests::assert_value_and_slope("ExitInLetElseBench", 1.0, 6.9);
    ExitTests::assert_value_and_slope("ValueAfterIfLetUBench", 4.3, 1.0);
}
