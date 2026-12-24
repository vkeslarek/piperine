//! `DerivePlan`: the param values a design derives from other params (feature `host-ii`, X9).
//! A placement `Child(..) { r: r_top }` gives its child a param that is an expression over the
//! parent's params (`ChildValue::Expression`, kept beside the child by the IR); the instance table holds
//! only the constant that expression folds to. A host `set` of a parent's param must recompute
//! what derives from it, so the plan lists every such binding, a parent before its children (a
//! chain derives top-down), with the parent's params each one reads.

use std::cell::Cell;

use piperine_ir::{ChildValue, Expression, ExpressionId, InstanceId, Ir, ValueType};

use crate::child_index::ChildIndex;

thread_local! {
    /// How many derive plans this thread has computed: what `DerivePlan::computed_on_this_thread` reads.
    static COMPUTED: Cell<u64> = const { Cell::new(0) };
}

/// One derived param: `child`'s `param` is `expr` over the params of `parent`.
#[derive(Clone, Debug, PartialEq)]
pub struct DeriveBinding {
    /// The index of the generated function that computes it: the binding's place in the plan.
    pub function_index: u32,
    /// The path of the instance whose params the expression reads.
    pub parent: String,
    /// The path of the instance whose param it gives.
    pub child: String,
    /// The child's param name.
    pub param: String,
    /// The index of that param in the child's body.
    pub param_index: u32,
    /// The type of that param.
    pub value_type: ValueType,
    /// The names of the parent's params the expression reads, in the parent's param order.
    pub reads: Vec<String>,
    /// The expression, over the parent body's params.
    pub expression: ExpressionId,
}

/// One param a placement gives as an expression over the params of its placer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Derivation {
    /// The instance whose params the expression reads.
    pub(crate) parent: InstanceId,
    /// The instance whose param it gives.
    pub(crate) child: InstanceId,
    /// The index of that param in the child's body.
    pub(crate) param: u32,
    /// The expression, over the parent body's params.
    pub(crate) expression: ExpressionId,
}

impl Derivation {
    /// The derivations of `ir`, in the order of [`DerivePlan::of`]: a param before those derived from it.
    pub(crate) fn of(ir: &Ir) -> Vec<Derivation> {
        let children = ChildIndex::of(ir);
        let mut derivations = Vec::new();
        for child in ir.instances() {
            let Some(parent) = child.parent() else { continue };
            let Some(placed) = children.position(parent.body().id(), child.name()) else { continue };
            for (param, value) in parent.body().child_params(placed) {
                let ChildValue::Expression(expression) = value else { continue };
                if child.body().params().len() > *param as usize {
                    derivations.push(Derivation { parent: parent.id(), child: child.id(), param: *param, expression: *expression });
                }
            }
        }
        derivations
    }

    /// The binding of the derivation, the one at `function_index` of the plan, by the names a host uses.
    fn binding(&self, ir: &Ir, function_index: u32) -> DeriveBinding {
        let (parent, child) = (ir.instance(self.parent), ir.instance(self.child));
        let param = &child.body().params()[self.param as usize];
        let read = DeriveParamReads::of(ir, self.expression);
        DeriveBinding {
            function_index,
            parent: parent.path().to_string(),
            child: child.path().to_string(),
            param: param.name.clone(),
            param_index: self.param,
            value_type: param.value_type.clone(),
            reads: (0u32..).zip(parent.body().params()).filter(|(index, _)| read.contains(index)).map(|(_, param)| param.name.clone()).collect(),
            expression: self.expression,
        }
    }
}

/// Every derived param of a design, in instance order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DerivePlan {
    bindings: Vec<DeriveBinding>,
}

impl DerivePlan {
    /// The derived bindings of `ir`: one per `ChildValue::Expression` of each instance's placement, the
    /// instances in the IR's order (a parent before its children), a placement's params in the
    /// order they were set. A child is found among its parent's children by name, through one `ChildIndex`.
    pub fn of(ir: &Ir) -> DerivePlan {
        COMPUTED.with(|computed| computed.set(computed.get() + 1));
        let bindings = Derivation::of(ir).iter().zip(0..).map(|(derivation, function_index)| derivation.binding(ir, function_index)).collect();
        DerivePlan { bindings }
    }

    /// How many derive plans `DerivePlan::of` has computed on the calling thread since it started: an open computes
    /// one, and its print, its load and its bind read that one.
    pub fn computed_on_this_thread() -> u64 {
        COMPUTED.with(Cell::get)
    }

