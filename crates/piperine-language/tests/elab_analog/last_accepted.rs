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
fn a_body_let_reads_its_own_accepted_past_and_a_core_module_cycle_stays_e0353() {
    // §8.2.16, §8.3.5, §14.15.3: a body `let` read in its own value through `last_accepted` is legal feedback, so the Meyer
    // step `q = q₋ + (v − v₋) c` elaborates with one site for the charge, whose input reads the site itself
    let meyer = "module M(a: Electrical) { c: f64 = 1p; let vgs = v(a, gnd); let q = match (last_accepted(q), last_accepted(vgs)) { (Some(q0), Some(v0)) => q0 + (vgs - v0) * c, _ => c * vgs, }; }\nanalog for M { i(a, gnd) +> ddt(q); }\nmodule Top() { signal a: Electrical; let m = M { }(a); }";
    let ir = SourceElaboration::ir(meyer, "Top");
    assert!(ir.check().is_empty(), "{ir}");
    let text = ir.to_string();
    assert!(text.contains("last_accepted0") && text.contains("last_accepted1"), "one site per call: {text}");
    // the same cycle through `ddt`, whose result depends directly on its input (§8.3.6), has no unknown in it
    let direct = "module M(a: Electrical) { let q = ddt(q) + v(a, gnd); }\nanalog for M { i(a, gnd) +> q; }\nmodule Top() { signal a: Electrical; let m = M { }(a); }";
    let codes = SourceElaboration::codes(&SourceElaboration::run(direct, "Top").expect_err("a cycle with no unknown"));
    assert!(codes.contains(&"E0353".to_string()), "{codes:?}");
    // the read is typed as the `f64` the input of `last_accepted` is: a `let` whose value is no `f64` is `E0180` (§14.15.1)
    let optional = "module M(a: Electrical) { let q = last_accepted(q); }\nanalog for M { i(a, gnd) +> v(a, gnd); }\nmodule Top() { signal a: Electrical; let m = M { }(a); }";
    // `let q = last_accepted(q);` is an `Option<f64>` read as the `f64` it feeds
    let codes = SourceElaboration::codes(&SourceElaboration::run(optional, "Top").expect_err("an Option fed back as an f64"));
    assert_eq!(codes, ["E0180"], "the hold is the one diagnostic");
}
