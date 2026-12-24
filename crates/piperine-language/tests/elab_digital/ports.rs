//! The port list of a module as the elaborator reads it (part III §8.1.4): an `in` port connected to a discrete expression.

use piperine_language_fixtures::elaboration::SourceElaboration;

#[test]
fn call06_ac3_in_port_connected_discrete_expression_anonymous_definition() {
    // CALL-06 AC 3 (§8.1.12, §8.2.9): `in a: Bit<T>` given a discrete expression makes an anonymous definition of the parent, one
    // carrier of its own named under the child; a carrier given as it is makes none.
    let src = "module Child(in a: Bit<f64>) { }\nmodule Top(in c: Bit<f64>) { let k = Child(c * 2.0); }";
    let ir = SourceElaboration::ir(src, "Top");
    let top = ir.bodies().find(|b| b.name() == "Top").expect("the body Top");
    assert_eq!(top.carriers().iter().filter(|carrier| carrier.name.contains('.')).count(), 1, "one anonymous definition");
    let plain = SourceElaboration::ir("module Child(in a: Bit<f64>) { }\nmodule Top(in c: Bit<f64>) { let k = Child(c); }", "Top");
    let top = plain.bodies().find(|b| b.name() == "Top").expect("the body Top");
    assert_eq!(top.carriers().iter().filter(|carrier| carrier.name.contains('.')).count(), 0, "a carrier given as it is binds the port");
}

#[test]
fn a_carrier_given_through_a_callable_bound_is_driven_as_the_module_placed_has_the_port() {
    // §8.4.5, §3.3.4, §5.2.6: `Fn(Bit<u32>)` writes no direction, so the module each instance places says who drives what it is given:
    // at an `out` port the instance does, which gives the carrier its value from (0, 0) and leaves the parent no drive and nothing that
    // is not its own to hand over; at an `in` port the parent still does
    let source = |cell: &str, holder: &str, top: &str| format!("module Cell({cell}\nmodule Holder<C: Fn(Bit<u32>)>({holder}\nmodule Top() {{ {top} }}\n");
    let (out, reads) = ("out y: Bit<u32>) { y = 3; }", "in y: Bit<u32>) { }");
    let driven = "signal s: Bit<u32>; let h = Holder(s) { cell: Cell { } };";
    let given = "signal s: Bit<u32> = 7; let h = Holder(s) { cell: Cell { } };";
    let alone = "let h = Holder() { cell: Cell { } };";
    for (cell, holder, top, codes) in [
        (out, "out y: Bit<u32>) { cell: C; let c = cell(y); }", driven, &[][..]),
        (reads, "out y: Bit<u32>) { cell: C; let c = cell(y); }", driven, &["E0187"]),
        (reads, "out y: Bit<u32>) { cell: C; let c = cell(y); y = 4; }", driven, &[]),
        (reads, "in y: Bit<u32>) { cell: C; let c = cell(y); }", given, &[]),
        (out, "out y: Bit<u32>) { cell: C; let c = cell(y); y = 4; }", driven, &["E0220"]),
        (out, "out y: Bit<u32>) { cell: C; let c = cell(y); let d = cell(y); }", driven, &["E0220"]),
        (out, "out y: Bit<u32> = 5) { cell: C; let c = cell(y); }", driven, &["E0223"]),
        (out, "in y: Bit<u32>) { cell: C; let c = cell(y); }", given, &["E0314"]),
        (out, ") { cell: C; signal s: Bit<u32> = 1 where s < 5; let c = cell(s); }", alone, &["E0318"]),
        (reads, ") { cell: C; signal s: Bit<u32> = 1 where s < 5; let c = cell(s); }", alone, &[]),
    ] {
        let text = source(cell, holder, top);
        let found = SourceElaboration::run(&text, "Top").err().map(|found| SourceElaboration::codes(&found)).unwrap_or_default();
        assert_eq!(found, codes, "{text}");
    }
}

#[test]
fn an_expression_or_a_field_of_a_bundle_handle_given_through_a_callable_bound_is_judged_by_the_module_placed() {
    // §8.2.9, §8.1.11, §7 rule 13: at an `in` port of the module placed an expression is an anonymous definition and a field named by a
    // handle of its bundle is read; at an `out` port the first is `E0314` and the second `E0133`, as for a module named by the placement
    let value = |cell: &str, given: &str| {
        format!("module Cell({cell}\nmodule Holder<C: Fn(Bit<u32>)>() {{ cell: C; signal s: Bit<u32> = 1; let c = cell({given}); }}\nmodule Top() {{ let h = Holder() {{ cell: Cell {{ }} }}; }}\n")
    };
    let field = |cell: &str, given: &str| {
        format!(
            "struct Pipe {{ out valid: Bit, in ready: Bit }}\nmodule Source(p: Pipe) {{ p.valid = true; }}\nmodule Cell({cell}\n\
             module Holder<C: Fn(Bit)>(p: flip Pipe) {{ cell: C; let h = p; p.ready = true; let c = cell({given}); }}\n\
             module Top() {{ signal s: Pipe; let a = Source(s); let b = Holder(s) {{ cell: Cell {{ }} }}; }}\n"
        )
    };
    for (text, codes) in [
        (value("in y: Bit<u32>) { }", "5"), &[][..]),
        (value("in y: Bit<u32>) { }", "s + 1"), &[]),
        (value("out y: Bit<u32>) { y = 3; }", "5"), &["E0314"]),
        (field("in y: Bit) { }", "h.valid"), &[]),
        (field("out y: Bit) { y = true; }", "h.valid"), &["E0133"]),
        (field("out y: Bit) { y = true; }", "h.ready"), &["E0133"]),
    ] {
        let found = SourceElaboration::run(&text, "Top").err().map(|found| SourceElaboration::codes(&found)).unwrap_or_default();
        assert_eq!(found, codes, "{text}");
    }
}
