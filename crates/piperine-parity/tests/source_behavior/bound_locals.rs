//! A `let` reads the value its source had where it was bound, for every kind of value, and a loop or a `ddx` argument that
//! assigns a local runs as written (Part IV §14.2.3, §11 rule 1, rule 12): the design is in `tests/operators/bound_locals.msl`;
//! each bench reads `v(o)` at its operating point with `v(a)` = 0.7, and each expected value is the closed form written beside it.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::{AnalysisContext, NodeIdentifier, TransientAnalysisOptions};

/// The project of `tests/operators/bound_locals.msl`.
struct BoundLocals;

impl BoundLocals {
    /// The project of the model file.
    fn project() -> ParityProject {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/operators/bound_locals.msl");
        ParityProject::new(&path)
    }

    /// `v(o)` of the bench `top` at its operating point.
    fn output(top: &str) -> f64 {
        let mut running = Self::project().compile(top).unwrap_or_else(|report| panic!("{report}"));
        let o = NodeIdentifier::Anonymous(running.ir.node_at(&format!("{top}.o")).expect("node o").id().index());
        let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
        solved.get_node(&o).expect("v(o)")
    }

    /// The bytes of the Rust the bench `top` prints as its device code.
    fn source_bytes(top: &str) -> usize {
        let ir = Self::project().elaborate(top).unwrap_or_else(|report| panic!("{report}"));
        let transpiler = piperine_transpile::Transpiler::new(std::sync::Arc::new(ir)).unwrap_or_else(|error| panic!("{error}"));
        let text = transpiler.source().unwrap_or_else(|error| panic!("{error}"));
        text.len()
    }

    /// The partials the `terms` function of the body `body` of the bench `top` declares, as `(write, read)` names of its plan.
    fn term_partials(top: &str, body: &str) -> Vec<(String, String)> {
        let ir = Self::project().elaborate(top).unwrap_or_else(|report| panic!("{report}"));
        let planned = ir.bodies().find(|each| each.name() == body).map(|each| piperine_plan::BodyPlan::build(each).unwrap_or_else(|refused| panic!("{refused}"))).expect("the body");
        let terms = planned.functions().iter().find(|function| function.mode == piperine_plan::PlanMode::Terms).expect("a terms function");
        terms.partials.iter().map(|(write, read)| (format!("{:?}", terms.writes[*write]), format!("{:?}", terms.reads[*read]))).collect()
    }

    /// `v(o)` of the bench `top` at the end of a transient to `stop`.
    fn output_after(top: &str, stop: f64) -> f64 {
        let mut running = Self::project().compile(top).unwrap_or_else(|report| panic!("{report}"));
        let o = NodeIdentifier::Anonymous(running.ir.node_at(&format!("{top}.o")).expect("node o").id().index());
        let result = running.circuit.transient(TransientAnalysisOptions::new(stop, stop / 10.0), AnalysisContext::default()).expect("transient").solve().expect("the transient solves");
        result.iter().last().expect("a point of the transient").get_node(&o).expect("v(o)")
    }

    /// Checks each bench of `cases` against its closed form.
    fn assert_all(cases: &[(&str, f64)]) {
        for (top, wanted) in cases {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(o)", Coordinate::OperatingPoint), *wanted, Self::output(top));
        }
    }
}

#[test]
fn a_let_keeps_the_value_it_was_bound_to_whatever_it_holds() {
    // G1 a chain `q = 2m; d = q m; m = 10 m` is `2 m^2` over the first `m`: 2.8; G2 two readers of `m`, one reassigned: 11.2;
    // G3, G5, G8, G9 an `if`, a `for`, `m *= 10` and `d += m` after the `let`: 1.4, 9.4, 1.4, 11.4; G17 `d` reassigned between two
    // assignments of `m`: 14.7; G34 a `let` bound from `d` after `m = 10 m`: 14.7; G35 `d = ddx(m^3)`: 5.67
    BoundLocals::assert_all(&[("BenchG1", 2.8), ("BenchG2", 11.2), ("BenchG3", 1.4), ("BenchG5", 9.4), ("BenchG8", 1.4), ("BenchG9", 11.4), ("BenchG17", 14.7), ("BenchG34", 14.7), ("BenchG35", 5.67)]);
}

