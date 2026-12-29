//! `ddx` of a `let` assigned again, run from source (Part IV §14.2, §11 rule 12): the design is in
//! `tests/structure/assigned_derivative.msl`; each output holds the product of the factors the assignments applied.
#![cfg(unix)]

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::project::ParityProject;
use piperine_parity::source::run::SourceRun;

/// The model file of `tests/structure/`.
const RUN: SourceRun = SourceRun::in_directory("tests/structure");

#[test]
fn a_ddx_of_a_let_assigned_under_a_condition_a_match_and_a_loop_follows_the_arm_taken() {
    // `if v(a) > 0` takes `* 3`; the `match` takes the `true` arm, `* 5`; two nested loops of two apply `* 2` four times; a `break` at the
    // third iteration leaves two `* 2`; a `continue` at the second leaves three; a loop bounded by the param `n = 3` applies three
    let seen = RUN.operating_point("assigned_derivative.msl", "Top", &["o1", "o2", "o3", "o4", "o5", "o6"]);
    for ((name, wanted), actual) in [("y", 3.0), ("z", 5.0), ("w", 16.0), ("b", 4.0), ("c", 8.0), ("d", 8.0)].into_iter().zip(seen) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("assigned derivative", name, Coordinate::OperatingPoint), wanted, actual);
    }
}

#[test]
fn a_break_and_a_continue_decided_in_the_run_give_the_value_and_the_ddx_of_the_iterations_that_ran() {
    // above 0.5 V the `break` at the third iteration leaves two doublings (`v` = 0.7 * 4, `ddx` = 4) and the `continue` at the second
    // leaves three (0.7 * 8, 8); below it nothing is left: four doublings (0.3 * 16, 16) both ways
    let cases = [("RuntimeHigh", 0.7, [2.8, 4.0, 5.6, 8.0]), ("RuntimeLow", 0.3, [4.8, 16.0, 4.8, 16.0])];
    for (top, _volts, wanted) in cases {
        let seen = RUN.operating_point("assigned_derivative.msl", top, &["o1", "o2", "o3", "o4"]);
        for ((name, expected), actual) in ["break value", "break ddx", "continue value", "continue ddx"].into_iter().zip(wanted).zip(seen) {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, name, Coordinate::OperatingPoint), expected, actual);
        }
    }
}

#[test]
fn a_ddx_through_a_chosen_closure_takes_the_tangent_of_what_it_captured() {
    // `k = v(a)^2`: at 0.7 V the call of `y * k` with 2 is `2 v^2` = 0.98, its derivative `4 v` = 2.8; at 0.3 V the call of
    // `y + k` is `2 + v^2` = 2.09, its derivative `2 v` = 0.6
    for (top, wanted) in [("High", [0.98, 2.8]), ("Low", [2.09, 0.6])] {
        let seen = RUN.operating_point("chosen_closure_derivative.msl", top, &["o1", "o2"]);
        for ((name, expected), actual) in ["value", "ddx"].into_iter().zip(wanted).zip(seen) {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, name, Coordinate::OperatingPoint), expected, actual);
        }
    }
}

#[test]
fn a_ddx_through_a_closure_that_captured_a_function_is_the_slope_of_the_function() {
    // `captured_function_derivative.msl`, at y = 0.7 and y = -0.7, the closures written there. `3 y^2` above 0 and `y^2` below: 6 y and
    // 2 y, for a name and for a param; with `2 y^2` added, 10 y and 4 y; `3 y^2` and `2 y^2`, 6 y and 4 y; a captured closure, `2 y^3`
    // and `y^2`, 6 y^2 and 2 y, and `2 y^3` both ways when the choice was made before; second order, 6 and 2. A closure that wraps itself
    // twice: `3 y^4`, 12 y^3; with `2 y^4`, 20 y^3; second order, 36 y^2. A recursion: `9 y^3`, 27 y^2; `3 y^2 + 2 y^2`, 10 y
    let rows = [(4.2, -1.4), (4.2, -1.4), (7.0, -2.8), (4.2, -2.8), (2.94, -1.4), (2.94, 2.94), (6.0, 2.0), (4.116, -4.116), (6.86, -6.86), (17.64, 17.64), (13.23, 13.23), (7.0, -7.0)];
    let names: Vec<String> = (0..rows.len()).map(|at| format!("c.o[{at}]")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let high = RUN.operating_point("captured_function_derivative.msl", "High", &names);
    let low = RUN.operating_point("captured_function_derivative.msl", "Low", &names);
    for ((name, (above, below)), (high, low)) in names.into_iter().zip(rows).zip(high.into_iter().zip(low)) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("captured function at 0.7 V", name, Coordinate::OperatingPoint), above, high);
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("captured function at -0.7 V", name, Coordinate::OperatingPoint), below, low);
    }
}

#[test]
fn a_derivative_calls_the_function_last_given_where_the_code_runs_on() {
    // `assigned_function_derivative.msl` at y = 0.7 and y = -0.7, the functions written there: `2 y^2` and `y^2`, 4 y and 2 y; `3 y^2`
    // and `y^2`, 6 y and 2 y; `2 y`; `3 y`; `2 y^2` and `y^2`
    let names = ["c.o[0]", "c.o[1]", "c.o[2]", "c.o[3]", "c.o[4]"];
    for (top, expected) in [("High", [2.8, 4.2, 2.0, 3.0, 2.8]), ("Low", [-1.4, -1.4, 2.0, 3.0, -1.4])] {
        let seen = RUN.operating_point("assigned_function_derivative.msl", top, &names);
        for ((name, expected), seen) in names.into_iter().zip(expected).zip(seen) {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, name, Coordinate::OperatingPoint), expected, seen);
        }
    }
    let project = ParityProject::new(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/structure/assigned_function_derivative.msl"));
    let Err(refused) = project.compile("RefusedTop") else { panic!("two functions reach the call and it compiles") };
    let codes: Vec<String> = refused.diagnostics.iter().map(|found| found.diagnostic.code.to_string()).collect();
    assert_eq!(codes, ["E0459"]);
}

