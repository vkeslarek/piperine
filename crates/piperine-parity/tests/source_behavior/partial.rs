//! `ddx` run from MSL source (Part IV §14.2): each
//! module is written in `tests/operators/partial.msl`, elaborated by the front end, compiled
//! and run on the solver. Every module forces its output to the value of
//! one `ddx`, so the operating point reads the derivative as `v(o)`; every expected value is
//! written from the closed form its criterion gives, never read back from the model.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext, NodeIdentifier};

/// The project of `tests/operators/partial.msl`, and what a bench's operating point reads.
struct Partial;

impl Partial {
    fn project() -> ParityProject {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/operators/partial.msl");
        ParityProject::new(&path)
    }

    /// `v(o)` of the bench `top` at its operating point.
    fn output(top: &str) -> f64 {
        let mut running = Self::project().compile(top).unwrap_or_else(|r| panic!("{r}"));
        let o = NodeIdentifier::Anonymous(running.ir.node_at(&format!("{top}.o")).expect("node o").id().index());
        let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
        solved.get_node(&o).expect("v(o)")
    }

    /// Whether `actual` is `wanted` within `relative`.
    fn within(wanted: f64, actual: f64, relative: f64) -> bool {
        (actual - wanted).abs() <= relative * wanted.abs().max(f64::MIN_POSITIVE)
    }
}

#[test]
fn ddx_of_the_diode_current_is_its_conductance() {
    // AO-01 AC 1: `ddx(id, v(a, k))` of `is * (exp(v/nvt) - 1)` at 0.6 V is `is/nvt * exp(0.6/nvt)`,
    // to 1e-9 relative.
    let (is, nvt) = (1e-14, 25.85e-3);
    let wanted = is / nvt * (0.6f64 / nvt).exp();
    let actual = Partial::output("DiodeConductanceBench");
    assert!(Partial::within(wanted, actual, 1e-9), "g = {actual:e}, closed form {wanted:e}");
}

#[test]
fn ddx_differentiates_through_a_fn_and_a_fn_it_calls() {
    // AO-01 AC 1 (§14.2.3, the derivative is symbolic over pure functions): `shockley` (a `let` and a
    // value) plus `twice` (2 * a call of `shockley`) is three junctions: three times the conductance.
    let (is, nvt) = (1e-14, 25.85e-3);
    let wanted = 3.0 * is / nvt * (0.6f64 / nvt).exp();
    let actual = Partial::output("FnConductanceBench");
    assert!(Partial::within(wanted, actual, 1e-9), "g = {actual:e}, closed form {wanted:e}");
}

#[test]
fn ddx_of_two_calls_of_one_fn_reads_each_calls_arguments() {
    // `shockley(v, is) + shockley(v, 5 is)`: the second call binds the parameters again, so the
    // derivative is six times `is / nvt * exp(0.6 / nvt)`, not twice.
    let (is, nvt) = (1e-14, 25.85e-3);
    let wanted = 6.0 * is / nvt * (0.6f64 / nvt).exp();
    let actual = Partial::output("FnTwiceConductanceBench");
    assert!(Partial::within(wanted, actual, 1e-9), "g = {actual:e}, closed form {wanted:e}");
}

#[test]
fn ddx_against_the_flow_of_a_branch_with_no_potential_contribution_is_zero() {
    // §14.2.3: the flow of a branch the module only gives a flow contribution is no unknown, so the
    // expression is held constant against it: `ddx(3 v(a), i(a))` is 0.
    assert!(Partial::output("FlowOfAFlowBranchBench").abs() <= 1e-12);
}

#[test]
fn ddx_against_the_reversed_branch_is_minus_one() {
    // AO-01 AC 2: `ddx(v(k, a), v(a, k))`: the reversed branch contributes -1.
    assert!(Partial::within(-1.0, Partial::output("ReversedBranchBench"), 1e-12));
}

#[test]
fn ddx_of_single_node_probes_against_a_branch_is_zero() {
    // AO-01 AC 3: `ddx(v(g) - v(s), v(g, s))` is 0, the two single-node probes being other branches
    // (§14.2.3's resolution).
    assert!(Partial::output("OtherBranchesBench").abs() <= 1e-12);
}

#[test]
fn ddx_against_a_flow_probe_gives_its_factor() {
    // AO-01 AC 4: `ddx(x * i(a, b), i(a, b))` is `x` = 3.
    assert!(Partial::within(3.0, Partial::output("FlowFactorBench"), 1e-12));
}

#[test]
fn ddx_differentiates_through_limit() {
    // AO-01 AC 5 (§18 rule 3): `ddx(limit(a, f) * 2.0, v(a))` is 2: `limit` is transparent.
    assert!(Partial::within(2.0, Partial::output("ThroughLimitBench"), 1e-12));
}