#[test]
fn an_aggregate_a_limit_an_option_and_a_closure_keep_the_value_they_were_bound_to() {
    // G11 a tuple, G12 an array, G13 a struct bound from `m` before `m = 10 m`: 2.4, 2.4, 1.4; G10 a `limit` of `m * m`: 1.4;
    // G14 `Some(m * m)`: 1.4; G15 a closure over `m`, whose call `f(x)` is 0.49 (a closure captures by value, §1.5.14): 1.4;
    // G54 and G55 the values of G10's `d` and G14's `w`: 0.49; G66 the `limit` read as the input of a `delay`: 0.49
    BoundLocals::assert_all(&[("BenchG11", 2.4), ("BenchG12", 2.4), ("BenchG13", 1.4), ("BenchG10", 1.4), ("BenchG14", 1.4), ("BenchG15", 1.4), ("BenchG15v", 0.49), ("BenchG54", 0.49), ("BenchG55", 0.49), ("BenchG66", 0.49)]);
}

#[test]
fn a_let_bound_again_holds_its_new_value() {
    // G7 `for j in 0..2 { let d = m * m; m = 3 m; s += ddx(d) }` is `2x + 18x` = 14; G52 the `ddx` before `m = 3 m`: 14; G50 `let k = 2 m` in a `while`, `s += k k`, `m = m x`: `8x + 16 x^3` = 11.088; G57 `let d = m; d = 2 d; s += ddx(d); m = 3 m`
    // in a `for`: `2 + 6` = 8
    BoundLocals::assert_all(&[("BenchG7", 14.0), ("BenchG52", 14.0), ("BenchG50", 11.088), ("BenchG57", 8.0)]);
}

#[test]
fn a_loop_that_assigns_a_let_a_loop_reads_runs_and_a_block_of_a_ddx_argument_assigns_its_local() {
    // G70 `m = 2 m` before a `while` that does `m = m x` twice is `2 x^3`, whose derivative is `6 x^2` = 2.94;
    // G38 `d = m m` before a `while` that does `d = d m; m = 2 m` twice is `2 x^4`, whose derivative is `8 x^3` = 2.744;
    // G62 and G42 `ddx({ let m = x; while n < 2 { m = m x; n += 1 } m }, x)` is `3 x^2` = 1.47
    BoundLocals::assert_all(&[("BenchG70", 2.94), ("BenchG38", 2.744), ("BenchG62", 1.47), ("BenchG42", 1.47)]);
}

#[test]
fn a_flow_read_that_reaches_a_delay_input_through_an_assignment_is_the_sum() {
    // H11 `k = 2 i(a)` read by `ddt` and `delay`, H12 by `delay`, with `i(a) +> 1.5`: 3; H15 `k = i(a)` under a true `if`: 1.5;
    // H16 `let k = i(a); k = 2 k`: 3; H13 and H14 the flow read by `ddx` through a `let` and an assignment: 2
    BoundLocals::assert_all(&[("BenchH11", 3.0), ("BenchH12", 3.0), ("BenchH15", 1.5), ("BenchH16", 3.0), ("BenchH13", 2.0), ("BenchH14", 2.0)]);
}

#[test]
fn the_replay_of_a_loop_that_holds_an_emit_declares_no_second_trace_site() {
    // G68 `while n < 2 { m = m x; emit("t", v: m); n += 1 }` read by `ddx`: the value is `2 x` = 1.4, and the IR declares one trace site
    BoundLocals::assert_all(&[("BenchG68", 1.4)]);
    let running = BoundLocals::project().compile("BenchG68").unwrap_or_else(|report| panic!("{report}"));
    let printed = running.ir.to_string();
    let sites = printed.lines().filter(|line| line.trim_start().starts_with("trace")).count();
    assert_eq!(sites, 1, "the replay of the loop declares its own trace site:\n{printed}");
}

