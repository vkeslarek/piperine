//! An element of a local array assigned in a `fn`, run from source (Part I §1.5.12): the design is in
//! `tests/structure/element_assignment.msl`; the value the compiled design holds is the closed form.
#![cfg(unix)]

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::source::run::SourceRun;

/// The model file of `tests/structure/`.
const RUN: SourceRun = SourceRun::in_directory("tests/structure");

#[test]
fn sm12_ac2_out_k_x_written_in_a_fn_gives_the_element_values_when_run() {
    // `fill(2.0)`: the elements are `[2, 4, 2, 2]`, so `out[0] + out[3] + out[1]` is 8
    let seen = RUN.operating_point("element_assignment.msl", "Top", &["o"]);
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("fill", "v(o)", Coordinate::OperatingPoint), 8.0, seen[0]);
}
