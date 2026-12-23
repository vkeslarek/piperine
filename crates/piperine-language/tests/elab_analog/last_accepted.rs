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
    // the same read inside a product: only the other factor moves with the probe (the run value is `ddx_of_a_last_accepted_product_moves_with_the_other_factor_only`)
    let product = LastAcceptedDesign::design("v(o, gnd) +> ddx(last_accepted(v(a, gnd)).unwrap_or(0.0) * v(a, gnd), v(a, gnd));");
    let ir = SourceElaboration::ir(&product, "Top");
    assert!(ir.check().is_empty(), "{ir}");
    // `d(l · v)/dv` is `l`: the read itself, `Some` only in a transient step (§14.15.6), the default 0 elsewhere. Re-pinned by
    // T250 (C148): the read is the `Option<f64>` enum and `unwrap_or` the `std` method, inlined where the derivative is taken
    // (`e8` is the read's own node, tested then read)
    let read = "if (analysis(Transient) && (!static())) { \"Option<f64>\"::Some(last_accepted0.value) } else { \"Option<f64>\"::None() }";
    assert!(ir.to_string().contains(&format!("potential +> direct if matches!({read}, \"Option<f64>\"::Some) {{ e8 as variant 1 .0 }} else {{ 0.0 }}")), "{ir}");
    // no direct dependence on its input (§8.3.5): a quantity defined from its own last value is legal feedback
    let feedback = LastAcceptedDesign::design("v(o, gnd) +> last_accepted(v(o, gnd)).unwrap_or(0.0) + v(a, gnd);");
    let ir = SourceElaboration::ir(&feedback, "Top");
    assert!(ir.check().is_empty(), "{ir}");
}

#[test]
fn a_signal_reads_its_own_accepted_past_and_a_module_cycle_stays_e0353() {
    // §6 rule 19, §14.15.3: a signal read in its own contribution through `last_accepted` is legal feedback and stays explicit, so the
    // Meyer step `q = q₋ + (v − v₋) c` elaborates with one site for the charge, whose input reads the site itself
    let meyer = "module M(a: Electrical) { signal q: Charge; c: f64 = 1p; let vgs = v(a, gnd); }\nanalog for M { charge(q) +> match (last_accepted(charge(q)), last_accepted(v(a, gnd))) { (Some(q0), Some(v0)) => q0 + (vgs - v0) * c, _ => c * vgs, }; i(a, gnd) +> ddt(charge(q)); }\nmodule Top() { signal a: Electrical; let m = M { }(a); }";
    let ir = SourceElaboration::ir(meyer, "Top");
    assert!(ir.check().is_empty(), "{ir}");
    let text = ir.to_string();
    assert!(text.contains("last_accepted0") && text.contains("last_accepted1"), "one site per call: {text}");
    // a cycle through a module whose result depends directly on its input (§8.3.6) has no unknown in it
    let direct = "module Twice(x: f64) -> f64 { 2.0 * x }\nmodule M(a: Electrical) { let q = Twice(q) + v(a, gnd); }\nanalog for M { i(a, gnd) +> q; }\nmodule Top() { signal a: Electrical; let m = M { }(a); }";
    let codes = SourceElaboration::codes(&SourceElaboration::run(direct, "Top").expect_err("a cycle with no unknown"));
    assert!(codes.contains(&"E0353".to_string()), "{codes:?}");
    // the read is an `Option<f64>`, no value a contribution takes (§14.15.1)
    let optional = "module M(a: Electrical) { signal q: Tracked; }\nanalog for M { potential(q) +> last_accepted(potential(q)); i(a, gnd) +> v(a, gnd); }\nmodule Top() { signal a: Electrical; let m = M { }(a); }";
    let codes = SourceElaboration::codes(&SourceElaboration::run(optional, "Top").expect_err("an Option contributed as an f64"));
    assert_eq!(codes, ["E0417"], "the value of the contribution is the one diagnostic");
}
