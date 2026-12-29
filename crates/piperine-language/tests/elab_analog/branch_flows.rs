//! The flow of a branch the module gives no potential contribution, read in `analog` (§11 rule 1, §14.2.3): a local that
//! each flow contribution to the branch adds to where it stands, a leaf under `ddx`, and `E0353` for a contribution that
//! depends on the flow of its own branch.
//! Each source is a module `M` placed by `Top`.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// The sources of the tests.
struct Sources;

impl Sources {
    /// The design `M` placed once, whose `analog` block is `body`.
    fn design(body: &str) -> String {
        format!("module M(a: Electrical, o: Electrical) {{ k: f64 = 2.0; }}\nanalog for M {{ {body} }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; let m = M {{ }}(a, o); }}")
    }

    /// The same design with a signal `held` of `Tracked`, which `body` contributes to once: what an operator with a memory reads.
    fn holding(body: &str) -> String {
        Self::design(body).replace("{ k: f64 = 2.0; }", "{ signal held: Tracked; k: f64 = 2.0; }")
    }
}

#[test]
fn eval08_ac6_flow_branch_no_potential_contribution_read_give() {
    // `i(a, gnd)` has no potential contribution: its value is a local of the block that each contribution adds to where it
    // stands, and a read after them reads the local
    let ir = SourceElaboration::ir(&Sources::design("i(a, gnd) +> v(a, gnd) / 1k; i(a, gnd) +> 3.0; v(o, gnd) +> i(a, gnd);"), "Top");
    let text = ir.to_string();
    assert!(text.contains("let flow$0 = 0.0"), "{text}");
    // the contribution and the sum read one local, so the term is computed once
    assert!(text.contains("let term = (probe(a, gnd) / 1000.0)") && text.contains("flow$0 += term"), "{text}");
    assert!(text.contains("flow$0 += 3.0"), "{text}");
    assert!(text.contains("b1.potential +> direct flow$0"), "{text}");
    // read the other way round than the contribution: the sum of the branch as the read names it
    let reversed = SourceElaboration::ir(&Sources::design("i(a, gnd) +> 3.0; v(o, gnd) +> i(gnd, a);"), "Top");
    let text = reversed.to_string();
    assert!(text.contains("flow$0 += (-3.0)") && text.contains("b1.potential +> direct flow$0"), "{text}");
    // a contribution under an `if` adds where its condition holds
    let guarded = SourceElaboration::ir(&Sources::design("if v(a, gnd) > 0.0 { i(a, gnd) +> 3.0; } v(o, gnd) +> i(a, gnd);"), "Top");
    assert!(guarded.to_string().contains("if (probe(a, gnd) > 0.0) { flow$0 += 3.0;"), "the add stands under the condition: {guarded}");
    // under `ddx` it is a leaf contributing 1 against itself, and a derivative that reads its value reads the local
    let ir = SourceElaboration::ir(&Sources::design("i(a, gnd) +> 2.0 * v(a, gnd); v(o, gnd) +> ddx(i(a, gnd) * i(a, gnd), i(a, gnd));"), "Top");
    let text = ir.to_string();
    assert!(text.contains("potential +> direct (flow$0 + flow$0)"), "{text}");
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
    // a contribution that holds a `ddt` makes its site once: the sum and the contribution read the rate of the branch (§14 rule 3a)
    let ddt = SourceElaboration::ir(&Sources::design("i(a, gnd) +> ddt(a, gnd); v(o, gnd) +> i(a, gnd) + ddx(i(a, gnd) * v(a, gnd), v(a, gnd));"), "Top");
    let text = ddt.to_string();
    assert!(text.contains("flow$0 += derivative0.value") && text.contains("b0.flow +> direct derivative0.value") && !text.contains("derivative1"), "{text}");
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
fn a_flow_read_stands_wherever_the_contributions_do() {
    // the flow is the sum of every contribution: a read written before the contributions reads the local after the adds
    let early = SourceElaboration::ir(&Sources::design("v(o, gnd) +> i(gnd, a); i(a, gnd) +> 3.0;"), "Top");
    let text = early.to_string();
    let (add, read) = (text.find("flow$0 += (-3.0)").expect(&text), text.find("potential +> direct flow$0").expect(&text));
    assert!(add < read, "{text}");
    // in a loop the reads that stand before the contributions of a later turn read the whole sum
    let looped = SourceElaboration::ir(&Sources::design("for j in 0..2 { v(o, gnd) +> i(a, gnd); i(a, gnd) +> 1.0; }"), "Top");
    let text = looped.to_string();
    assert_eq!(text.matches("flow$0 += 1.0").count(), 2, "{text}");
    assert!(text.rfind("flow$0 += 1.0") < text.find("potential +> direct flow$0"), "{text}");
    // a read in the `then` arm and a contribution in the `else` arm: the arms are two paths, no cycle
    let arms = SourceElaboration::ir(&Sources::design("if v(a, gnd) > 1.0 { i(o, gnd) +> i(a, gnd); } else { i(a, gnd) +> 7.0; }"), "Top");
    assert!(arms.to_string().contains("flow$0 += 7.0"), "{arms}");
}

#[test]
fn a_read_and_an_add_on_one_path_give_the_sum_and_only_a_true_cycle_is_e0353() {
    // a read then an add in one arm: the add runs first inside the arm, and the other contributions come before the arm
    let src = Sources::design("if v(a, gnd) > 0.5 { i(o, gnd) +> i(a, gnd); i(a, gnd) +> 2.0; } i(a, gnd) +> 3.0;");
    let text = SourceElaboration::ir(&src, "Top").to_string();
    let (second, first, read) = (text.rfind("flow$0 += 2.0").expect(&text), text.find("flow$0 += 3.0").expect(&text), text.find("direct flow$0").expect(&text));
    assert!(first < second && second < read, "the add outside the arm, then the add in the arm, then the read in the arm: {text}");
    // a nested loop of contributions around the read
    let nested = Sources::design("for j in 0..2 { for k in 0..2 { i(a, gnd) +> 1.0; } } i(o, gnd) +> i(a, gnd);");
    let text = SourceElaboration::ir(&nested, "Top").to_string();
    assert_eq!(text.matches("flow$0 += 1.0").count(), 4, "{text}");
    // the condition reads the flow the arm adds to: a true cycle
    let cycle = SourceElaboration::run(&Sources::design("if i(a, gnd) > 0.5 { i(a, gnd) +> 2.0; }"), "Top").expect_err("a cycle");
    assert_eq!(SourceElaboration::codes(&cycle), ["E0353"]);
}

#[test]
fn a_trace_reads_the_whole_flow_and_no_trace_moves_across_another() {
    // §11 rule 1: the add stands in a statement that traces after the trace that reads the flow, so that statement leaves its trace:
    // the add under the condition, the first trace, then the second under the condition again. The term is added once
    let src = Sources::design("emit(\"t\", v: i(a, gnd)); if v(a, gnd) > 0.5 { emit(\"t\", v: 2.0); i(a, gnd) +> 1.0; }");
    let text = SourceElaboration::ir(&src, "Top").to_string();
    assert_eq!((text.matches("flow$0 += 1.0").count(), text.matches("if (probe(a, gnd) > 0.5)").count()), (1, 2), "{text}");
    let (add, second_condition) = (text.find("flow$0 += 1.0").expect(&text), text.rfind("if (probe(a, gnd) > 0.5)").expect(&text));
    assert!(add < second_condition, "{text}");
    // a trace that no add depends on stays where it stands, and an add among traces moves only past what reads it
    let src = Sources::design("emit(\"t\", v: 1.0); if v(a, gnd) > 0.5 { emit(\"t\", v: 2.0); i(a, gnd) +> 1.0; } i(o, gnd) +> i(a, gnd);");
    let text = SourceElaboration::ir(&src, "Top").to_string();
    assert_eq!(text.matches("if (probe(a, gnd) > 0.5)").count(), 1, "nothing is taken apart: {text}");
    // a contribution that depends on the flow is a cycle still, whatever traces stand beside it
    let cycle = Sources::design("emit(\"t\", v: i(a, gnd)); if k > 1.0 { emit(\"t\", v: 2.0); i(a, gnd) +> i(o, gnd); } i(o, gnd) +> i(a, gnd);");
    let found = SourceElaboration::run(&cycle, "Top").expect_err("a cycle of two flows");
    assert_eq!(SourceElaboration::codes(&found), ["E0353"]);
}

#[test]
fn eval08_ac7_i_b_reads_flow_potential_branch_declared() {
    // the branch `(a, o)` is declared by the potential contribution; `i(o, a)` reads its flow the other way round, the
    // negated flow, and `i(a, o)` the flow itself
    let ir = SourceElaboration::ir(&Sources::design("v(a, o) +> 1.0; v(o, gnd) +> i(o, a) + 10.0 * i(a, o);"), "Top");
    let text = ir.to_string();
    assert!(text.contains("b1.potential +> direct ((-flow(b0)) + (10.0 * flow(b0)))"), "{text}");
}

#[test]
fn a_flow_read_inside_the_input_of_a_core_module_is_the_sum_and_a_true_cycle_stays_e0353() {
    // the signal `ddt` and `delay` read holds the sum the block holds of the flow, as the block reads it: no cycle, no `E0353`
    let read = SourceElaboration::run(&Sources::holding("potential(held) +> i(a, gnd); v(o, gnd) +> ddt(held) + delay(held, 1n); i(a, gnd) +> 1.0;"), "Top");
    assert!(read.is_ok(), "{:?}", read.err().map(|found| found.iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>()));
    // a contribution that reads the past of the flow it adds to has the signal for its unknown: no cycle
    assert!(SourceElaboration::run(&Sources::holding("potential(held) +> i(a, gnd); i(a, gnd) +> ddt(held);"), "Top").is_ok());
    // and one that reads the flow itself beside it is a cycle with no unknown in it
    let cycle = SourceElaboration::run(&Sources::holding("potential(held) +> i(a, gnd); i(a, gnd) +> ddt(held) + 2.0 * i(a, gnd);"), "Top").expect_err("a flow read by its own contribution");
    assert_eq!(SourceElaboration::codes(&cycle), ["E0353"]);
}

#[test]
fn a_flow_read_in_a_guard_of_a_contribution_to_the_same_branch_is_e0353() {
    let cycle = SourceElaboration::run(&Sources::holding("potential(held) +> i(a, gnd); if i(a, gnd) > 0.5 { i(a, gnd) +> 2.0; } v(o, gnd) +> ddt(held);"), "Top").expect_err("a guard that reads the sum it guards");
    assert!(!SourceElaboration::codes(&cycle).is_empty() && SourceElaboration::codes(&cycle).iter().all(|code| code == "E0353"), "{cycle:?}");
}

#[test]
fn a_contribution_to_a_flow_a_primitive_reads_may_bind_a_local() {
    // the density of the `noise` is computed in the block, after the sum: what a contribution binds is in reach
    let ir = SourceElaboration::ir(&Sources::design("i(a, gnd) +> { let t = 1.0; let n = 0; while n < 3 { t = t * 2.0; n += 1; } t }; i(o, gnd) +> noise(i(a, gnd));"), "Top");
    let text = ir.to_string();
    let (add, density) = (text.find("flow$0 += term").expect(&text), text.find("let noise0_density = flow$0").expect(&text));
    assert!(add < density, "{text}");
}

#[test]
fn a_local_assigned_again_holds_two_values_and_closes_no_cycle() {
    // `i(o)` reads the first `x`, and the flow it reads takes the second: the first stands in a local of its own
    let ir = SourceElaboration::ir(&Sources::design("let x = k; i(o, gnd) +> i(a, gnd) * x; x = 3.0; i(a, gnd) +> x;"), "Top");
    let text = ir.to_string();
    let (add, read) = (text.find("flow$0 += ").expect(&text), text.find("(flow$0 * ").expect(&text));
    assert!(add < read, "the contribution to the flow, then its read: {text}");
    // a value that depends on the flow, overwritten before the contribution to it
    let overwritten = "let x = 2.0 * i(a, gnd); i(o, gnd) +> x; x = 3.0; i(a, gnd) +> x;";
    // a conditional write starts from what the local held, and a local of the block around an arm keeps its last value
    let conditional = "let x = 1.0; i(o, gnd) +> i(a, gnd) * x; if v(a, gnd) > 0.5 { x = 3.0; } i(a, gnd) +> x;";
    let around = "let x = 1.0; if v(a, gnd) > 0.5 { i(o, gnd) +> i(a, gnd) * x; x = 3.0; i(a, gnd) +> x; } v(o, a) +> x;";
    for body in [overwritten, conditional, around] {
        let found = SourceElaboration::run(&Sources::design(body), "Top");
        assert!(found.is_ok(), "`{body}`: {:?}", found.err().map(|found| found.iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>()));
    }
    // the second value depends on the flow it is contributed to: a cycle, whatever the local held before
    for body in ["let x = 1.0; x = i(a, gnd) * x; i(a, gnd) +> x;", "let x = i(a, gnd); i(o, gnd) +> x; x += 1.0; i(a, gnd) +> x;"] {
        let found = SourceElaboration::run(&Sources::design(body), "Top").expect_err(body);
        assert_eq!(SourceElaboration::codes(&found), ["E0353"], "`{body}`");
    }
}

#[test]
fn a_statement_taken_apart_evaluates_its_condition_once_and_a_true_cycle_in_it_is_e0353() {
    let src = Sources::design("let x = k; if v(a, gnd) > 0.5 { i(o, gnd) +> i(a, gnd) * x; x = 3.0; } i(a, gnd) +> x;");
    let text = SourceElaboration::ir(&src, "Top").to_string();
    assert_eq!(text.matches("(probe(a, gnd) > 0.5)").count(), 1, "the condition is held in a local: {text}");
    assert_eq!(text.matches(".flow +> direct").count(), 2, "each contribution is made once: {text}");
    // what the arm or the turn writes depends on the flow the later contribution adds it to
    let cycles = [
        "let x = 1.0; if k > 1.0 { i(o, gnd) +> i(a, gnd) * x; x = i(a, gnd); } i(a, gnd) +> x;",
        "let x = 1.0; if i(a, gnd) > 1.0 { x = 3.0; } i(a, gnd) +> x;",
        "let x = 1.0; let n = 0; while n < 3 { x = i(a, gnd) * x; n = n + 1; } i(a, gnd) +> x;",
        "for n in 0..3 { i(a, gnd) +> 0.5 * i(a, gnd); }",
    ];
    for body in cycles {
        let found = SourceElaboration::run(&Sources::design(body), "Top").expect_err(body);
        assert_eq!(SourceElaboration::codes(&found), ["E0353"], "`{body}`");
    }
}

#[test]
fn a_module_with_a_result_reads_no_flow_where_it_contributes_none() {
    // §11 rule 4: a branch with no contribution has no flow, whatever the module of the read has besides
    let design = |rest: &str| format!("module F(x: Electrical, y: Electrical) -> f64 {{ i(x) }}\n{rest}\nmodule Top() {{ signal a: Electrical; signal b: Electrical; let f = F(a, b); }}\nanalog for Top {{ v(a) +> 1.0; v(b) +> 2.0 + f; }}");
    for rest in ["", "analog for F {}", "analog for F { i(y) +> 1.0; }", "analog for F { for n in 0..0 { i(x) +> 1.0; } }"] {
        let text = SourceElaboration::ir(&design(rest), "Top").to_string();
        assert_eq!(text.matches("let flow$").count(), 1, "one local that starts at 0 stands for the flow: {text}");
        assert!(!text.contains("flow$0 +="), "{text}");
    }
}

#[test]
fn a_flow_a_placed_module_contributes_to_is_added_before_its_placer_reads_it() {
    // §11 rule 1: the block of `Top` is written first and reads the flow the block of `F` adds to, so the add stands ahead of the read
    let design = |block: &str| format!("module F(x: Electrical, y: Electrical) -> f64 {{ i(x) }}\nanalog for F {{ {block} }}\nmodule Top() {{ signal a: Electrical; signal b: Electrical; let f = F(a, b); }}\nanalog for Top {{ v(a) +> 1.0; v(b) +> 2.0 + f; }}");
    for (block, added) in [("i(x) +> 3.0;", "flow$0 += 3.0"), ("i(gnd, x) +> 3.0;", "flow$0 += (-3.0)"), ("if v(y) > 0.0 { i(gnd, x) +> 3.0; }", "flow$0 += (-3.0)")] {
        let text = SourceElaboration::ir(&design(block), "Top").to_string();
        assert_eq!(text.matches("let flow$").count(), 1, "one local holds the sum: {text}");
        let block: Vec<&str> = text.lines().skip_while(|line| !line.contains("let flow$0 = 0.0")).skip(1).filter(|line| line.contains("flow$0")).collect();
        assert!(block.len() > 1 && block[0].contains(added), "the add stands ahead of every read: {text}");
    }
}

#[test]
fn a_flow_that_depends_on_itself_through_another_module_is_a_circle() {
    // §11 rule 1: each module contributes what the other reads of its flow, with no unknown between the two
    let design = |second: &str| format!("module G(x: Electrical, n: f64) -> f64 {{ i(x) }}\nanalog for G {{ i(x) +> n; }}\nmodule Top() {{ signal a: Electrical; signal b: Electrical; let f = G(a, h); let h = G(b, {second}); }}\nanalog for Top {{ v(a) +> 1.0; v(b) +> f; }}");
    let found = SourceElaboration::run(&design("f"), "Top").expect_err("a circle");
    assert_eq!(SourceElaboration::codes(&found), ["E0353"]);
    // the same two modules with the second fed by a constant are none
    SourceElaboration::ir(&design("2.0"), "Top");
}

#[test]
fn a_value_written_inside_a_statement_has_a_place_of_its_own() {
    // §11 rule 1: an arm an inner `if` closes, an arm that reads a local and then gives it the flow, a condition and a field that assign
    for body in [
        "let n = 0.0; if k > 1.0 { n = 2.0; if i(a, gnd) > 1.0 { i(o, gnd) +> 1.0; } } i(a, gnd) +> n;",
        "let n = 2.0; let c = 0.0; if k > 1.0 { c = 2.0 * n; n = i(a, gnd); } i(a, gnd) +> c; i(o, gnd) +> n;",
        "let n = 1.0; if { n += 1.0; i(a, gnd) > n } { i(o, gnd) +> 1.0; } i(a, gnd) +> n;",
        "let n = 1.0; emit(\"t\", v: { n += 1.0; n + i(a, gnd) }); i(a, gnd) +> n;",
    ] {
        let found = SourceElaboration::run(&Sources::design(body), "Top");
        assert!(found.is_ok(), "{body}: {:?}", found.err().map(|found| found.iter().map(|d| d.diagnostic.message.clone()).collect::<Vec<_>>()));
    }
    // a value that waits for the flow and reaches a contribution to it is a cycle, whatever its place
    for body in [
        "let n = 2.0; let c = 0.0; if k > 1.0 { n = i(a, gnd); c = 2.0 * n; } i(a, gnd) +> c;",
        "let n = 0.0; if k > 1.0 { n = 2.0; if i(a, gnd) > 1.0 { n = 3.0; } } i(a, gnd) +> n;",
        "let n = 1.0; if { n += i(a, gnd); n > 1.0 } { i(o, gnd) +> 1.0; } i(a, gnd) +> n;",
    ] {
        let found = SourceElaboration::run(&Sources::design(body), "Top").expect_err("a cycle");
        assert_eq!(SourceElaboration::codes(&found), ["E0353"], "{body}");
    }
}

/// A child `R` that contributes `2 · v(p)` to its branch, placed by `Top` as `r`.
struct ContributingChild;

impl ContributingChild {
    /// The design where `R` has the items `items` and `Top` the items `read` and the drive `drawn`.
    fn design(items: &str, read: &str, drawn: &str) -> String {
        format!("module H(x: f64) -> f64 {{ 3.0 * x }}\nmodule R(p: Electrical) {{ {items} }}\nanalog for R {{ i(p) +> 2.0 * v(p); }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; let r = R(a); {read} }}\nanalog for Top {{ v(a) +> 1.0; i(o) +> v(o) - {drawn}; }}")
    }

    /// How many contributions the body of `R` holds in `design`.
    fn contributions(design: &str) -> usize {
        let ir = SourceElaboration::ir(design, "Top");
        let body = ir.bodies().find(|body| body.name().starts_with('R')).expect("the body R");
        body.branches().len()
    }
}

#[test]
fn a_child_gives_its_parent_the_flow_a_body_let_reads_through_one_node() {
    // §8.2.8: the flow is the child's alone, so the child contributes the value to a node the parent probes
    let let_of_the_flow = "pub let z = i(p);";
    assert_eq!(ContributingChild::contributions(&ContributingChild::design(let_of_the_flow, "", "0.0")), 1, "a `let` no parent reads costs nothing");
    assert_eq!(ContributingChild::contributions(&ContributingChild::design(let_of_the_flow, "", "r.z")), 2);
    assert_eq!(ContributingChild::contributions(&ContributingChild::design(let_of_the_flow, "let q = 2.0 * r.z;", "r.z * r.z")), 2, "read three times, it has one node");
    // each part of a composite and each iteration of a generation has its own
    assert_eq!(ContributingChild::contributions(&ContributingChild::design("pub let z = (i(p), 1.0);", "", "r.z.0")), 3);
    assert_eq!(ContributingChild::contributions(&ContributingChild::design("for k in 0..3 { pub let z = i(p) * (k as f64); }", "", "r.z[1]")), 4);
}

#[test]
fn what_a_child_cannot_give_through_a_node_is_refused_by_name() {
    let refused = |items: &str, drawn: &str| {
        let found = SourceElaboration::run(&ContributingChild::design(items, "", drawn), "Top").expect_err(drawn);
        SourceElaboration::codes(&found).into_iter().map(|code| code.to_string()).collect::<Vec<String>>()
    };
    // a part that is no `f64` has no potential (§8.2.8)
    assert_eq!(refused("pub let z = i(p) > 1.0;", "if r.z { 1.0 } else { 0.0 }"), ["E0460"]);
    // a derivative through a value the child alone computes (§14.2.3)
    assert_eq!(refused("pub let z = i(p);", "ddx(r.z, v(a))"), ["E0459"]);
    // an operand of an operator the child places is no `let` (GAPS L125)
    assert_eq!(refused("pub let h = H(i(p));", "r.h.x"), ["E0353"]);
}
