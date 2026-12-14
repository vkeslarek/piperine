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
