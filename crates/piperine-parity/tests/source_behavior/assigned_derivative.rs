//! `ddx` of a `let` assigned again, run from source (Part IV §14.2, §11 rule 12): the design is in
//! `tests/structure/assigned_derivative.msl`; each output holds the product of the factors the assignments applied.
#![cfg(unix)]

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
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
fn a_ddx_past_an_assignment_whose_right_operand_writes_the_local_follows_the_order_of_evaluation() {
    // 0.7 + 3 * 0.7 = 2.8, whose derivative is 4, over a local, an element and a tuple part; the plain assignment stores 0.7
    let names = ["o[0]", "o[1]", "o[2]", "o[3]", "d[0]", "d[1]", "d[2]", "d[3]"];
    let seen = RUN.operating_point("assigned_derivative.msl", "CompoundTop", &names);
    for ((name, wanted), actual) in names.into_iter().zip([2.8, 2.8, 2.8, 0.7, 4.0, 4.0, 4.0, 1.0]).zip(seen) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("CompoundTop", name, Coordinate::OperatingPoint), wanted, actual);
    }
}
