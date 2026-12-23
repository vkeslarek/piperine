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
        assert!(declared.structural, "a `str` param of {path} is fixed at elaboration");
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
