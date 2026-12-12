//! A `match` that binds the payload of an enum variant and computes with it, run from source (§1.6, §13 rule 4): the design is in
//! `tests/structure/enum_payload.msl`. The arm `t + v(a)` in a `delay` value input gives its value at two operating points.
#![cfg(unix)]

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::source::run::SourceRun;

/// The model file of `tests/structure/`.
const RUN: SourceRun = SourceRun::in_directory("tests/structure");

#[test]
fn a_delay_value_input_that_adds_to_an_enum_payload_gives_the_sum() {
    // `mode` is `After(2.0)`: `q` is `2.0 + v(a)` delayed, 2.7 V at 0.7 V and 2.3 V at 0.3 V at the operating point
    for (top, wanted) in [("DelayHigh", 2.7), ("DelayLow", 2.3)] {
        let seen = RUN.operating_point("enum_payload.msl", top, &["q"]);
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "delayed payload", Coordinate::OperatingPoint), wanted, seen[0]);
    }
}
