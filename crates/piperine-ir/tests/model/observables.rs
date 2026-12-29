//! Scope: the named `let`s of a body in the IR (§21 rule 5): one entry per name with its last
//! binding, and an `analog` `let` that shadows a param, a port, a signal or a body `let`
//! is listed under `analog.<name>` alone (D-14). Each test builds a body by hand and reads its table.

use piperine_ir::{BodyId, BodySpec, BodyNode, BodyParam, Ir, InstanceSpec, IrBuilder, IrOrigin, NodeRef, TypeConstant, Expression, Observable, ObservableScope, NodeRole, Local, Statement, ValueType};
use piperine_ir_fixtures::devices::Devices;

/// One body `Shape(p)` with a param `gain`, a port `p`, and the means to list `let`s.
struct Shape {
    builder: IrBuilder,
    body: BodyId,
}

impl Shape {
    const FILE: &'static str = "observables.msl";

    fn origin() -> IrOrigin {
        IrOrigin { file: Self::FILE.into(), line: 1, column: 1 }
    }

    /// A body with a param `gain` and a port `p`.
    fn new() -> Shape {
        Shape::over(vec![])
    }

    /// The body with the locals `locals`.
    fn over(locals: Vec<Local>) -> Shape {
        let mut builder = IrBuilder::new();
        let electrical = Devices::electrical(&mut builder);
        let params = vec![BodyParam { name: "gain".into(), value_type: ValueType::F64, default: None, check: None, check_label: None, structure: Default::default(), source: Default::default(), origin: Self::origin() }];
        let nodes = vec![BodyNode { name: "p".into(), nature: electrical, role: NodeRole::Port, initial_value: None, origin: Self::origin() }];
        let body = builder.body(BodySpec { name: "Shape".into(), origin: Self::origin(), params, nodes, branches: vec![], limits: vec![], stimuli: vec![], locals, analog: None, children: vec![] });
        Shape { builder, body }
    }

    /// A real constant expression of `value`.
    fn real(&mut self, value: f64) -> piperine_ir::ExpressionId {
        self.builder.expression(Expression::Real(piperine_ir::IrReal::new(value)), ValueType::F64, Self::origin())
    }

    /// Lists the `let` `name` of `scope` holding `value`; whether it was listed.
    fn list(&mut self, name: &str, scope: ObservableScope, value: f64) -> bool {
        let expression = self.real(value);
        self.builder.observable(self.body, Observable { name: name.into(), scope, expression, origin: Self::origin(), observed: false, shadowed: false }).expect("body in range")
    }

    /// The host names listed, in order, each with the real its expression holds.
    fn listed(mut self) -> Vec<(String, f64)> {
        let top = Devices::alone(&mut self.builder, self.body, "Shape", 1, vec![]);
        let ir: Ir = self.builder.finish(top);
        ir.bodies().next().expect("body").observables().iter().map(|o| (o.host_name(), Self::value_of(&ir, o.expression))).collect()
    }

    /// The real constant `expression` holds.
    fn value_of(ir: &Ir, expression: piperine_ir::ExpressionId) -> f64 {
        match ir.expression(expression) {
            Expression::Real(value) => value.get(),
            other => panic!("not a real: {other:?}"),
        }
    }
}

#[test]
fn sm03_ac3_analog_let_has_name_param_port_signal() {
    let mut shape = Shape::new();
    assert!(shape.list("id", ObservableScope::Analog, 1.0), "a name no item has is listed");
    assert!(!shape.list("gain", ObservableScope::Analog, 2.0), "a param's name is not listed");
    assert!(!shape.list("p", ObservableScope::Analog, 3.0), "a port's name is not listed");
    assert!(shape.list("rs", ObservableScope::Body, 4.0), "a body let is listed");
    assert!(!shape.list("rs", ObservableScope::Analog, 5.0), "a body let's name is not listed by an analog let");
    // SM-24 (the coordinator's ruling of 2026-12-22): each shadowing `let` is listed under `analog.<name>`, never under its name
    let listed = vec![("id", 1.0), ("analog.gain", 2.0), ("analog.p", 3.0), ("rs", 4.0), ("analog.rs", 5.0)];
    assert_eq!(shape.listed(), listed.into_iter().map(|(name, value)| (name.to_string(), value)).collect::<Vec<_>>());
}

#[test]
fn sm24_an_analog_let_listed_before_the_body_let_of_its_name_moves_under_analog() {
    // SM-24: an `analog` `let` listed first, then a body `let` of its name: the body `let` takes the name, the `analog` one is
    // listed under `analog.<name>`, and a later binding of that `analog` name replaces it there
    let mut shape = Shape::new();
    assert!(shape.list("rd", ObservableScope::Analog, 1.0));
    assert!(shape.list("rd", ObservableScope::Body, 2.0));
    assert!(!shape.list("rd", ObservableScope::Analog, 3.0));
    assert_eq!(shape.listed(), vec![("analog.rd".to_string(), 3.0), ("rd".to_string(), 2.0)]);
}

