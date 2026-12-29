//! Scope: the name of the check pin of a param (§8.1.1): `check:<param>` for the param's own `where`, and `check:<label>` for a
//! param that holds the `where` of a placed module, so a refusal names the param it judges.

use piperine_ir::{BodyParam, BodySpec, Expression, InstanceSpec, Ir, IrBuilder, IrOrigin, TypeConstant, IrReal, ValueType};
use piperine_plan::BodyPlan;

/// A body with one `f64` param `g` whose `where` is `true`, labelled `label`.
struct LabelledBody;

impl LabelledBody {
    /// The IR of `Top` whose param `g` has the check label `label`.
    fn ir(label: Option<&str>) -> Ir {
        let origin = IrOrigin { file: "label.msl".into(), line: 1, column: 1 };
        let mut builder = IrBuilder::new();
        let check = builder.expression(Expression::Bool(true), ValueType::Bool, origin.clone());
        let param = BodyParam { name: "g".into(), value_type: ValueType::F64, default: Some(TypeConstant::Real(IrReal::new(1.0))), check: Some(check), check_label: label.map(str::to_string), structure: Default::default(), source: Default::default(), origin: origin.clone() };
        let body = builder.body(BodySpec { name: "Top".into(), origin: origin.clone(), params: vec![param], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
        let top = builder.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body, parent: None, nodes: vec![], params: vec![TypeConstant::Real(IrReal::new(1.0))], origin });
        builder.finish(top)
    }

    /// The names of the discrete pins and of the functions of the plan of `ir`'s body.
    fn names(ir: &Ir) -> (Vec<String>, Vec<String>) {
        let plan = BodyPlan::build(ir.bodies().next().expect("a body")).expect("the body plans");
        let shape = plan.shape();
        (shape.discrete_pins.iter().map(|pin| pin.name.as_str().to_string()).collect(), shape.functions.iter().map(|function| function.name.as_str().to_string()).collect())
    }
}

#[test]
fn the_check_of_a_param_goes_by_its_own_name_or_by_the_label_it_judges() {
    let own = LabelledBody::names(&LabelledBody::ir(None));
    assert!(own.0.contains(&"check:g".to_string()) && own.1.contains(&"check:g".to_string()), "{own:?}");
    let labelled = LabelledBody::names(&LabelledBody::ir(Some("laplace_nd#[0].den")));
    assert!(labelled.0.contains(&"check:laplace_nd#[0].den".to_string()) && labelled.1.contains(&"check:laplace_nd#[0].den".to_string()), "{labelled:?}");
    assert!(!labelled.0.contains(&"check:g".to_string()), "{labelled:?}");
}