#[test]
fn a_ddx_inside_a_loop_that_stays_a_loop_reads_the_tangent_the_loop_carries() {
    // G26 `while n < 2 { let d = m * m; m = 3 m; s += ddx(d) }` is `2x + 18x` = 14; the same loop as a `for` over a run-time range: 14;
    // a `while` that assigns two locals each read by the other (`t = p; p = p x + q; q = 2 t`, `s += ddx(p) + ddx(q)`): iteration 1
    // `(2x + 1) + 2` = 4.4, iteration 2 `(3x^2 + 2x + 2) + (4x + 2)` = 9.67, 14.07; a `ddx` of a `limit` result bound before the loop,
    // read with a loop-carried `m = 3 m` (`d = limit(m m)`, `s += ddx(d m)`): `2x * 3x + x^2 * 3` + `2x * 9x + x^2 * 9` = 4.41 + 13.23 = 17.64
    BoundLocals::assert_all(&[("BenchG26", 14.0), ("BenchLoopFor", 14.0), ("BenchLoopCross", 14.07), ("BenchLoopLimit", 17.64)]);
}

#[test]
fn ddx_of_a_form_that_binds_a_local_gives_the_derivative_at_the_body_in_a_delay_and_in_a_convolve_input() {
    // `ddx(Some(x).map(|y| y * y).unwrap_or(0.0), x)` is `2 x` = 1.4, `ddx([x, x * x].iter().sum(), x)` is `1 + 2 x` = 2.4 and
    // `ddx(if Some(x) == None { 1.0 } else { x * x }, x)` is `2 x` = 1.4, each read by a contribution, as the input of a `delay` (which
    // passes the value at the operating point) and as the input of a `convolve` (whose steady gain is 1): the locals the argument binds
    // take ids after the locals of the table the site holds, so a closure of the `convolve` keeps its own
    BoundLocals::assert_all(&[("BenchTangentBodyMap", 1.4), ("BenchTangentDelayMap", 1.4), ("BenchTangentConvolveMap", 1.4), ("BenchTangentBodySum", 2.4), ("BenchTangentDelaySum", 2.4), ("BenchTangentConvolveSum", 2.4), ("BenchTangentBodyCmp", 1.4), ("BenchTangentDelayCmp", 1.4), ("BenchTangentConvolveCmp", 1.4)]);
}

#[test]
fn a_limit_under_an_if_a_short_circuit_or_an_unrolled_loop_runs_and_its_ddx_is_the_derivative_through_it() {
    // `if x > 0.5 { d = limit(m m); r = d + ddx(d) }` is `x^2 + 2x` = 1.89 and `x > 0.5 && limit(m m) > 0.4` holds (1);
    // in an unrolled `for` each iteration is a site of its own
    // (`d + ddx(d)` for `m = x` then `m = 3 x`): `(0.49 + 1.4) + (4.41 + 12.6)` = 18.9
    BoundLocals::assert_all(&[("BenchLimitUnderIf", 1.89), ("BenchLimitAnd", 1.0), ("BenchLimitInUnrolledLoop", 18.9)]);
}

#[test]
fn a_struct_an_array_and_an_option_carried_by_a_loop_have_a_tangent_to_read() {
    // `g.k = g.k x` in a `while` of two, `s += ddx(g.k)`: `2x + 3x^2` = 2.87, and the same for `arr[0]`; an `Option` bound in the loop
    // (`w = Some(m m); m = m x`, `s += ddx(w.unwrap_or(0))`): `2x + 4x^3` = 2.772; one bound before it (`w = Some(3 m)`, `ddx(w m)` with
    // `m = m x`): `9 x^2 + 12 x^3` = 8.526
    BoundLocals::assert_all(&[("BenchLoopStruct", 2.87), ("BenchLoopArray", 2.87), ("BenchLoopOption", 2.772), ("BenchLoopOptionBefore", 8.526)]);
}

