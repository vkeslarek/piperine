//! An array param bound from the placer's params and from a body `let`, run from source (Part III §8.1.19): the
//! designs are in `tests/structure/bound_params.msl`; each node settles at the closed form of the conductance the array holds.
#![cfg(unix)]

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::source::run::SourceRun;

/// The model file of `tests/structure/`.
const RUN: SourceRun = SourceRun::in_directory("tests/structure");

#[test]
fn sm04_ac1_a_placement_that_binds_an_array_param_from_params_and_from_a_let_runs() {
    // `den[1]` is `2 * 3 = 6` S from the params and `2 * 4 = 8` S from the body `let`; one ampere into either settles at its inverse
    for (top, siemens) in [("FromParams", 6.0), ("FromLet", 8.0)] {
        let seen = RUN.operating_point("bound_params.msl", top, &["a"]);
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 1.0 / siemens, seen[0]);
    }
}