#[test]
fn ddx_of_an_expression_that_reads_no_probe_is_zero() {
    // `ddx(k * 2.0, v(a))`: the expression does not move with the probe.
    assert!(Partial::output("NoProbeBench").abs() <= 1e-12);
}

#[test]
fn an_ac_sweep_takes_ddx_at_the_operating_point() {
    // AO-01 AC 9: `i(o) +> ddx(id, v(a, k)) * v(in)` into 1 kohm, `in` a unit stimulus: |v(o)| is
    // the operating point's `ddx` (the conductance) times the load, whatever the frequency.
    let (is, nvt) = (1e-14, 25.85e-3);
    let g = is / nvt * (0.6f64 / nvt).exp();
    let mut running = Partial::project().compile("ConductanceAcBench").unwrap_or_else(|r| panic!("{r}"));
    let o = NodeIdentifier::Anonymous(running.ir.node_at("ConductanceAcBench.o").expect("node o").id().index());
    let mut ac = running.circuit.ac(AnalysisContext::default()).expect("ac");
    let sweep = ac.solve_sweep(AcSweepAnalysisOptions { start_frequency: 1e3, stop_frequency: 1e5, steps: 3, logarithmic: true }).unwrap_or_else(|e| panic!("the sweep does not solve: {e}"));
    assert_eq!(sweep.iter().count(), 3);
    for step in sweep.iter() {
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new("ddx ac", "|v(o)|", Coordinate::Frequency(step.frequency)), g * 1e3, step.get_node(&o).expect("v(o)").norm());
    }
}

#[test]
fn an_ac_stim_read_by_a_ddx_is_a_constant_of_the_derivative() {
    // §14.3.1, §14.2.3: `ddx(ac_stim(2) * x + 3 x, x)` is `ac_stim(2) + 3`: the stimulus is no function of the probe, so its
    // derivative is 0 and the product rule leaves `ac_stim`. The operating point reads 3 (the stimulus is 0 there),
    // the sweep reads the stimulus 2 at the output, at every frequency.
    assert!(Partial::within(3.0, Partial::output("StimulusDdxBench"), 1e-12));
    let mut running = Partial::project().compile("StimulusDdxBench").unwrap_or_else(|r| panic!("{r}"));
    let o = NodeIdentifier::Anonymous(running.ir.node_at("StimulusDdxBench.o").expect("node o").id().index());
    let mut ac = running.circuit.ac(AnalysisContext::default()).expect("ac");
    let sweep = ac.solve_sweep(AcSweepAnalysisOptions { start_frequency: 1e3, stop_frequency: 1e5, steps: 3, logarithmic: true }).unwrap_or_else(|e| panic!("the sweep does not solve: {e}"));
    for step in sweep.iter() {
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new("ddx ac_stim", "|v(o)|", Coordinate::Frequency(step.frequency)), 2.0, step.get_node(&o).expect("v(o)").norm());
    }
}

#[test]
fn ddx_of_an_ac_stim_alone_is_zero_and_the_site_still_runs() {
    // §14.2.3: the derivative of the stimulus against a probe is 0 (it reads no probe), at the operating
    // point and in the sweep, where the stimulus site is still evaluated without a statement that reads it.
    assert!(Partial::output("StimulusAloneDdxBench").abs() <= 1e-12);
    let mut running = Partial::project().compile("StimulusAloneDdxBench").unwrap_or_else(|r| panic!("{r}"));
    let o = NodeIdentifier::Anonymous(running.ir.node_at("StimulusAloneDdxBench.o").expect("node o").id().index());
    let mut ac = running.circuit.ac(AnalysisContext::default()).expect("ac");
    let sweep = ac.solve_sweep(AcSweepAnalysisOptions { start_frequency: 1e3, stop_frequency: 1e3, steps: 1, logarithmic: true }).unwrap_or_else(|e| panic!("the sweep does not solve: {e}"));
    for step in sweep.iter() {
        ToleranceContract::AC_MAGNITUDE.assert(&Point::new("ddx of ac_stim", "|v(o)|", Coordinate::Frequency(step.frequency)), 0.0, step.get_node(&o).expect("v(o)").norm());
    }
}

#[test]
fn an_ac_stim_read_by_a_ddt_state_compiles_and_reads_zero_at_the_operating_point() {
    // §14.3.1: a derivative site's state is a value input that only `analog` reads: `ddt` of a signal that holds `ac_stim(2) + v(a)` runs, and
    // is 0 at the operating point (the stimulus is 0 there and `v(a)` is held).
    assert!(Partial::output("StimulusStateBench").abs() <= 1e-12);
}