#[test]
fn sm03_ac4_one_block_binds_name_twice_metadata_list() {
    let mut shape = Shape::new();
    assert!(shape.list("id", ObservableScope::Analog, 1.0));
    assert!(shape.list("other", ObservableScope::Analog, 9.0));
    assert!(shape.list("id", ObservableScope::Analog, 2.0), "the second binding is listed in place of the first");
    assert_eq!(shape.listed(), vec![("id".to_string(), 2.0), ("other".to_string(), 9.0)]);
}

#[test]
fn an_observable_reads_what_its_expression_reads() {
    // SM-03: the plan declares what the writer of an operating-point variable reads by the body's dependency walk
    let mut shape = Shape::new();
    let gain = shape.builder.expression(Expression::Param(0), ValueType::F64, Shape::origin());
    let observable = Observable { name: "twice".into(), scope: ObservableScope::Body, expression: gain, origin: Shape::origin(), observed: false, shadowed: false };
    assert!(shape.builder.observable(shape.body, observable).expect("body in range"));
    let top = Devices::alone(&mut shape.builder, shape.body, "Shape", 1, vec![]);
    let ir: Ir = shape.builder.finish(top);
    let body = ir.bodies().next().expect("body");
    assert_eq!(body.dependencies(piperine_ir::DependencyTarget::Observable(0)).params, vec![0]);
}

#[test]
fn the_statements_of_the_observation_bind_what_two_observables_read() {
    // T777: `let half = gain * 0.5;` that two operating-point variables read runs once, after the `analog` block, and is no statement of it
    let mut shape = Shape::over(vec![Local { name: "half".into(), value_type: ValueType::F64, mutable: false }]);
    let gain = shape.builder.expression(Expression::Param(0), ValueType::F64, Shape::origin());
    let one_half = shape.real(0.5);
    let half = shape.builder.expression(Expression::Binary { operator: piperine_ir::BinaryOp::Mul, left: gain, right: one_half }, ValueType::F64, Shape::origin());
    let bind = shape.builder.statement(Statement::Let { local: 0, initial_value: half });
    shape.builder.observation(shape.body, vec![bind]).expect("body in range");
    for name in ["half", "again"] {
        let expression = shape.builder.expression(Expression::Local(0), ValueType::F64, Shape::origin());
        let observable = Observable { name: name.into(), scope: ObservableScope::Body, expression, origin: Shape::origin(), observed: false, shadowed: false };
        assert!(shape.builder.observable(shape.body, observable).expect("body in range"));
    }
    let top = shape.builder.instance(InstanceSpec {
        path: "Shape".into(),
        name: "Shape".into(),
        body: shape.body,
        parent: None,
        nodes: vec![NodeRef::Ground],
        params: vec![TypeConstant::Real(piperine_ir::IrReal::new(2.0))],
        origin: Shape::origin(),
    });
    let ir: Ir = shape.builder.finish(top);
    assert_eq!(ir.check(), vec![], "{ir}");
    let body = ir.bodies().next().expect("body");
    assert_eq!((body.analog(), body.observation()), (None, &[bind][..]));
    for index in [0, 1] {
        assert_eq!(body.dependencies(piperine_ir::DependencyTarget::Observable(index)).params, vec![0]);
    }
    assert!(ir.to_string().contains("observation"), "{ir}");
}

#[test]
fn listing_a_let_reads_only_the_entries_of_its_own_name() {
    // 4000 `let`s: a new name reads no entry, and a name listed again reads the one entry it replaces or moves under `analog`,
    // whatever the body already lists
    const LETS: usize = 4000;
    let mut shape = Shape::new();
    for (scope, value, read, shown) in [
        (ObservableScope::Analog, 1.0, 0, true),
        // the same names again: each replaces its entry
        (ObservableScope::Analog, 2.0, LETS, true),
        // a body `let` of each name: each moves the `analog` entry under `analog.<name>` and takes the name
        (ObservableScope::Body, 3.0, 2 * LETS, true),
        // the `analog` names once more: each replaces the entry under `analog.<name>`
        (ObservableScope::Analog, 4.0, 3 * LETS, false),
    ] {
        for k in 0..LETS {
            assert_eq!(shape.list(&format!("x{k}"), scope, value), shown, "x{k} {scope:?}");
        }
        assert_eq!(shape.builder.observable_entries_read(), read, "{scope:?} {value}");
    }
    let listed = shape.listed();
    assert_eq!(listed.len(), 2 * LETS);
    assert_eq!(listed[0], ("analog.x0".to_string(), 4.0));
    assert_eq!(listed[LETS], ("x0".to_string(), 3.0));
}
