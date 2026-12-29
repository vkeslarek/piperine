//! `gnd` in the elaborator (§6 rule 1): the reference node of every continuous nature wherever a value name is read, in
//! a `fn` included. A probe with `gnd` first is the negated potential of the other node, a probe of `gnd` alone reads 0.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// The design `Reader` drives its output `o` with what `read` writes of its node `a`, placed by `Top`; `items` holds the
/// declarations `read` names.
struct GroundReader;

impl GroundReader {
    /// The source of the design.
    fn source(items: &str, read: &str) -> String {
        format!(
            "{items}\nmodule Reader(a: Electrical, o: VSignal) {{ }}\nanalog for Reader {{ potential(o) +> {read}; }}\n\
             module Top() {{ signal a: Electrical; signal o: VSignal; let r = Reader(a, o); }}\n"
        )
    }

    /// The IR text of the design.
    fn ir(items: &str, read: &str) -> String {
        SourceElaboration::ir(&Self::source(items, read), "Top").to_string()
    }

    /// The codes the design is refused with; empty when it elaborates.
    fn codes(items: &str, read: &str) -> Vec<String> {
        SourceElaboration::run(&Self::source(items, read), "Top").err().map(|found| SourceElaboration::codes(&found)).unwrap_or_default()
    }
}

#[test]
fn name05_ac1_gnd_read_where_value_name_read_fn() {
    // a probe function that names `gnd` in its body probes the reference node: its call is the probe of the branch the
    // arguments name against `gnd`, with no `E0450` for a probe of a `fn`
    let helper = "fn against_ground<N: Potential<Voltage>>(a: N) -> f64 { potential(a, gnd) }\n\
                  fn from_ground<N: Potential<Voltage>>(a: N) -> f64 { potential(gnd, a) }";
    let against = GroundReader::ir(helper, "against_ground(a)");
    assert!(against.contains("e0: f64 = probe n0 gnd"), "`gnd` second in a `fn` is the reference node: {against}");
    let from = GroundReader::ir(helper, "from_ground(a)");
    assert!(from.contains("e0: f64 = probe gnd n0"), "`gnd` first in a `fn` is the reference node: {from}");
    // read where any value name is read, `gnd` held in a `let` is the reference node as well
    let held = GroundReader::ir("", "{ let reference = gnd; potential(a, reference) }");
    assert!(held.contains("probe n0 gnd"), "{held}");
}

#[test]
fn name05_ac4_model_writes_v_gnd_give_negated_potential() {
    let negated = GroundReader::ir("", "v(gnd, a)");
    assert!(negated.contains("probe gnd n0"), "`v(gnd, a)` is the branch `(gnd, a)`, read as the negated potential of `a`: {negated}");
    let zero = GroundReader::ir("", "v(gnd)");
    assert!(zero.contains("e0: f64 = probe gnd gnd"), "`v(gnd)` is the probe of the branch `(gnd, gnd)`, which reads 0.0 (§6 rule 9): {zero}");
}

#[test]
fn a_none_second_node_is_the_node_left_out_however_it_is_spelt() {
    // §3.2.10, §14.1: the second node of a branch is an optional reference; `None` written for it is the node left out, in place or
    // in a `fn`: the branch `(a, gnd)` (re-pinned from `E0180`, finding 31)
    let left_out = GroundReader::ir("", "v(a)");
    assert!(left_out.contains("e0: f64 = probe n0 gnd"), "{left_out}");
    assert_eq!(GroundReader::ir("", "v(a, gnd)"), left_out);
    for spelling in ["None", "(None)", "{ None }"] {
        // the branch of the body, not the whole text: writing `None` also names the optional type in the table
        let written = GroundReader::ir("", &format!("v(a, {spelling})"));
        assert!(written.contains("e0: f64 = probe n0 gnd") && !written.contains("e1: f64 = probe"), "in place, {spelling}: {written}");
        let helper = format!("fn grounded<N: Potential<Voltage>>(a: N) -> f64 {{ potential(a, {spelling}) }}");
        assert_eq!(GroundReader::codes(&helper, "grounded(a)"), Vec::<String>::new(), "in a `fn`, {spelling}");
    }
}