#[test]
fn ddx_against_a_flow_with_no_potential_contribution_reads_the_expression() {
    // AO-01 AC 11 (§14.2.3): a probe of the same flow contributes 1, so `ddx(5 i(a), i(a))` is 5 of a flow
    // branch that is no unknown, -5 against the reversed branch, and still 5 when no contribution of the
    // module reaches the branch: the derivative is the expression's, never a literal.
    assert!(Partial::within(5.0, Partial::output("FlowLeafFactorBench"), 1e-12));
    assert!(Partial::within(-5.0, Partial::output("FlowLeafReversedBench"), 1e-12));
    assert!(Partial::within(5.0, Partial::output("FlowLeafAloneBench"), 1e-12));
}

#[test]
fn ddx_through_a_fn_that_returns_early_follows_the_branch_the_operating_point_takes() {
    // §14.2.3: `clip(x)` is `2 x^2` above 0.5 and `3 x` below, so its derivative is `4 x` at 0.6 and 3 at 0.4.
    assert!(Partial::within(4.0 * 0.6, Partial::output("FnEarlyReturnHighBench"), 1e-12));
    assert!(Partial::within(3.0, Partial::output("FnEarlyReturnLowBench"), 1e-12));
}

#[test]
fn ddx_through_a_closure_that_returns_from_inside_a_loop_follows_the_return_taken() {
    // §14.2.3, §1.5.15: a `return` inside a loop of a closure leaves the closure, a branch exit like any other: `looped` is
    // `x^2 + 10 (3 x) + 100 (5 x)` at 0.4, so its derivative is `2 x + 30 + 500` = 530.8
    assert!(Partial::within(2.0 * 0.4 + 30.0 + 500.0, Partial::output("ClosureLoopReturnBench"), 1e-12));
}

#[test]
fn ddx_through_a_closure_that_returns_from_a_loop_calls_the_closure_its_body_defines() {
    // §14.2.3, §1.5.14: the closure `inner` bound before the loop is the one its call inside the loop runs, an iteration
    // writes no other: `nested` is `2 x^2`, so its derivative is `4 x` = 1.6 at 0.4
    assert!(Partial::within(4.0 * 0.4, Partial::output("ClosureInnerClosureBench"), 1e-12));
}

#[test]
fn ddx_through_a_fn_that_assigns_in_the_branches_of_an_if_follows_the_branch_taken() {
    // `banded` is `x^2` below 0.5, `x^3` below 0.8 and `x` after: its derivative is `3 x^2` at 0.6 and 1 at 0.9.
    assert!(Partial::within(3.0 * 0.6 * 0.6, Partial::output("FnBranchAssignMiddleBench"), 1e-12));
    assert!(Partial::within(1.0, Partial::output("FnBranchAssignHighBench"), 1e-12));
}

#[test]
fn ddx_through_a_fn_that_assigns_is_the_derivative_of_the_last_value() {
    // `y = x * x; y += x` is `x^2 + x`: the derivative `2 x + 1` is 1.8 at 0.4.
    assert!(Partial::within(2.0 * 0.4 + 1.0, Partial::output("FnAssignBench"), 1e-12));
}

#[test]
fn ddx_through_a_fn_with_a_constant_loop_unrolls_it() {
    // three trips of `p = p * x` is `x^3`, its derivative `3 x^2` = 0.48 at 0.4; `k x` added for the trips with `k > 1` is `5 x`.
    assert!(Partial::within(3.0 * 0.4 * 0.4, Partial::output("FnLoopBench"), 1e-12));
    assert!(Partial::within(5.0, Partial::output("FnLoopVariableBench"), 1e-12));
}

#[test]
fn ddx_through_a_fn_reads_an_option_and_a_str_parameter() {
    // `x * gain.unwrap_or(2)` is 5 with `Some(5)` and 2 with the gain left out (the second output); a `str` is bound to its text.
    let mut running = Partial::project().compile("FnOptionBench").unwrap_or_else(|r| panic!("{r}"));
    let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
    let read = |name: &str| solved.get_node(&NodeIdentifier::Anonymous(running.ir.node_at(&format!("FnOptionBench.{name}")).expect("a node").id().index())).expect("a value");
    assert!(Partial::within(5.0, read("o"), 1e-12));
    assert!(Partial::within(2.0, read("p"), 1e-12));
    assert!(Partial::within(4.0, Partial::output("FnTextBench"), 1e-12));
}

