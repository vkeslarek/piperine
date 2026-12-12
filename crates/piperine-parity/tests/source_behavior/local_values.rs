//! Locals read by `ddx` and flows read by value, run from source (Part IV §11 rule 1, §14.2.3): the design is in
//! `tests/operators/local_values.msl`; each bench reads `v(o)` at its operating point with `v(a)` = 0.7, and each expected value
//! is the closed form written beside it.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::{AnalysisContext, NodeIdentifier};

/// The project of `tests/operators/local_values.msl`.
struct LocalValues;

impl LocalValues {
    /// The project of the model file.
    fn project() -> ParityProject {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/operators/local_values.msl");
        ParityProject::new(&path)
    }

    /// `v(o)` of the bench `top` at its operating point.
    fn output(top: &str) -> f64 {
        let mut running = Self::project().compile(top).unwrap_or_else(|report| panic!("{report}"));
        let o = NodeIdentifier::Anonymous(running.ir.node_at(&format!("{top}.o")).expect("node o").id().index());
        let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
        solved.get_node(&o).expect("v(o)")
    }

    /// Checks each bench of `cases` against its closed form.
    fn assert_all(cases: &[(&str, f64)]) {
        for (top, wanted) in cases {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(o)", Coordinate::OperatingPoint), *wanted, Self::output(top));
        }
    }
}

#[test]
fn a_flow_with_no_potential_contribution_reads_the_sum_wherever_the_read_stands() {
    // F1 `x = 1; v(o) +> i(a); x = 5; i(a) +> x` is 5 (a local read by a contribution that stands after the read); F2 a read, then 2 under a
    // true `if`, then 3: 5; F20 `s = s + i(a)` and an add of 1 in a loop of three: each read is the whole sum, 3, and `s` adds it
    // three times: 9; F8 `let y = 2 i(a)` then the add of 3: 6; F9 a closure over `k = i(a)`, then 3: `2 * 3` = 6;
    // F10 `sq(i(a))` before the add of 3: 9
    LocalValues::assert_all(&[("Bench1", 5.0), ("Bench2", 5.0), ("Bench20", 9.0), ("Bench8", 6.0), ("Bench9", 6.0), ("Bench10", 9.0)]);
}

#[test]
fn ddx_against_a_flow_leaf_reads_the_sum_for_the_value() {
    // F7 `ddx(i * i, i)` with `i(a) +> 2 v(a)` is `2 i` = 2.8; F11 `ddx(i * y, v)` with `y = v * v` and `i +> y` is `y` = 0.49 plus
    // `i * 2 v` = 0.49 * 1.4 = 0.686; F19 `i + ddx(i * v, v)` with `i +> ddt(v) + 3` is 3 + 3 = 6 at the operating point
    LocalValues::assert_all(&[("Bench7", 2.8), ("Bench11", 0.686), ("Bench19", 6.0)]);
}

#[test]
fn ddx_follows_a_let_a_conditional_a_function_and_a_remainder() {
    // F12 `m = 3 m` is 3; F13 `m = m * m` under a true `if` is 1.4; F16 `clip` taken at 0.7 is `3 v^2` = 1.47
    LocalValues::assert_all(&[("Bench12", 3.0), ("Bench13", 1.4), ("Bench16", 1.47)]);
}

#[test]
fn ddx_of_a_last_accepted_product_moves_with_the_other_factor_only() {
    // F17 `ddx(last_accepted(v).unwrap_or(2) * v, v)` at the operating point, where `last_accepted` is `None`: the read is the
    // default 2 and has the tangent 0, so the derivative is 2 (§14.15.4)
    LocalValues::assert_all(&[("Bench17", 2.0)]);
}

#[test]
fn ddx_reads_the_locals_a_let_read_as_they_stand_at_the_let() {
    // F26 `m = v; d = ddx(m * m, v); m = m * 10; ddx(d, v)` is `ddx(2 m)` = 2 (not 200); F27 `d = m * m` read after `m = 10 m` is
    // `ddx(m * m)` = 2 * 0.7 = 1.4 (not 140); F28 the value `d * m` = 1.4 * 7 = 9.8; F29 with no assignment `d + ddx(d * m)` = 1.4 + 2.8 = 4.2;
    // F18 `d + ddx(d * m)` after `m = 10 m`: d = 1.4 with the tangent 2 and m = 7 with the tangent 10, so 1.4 + 2 * 7 + 1.4 * 10 = 29.4
    LocalValues::assert_all(&[("Bench26", 2.0), ("Bench27", 1.4), ("Bench28", 9.8), ("Bench29", 4.2), ("Bench18", 29.4)]);
}

#[test]
fn ddx_reads_a_let_assigned_in_a_loop_that_stays_a_loop() {
    // F15 `m = 1; n = 0; while n < 3 { m = m * v; n += 1 }` is `3 v^2` = 1.47; F25 `y = y * 3` twice is 9; F14 a `for` of three products is 1.47
    LocalValues::assert_all(&[("Bench15", 1.47), ("Bench25", 9.0), ("Bench14", 1.47)]);
}

#[test]
fn a_flow_read_inside_the_input_of_a_core_module_is_the_sum() {
    // F24 `v(o) +> ddt(i(a)) + delay(i(a), 1n); i(a) +> 1`: the sum of the branch is 1, `ddt` of a constant is 0 and `delay` holds 1 at the operating point
    LocalValues::assert_all(&[("Bench24", 1.0)]);
}