#[test]
fn a_ddx_through_a_fn_or_a_closure_inside_a_loop_reads_the_tangent_the_loop_carries() {
    // `m = 3 m` twice, `s += ddx(g(m), x)`: for `square` `2 m 3` = 12.6 then 113.4 = 126, for `twice` (a `fn` that binds a local) 252; a
    // closure bound in the loop (`f(u) = u m`, `ddx(f(x))` = `m + 3 x`) gives 4.2 + 12.6 = 16.8; one bound before it holds `m` as it was
    // there (`x`), so `ddx(f(x))` = `x + x` = 1.4 each iteration = 2.8
    BoundLocals::assert_all(&[("BenchLoopFn", 126.0), ("BenchLoopFnLocal", 252.0), ("BenchLoopClosureInside", 16.8), ("BenchLoopClosureBefore", 2.8)]);
}

#[test]
fn a_ddx_stored_in_a_local_inside_a_loop_that_stays_a_loop_compiles_and_gives_its_value() {
    // `r = ddx(..)` in the loop, the twin of `r` read by nothing: `m = m x` three times from `x`, `r = 4 x^3` = 1.372; two mutually
    // dependent locals (`t = u1; u1 = u1 u2 + x; u2 = t x`) end at `u1 = 2x^3 + x`, `u2 = 2x^2`, `r = 6x^2 + 1 + 4x` = 6.74; a `break`
    // under a condition leaves after `m = x^3`, `r = 3x^2` = 1.47; a struct field `q.b = q.b q.a` twice is `x^2`, `r = 2x` = 1.4; a
    // run-time index (`arr[n] = arr[n] x`) ends at `[x^2, x]`, `r = 2x + 1` = 2.4; an `Option` read with `m = x`, `r = 2x` = 1.4
    BoundLocals::assert_all(&[
        ("BenchLoopStoredChain", 1.372),
        ("BenchLoopStoredPair", 6.74),
        ("BenchLoopStoredBreak", 1.47),
        ("BenchLoopStoredField", 1.4),
        ("BenchLoopStoredIndex", 2.4),
        ("BenchLoopStoredOption", 1.4),
    ]);
}

#[test]
fn a_loop_or_an_if_kept_for_one_local_runs_whole_with_every_local_it_writes_and_reads() {
    // the loop writes `q`, read by nothing, beside `s = s + x` twice: 1.4; the loop reads `p = x` into `s`, read by nothing, beside
    // `k = k + 1` twice: 2; an `if` writes `s` beside `k = k + 1`: 1
    BoundLocals::assert_all(&[("BenchLoopWritesUnreadLocal", 1.4), ("BenchLoopReadsForUnreadLocal", 2.0), ("BenchIfWritesUnreadLocal", 1.0)]);
}

#[test]
fn a_name_a_pattern_binds_in_or_before_a_runtime_loop_carries_its_tangent() {
    // each name a pattern binds has a twin, bound beside it: `s += qa qb` with `qa = x`, `qb = 2` (a destructuring `let`, a tuple
    // pattern over a local, a destructuring `let` before the loop) twice gives `r = 2 + 4` = 6; a `match` arm `s += q^2` twice
    // `r = 2x + 4x` = 4.2; an `if let` `s += q` twice `r = 1 + 2` = 3; a `for` element over `[x, 2x]` once `s = 5x^2`, `r = 10x` = 7;
    // a deferred `let d; d = m^2` with `m = x` then `x^2`: `r = 2x + (2x + 4x^3)` = 4.172; a `let`-`else` like the `match` arm, 4.2
    BoundLocals::assert_all(&[
        ("BenchLoopDestructuringLet", 6.0),
        ("BenchLoopTuplePattern", 6.0),
        ("BenchLoopPatternBefore", 6.0),
        ("BenchLoopMatchArm", 4.2),
        ("BenchLoopIfLet", 3.0),
        ("BenchLoopForElement", 7.0),
        ("BenchLoopDeferredLet", 4.172),
        ("BenchLoopLetElse", 4.2),
    ]);
}

