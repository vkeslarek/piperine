//! Scope: the forms the `Value` family of the refusal table held (spec-closure): what the specification accepts elaborates, and
//! what it forbids has the code of its rule, never `P0001`.

use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::refusals::ElaborationRefusals;

/// The sources of the family's rows.
struct ValueRows;

impl ValueRows {
    /// A `Top` with a node `a`, the items `items` before it and `body` as its `analog` block.
    fn analog(items: &str, body: &str) -> String {
        format!("{items}\nmodule Top() {{ signal a: Electrical; }}\nanalog for Top {{ {body} v(a, gnd) +> 1.0; }}")
    }

    /// Elaborating `Top` of `src` is refused with the one code `code`, whose message holds each of `named`.
    fn refused(src: &str, code: &str, named: &[&str]) {
        let found = ElaborationRefusals::of(src);
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), [code], "{src}\n{found:?}");
        for text in named {
            assert!(found[0].1.contains(text), "`{text}` is named: {}", found[0].1);
        }
    }

    /// Every one of `sources` elaborates.
    fn run(sources: &[&str]) {
        for src in sources {
            assert_eq!(ElaborationRefusals::of(src), [], "{src}");
        }
    }
}

#[test]
fn control_forms_run_or_have_their_codes() {
    // §1.7, §1.8.6: a `let` takes every irrefutable pattern, and a `match` covers every value with the arms that have no guard
    for body in [
        "let _ = 1.0;",
        "let x @ (y, z) = (1.0, 2.0);",
        "let (first, ..) = (1.0, 2.0, 3.0);",
        "let One::A = One::A;",
        "let x = match v(a) > 0.0 { true => 1.0, false => 3.0, _ if v(a) < 2.0 => 2.0 };",
        "let f = |(x, y): (f64, f64)| x + y; let z = f((1.0, 2.0));",
        "let f = |x @ (_, y): (f64, f64)| x.0 + y; let z = f((1.0, 2.0));",
    ] {
        ValueRows::run(&[&ValueRows::analog("enum One { A }", body)]);
    }
    // §1.7.5, §1.6.11: a pattern takes a value, and one a value may miss binds none
    ValueRows::refused(&ValueRows::analog("", "let (x, y);"), "E0183", &[]);
    ValueRows::refused(&ValueRows::analog("", "let f = |Some(x): f64?| x; let z = f(Some(1.0));"), "E0184", &[]);
    // the argument of an event binds its locals in the table of the definitions (§13 rule 4)
    let timed = "module Top() { signal s: Bit<u8> = 0; }\ndigital for Top { on at({ let t = 1n; t = t + 2n; t }) { s <- 1; } }";
    let ir = SourceElaboration::ir(timed, "Top");
    let top = ir.bodies().find(|body| body.name() == "Top").expect("the body of Top");
    assert_eq!(top.drive_locals().iter().map(|local| local.name.as_str()).collect::<Vec<_>>(), ["t"]);
    assert!(top.locals().is_empty(), "the `analog` block has no local");
}
