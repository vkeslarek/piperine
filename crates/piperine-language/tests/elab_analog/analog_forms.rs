//! Scope: the forms the `Analog` family of the refusal table held (spec-closure): what the specification accepts elaborates, and
//! what it forbids has the code of its rule, never `P0001`.

use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::refusals::ElaborationRefusals;

/// The sources of the family's rows.
struct AnalogRows;

impl AnalogRows {
    /// The structure of the design of `body`, the `analog` block of a `Top` with a node `a` and the params `items`.
    fn structure(items: &str, body: &str) -> String {
        let src = format!("module Top() {{ {items} signal a: Electrical; }}\nanalog for Top {{ {body} v(a, gnd) +> 1.0; }}");
        SourceElaboration::ir(&src, "Top").print_structural()
    }

    /// The design of `behavior`, a behavior block or a function and a block, over a `Top` of nodes and bits.
    fn mixed(behavior: &str) -> String {
        format!("module Top() {{ signal a: Electrical; signal b: Electrical; signal c: Bit = false; signal d: Bit = false; signal q: Bit<u8> = 0; }}\n{behavior}")
    }

    /// The `analog` block of [`Self::mixed`] with `body` in it.
    fn analog(body: &str) -> String {
        Self::mixed(&format!("analog for Top {{ {body} i(a, gnd) +> v(a); }}"))
    }

    /// Elaborating `src` is refused with the one code `code`.
    fn refused(src: &str, code: &str) {
        let found = ElaborationRefusals::of(src);
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), [code], "{src}\n{found:?}");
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

#[test]
fn ref05_ac1_row_analog_family_names_form_spec_makes() {
    // REF-05 AC 1: what the specification accepts elaborates
    for src in [
        // a node is chosen by any expression that gives one, and a node left out is ground (§1.4.7, §9.1, §3.2.8)
        AnalogRows::analog("let z = v({ a });"),
        AnalogRows::analog("let z = v(match 1 { 1 => a, _ => gnd });"),
        AnalogRows::analog("let z = v(a);"),
        // a name of a noise source is any `str?` of stage `const` (§14.3)
        AnalogRows::analog("i(a, gnd) +> white_noise(1.0, None); i(a, gnd) +> white_noise(1.0, Some(\"x\"));"),
        // `bound_step` runs in a closure given to a method (§14.3)
        AnalogRows::analog("let z = Some(1.0e-6).map(|x| { bound_step(x); x });"),
        // the head of a guard is any expression that gives an `Event` (§13 rule 1)
        AnalogRows::mixed("digital for Top { on loop { break c.rise() } { q <- 1; } }"),
        AnalogRows::mixed("digital for Top { on { let e = c.rise(); for k in 0..2 { } e } { q <- 1; } }"),
    ] {
        assert_eq!(ElaborationRefusals::of(&src), [], "{src}");
    }
    // and what it forbids has the code of its rule
    for (src, code) in [
        // node and probe arguments
        // re-pinned (§5.3.12, finding 5 of the carriers lane): a value in the place of the carrier is an unsatisfied bound
        (AnalogRows::analog("let z = v(1.0);"), "E0187"),
        (AnalogRows::analog("let z = v(a, b, a);"), "E0141"),
        (AnalogRows::analog("1.0 +> 2.0;"), "E0410"),
        // a node is named where it is bound, and one a loop of the run chooses is chosen by the run (§1.4.7, §3.1.5)
        (AnalogRows::analog("let n = a; n = b;"), "E0133"),
        (AnalogRows::analog("let n; n = a;"), "E0133"),
        (AnalogRows::analog("let n: Electrical;"), "E0133"),
        // the session functions (§14.4)
        (AnalogRows::analog("let z = analysis(1.0);"), "E0180"),
        // events: none is read in an `analog` block (§13 rule 8), a guard takes one (§12.1.10), and its choice is structure (T1 row 4)
        (AnalogRows::analog("let z = c.changed();"), "E0441"),
        (AnalogRows::mixed("digital for Top { on 1.0 { q <- 1; } }"), "E0430"),
        (AnalogRows::mixed("digital for Top { on { let es = [c.rise(), c.fall()]; es[if d { 1 } else { 0 }] } { q <- 1; } }"), "E0188"),
        // the control string and the samples of a table (§22.2.15)
        (AnalogRows::analog("let r = table_model(v(a), [(0.0, 0.0), (1.0, 1.0)], \"9\");"), "E0703"),
    ] {
        AnalogRows::refused(&src, code);
    }
}