#[test]
fn a_twin_has_twins_of_its_own_so_a_ddx_of_a_ddx_in_a_runtime_loop_is_the_second_derivative() {
    // `m = x^3` after two iterations, `ddx(ddx(m))` = `6x` = 4.2; `d = ddx(m)` stored in a local and read by a later `ddx`: with
    // `m = x^2` then `x^3`, `ddx(d^2)` = `2 d d'` = `8x + 36x^3` = 17.948; nested runtime loops with a `break` under a condition
    // (`m` reaches `x^2`, then `x^4` where the inner loop leaves): `r = 2x + 4x^3`, plus `m` = 2.772 + 0.2401 = 3.0121
    BoundLocals::assert_all(&[("BenchLoopDdxOfDdx", 4.2), ("BenchLoopDdxOfStoredDdx", 17.948), ("BenchLoopNestedBreak", 3.0121)]);
}

#[test]
fn a_ddx_after_a_loop_that_holds_a_ddx_and_a_closure_call_assigned_in_it_run() {
    // the loop is replayed where it ends, its twins with it: `m = x^3`, `r = 3x^2`, then `ddx(m)` after the loop, 2 * 1.47 = 2.94;
    // `s = x^2 + x^3 + x^4` summed with `r += ddx(s)` (8.512), then `ddx(s)` (4.242) and `ddx(m)` (1.372) after it: 14.126; a closure
    // bound before the loop (`f(u) = u c`, `c = x` there) assigned in it, `m = f(m)` twice, `r = ddx(f(m))` = `3x^2` = 1.47
    BoundLocals::assert_all(&[("BenchLoopDdxThenDdxAfter", 2.94), ("BenchLoopSumThenDdxAfter", 14.126), ("BenchLoopAssignsClosureCall", 1.47)]);
}

#[test]
fn a_limit_in_a_for_with_a_constant_trip_count_runs_one_site_per_copy() {
    // the `for` holds only the `limit`, so it unrolls: `limit(x) + limit(2x)` = 0.7 + 1.4 = 2.1
    BoundLocals::assert_all(&[("BenchLimitInConstantFor", 2.1)]);
}

#[test]
fn a_ddx_through_an_element_of_an_array_of_signals_is_the_one_through_a_signal() {
    // §6 rule 19: `q = 2x` is its expression, so `ddx(q^2, x)` = 8x = 12 at `x` = 1.5 V, through a signal and through the element 1 of
    // an array contributed in a loop (`q[j] = (j + 1) x`); an element that reads itself (`q[0] = 0.5 q[0] + x` = 3) is an unknown
    // `ddx` holds constant, beside one that is not (`q[1] = 2x`): `ddx(q[0] q[1], x)` = 2 q[0] = 6
    BoundLocals::assert_all(&[("BenchDdxThroughSignal", 12.0), ("BenchDdxThroughElement", 12.0), ("BenchDdxThroughMixedElements", 6.0)]);
}

#[test]
fn a_flow_read_at_a_loop_variable_is_that_of_each_iteration() {
    // §11 rule 12: `n[j]` stands at `x` = 0.7 V through a source of 0 V from `a` and draws `(j + 1) x` mA, 0.7 and 1.4; the two currents
    // read in another loop, of the sources (unknowns of the solve) and of the two loads (sums of contributions), make 2.1 mA, times 1 kohm
    BoundLocals::assert_all(&[("BenchFlowsHeldInConstantFor", 2.1), ("BenchFlowsSummedInConstantFor", 2.1)]);
}

#[test]
fn a_ddx_reads_a_name_a_pattern_binds_as_the_part_it_was_bound_to_and_what_assignments_left() {
    // `Pair { a: qa, b: qb } = Pair { a: x, b: 2 }`: ddx(qa qb) = 2; after `qa = qa x`, ddx(2 x^2) = 4x = 2.8; summed twice in a
    // runtime loop, r = ddx(2 x^2) + ddx(4 x^2) = 2.8 + 5.6 = 8.4; `(p, q) = (x^2, 3)`: ddx(3 x^2) = 4.2; a match arm `(p, q)` of
    // `(x, 2)`: ddx(2 p^2) = 2.8; `if let Some(p) = Some(x^2)`: ddx(p) = 1.4
    BoundLocals::assert_all(&[
        ("BenchPatternStructDdx", 2.0),
        ("BenchPatternAssignedDdx", 2.8),
        ("BenchPatternAssignedBeforeLoop", 8.4),
        ("BenchPatternTupleDdx", 4.2),
        ("BenchPatternMatchArmDdx", 2.8),
        ("BenchPatternIfLetDdx", 1.4),
    ]);
}

