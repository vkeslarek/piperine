//! Scope: definitions, guards, selectors, initial values, bound param values and inputs of a core module read through the one
//! evaluator (EVAL-05): every value form stands in each, subject to the stage of the position alone.

use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::ElaborationForms;

/// The value forms of EVAL-05 AC 1, each a `u8` over `a`.
struct ValueForms;

impl ValueForms {
    /// The items the forms call.
    const ITEMS: &'static str = "fn pick(x: u8) -> u8 { if x > 3u8 { return x; } x + 1u8 }\n";

    /// Each form with the value it gives at `a = 5`, computed by hand.
    const FORMS: [(&'static str, &'static str); 9] = [
        ("{ let x = a + 1u8; x }", "6"),
        ("{ let (x, y) = (a, 1u8); x + y }", "6"),
        ("if let Some(x) = if a > 3u8 { Some(a) } else { None } { x } else { 0u8 }", "5"),
        ("match a { 0u8 => 1u8, m if m > 4u8 => m, _ => 2u8 }", "5"),
        // passes 1 and 3 add 5; pass 2 is skipped and pass 4 leaves
        ("{ let i = 0u8; let s = 0u8; while i < 4u8 { i += 1u8; if i == 2u8 { continue; } if i == 4u8 { break; } s += a; } s }", "10"),
        ("{ let i = 0u8; loop { i += 1u8; if i > a { break i; } } }", "6"),
        ("pick(a)", "5"),
        ("{ let o: Option<u8> = Some(a); o.unwrap_or(0u8) }", "5"),
        ("{ let s = 0u8; for k in 0u8..3u8 { s += k; } s + a }", "8"),
    ];
}

#[test]
fn eval05_ac1_let_pattern_let_guard_match_loop_break() {
    for (form, at_five) in ValueForms::FORMS {
        let items = ValueForms::ITEMS;
        // a definition and a guard over a signal, so the form stays in the run
        let run = format!("{items}module Top(in clk: Bit, in a: Bit<u8>, out d: Bit<u8>, out q: Bit = false) {{ d = {form}; }}\ndigital for Top {{ on clk.rise() && ({form}) > 0u8 {{ q <- true; }} }}\n");
        SourceElaboration::ir(&run, "Top");
        // a bound param value and an initial value, folded by hand
        let folded = format!("{items}module Top() {{ a: u8 = 5; p: u8 = {form}; }}");
        assert_eq!(ElaborationForms::param_values(&folded), ["5".to_string(), at_five.to_string()], "{form}");
        let initial = format!("{items}module Top(in clk: Bit) {{ a: u8 = 5; signal s: Bit<u8> = {form}; }}\ndigital for Top {{ on clk.rise() {{ s <- s; }} }}\n");
        SourceElaboration::ir(&initial, "Top");
    }
}
