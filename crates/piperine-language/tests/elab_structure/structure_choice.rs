//! A use that makes structure needs one leaf (ELAB-03, P2.4): the head of a placement, a connection and the target of a
//! contribution chosen by a value later than `const` are refused, and a param that chooses one is structural.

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
        found.iter().map(|d| (d.diagnostic.code.clone(), d.diagnostic.message.clone())).collect()
    }
}

#[test]
fn elab03_ac1_template_head_placement_connection_target_contribution_definition() {
    // ELAB-03 AC 1: the template at the head of a placement is `E0362`, a connection and the target of a contribution `E0133`,
    // each naming the value that chooses, the last two the use too
    let head = ChosenUse::refused(&ChosenUse::source("let t = if sig { Sink { g: 1.0 } } else { Sink { g: 2.0 } }; let s = t(a);", ""));
    assert_eq!(head.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0362"], "{head:?}");
    let connection = ChosenUse::refused(&ChosenUse::source("let s = Sink(if sig { a } else { b });", ""));
    assert_eq!(connection.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0133"], "{connection:?}");
    assert!(connection[0].1.contains("in a connection"), "{connection:?}");
    let target = ChosenUse::refused(&ChosenUse::source("", "v(if v(b) > 0.0 { a } else { b }) +> 1.0;"));
    assert_eq!(target.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0133"], "{target:?}");
    assert!(target[0].1.contains("in the target of a contribution"), "{target:?}");
}

#[test]
fn elab03_ac2_let_s_sink_p_0_0_else() {
    // ELAB-03 AC 2: a param chooses the connection, so it is accepted and structural
    let ir = SourceElaboration::ir(&ChosenUse::source("let s = Sink(if p > 0.0 { a } else { b });", ""), "Top");
    let top = ir.bodies().find(|body| body.name().starts_with("Top")).expect("a body of Top");
    assert!(top.params().iter().any(|param| param.name == "p" && param.structural), "{}", ir.print_structural());
}

#[test]
fn elab03_ac3_sink_sig_else_written_sig_signal_report() {
    // ELAB-03 AC 3: both arms name one node and the choice is still the run's: the test is the stage, never what the evaluator
    // happens to know
    let found = ChosenUse::refused(&ChosenUse::source("let s = Sink(if sig { a } else { a });", ""));
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0133"], "{found:?}");
}