#[test]
fn a_ddx_of_every_order_goes_through_a_closure_that_wraps_itself_in_the_block() {
    // `self_wrapped_block_derivative.msl` at y = 0.7: `y^4`, so 4 y^3 = 1.372, 12 y^2 = 5.88 and 24 y = 16.8
    let names = ["c.o[0]", "c.o[1]", "c.o[2]"];
    let seen = RUN.operating_point("self_wrapped_block_derivative.msl", "Top", &names);
    for ((name, expected), seen) in names.into_iter().zip([1.372, 5.88, 16.8]).zip(seen) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("a closure that wraps itself, by order", name, Coordinate::OperatingPoint), expected, seen);
    }
}

#[test]
fn a_ddx_through_a_choice_of_captured_functions_is_refused_and_never_zero() {
    // §14.2.3, the refusal of a call: two named functions reach the call and no closure is among them, so there is no tangent to call
    let project = ParityProject::new(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/structure/captured_function_derivative.msl"));
    for top in ["RefusedTop", "RefusedWrappedTop"] {
        let Err(refused) = project.compile(top) else { panic!("{top} compiles") };
        let codes: Vec<String> = refused.diagnostics.iter().map(|found| found.diagnostic.code.to_string()).collect();
        assert_eq!(codes, ["E0459"], "{top}");
    }
}

#[test]
fn a_ddx_in_the_body_of_a_closure_held_as_a_value_takes_the_tangent_of_what_it_captured() {
    // `k = 2 v(a)` at 0.7 V, and every closure is `|x| ddx(k * x, v(a))`, called with 3, where it is `2 * 3` = 6: stored, returned by a
    // function, chosen (the other arm is `ddx(k * k, ..)` = 8 v), assigned, and handed to a function that stores it. The last is called
    // with `v(a)`, which moves too: `d(2 v^2)/dv` = 4 v = 2.8
    let seen = RUN.operating_point("held_closure_derivative.msl", "Top", &["o1", "o2", "o3", "o4", "o5", "o6"]);
    for ((name, wanted), actual) in [("stored", 6.0), ("returned", 6.0), ("chosen", 6.0), ("assigned", 6.0), ("handed on", 6.0), ("moving argument", 2.8)].into_iter().zip(seen) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("held closure derivative", name, Coordinate::OperatingPoint), wanted, actual);
    }
}

#[test]
fn a_ddx_past_an_assignment_whose_right_operand_writes_the_local_follows_the_order_of_evaluation() {
    // 0.7 + 3 * 0.7 = 2.8, whose derivative is 4, over a local, an element and a tuple part; the plain assignment stores 0.7
    let names = ["o[0]", "o[1]", "o[2]", "o[3]", "o[4]", "o[5]", "d[0]", "d[1]", "d[2]", "d[3]", "d[4]", "d[5]"];
    let seen = RUN.operating_point("assigned_derivative.msl", "CompoundTop", &names);
    for ((name, wanted), actual) in names.into_iter().zip([2.8, 2.8, 2.8, 0.7, 2.1, 1.4, 4.0, 4.0, 4.0, 1.0, 3.0, 2.0]).zip(seen) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("CompoundTop", name, Coordinate::OperatingPoint), wanted, actual);
    }
}

#[test]
fn a_compound_assignment_of_an_analog_block_reads_the_place_before_its_right_operand_runs() {
    // `compound_derivative.msl` at 0.7 V, each `let` with its value and its `ddx`: `y + 3 y` is 2.8 and 4; an element so twice is 16 v,
    // 11.2 and 16; `w[i] += { i = 1; 5.0 }` adds to the element 0, 100 * 5.7 + 1 = 571 and 100; `z + 3 v^2` is 2.17 and 1 + 6 v = 5.2;
    // and `x += ddx({ x *= 3.0; x }, v)`, whose own tangent no `ddx` reads, is 0.7 + 3 = 3.7
    let rows = [("o[0]", 2.8), ("d[0]", 4.0), ("o[1]", 11.2), ("d[1]", 16.0), ("o[2]", 571.0), ("d[2]", 100.0), ("o[3]", 2.17), ("d[3]", 5.2), ("o[4]", 3.7)];
    let seen = RUN.operating_point("compound_derivative.msl", "Top", &rows.map(|(name, _)| name));
    for ((name, wanted), actual) in rows.into_iter().zip(seen) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("compound derivative", name, Coordinate::OperatingPoint), wanted, actual);
    }
}

#[test]
fn a_ddx_of_a_higher_order_goes_through_a_closure_a_function_holds() {
    // `closure_orders.msl` at 0.7 V: `x^3 / 2` through a closure called with a constant, whose second derivative is 3 x = 2.1 and whose
    // third is 3; `x^3` through one called with `x`, and through `Option::map`, whose second is 6 x = 4.2
    let rows = [("held", 2.1), ("third", 3.0), ("moving", 4.2), ("mapped", 4.2)];
    let seen = RUN.operating_point("closure_orders.msl", "Top", &rows.map(|(name, _)| name));
    for ((name, wanted), actual) in rows.into_iter().zip(seen) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("closure orders", name, Coordinate::OperatingPoint), wanted, actual);
    }
}
