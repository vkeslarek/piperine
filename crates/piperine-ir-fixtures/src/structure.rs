//! The small bodies the `analog-structure` tests of the plan, the transpiler and the printer
//! share: one body `Sw(a)` with one branch of a chosen kind, a param, an input carrier and an `analog` block the
//! test writes (`Switching`), and one body `Lag` with a param event and a reaction (`ParamEvents`).

use crate::devices::{Devices, ExpressionBuilder};
use piperine_ir::{
    Addend, BinaryOp, BodyNode, BodySpec, Branch, BranchKind, Carrier, CarrierRole, TypeConstant, Drive, Event, EventSource, Expression, ExpressionId, InstanceSpec, Ir, IrBuilder, Local, BuildNetSpec, NodeRef, NodeRole, Operator, IrOrigin, BodyParam, QuantityRole, DigitalReaction, IrReal, AnalogSite, Statement, StatementId, Terminal, ValueType, WholeDerivative, HistoryOperator, HistoryRole, HistorySite,
};

/// What a test writes into the body `Sw` that `Switching` builds.
#[derive(Default)]
pub struct SwitchingWrites {
    /// The statements of the `analog` block.
    pub analog: Vec<StatementId>,
    /// The history sites of the body.
    pub histories: Vec<HistorySite>,
    /// Where each `ddt` that is a whole addend is written, with the tolerance of its state.
    pub whole_derivatives: Vec<WholeDerivative>,
    /// The `limit` sites of the body.
    pub limits: Vec<AnalogSite>,
    /// The `ac_stim` sites of the body.
    pub stimuli: Vec<AnalogSite>,
    /// The body's locals: the parameters of a `limit` closure.
    pub locals: Vec<Local>,
}

/// One body `Sw(a)` with the branch `(a, gnd)` of a given kind, one param `tol: f64`, a `Bool`
/// input carrier `en`, and an `analog` block the test writes; placed alone as the design.
pub struct Switching;

impl Switching {
    /// The file every node of `Switching` is attributed to.
    pub const FILE: &'static str = "structure_shape.msl";

    /// The origin every form of `Switching` carries: line 3, column 5 of `structure_shape.msl`.
    pub fn at() -> IrOrigin {
        IrOrigin { file: Self::FILE.into(), line: 3, column: 5 }
    }

