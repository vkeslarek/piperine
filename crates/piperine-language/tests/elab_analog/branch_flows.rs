//! The flow of a branch the module gives no potential contribution, read in `analog` (§11 rule 1, §14.2.3): a local that
//! each flow contribution to the branch adds to where it stands, a leaf under `ddx`, and `E0353` for a contribution that
//! follows a read of its branch flow, its own read included.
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
    // `i(a, gnd)` has no potential contribution: its value is a local of the block that each contribution adds to where it
    // stands, and a read after them reads the local
    let ir = SourceElaboration::ir(&Sources::design("i(a, gnd) +> v(a, gnd) / 1k; i(a, gnd) +> 3.0; v(o, gnd) +> i(a, gnd);"), "Top");
    let text = ir.to_string();
    assert!(text.contains("let flow$0 = 0.0"), "{text}");
    assert!(text.contains("flow$0 += (probe(a, gnd) / 1000.0)"), "{text}");
    assert!(text.contains("flow$0 += 3.0"), "{text}");
    assert!(text.contains("b1.potential +> direct flow$0"), "{text}");
    // read the other way round: the sum, negated
    let reversed = SourceElaboration::ir(&Sources::design("i(a, gnd) +> 3.0; v(o, gnd) +> i(gnd, a);"), "Top");
    assert!(reversed.to_string().contains("b1.potential +> direct (-flow$0)"), "{reversed}");
    // a contribution under an `if` adds where its condition holds
    let guarded = SourceElaboration::ir(&Sources::design("if v(a, gnd) > 0.0 { i(a, gnd) +> 3.0; } v(o, gnd) +> i(a, gnd);"), "Top");
    assert!(guarded.to_string().contains("flow$0 += 3.0"), "{guarded}");
    // under `ddx` it is a leaf contributing 1 against itself, and a derivative that reads its value reads the local
    let ir = SourceElaboration::ir(&Sources::design("i(a, gnd) +> 2.0 * v(a, gnd); v(o, gnd) +> ddx(i(a, gnd) * i(a, gnd), i(a, gnd));"), "Top");
    let text = ir.to_string();
    assert!(text.contains("potential +> direct (flow$0 + e"), "{text}");
}

#[test]
fn a_flow_sum_adds_contributions_in_a_loop_a_match_or_holding_a_site() {
    // a loop adds once per iteration, where it stands
    let looped = SourceElaboration::ir(&Sources::design("for j in 0..3 { i(a, gnd) +> 2.0; } v(o, gnd) +> ddx(i(a, gnd) * 3.0, i(a, gnd));"), "Top");
    let text = looped.to_string();
    assert_eq!(text.matches("flow$0 += ").count(), 3, "{text}");
    assert!(text.contains("potential +> direct 3.0"), "{text}");
    // an arm of a `match` adds in the arm
    let matched = SourceElaboration::ir(&Sources::design("match k > 1.0 { true => { i(a, gnd) +> 5.0; }, false => { i(a, gnd) +> 7.0; } } v(o, gnd) +> i(a, gnd) + ddx(i(a, gnd), i(a, gnd));"), "Top");
    let text = matched.to_string();
    assert!(text.contains("flow$0 += 5.0") && text.contains("flow$0 += 7.0"), "{text}");
    // a contribution that holds a `ddt` makes its site once: the local adds the rate the contribution adds
    let ddt = SourceElaboration::ir(&Sources::design("i(a, gnd) +> ddt(v(a, gnd)); v(o, gnd) +> i(a, gnd) + ddx(i(a, gnd) * v(a, gnd), v(a, gnd));"), "Top");
    let text = ddt.to_string();
    assert!(text.contains("flow$0 += rate(D0)") && !text.contains("D1"), "{text}");
    assert!(text.contains("potential +> direct (flow$0 + flow$0)"), "{text}");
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
fn a_flow_read_before_a_contribution_to_its_branch_is_e0353() {
    // the flow is read after every contribution to it: a read that a contribution follows closes a loop with no unknown
    let early = SourceElaboration::run(&Sources::design("v(o, gnd) +> i(gnd, a); i(a, gnd) +> 3.0;"), "Top").expect_err("a read before the contribution");
    assert_eq!(SourceElaboration::codes(&early), ["E0353"]);
    // in a loop the read that stands before the contribution of the next turn is the same
    let looped = SourceElaboration::run(&Sources::design("for j in 0..2 { v(o, gnd) +> i(a, gnd); i(a, gnd) +> 1.0; }"), "Top").expect_err("a read in a loop");
    assert_eq!(SourceElaboration::codes(&looped), ["E0353"]);
}

#[test]
fn eval08_ac7_i_b_reads_flow_potential_branch_declared() {
    // the branch `(a, o)` is declared by the potential contribution; `i(o, a)` reads its flow the other way round, the
    // negated flow, and `i(a, o)` the flow itself
    let ir = SourceElaboration::ir(&Sources::design("v(a, o) +> 1.0; v(o, gnd) +> i(o, a) + 10.0 * i(a, o);"), "Top");
    let text = ir.to_string();
    assert!(text.contains("b1.potential +> direct ((-flow(b0)) + (10.0 * flow(b0)))"), "{text}");
}
