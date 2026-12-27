//! A use that makes structure needs one leaf (P2.4): the head of a placement, a connection, the target of a
//! contribution or a definition, the head of an `on` and a stream name chosen by a value later than `const` are refused, and a
//! param that chooses one is structural.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// The source of `Top` with two nodes, a discrete `sig` and a `Sink`, and what each test writes.
struct ChosenUse;

impl ChosenUse {
    /// `Top` holding `items` in its body and `analog` as its `analog` block.
    fn source(items: &str, analog: &str) -> String {
        format!("module Sink(x: Electrical) {{ g: f64 = 1.0; }}\nanalog for Sink {{ i(x, gnd) +> g * v(x); }}\nmodule Top() {{ signal a: Electrical; signal b: Electrical; signal sig: Bit = false; p: f64 = 1.0; {items} }}\nanalog for Top {{ {analog} }}")
    }

    /// The codes and messages of `source`, which must be refused.
    fn refused(source: &str) -> Vec<(String, String)> {
        let found = SourceElaboration::run(source, "Top").expect_err("a choice of structure by a value later than `const`");
        found.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect()
    }
}

#[test]
fn elab03_ac1_template_head_placement_connection_target_contribution_definition() {
    // ELAB-03 AC 1: the template at the head of a placement is `E0362`; a connection, the target of a contribution and the head of
    // an `on` are `E0133`, each naming the use and the value that chooses; an index that does not fold is `E0188`
    let head = ChosenUse::refused(&ChosenUse::source("let t = if sig { Sink { g: 1.0 } } else { Sink { g: 2.0 } }; let s = t(a);", ""));
    assert_eq!(head.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0362"], "{head:?}");
    let connection = ChosenUse::refused(&ChosenUse::source("let s = Sink(if sig { a } else { b });", ""));
    assert_eq!(connection.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0133"], "{connection:?}");
    assert!(connection[0].1.contains("in a connection"), "{connection:?}");
    let target = ChosenUse::refused(&ChosenUse::source("", "v(if v(b) > 0.0 { a } else { b }) +> 1.0;"));
    assert_eq!(target.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0133"], "{target:?}");
    assert!(target[0].1.contains("in the target of a contribution"), "{target:?}");
    // the target of a definition is a place, so only its index can be chosen: one the run gives does not fold
    let definition = ChosenUse::refused("module Top(in at: Bit<u2>) { signal l: [Bit; 4]; l[at] = true; }");
    assert_eq!(definition.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0188"], "{definition:?}");
    assert!(definition[0].1.contains("`l[at]`"), "{definition:?}");
    let carriers = "module Top() { signal sig: Bit = false; signal x: Bit = false; signal y: Bit = false; }";
    let head = ChosenUse::refused(&format!("{carriers}\ndigital for Top {{ on (if sig {{ x }} else {{ y }}).rise() {{ }} }}"));
    assert_eq!(head.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0133"], "{head:?}");
    assert!(head[0].1.contains("in the head of an `on`"), "{head:?}");
    // a stream name is row 5 of B.2.1, a `#[stage(const)]` argument, whose code is `E0188` (`E0602` retired)
    let stream = ChosenUse::refused(&format!("{carriers}\ndigital for Top {{ on sig.rise() {{ emit(if sig {{ \"a\" }} else {{ \"b\" }}); }} }}"));
    assert_eq!(stream.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0188"], "{stream:?}");
}

#[test]
fn elab03_ac2_let_s_sink_p_0_0_else() {
    // ELAB-03 AC 2: a param chooses the connection, so it is accepted and structural
    let ir = SourceElaboration::ir(&ChosenUse::source("let s = Sink(if p > 0.0 { a } else { b });", ""), "Top");
    let top = ir.bodies().find(|body| body.name().starts_with("Top")).expect("a body of Top");
    assert!(top.params().iter().any(|param| param.name == "p" && param.is_structural()), "{}", ir.print_structural());
}

#[test]
fn elab03_ac3_sink_signal_else_written_signal_signal_report() {
    // ELAB-03 AC 3: both arms name one node and the choice is still the run's: the test is the stage, never what the evaluator
    // happens to know
    let found = ChosenUse::refused(&ChosenUse::source("let s = Sink(if sig { a } else { a });", ""));
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0133"], "{found:?}");
}

#[test]
fn an_index_of_nodes_that_reads_a_loop_variable_the_body_assigns_does_not_fold() {
    // §3.9.2, §1.5.12: the variable of a loop that unrolls is a constant of the iteration until the body assigns it; then it is a local
    // of the run, before the assignment as after it, and an index that reads it, itself or through a `let`, is `E0188`
    let source = |body: &str| format!("module M(each: [Electrical; 3]) {{}}\nanalog for M {{ {body} }}\nmodule Top() {{ signal e: [Electrical; 3]; let m = M(e); }}");
    for (body, index) in [
        ("for k in 0usize..2 { k += 1; i(gnd, each[k]) +> 1.0; }", "`k`"),
        ("for k in 0usize..2 { i(gnd, each[k]) +> 1.0; k += 1; }", "`k`"),
        ("for k in 0usize..2 { k += 1; v(each[k + 0], gnd) +> 1.0; }", "`k + 0`"),
        ("for k in 0usize..2 { k += 1; let j = k; i(gnd, each[j]) +> 1.0; }", "`j`"),
        ("let x = 0.0; for k in 0usize..2 { k += 1; x += v(each[k]); } i(gnd, each[0]) +> x;", "`k`"),
    ] {
        let found = ChosenUse::refused(&source(body));
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0188"], "{body}: {found:?}");
        assert!(found[0].1.contains(index), "{body}: {found:?}");
    }
    // one the body does not assign names the node of each iteration
    SourceElaboration::ir(&source("for k in 0usize..2 { i(gnd, each[k + 1]) +> 1.0; }"), "Top");
}