    /// The expression helper at a fixed position.
    pub fn expression_builder(b: &mut IrBuilder) -> ExpressionBuilder<'_> {
        ExpressionBuilder::new(b, Self::FILE, 3, 5)
    }

    /// `i(a, gnd) +> value;` or `v(a, gnd) +> value;`.
    pub fn contribute(b: &mut IrBuilder, quantity: QuantityRole, value: f64) -> StatementId {
        let value = Self::expression_builder(b).real(value);
        Self::contribute_expression(b, quantity, Operator::Direct, value)
    }

    /// A contribution of `value` with the given operator.
    pub fn contribute_expression(b: &mut IrBuilder, quantity: QuantityRole, operator: Operator, value: ExpressionId) -> StatementId {
        b.statement(Statement::Contribute { branch: 0, quantity, addends: vec![Addend { operator, negated: false, value }] })
    }

    /// `if cond { then } else { otherwise }` as a statement.
    pub fn branch_on(b: &mut IrBuilder, cond: ExpressionId, then: Vec<StatementId>, otherwise: Vec<StatementId>) -> StatementId {
        let then = Self::expression_builder(b).block(then, None, ValueType::Unit);
        let otherwise = Self::expression_builder(b).block(otherwise, None, ValueType::Unit);
        let expr = b.expression(Expression::If { condition: cond, then, otherwise }, ValueType::Unit, Self::at());
        b.statement(Statement::Expression(expr))
    }

    /// A read of the `bool` carrier `en`.
    pub fn carrier_high(b: &mut IrBuilder) -> ExpressionId {
        b.expression(Expression::Carrier(0), ValueType::Bool, Self::at())
    }

    /// `<quantity>(a, gnd) +> 2.0 * derivative<k>.value;`
    pub fn contribute_twice_the_rate(b: &mut IrBuilder, quantity: QuantityRole, k: u32) -> StatementId {
        let rate = b.expression(Expression::History(HistoryOperator::Derivative.site(k)), ValueType::F64, Self::at());
        let mut e = Self::expression_builder(b);
        let two = e.real(2.0);
        let value = e.binary(BinaryOp::Mul, two, rate);
        Self::contribute_expression(b, quantity, Operator::Direct, value)
    }

    /// The derivative site `ddt(v(a, gnd), <abstol>)` named `q`.
    pub fn site(b: &mut IrBuilder, abstol: Option<ExpressionId>) -> HistorySite {
        let state = Self::probe(b);
        HistorySite::new(HistoryOperator::Derivative, "q", state, Self::at()).with(HistoryRole::AbsoluteTolerance, abstol)
    }

    /// `v(a, gnd) <op> edge`, a `bool`.
    pub fn compare(b: &mut IrBuilder, op: BinaryOp, edge: f64) -> ExpressionId {
        let (probe, edge) = (Self::probe(b), Self::expression_builder(b).real(edge));
        Self::expression_builder(b).binary(op, probe, edge)
    }

    /// `v(a, gnd)`.
    pub fn probe(b: &mut IrBuilder) -> ExpressionId {
        Self::expression_builder(b).probe(Terminal::Node(0), Terminal::Ground)
    }

    /// The design: `kind` is the kind of branch 0; `write` returns what the body holds.
    pub fn ir(kind: BranchKind, write: impl FnOnce(&mut IrBuilder) -> SwitchingWrites) -> Ir {
        let mut b = IrBuilder::new();
        let el = Devices::electrical(&mut b);
        let origin = IrOrigin { file: Self::FILE.into(), line: 1, column: 1 };
        let SwitchingWrites { analog, histories, whole_derivatives, limits, stimuli, locals } = write(&mut b);
        let tolerance = BodyParam { name: "tol".into(), value_type: ValueType::F64, default: Some(TypeConstant::Real(IrReal::new(1e-9))), check: None, check_label: None, structure: Default::default(), source: Default::default(), origin: origin.clone() };
        let body = b.body(BodySpec {
            name: "Sw".into(),
            origin: origin.clone(),
            params: vec![tolerance],
            nodes: vec![BodyNode { name: "a".into(), nature: el, role: NodeRole::Port, initial_value: None, origin: origin.clone() }],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Ground, kind }],
            limits,
            stimuli,
            locals,
            analog: Some(analog),
            children: vec![],
        });
        b.carrier(body, Carrier { name: "en".into(), value_type: ValueType::Bool, role: CarrierRole::In, initial_value: None, origin: origin.clone(), count: None }).expect("a body this builder handed out");
        for site in histories {
            b.history(body, site).expect("a body this builder handed out");
        }
        for whole in whole_derivatives {
            b.whole_derivative(body, whole).expect("a body this builder handed out");
        }
        let top = b.next_instance_id();
        let net = b.net(BuildNetSpec { path: "Sw.en".into(), value_type: ValueType::Bool, declared_by: top, initial_value: None, origin: origin.clone() });
        let params = vec![TypeConstant::Real(IrReal::new(1e-9))];
        let top = b.instance(InstanceSpec { path: "Sw".into(), name: "Sw".into(), body, parent: None, nodes: vec![NodeRef::Ground], params, origin });
        b.bind_nets(top, vec![net]).unwrap();
        let ir = b.finish(top);
        assert_eq!(ir.check(), vec![], "the fixture passes check(): {ir}");
        ir
    }

    /// `if en { v(a, gnd) +> 1.0; } else { i(a, gnd) +> 2.0; }`: a switch branch.
    pub fn on_the_carrier(b: &mut IrBuilder) -> SwitchingWrites {
        let (cond, potential, flow) = (Switching::carrier_high(b), Switching::contribute(b, QuantityRole::Potential, 1.0), Switching::contribute(b, QuantityRole::Flow, 2.0));
        SwitchingWrites { analog: vec![Switching::branch_on(b, cond, vec![potential], vec![flow])], ..SwitchingWrites::default() }
    }

    /// The two `f64` locals `new` and `old` that `halving_limit` closes over.
    pub fn limit_locals() -> Vec<Local> {
        ["new", "old"].iter().map(|name| Local { name: (*name).into(), value_type: ValueType::F64, mutable: false }).collect()
    }

    /// `limit(a, |new, old| old + (new - old) * 0.5, b: gnd)` as site 0, over the locals of
    /// `limit_locals`: it moves half way from the held value to the proposed one.
    pub fn halving_limit(b: &mut IrBuilder) -> ExpressionId {
        let x = Self::probe(b);
        let mut e = Self::expression_builder(b);
        let (new, old, held, half) = (e.local(0), e.local(1), e.local(1), e.real(0.5));
        let step = e.binary(BinaryOp::Sub, new, old);
        let scaled = e.binary(BinaryOp::Mul, step, half);
        let moved = e.binary(BinaryOp::Add, held, scaled);
        let closure = e.closure(vec![0, 1], moved);
        b.expression(Expression::Limit { site: 0, unlimited: x, limiter: closure, seed: None }, ValueType::F64, Self::at())
    }

    /// `limit(a, |..| 0.0, b: gnd)` as site 0.
    pub fn limit_read(b: &mut IrBuilder) -> ExpressionId {
        let x = Self::probe(b);
        let function = Self::expression_builder(b).real(0.0);
        let closure = b.expression(Expression::Closure { params: vec![], body: function }, ValueType::Fn(vec![], Box::new(ValueType::F64)), Self::at());
        b.expression(Expression::Limit { site: 0, unlimited: x, limiter: closure, seed: None }, ValueType::F64, Self::at())
    }
}

