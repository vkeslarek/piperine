//! Scope: params of an elaboration-value type (`docs/spec` §8.1.19, §23.1 rule 7): a `str` param and a param of module
//! type are accepted, the placement is elaborated through them, and each is fixed at elaboration.

use piperine_ir::{Ir, TypeConstant, ValueType};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// A module whose `str` param chooses its conductance, and one that hands its own text down to it.
const DEVICES: &str = "module Cell(a: Electrical) { label: str = \"slow\"; }\nanalog for Cell { i(a, gnd) +> v(a, gnd) * (if label == \"fast\" { 2.0 } else { 1.0 }); }\nmodule Mid(a: Electrical) { name: str = \"fast\"; let c = Cell(a) { label: name }; }\n";

/// The `str` params of an elaborated design, read by path.
struct TextParam;

impl TextParam {
    /// The text the first param of the instance at `path` holds, a `str` fixed at elaboration.
    fn of(ir: &Ir, path: &str) -> String {
        let instance = ir.instance_at(path).unwrap_or_else(|| panic!("no instance {path}"));
        let declared = &instance.body().params()[0];
        assert_eq!(declared.value_type, ValueType::Text, "{path}");
        assert!(declared.is_structural(), "a `str` param of {path} is fixed at elaboration");
        match instance.param(0) {
            Some(TypeConstant::Integer(index)) => ir.texts()[usize::try_from(*index).expect("an index")].clone(),
            other => panic!("not the index of a text: {other:?}"),
        }
    }
}

#[test]
fn elab09_ac1_param_has_type_str_template_type_closure() {
    // ELAB-09 AC 1, the `str` and template parts: the default, a bound literal, a text handed down and a template
    let source = format!(
        "{DEVICES}module Plain(a: Electrical) {{ g: f64 = 1.0; }}\nanalog for Plain {{ i(a, gnd) +> v(a, gnd) * g; }}\nmodule Top() {{ cell: Plain = Plain {{ g: 3.0 }}; signal x: Electrical; let c1 = Cell(x); let c2 = Cell(x) {{ label: \"fast\" }}; let m = Mid(x); let t = cell(x); }}"
    );
    let ir = SourceElaboration::ir(&source, "Top");
    assert_eq!(TextParam::of(&ir, "Top.c1"), "slow");
    assert_eq!(TextParam::of(&ir, "Top.c2"), "fast");
    assert_eq!(TextParam::of(&ir, "Top.m"), "fast");
    assert_eq!(TextParam::of(&ir, "Top.m.c"), "fast");
    // one body for each text a module is placed with
    let body = |path: &str| ir.instance_at(path).map(|instance| instance.body().name().to_string());
    assert_ne!(body("Top.c1"), body("Top.c2"));
    assert_eq!(body("Top.c2"), body("Top.m.c"));
    assert_eq!(ir.instance_at("Top.t").and_then(|instance| instance.param(0)), Some(&TypeConstant::Real(piperine_ir::IrReal::new(3.0))));
}

#[test]
fn elab09_ac2_value_bound_such_param_has_content_stage() {
    // ELAB-09 AC 2: a text, a template and a closure whose content is later than `param` are no param values, whatever part of them
    // reads it: the selector of the choice, the block of the template, or the body of the closure
    const LAWS: &str = "module Plain(a: Electrical) { g: f64 = 1.0; }\nanalog for Plain { i(a, gnd) +> v(a, gnd) * g; }\n\
                        module Holder(a: Electrical) { cell: Plain = Plain; let c = cell(a); }\n\
                        module Law<F: Fn(f64) -> f64>(a: Electrical) { f: F; }\nanalog<F> for Law<F> { i(a, gnd) +> f(v(a, gnd)); }\n\
                        module Sense<H: Fn(Electrical) -> f64>(a: Electrical, b: Electrical) { h: H; }\nanalog<H> for Sense<H> { i(a, gnd) +> h(b); }";
    let placed = |placement: &str| format!("{DEVICES}{LAWS}\nmodule Top() {{ k: f64 = 2.0; signal x: Electrical; signal y: Electrical; let s = {placement}; }}\n");
    for (placement, code) in [
        ("Cell(x) { label: if v(y) > 0.0 { \"fast\" } else { \"slow\" } }", "E0321"),
        ("Holder(x) { cell: Plain { g: v(y) } }", "E0321"),
        ("Holder(x) { cell: if v(y) > 0.0 { Plain } else { Plain { g: 2.0 } } }", "E0321"),
        ("Law(x) { f: |u: f64| u * v(y) }", "E0321"),
        ("Law(x) { f: |u: f64| u * now() }", "E0321"),
        ("Law(x) { f: |u: f64| u * temperature().unwrap_or(1.0) }", "E0323"),
        ("Sense(x, y) { h: |n: Electrical| v(n) * v(y) }", "E0321"),
    ] {
        let found = SourceElaboration::run(&placed(placement), "Top").expect_err(placement);
        assert_eq!(SourceElaboration::codes(&found), [code], "{placement}");
    }
    // what reads params alone is one, and so is a closure that probes its own parameters
    for placement in [
        "Cell(x) { label: if k > 1.0 { \"fast\" } else { \"slow\" } }",
        "Holder(x) { cell: Plain { g: k } }",
        "Law(x) { f: |u: f64| u * k }",
        "Sense(x, y) { h: |n: Electrical| v(n) * k }",
    ] {
        SourceElaboration::ir(&placed(placement), "Top");
    }
}
