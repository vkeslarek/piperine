//! Scope: the elaboration of `last_accepted` (Part IV §14.15) under `ddx` (§14.2.3): a read of `last_accepted(x)`
//! has tangent 0 against every leaf and no direct dependence on `x` (§8.3.5).

use piperine_language_fixtures::elaboration::SourceElaboration;

/// The sources of the tests.
struct LastAcceptedDesign;

impl LastAcceptedDesign {
    /// The design `M` placed once, whose `analog` block is `body`.
    fn design(body: &str) -> String {
        format!("module M(a: Electrical, o: Electrical) {{ }}\nanalog for M {{ {body} }}\nmodule Top() {{ signal a: Electrical; signal o: Electrical; let m = M {{ }}(a, o); }}")
    }
}

#[test]
fn sm18_ac5_ddx_taken_expression_reads_last_accepted_x() {
    // the derivative of a read of `last_accepted(v(a))` against `v(a)` is the literal zero: the read is one more
    // unknown of the system, never a function of the probe
    let src = LastAcceptedDesign::design("v(o, gnd) +> ddx(last_accepted(v(a, gnd)).unwrap_or(0.0), v(a, gnd));");
    let ir = SourceElaboration::ir(&src, "Top");
    assert!(ir.to_string().contains("potential +> direct 0.0"), "{ir}");
    // the same read inside a product: only the other factor moves with the probe
    let product = LastAcceptedDesign::design("v(o, gnd) +> ddx(last_accepted(v(a, gnd)).unwrap_or(0.0) * v(a, gnd), v(a, gnd));");
    let ir = SourceElaboration::ir(&product, "Top");
    assert!(ir.check().is_empty(), "{ir}");
    // no direct dependence on its input (§8.3.5): a quantity defined from its own last value is legal feedback
    let feedback = LastAcceptedDesign::design("v(o, gnd) +> last_accepted(v(o, gnd)).unwrap_or(0.0) + v(a, gnd);");
    let ir = SourceElaboration::ir(&feedback, "Top");
    assert!(ir.check().is_empty(), "{ir}");
}