    /// The bindings, `k` the index of each.
    pub fn bindings(&self) -> &[DeriveBinding] {
        &self.bindings
    }

    /// Whether the design derives nothing.
    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    /// The bindings (by `k`) that read `param` of `instance`, in plan order.
    pub fn readers(&self, instance: &str, param: &str) -> Vec<u32> {
        self.bindings.iter().filter(|b| b.parent == instance && b.reads.iter().any(|r| r == param)).map(|b| b.function_index).collect()
    }

    /// The binding that gives `param` of `instance`, if the design derives it.
    pub fn giving(&self, instance: &str, param: &str) -> Option<&DeriveBinding> {
        self.bindings.iter().find(|b| b.child == instance && b.param == param)
    }
}

/// The params an expression reads: one walk over every form of `Expr`, shared by the derive plan
/// (which bindings a `set` must recompute) and by the host's refusals (which params others derive
/// from). A form that is added to `Expr` fails to compile here until the walk says what it reads.
pub struct DeriveParamReads;

impl DeriveParamReads {
    /// The indices of the params of the body that `expr` reads, in the order the walk meets them
    /// (a param read twice appears twice).
    pub fn of(ir: &Ir, expr: ExpressionId) -> Vec<u32> {
        let mut found = Vec::new();
        DeriveParamReads::walk(ir, expr, &mut found);
        found
    }

    /// Whether `expr` reads the param at `index`.
    pub fn reads(ir: &Ir, expr: ExpressionId, index: u32) -> bool {
        DeriveParamReads::of(ir, expr).contains(&index)
    }