#[test]
fn ddx_through_a_method_a_generic_fn_a_recursion_and_a_handle() {
    // a method `self * k` (7), a generic `fn` `x * N` with `N` = 3 (3), `power(x, 3)` = `x^3` unrolled (`3 x^2` = 0.48 at 0.4), a handle `2 v(h)` (2).
    assert!(Partial::within(7.0, Partial::output("FnMethodBench"), 1e-12));
    assert!(Partial::within(3.0, Partial::output("FnGenericBench"), 1e-12));
    assert!(Partial::within(3.0 * 0.4 * 0.4, Partial::output("FnRecursionBench"), 1e-12));
    assert!(Partial::within(2.0, Partial::output("FnHandleBench"), 1e-12));
}

#[test]
fn an_integer_cast_in_an_analog_term_runs_without_a_digital_form() {
    // `k as f64` of the variable of an unrolled analog loop is a term of an analog-only design: the four trips of
    // `v(o) +> k * 0.1` add up to `(0 + 1 + 2 + 3) * 0.1`.
    assert!(Partial::within(0.6, Partial::output("UnrolledCastBench"), 1e-12));
}

#[test]
fn ddx_through_a_method_of_a_struct_reads_the_field_of_its_receiver() {
    // `Gain { k: 7 }.apply(x)` is `x * self.k`: the field of a struct written out is the part it names, so the derivative
    // is 7; the same struct held in a `let` of a `fn` gives its own 9.
    let mut running = Partial::project().compile("FnStructMethodBench").unwrap_or_else(|r| panic!("{r}"));
    let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
    let read = |name: &str| solved.get_node(&NodeIdentifier::Anonymous(running.ir.node_at(&format!("FnStructMethodBench.{name}")).expect("a node").id().index())).expect("a value");
    assert!(Partial::within(7.0, read("o"), 1e-12));
    assert!(Partial::within(9.0, read("p"), 1e-12));
}

#[test]
fn ddx_reads_a_let_as_it_was_assigned() {
    // §14.2.3: `let y = v(a); y = y * 3.0` holds `3 v(a)`, so `ddx(y, v(a))` is 3; `y += y` holds `6 v(a)`, so 6.
    let mut running = Partial::project().compile("ReassignedLetBench").unwrap_or_else(|r| panic!("{r}"));
    let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
    let read = |name: &str| solved.get_node(&NodeIdentifier::Anonymous(running.ir.node_at(&format!("ReassignedLetBench.{name}")).expect("a node").id().index())).expect("a value");
    assert!(Partial::within(3.0, read("o"), 1e-12), "o = {}", read("o"));
    assert!(Partial::within(6.0, read("p"), 1e-12), "p = {}", read("p"));
}

#[test]
fn ddx_reads_a_limit_result_as_it_was_assigned() {
    // the same with the `let` bound to `limit(a, ..)`: at the solution the limit is its argument, so 3
    assert!(Partial::within(3.0, Partial::output("ReassignedLimitBench"), 1e-12));
}

#[test]
fn ddx_of_a_limit_whose_argument_reads_a_let_is_the_derivative_of_its_argument() {
    // `z = limit(2 v(a), ..)`: `ddx(z * z, v(a))` is `2 z * 2` = 8 * 0.7
    assert!(Partial::within(5.6, Partial::output("LimitOfLocalBench"), 1e-12));
}

#[test]
fn ddx_reads_a_let_assigned_in_an_unrolled_loop_and_through_a_field() {
    // §14.2.3: three iterations of `y = y * 2.0` hold `8 v(a)`, so 8; `t.0 = t.0 * 3.0` holds `3 v(a)` in the first field, so 3
    let mut running = Partial::project().compile("AssignedInLoopAndFieldBench").unwrap_or_else(|r| panic!("{r}"));
    let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
    let read = |name: &str| solved.get_node(&NodeIdentifier::Anonymous(running.ir.node_at(&format!("AssignedInLoopAndFieldBench.{name}")).expect("a node").id().index())).expect("a value");
    assert!(Partial::within(8.0, read("o"), 1e-12), "o = {}", read("o"));
    assert!(Partial::within(3.0, read("p"), 1e-12), "p = {}", read("p"));
}

#[test]
fn ddx_through_a_closure_whose_loop_assigns_a_local_is_its_slope() {
    // §14.2.3 (T580): a closure's locals are bound again by each call, and a loop that assigns one is differentiated as a
    // function's is: at 0.4 the slopes are 4 (`for`), 6 a = 2.4 (`while`) and 4 a = 1.6 (a counting `loop`)
    for (bench, wanted) in [("ForClosureBench", 4.0), ("WhileClosureBench", 2.4), ("CountingClosureBench", 1.6)] {
        let actual = Partial::output(bench);
        assert!(Partial::within(wanted, actual, 1e-12), "{bench}: {actual}, closed form {wanted}");
    }
}