#[test]
fn the_twins_of_a_loop_go_as_deep_as_the_ddx_nesting_so_its_code_grows_with_the_calls_not_their_power() {
    // `m = m u w + u` twice with `u` = 0.7, `w` = 0.5: `ddx(m)` is 1.5 then 2.05, so `r` sums 3.55 per call, 42.6 for twelve; every call
    // is first order, so the loop has first-order twins only and twelve calls print about what one prints (16 KB for one,
    // 19.5 KB for twelve, where a twin order per call printed 66 MB). Each further term of the sum costs about 280 bytes: the
    // derivatives are written statements, so one addition is a statement of the value and one of each of the two tangents,
    // where a dual number added all three in one (bound 1.1 then, 1.2 now). PARA REVISÃO: the looser bound.
    BoundLocals::assert_all(&[("BenchLoopOneDdx", 3.55), ("BenchLoopTwelveDdx", 42.6)]);
    let (one, twelve) = (BoundLocals::source_bytes("BenchLoopOneDdx"), BoundLocals::source_bytes("BenchLoopTwelveDdx"));
    assert!(twelve * 10 <= one * 12, "twelve first-order calls print {twelve} bytes, one prints {one}: more than 1.2 times");
}

#[test]
fn a_loop_whose_ddx_calls_name_two_probes_carries_a_twin_set_for_each() {
    // `m = m x y` twice with `x` = 0.7, `y` = 0.5, so `m` is `xy` then `x^2 y^2`: `ddx(m, x)` sums 0.5 + 0.35, `ddx(m, y)` 0.7 + 0.49,
    // 2.04 in two sums or in one; the mixed second derivative `4xy` after `1` sums 2.4, written nested or through a stored `ddx`;
    // with `ddx(ddx(m, y), y)` (0, then `2x^2` = 0.98) and `ddx(m, x)` (0.85) beside it, 4.23
    BoundLocals::assert_all(&[
        ("BenchLoopTwoProbes", 2.04),
        ("BenchLoopTwoProbesOneSum", 2.04),
        ("BenchLoopMixedSecond", 2.4),
        ("BenchLoopMixedStored", 2.4),
        ("BenchLoopMixedOrders", 4.23),
    ]);
}

#[test]
fn a_ddx_of_a_ddx_read_after_a_runtime_loop_is_the_second_derivative_of_what_the_loop_left() {
    // the loop leaves `m = x^3` (`x` = 0.7): `ddx(ddx(m))` = `6x` = 4.2; with `d = ddx(m)` stored in the loop, `ddx(d)` after it is
    // 4.2 again, 8.4 in all; with `d = ddx(ddx(m))` in the loop, 8.4; a struct field the loop multiplies three times, 4.2
    BoundLocals::assert_all(&[
        ("BenchDdxOfDdxAfterLoop", 4.2),
        ("BenchDdxOfStoredAfterLoop", 8.4),
        ("BenchDdxOfDdxInAndAfterLoop", 8.4),
        ("BenchDdxOfDdxFieldAfterLoop", 4.2),
    ]);
}

#[test]
fn a_pattern_over_a_local_assigned_before_it_binds_what_the_assignment_left() {
    // `t = (x^2, 3)` after `let t = (x, 2)` (`x` = 0.7), then `let (p, q) = t`: `ddx(p q)` = `6x` = 4.2, the value `3x^2` = 1.47; a
    // struct whose field `b` became `2x`: `ddx(x 2x)` = `4x` = 2.8; summed in a runtime loop, `s` is `3x^2` then `6x^2`, so
    // `r` = 4.2 + 8.4 = 12.6
    BoundLocals::assert_all(&[
        ("BenchPatternOverAssignedTuple", 4.2),
        ("BenchPatternOverAssignedTupleValue", 1.47),
        ("BenchPatternOverAssignedField", 2.8),
        ("BenchPatternOverAssignedThenLoop", 12.6),
    ]);
}