    /// Adds to `out` every param index `expr` reads.
    fn walk(ir: &Ir, expr: ExpressionId, out: &mut Vec<u32>) {
        match ir.expression(expr) {
            Expression::Param(index) => out.push(*index),
            Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Local(_) | Expression::Probe { .. } | Expression::Environment(_) | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) | Expression::Carrier(_) | Expression::Flow { .. } | Expression::Previous(_) | Expression::Fired(_) | Expression::Derivative(_) | Expression::Delay(_) | Expression::Convolution(_) | Expression::LastAccepted(_) | Expression::Noise(_) | Expression::ParamPrevious(_) | Expression::Others(_) | Expression::Resolve { .. } => {}
            Expression::Unary { expression: expr, .. } | Expression::Cast { expression: expr, .. } | Expression::LevelCast { expression: expr, .. } | Expression::Table { abscissa: expr, .. } | Expression::TableSlope { abscissa: expr, .. } | Expression::TableDerivative { abscissa: expr, .. } => DeriveParamReads::walk(ir, *expr, out),
            Expression::Closure { body, .. } => DeriveParamReads::walk(ir, *body, out),
            Expression::Dispatch { .. } => DeriveParamReads::walk_all(ir, &ir.expression(expr).operands(), out),
            Expression::CarrierElement { index, .. } | Expression::ElementPrevious { index, .. } | Expression::ElementChanged { index, .. } => DeriveParamReads::walk(ir, *index, out),
            Expression::Binary { left: first, right: second, .. } | Expression::Same { first, second } => DeriveParamReads::walk_all(ir, &[*first, *second], out),
            Expression::If { condition: cond, then, otherwise } => DeriveParamReads::walk_all(ir, &[*cond, *then, *otherwise], out),
            Expression::Call { arguments: args, .. } | Expression::Math { arguments: args, .. } => DeriveParamReads::walk_all(ir, args, out),
            Expression::Method { receiver, arguments: args, .. } => {
                DeriveParamReads::walk(ir, *receiver, out);
                DeriveParamReads::walk_all(ir, args, out);
            }
            Expression::Block { statements: stmts, value } => {
                for stmt in stmts {
                    DeriveParamReads::walk_all(ir, &ir.statement(*stmt).operands(), out);
                }
                if let Some(value) = value {
                    DeriveParamReads::walk(ir, *value, out);
                }
            }
            Expression::Limit { unlimited: x, limiter: f, seed, .. } => DeriveParamReads::walk_all(ir, &[*x, *f].into_iter().chain(*seed).collect::<Vec<_>>(), out),
            Expression::SessionParameter { .. } => {}
            Expression::Stimulus { magnitude: mag, phase, .. } => DeriveParamReads::walk_all(ir, &[*mag].into_iter().chain(*phase).collect::<Vec<_>>(), out),
            control @ (Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::Break(_) | Expression::Continue | Expression::Return(_) | Expression::FunctionRef(_) | Expression::CallValue { .. } | Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Field { .. } | Expression::Index { .. } | Expression::Length(_) | Expression::IsVariant { .. } | Expression::VariantField { .. } | Expression::Unwrap { .. } | Expression::Panic { .. } | Expression::Ddx { .. } | Expression::Default(_)) => {
                DeriveParamReads::walk_all(ir, &control.operands(), out);
                for stmt in control.statements() {
                    DeriveParamReads::walk_all(ir, &ir.statement(*stmt).operands(), out);
                }
            }
        }
    }

    /// Adds to `out` every param index each of `exprs` reads.
    fn walk_all(ir: &Ir, exprs: &[ExpressionId], out: &mut Vec<u32>) {
        for expr in exprs {
            DeriveParamReads::walk(ir, *expr, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use piperine_ir::{BodySpec, Child, TypeConstant, InstanceSpec, IrBuilder, IrOrigin, BodyParam, IrReal};

    use super::*;

    /// Hand-built expressions and bodies the derivation tests read.
    struct DerivedBodies;

    impl DerivedBodies {
        fn origin() -> IrOrigin {
            IrOrigin { file: "derive.rs".into(), line: 1, column: 1 }
        }

        fn param(name: &str) -> BodyParam {
            BodyParam { name: name.into(), value_type: ValueType::F64, default: Some(TypeConstant::Real(IrReal::new(1.0))), check: None, check_label: None, structural: false, origin: DerivedBodies::origin() }
        }

        fn spec(name: &str, params: Vec<BodyParam>, children: Vec<Child>) -> BodySpec {
            BodySpec { name: name.into(), origin: DerivedBodies::origin(), params, nodes: Vec::new(), branches: Vec::new(), limits: Vec::new(), stimuli: Vec::new(), locals: Vec::new(), analog: None, children }
        }

        fn placed(name: &str, body: piperine_ir::BodyId) -> Child {
            Child { name: name.into(), body, nodes: Vec::new(), params: Vec::new(), origin: DerivedBodies::origin() }
        }

        fn instance(path: &str, name: &str, body: piperine_ir::BodyId, parent: Option<piperine_ir::InstanceId>, params: Vec<TypeConstant>) -> InstanceSpec {
            InstanceSpec { path: path.into(), name: name.into(), body, parent, nodes: Vec::new(), params, origin: DerivedBodies::origin() }
        }

        fn real(v: f64) -> TypeConstant {
            TypeConstant::Real(IrReal::new(v))
        }

        /// `Leaf { r }`, `Mid { rr } { m: Leaf { r: rr * 2.0 } }`, `Top { rr } { m: Mid { rr: top * 3.0, other: 7.0 } }`:
        /// the leaf derives from Mid and Mid derives from Top.
        fn chain() -> Ir {
            let mut b = IrBuilder::new();
            let leaf = b.body(DerivedBodies::spec("Leaf", vec![DerivedBodies::param("r")], Vec::new()));
            let mid = b.body(DerivedBodies::spec("Mid", vec![DerivedBodies::param("rr"), DerivedBodies::param("other")], vec![DerivedBodies::placed("l", leaf)]));
            let top = b.body(DerivedBodies::spec("Top", vec![DerivedBodies::param("t")], vec![DerivedBodies::placed("m", mid)]));
            let two = b.expression(Expression::Real(IrReal::new(2.0)), ValueType::F64, DerivedBodies::origin());
            let rr = b.expression(Expression::Param(0), ValueType::F64, DerivedBodies::origin());
            let doubled = b.expression(Expression::Binary { operator: piperine_ir::BinaryOp::Mul, left: rr, right: two }, ValueType::F64, DerivedBodies::origin());
            b.child_param(mid, 0, 0, ChildValue::Expression(doubled)).expect("a body this builder handed out");
            let three = b.expression(Expression::Real(IrReal::new(3.0)), ValueType::F64, DerivedBodies::origin());
            let t = b.expression(Expression::Param(0), ValueType::F64, DerivedBodies::origin());
            let tripled = b.expression(Expression::Binary { operator: piperine_ir::BinaryOp::Mul, left: t, right: three }, ValueType::F64, DerivedBodies::origin());
            b.child_param(top, 0, 0, ChildValue::Expression(tripled)).expect("a body this builder handed out");
            b.child_param(top, 0, 1, ChildValue::Const(TypeConstant::Real(IrReal::new(7.0)))).expect("a body this builder handed out");
            let t_i = b.instance(DerivedBodies::instance("Top", "Top", top, None, vec![DerivedBodies::real(1.0)]));
            let m_i = b.instance(DerivedBodies::instance("Top.m", "m", mid, Some(t_i), vec![DerivedBodies::real(3.0), DerivedBodies::real(7.0)]));
            b.instance(DerivedBodies::instance("Top.m.l", "l", leaf, Some(m_i), vec![DerivedBodies::real(6.0)]));
            b.finish(t_i)
        }

        /// A body with one param `a` (index 0): the expressions the walk must see through.
        fn read_by(build: impl FnOnce(&mut IrBuilder, ExpressionId) -> Expression) -> Vec<u32> {
            let mut b = IrBuilder::new();
            let body = b.body(DerivedBodies::spec("Body", vec![DerivedBodies::param("a")], Vec::new()));
            let a = b.expression(Expression::Param(0), ValueType::F64, DerivedBodies::origin());
            let form = build(&mut b, a);
            let root = b.expression(form, ValueType::F64, DerivedBodies::origin());
            let instance = b.instance(DerivedBodies::instance("Body", "Body", body, None, vec![DerivedBodies::real(1.0)]));
            let ir = b.finish(instance);
            DeriveParamReads::of(&ir, root)
        }
    }

    #[test]
    fn a_derived_child_param_is_a_binding_of_its_parent() {
        // HII-18 AC 1: `rr` of `Top.m` is `t * 3.0` over the params of `Top`, and reads `t`
        let plan = DerivePlan::of(&DerivedBodies::chain());
        let first = &plan.bindings()[0];
        assert_eq!((first.parent.as_str(), first.child.as_str(), first.param.as_str()), ("Top", "Top.m", "rr"));
        assert_eq!(first.reads, ["t"]);
        assert_eq!(plan.readers("Top", "t"), [0]);
        assert!(plan.readers("Top", "other").is_empty());
        assert_eq!(plan.giving("Top.m", "rr").map(|b| b.function_index), Some(0));
        assert!(plan.giving("Top", "t").is_none(), "a param no placement gives is not derived");
    }

    #[test]
    fn a_chain_derives_top_down() {
        // HII-18 AC 1: a parent's binding comes before its children's, so applying them in plan
        // order gives the grandchild its value from the already recomputed middle param
        let plan = DerivePlan::of(&DerivedBodies::chain());
        let order: Vec<(&str, &str)> = plan.bindings().iter().map(|b| (b.child.as_str(), b.param.as_str())).collect();
        assert_eq!(order, [("Top.m", "rr"), ("Top.m.l", "r")]);
        assert_eq!(plan.bindings().iter().map(|b| b.function_index).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(plan.readers("Top.m", "rr"), [1]);
    }

    #[test]
    fn a_constant_placement_is_no_binding() {
        // `other: 7.0` is a `ChildValue::Const`: the instance table holds it, nothing derives it
        let plan = DerivePlan::of(&DerivedBodies::chain());
        assert!(plan.giving("Top.m", "other").is_none());
        assert_eq!(plan.bindings().len(), 2);
    }

    #[test]
    fn every_form_that_holds_an_operand_reports_the_params_it_reads() {
        // F1: the forms the walk once skipped (a method call) and the ones it kept, each over `a`
        let constant = |b: &mut IrBuilder| b.expression(Expression::Real(IrReal::new(0.0)), ValueType::F64, DerivedBodies::origin());
        assert_eq!(DerivedBodies::read_by(|_, a| Expression::Method { method: piperine_ir::ValueMethod::Max, receiver: a, arguments: Vec::new() }), [0]);
        assert_eq!(DerivedBodies::read_by(|b, a| Expression::Method { method: piperine_ir::ValueMethod::Max, receiver: constant(b), arguments: vec![a] }), [0]);
        assert_eq!(DerivedBodies::read_by(|_, a| Expression::Cast { expression: a, to: ValueType::F64 }), [0]);
        assert_eq!(DerivedBodies::read_by(|_, a| Expression::Block { statements: Vec::new(), value: Some(a) }), [0]);
        assert_eq!(DerivedBodies::read_by(|_, _| Expression::Real(IrReal::new(1.0))), Vec::<u32>::new());
    }
}