/// A body `Lag` with one param `tol: f64`, an `out` carrier `seen`, the event `param_changed tol`
/// and one reaction on it that commits what a test builds to `seen`.
pub struct ParamEvents;

impl ParamEvents {
    /// The origin of the event and the reaction: line 2, column 3 of `param_events.msl`.
    pub fn at() -> IrOrigin {
        IrOrigin { file: "param_events.msl".into(), line: 2, column: 3 }
    }

    /// The design: the body `Lag` whose reaction commits what `value` builds, to a `seen` carrier of type `seen_ty`.
    pub fn ir(seen_ty: ValueType, value: impl FnOnce(&mut IrBuilder) -> ExpressionId) -> Ir {
        let mut b = IrBuilder::new();
        let origin = IrOrigin { file: "param_events.msl".into(), line: 1, column: 1 };
        let value = value(&mut b);
        let commit = b.statement(Statement::Commit { carrier: 0, value, after: None, target: None });
        let tolerance = BodyParam { name: "tol".into(), value_type: ValueType::F64, default: Some(TypeConstant::Real(IrReal::new(1e-9))), check: None, check_label: None, structure: Default::default(), source: Default::default(), origin: origin.clone() };
        let body = b.body(BodySpec { name: "Lag".into(), origin: origin.clone(), params: vec![tolerance], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
        b.carrier(body, Carrier { name: "seen".into(), value_type: seen_ty.clone(), role: CarrierRole::Out, initial_value: None, origin: origin.clone(), count: None }).expect("a body this builder handed out");
        let event = b.event(body, Event { source: EventSource::ParamChanged(0), guard: None, origin: Self::at() }).expect("a body this builder handed out");
        b.reaction(body, DigitalReaction { on: vec![event], statements: vec![commit], locals: vec![], origin: Self::at() }).expect("a body this builder handed out");
        let top = b.next_instance_id();
        let net = b.net(BuildNetSpec { path: "Lag.seen".into(), value_type: seen_ty, declared_by: top, initial_value: None, origin: origin.clone() });
        let top = b.instance(InstanceSpec { path: "Lag".into(), name: "Lag".into(), body, parent: None, nodes: vec![], params: vec![TypeConstant::Real(IrReal::new(1e-9))], origin });
        b.bind_nets(top, vec![net]).unwrap();
        let ir = b.finish(top);
        assert_eq!(ir.check(), vec![], "the fixture passes check(): {ir}");
        ir
    }

    /// `Lag` with the drive `seen = tol.prev();` and no event: the value a drive writes is the
    /// previous value of the param `tol`.
    pub fn previous_drive() -> Ir {
        let mut b = IrBuilder::new();
        let origin = IrOrigin { file: "param_events.msl".into(), line: 1, column: 1 };
        let value = b.expression(Expression::ParamPrevious(0), ValueType::F64, Self::at());
        let tolerance = BodyParam { name: "tol".into(), value_type: ValueType::F64, default: Some(TypeConstant::Real(IrReal::new(1e-9))), check: None, check_label: None, structure: Default::default(), source: Default::default(), origin: origin.clone() };
        let body = b.body(BodySpec { name: "Lag".into(), origin: origin.clone(), params: vec![tolerance], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
        b.carrier(body, Carrier { name: "seen".into(), value_type: ValueType::F64, role: CarrierRole::Out, initial_value: None, origin: origin.clone(), count: None }).expect("a body this builder handed out");
        b.drive(body, Drive { carrier: 0, value, after: None, origin: Self::at(), element: None, path: vec![] }).expect("a body this builder handed out");
        let top = b.next_instance_id();
        let net = b.net(BuildNetSpec { path: "Lag.seen".into(), value_type: ValueType::F64, declared_by: top, initial_value: None, origin: origin.clone() });
        let top = b.instance(InstanceSpec { path: "Lag".into(), name: "Lag".into(), body, parent: None, nodes: vec![], params: vec![TypeConstant::Real(IrReal::new(1e-9))], origin });
        b.bind_nets(top, vec![net]).unwrap();
        let ir = b.finish(top);
        assert_eq!(ir.check(), vec![], "the fixture passes check(): {ir}");
        ir
    }
}