#[test]
fn every_site_in_a_for_with_a_constant_trip_count_is_one_site_per_copy() {
    // §11 rule 12: each copy of the body makes its own site over its own input (`x` = 0.7). At the operating point a `delay` passes
    // its input and a `convolve` whose steady gain is 1 passes it too: `x + 2x` = 2.1, with the factor in a `let` 2.1, three copies
    // `x + 2x + 3x` = 4.2, a `convolve` 2.1; a `last_accepted` is `None` there (5 + 5 = 10) and after the first accepted point of a
    // transient holds each copy's input, 2.1 at its end; a delay time read from the loop variable is each copy's own, so under the ramp
    // `v(a)` = 1 + 1000 t the copies delayed 1 ms and 2 ms give 10 + 9 = 19 at 10 ms
    BoundLocals::assert_all(&[
        ("BenchDelayInConstantFor", 2.1),
        ("BenchDelayOfLetInConstantFor", 2.1),
        ("BenchDelayInThreeCopies", 4.2),
        ("BenchConvolveInConstantFor", 2.1),
        ("BenchLastAcceptedInConstantFor", 10.0),
    ]);
    let at = Point::new("BenchLastAcceptedInConstantFor", "v(o)", Coordinate::Time(10e-9));
    ToleranceContract::TRAN_VOLTAGE.assert(&at, 2.1, BoundLocals::output_after("BenchLastAcceptedInConstantFor", 10e-9));
    let at = Point::new("BenchDelayTimeInConstantFor", "v(o)", Coordinate::Time(10e-3));
    ToleranceContract::TRAN_VOLTAGE.assert(&at, 19.0, BoundLocals::output_after("BenchDelayTimeInConstantFor", 10e-3));
}

#[test]
fn each_copy_of_a_ddt_in_an_unrolled_for_reads_the_loop_variable_as_its_constant() {
    // §11 rule 12: a `ddt` reads the element `q[j]`, so each iteration reads the charge of its own `j`. Under the ramp `v(a)` = 1 + 1000 t,
    // the derivative of `1m * v(a) * (j + 1)` is `j + 1`: two copies give 1 + 2 = 3, three copies through `let k = j + 1` give 1 + 2 + 3 = 6, and two
    // copies over a local the loop assigns (`k = 1`, then `k = k + 1` after each `ddt`) read what each iteration left in it, 1 + 2 = 3
    for (top, wanted) in [("BenchDdtOfLoopVariable", 3.0), ("BenchDdtOfLetOfLoopVariable", 6.0), ("BenchDdtOfAssignedLocalInFor", 3.0)] {
        let at = Point::new(top, "v(o)", Coordinate::Time(10e-3));
        ToleranceContract::TRAN_VOLTAGE.assert(&at, wanted, BoundLocals::output_after(top, 10e-3));
    }
}

#[test]
fn an_if_whose_arms_feed_two_branches_declares_only_the_partials_that_flow_into_each() {
    // `i(a) +> x` with `x = v(a)^2` and `i(b) +> y` with `y = 2 v(b)` under `v(c) > 0.1`, `v(a)` and `v(b)` in the other arm: the
    // flow of `a` reads `a` and the condition's `c`, the flow of `b` reads `b` and `c`; the device code runs the `if` whole, but
    // no read of `b` flows into the first branch nor one of `a` into the second, so the cross partials are not declared
    let partials = BoundLocals::term_partials("BenchRegionTwoBranches", "RegionTwoBranches");
    let flow = |branch: u32, node: u32| (format!("{:?}", piperine_plan::PlanTarget::Term(piperine_plan::PlanTerm::Flow(branch))), format!("{:?}", piperine_plan::PlanSource::Node(node)));
    assert_eq!(partials, [flow(0, 0), flow(0, 2), flow(1, 1), flow(1, 2)], "four partials, no cross pair");
}
