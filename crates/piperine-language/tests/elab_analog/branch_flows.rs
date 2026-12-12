//! The flow of a branch the module gives no potential contribution, read in `analog` (§11 rule 1, §14.2.3): the sum of the
//! module's flow contributions to it, a leaf under `ddx`, and `E0353` for a contribution that reads its own branch flow.
//! Each source is a module `M` placed by `Top`.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// The sources of the tests.
struct Sources;

impl Sources {
    /// The design `M` placed once, whose `analog` block is `body`.
    fn design(body: &str) -> String {
        format!("module M(a: Electrical, o: Electrical) {{ k: f64 = 2.0; }}\nanalog for M {{ {body} }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; let m = M {{ }}(a, o); }}")
    }
}

#[test]
fn eval08_ac6_flow_branch_no_potential_contribution_read_give() {
    // `i(a, gnd)` has no potential contribution: its value is the sum of the two flow contributions, in the order written,
    // wherever the read stands
    let ir = SourceElaboration::ir(&Sources::design("i(a, gnd) +> v(a, gnd) / 1k; i(a, gnd) +> 3.0; v(o, gnd) +> i(a, gnd);"), "Top");
    let text = ir.to_string();
    assert!(text.contains("((0.0 + (probe(a, gnd) / 1000.0)) + 3.0)"), "{text}");
    // read before the contributions are written, and reversed: the sum of the branch, negated
    let early = SourceElaboration::ir(&Sources::design("v(o, gnd) +> i(gnd, a); i(a, gnd) +> 3.0;"), "Top");
    assert!(early.to_string().contains("(0.0 + (-3.0))"), "{early}");
    // a contribution under an `if` counts where its condition holds
    let guarded = SourceElaboration::ir(&Sources::design("if v(a, gnd) > 0.0 { i(a, gnd) +> 3.0; } v(o, gnd) +> i(a, gnd);"), "Top");
    assert!(guarded.to_string().contains("(0.0 + if"), "{guarded}");
    // under `ddx` it is a leaf contributing 1 against itself, and a derivative that reads its value reads the sum
    let ir = SourceElaboration::ir(&Sources::design("i(a, gnd) +> 2.0 * v(a, gnd); v(o, gnd) +> ddx(i(a, gnd) * i(a, gnd), i(a, gnd));"), "Top");
    let text = ir.to_string();
    assert!(text.contains("potential +> direct ((0.0 + (2.0 * probe(a, gnd))) + e13)"), "{text}");
}

#[test]
fn edge8_contribution_branch_reads_flow_branch_branch_has() {
    // a contribution to a branch that reads the flow of that branch, which has no potential contribution, is a cycle with
    // no unknown in it
    let direct = SourceElaboration::run(&Sources::design("i(a, gnd) +> 2.0 * i(a, gnd);"), "Top").expect_err("a flow read by its own contribution");
    assert_eq!(SourceElaboration::codes(&direct), ["E0353"], "{:?}", direct.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
    // through another branch with no potential contribution
    let around = SourceElaboration::run(&Sources::design("i(a, gnd) +> i(o, gnd); i(o, gnd) +> i(a, gnd);"), "Top").expect_err("a cycle of two flows");
    assert!(SourceElaboration::codes(&around).iter().all(|code| *code == "E0353"), "{:?}", SourceElaboration::codes(&around));
    // a branch with a potential contribution has the flow of its unknown: no cycle
    assert!(SourceElaboration::run(&Sources::design("v(a, gnd) +> 1.0; i(o, gnd) +> 2.0 * i(a, gnd);"), "Top").is_ok());
}

#[test]
fn eval08_ac7_i_b_reads_flow_potential_branch_declared() {
    // the branch `(a, o)` is declared by the potential contribution; `i(o, a)` reads its flow the other way round, the
    // negated flow, and `i(a, o)` the flow itself
    let ir = SourceElaboration::ir(&Sources::design("v(a, o) +> 1.0; v(o, gnd) +> i(o, a) + 10.0 * i(a, o);"), "Top");
    let text = ir.to_string();
    assert!(text.contains("b1.potential +> direct ((-flow(b0)) + (10.0 * flow(b0)))"), "{text}");
}
