//! Scope: the forms the `Analog` family of the refusal table held (spec-closure): what the specification accepts elaborates, and
//! what it forbids has the code of its rule, never `P0001`.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// The sources of the family's rows.
struct AnalogRows;

impl AnalogRows {
    /// The structure of the design of `body`, the `analog` block of a `Top` with a node `a` and the params `items`.
    fn structure(items: &str, body: &str) -> String {
        let src = format!("module Top() {{ {items} signal a: Electrical; }}\nanalog for Top {{ {body} v(a, gnd) +> 1.0; }}");
        SourceElaboration::ir(&src, "Top").print_structural()
    }
}

#[test]
fn a_phase_is_any_option_and_none_is_zero() {
    // §14.3.1: `phase` is in radians; left out, it is 0. Whichever way the `f64?` is written, `Some(x)` is `x` and `None` is no phase
    for (phase, wanted) in [("0.5", "ac_stim S0 (1.0, phase 0.5)"), ("Some(0.5)", "ac_stim S0 (1.0, phase 0.5)"), ("None", "ac_stim S0 (1.0)"), ("if true { Some(0.5) } else { None }", "ac_stim S0 (1.0, phase 0.5)")] {
        let text = AnalogRows::structure("", &format!("let s = ac_stim(1.0, {phase});"));
        assert!(text.contains(wanted), "{phase}: {text}");
    }
    // one the run decides is its payload or 0
    let text = AnalogRows::structure("", "let s = ac_stim(1.0, if v(a) > 0.0 { Some(0.25) } else { None });");
    assert!(text.contains("ac_stim S0 (1.0, phase "), "{text}");
    AnalogRows::structure("ph: f64? = None;", "let s = ac_stim(1.0, ph);");
}
