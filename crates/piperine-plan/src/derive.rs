//! `DerivePlan`: the param values a design derives from other params (feature `host-ii`, X9).
//! A placement `Child(..) { r: r_top }` gives its child a param that is an expression over the
//! parent's params (`ChildValue::Expression`, kept beside the child by the IR); the instance table holds
//! only the constant that expression folds to. A host `set` of a parent's param must recompute
//! what derives from it, so the plan lists every such binding, a parent before its children (a
//! chain derives top-down), with the parent's params each one reads.
//!
//! The generated function is not the binding's own: the bindings of one parent body whose expressions have one shape
//! and whose params have one type share it, so that the source grows with what the design says, not with the
//! instances it places.

use std::cell::Cell;
use std::collections::HashMap;

use piperine_ir::{BodyId, ChildValue, Expression, ExpressionId, InstanceId, Ir, ValueType};

use crate::child_index::ChildIndex;
use crate::expression_shape::ExpressionShapes;
use crate::gradient::RoundedCast;

thread_local! {
    /// How many derive plans this thread has computed: what `DerivePlan::computed_on_this_thread` reads.
    static COMPUTED: Cell<u64> = const { Cell::new(0) };
}

/// One derived param: `child`'s `param` is `expr` over the params of `parent`.
#[derive(Clone, Debug, PartialEq)]
pub struct DeriveBinding {
    /// The index of the generated function that computes it, which the bindings that compute the same share.
    pub function_index: u32,
    /// The body of the instance whose params the expression reads.
    pub parent_body: BodyId,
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

impl DeriveBinding {
    /// Whether the param it gives follows `param` of its parent through a cast to `f16`, `f32` or `f128`: a difference of the function that
    /// computes it reads the rounding, 0 for a small move.
    pub fn rounds(&self, ir: &Ir, param: &str) -> bool {
        let Some(parent) = ir.instance_at(&self.parent).map(|instance| instance.body()) else { return false };
        let index = parent.params().iter().position(|held| held.name == param);
        index.is_some_and(|index| RoundedCast::of_a_given_param(parent, self.expression, index))
    }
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

    /// The binding of the derivation, computed by the function `function_index`, by the names a host uses.
    fn binding(&self, ir: &Ir, function_index: u32) -> DeriveBinding {
        let (parent, child) = (ir.instance(self.parent), ir.instance(self.child));
        let param = &child.body().params()[self.param as usize];
        let read = DeriveParamReads::of(ir, self.expression);
        DeriveBinding {
            function_index,
            parent_body: parent.body().id(),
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
    /// The position in `bindings` of the first binding of each function, by function index.
    functions: Vec<usize>,
}

/// The functions of a plan as its bindings are numbered.
struct FunctionNumbering<'a> {
    /// The design.
    ir: &'a Ir,
    /// The shapes of the expressions met.
    shapes: ExpressionShapes<'a>,
    /// The function of each expression of a parent body given to a param of a child body: what spares writing the
    /// shape of a placement again for each instance of its body.
    by_placement: HashMap<(BodyId, ExpressionId, BodyId, u32), u32>,
    /// The function of each parent body, shape and type of param.
    by_shape: HashMap<(BodyId, u32, String), u32>,
    /// The position of the first binding of each function.
    functions: Vec<usize>,
}

impl FunctionNumbering<'_> {
    /// The function of `binding`, which stands at `position` of the plan and gives a param of `child`: that of an
    /// earlier binding that computes the same, else the next one.
    fn number(&mut self, position: usize, binding: &DeriveBinding, child: BodyId) -> u32 {
        let placement = (binding.parent_body, binding.expression, child, binding.param_index);
        if let Some(function) = self.by_placement.get(&placement) {
            return *function;
        }
        let shape = self.shapes.expression(binding.expression, self.ir.body(binding.parent_body).locals());
        let next = self.functions.len() as u32;
        let function = *self.by_shape.entry((binding.parent_body, shape, format!("{:?}", binding.value_type))).or_insert(next);
        if function == next {
            self.functions.push(position);
        }
        self.by_placement.insert(placement, function);
        function
    }
}

impl DerivePlan {
    /// The derived bindings of `ir`: one per `ChildValue::Expression` of each instance's placement, the
    /// instances in the IR's order (a parent before its children), a placement's params in the
    /// order they were set. A child is found among its parent's children by name, through one `ChildIndex`.
    pub fn of(ir: &Ir) -> DerivePlan {
        COMPUTED.with(|computed| computed.set(computed.get() + 1));
        let mut numbering = FunctionNumbering { ir, shapes: ExpressionShapes::of(ir), by_placement: HashMap::new(), by_shape: HashMap::new(), functions: Vec::new() };
        let bindings = Derivation::of(ir)
            .iter()
            .enumerate()
            .map(|(position, derivation)| {
                let mut binding = derivation.binding(ir, 0);
                binding.function_index = numbering.number(position, &binding, ir.instance(derivation.child).body().id());
                binding
            })
            .collect();
        DerivePlan { bindings, functions: numbering.functions }
    }

    /// How many derive plans `DerivePlan::of` has computed on the calling thread since it started: an open computes
    /// one, and its print, its load and its bind read that one.
    pub fn computed_on_this_thread() -> u64 {
        COMPUTED.with(Cell::get)
    }

    /// The bindings, a param before those derived from it.
    pub fn bindings(&self) -> &[DeriveBinding] {
        &self.bindings
    }

    /// One binding for each generated function, the first that it computes, `k` the index of each.
    pub fn functions(&self) -> impl Iterator<Item = &DeriveBinding> {
        self.functions.iter().map(|position| &self.bindings[*position])
    }

    /// Whether the design derives nothing.
    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    /// The bindings (by their place in [`DerivePlan::bindings`]) that read `param` of `instance`, in plan order.
    pub fn readers(&self, instance: &str, param: &str) -> Vec<usize> {
        self.bindings.iter().enumerate().filter(|(_, b)| b.parent == instance && b.reads.iter().any(|r| r == param)).map(|(position, _)| position).collect()
    }

    /// The binding that gives `param` of `instance`, if the design derives it.
    pub fn giving(&self, instance: &str, param: &str) -> Option<&DeriveBinding> {
        self.bindings.iter().find(|b| b.child == instance && b.param == param)
    }
}

/// The params an expression reads: one walk over every form of `Expr`, shared by the derive plan
/// (which bindings a `set` must recompute) and by the host's refusals (which params others derive
/// from). It walks what `Expression::operands` and `Expression::statements` give, which name every form.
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
            // the statements of a block run before its value
            Expression::Block { statements, value } => {
                for statement in statements {
                    DeriveParamReads::walk_all(ir, &ir.statement(*statement).operands(), out);
                }
                if let Some(value) = value {
                    DeriveParamReads::walk(ir, *value, out);
                }
            }
            form => {
                DeriveParamReads::walk_all(ir, &form.operands(), out);
                for statement in form.statements() {
                    DeriveParamReads::walk_all(ir, &ir.statement(*statement).operands(), out);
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
            BodyParam { name: name.into(), value_type: ValueType::F64, default: Some(TypeConstant::Real(IrReal::new(1.0))), check: None, check_label: None, structure: Default::default(), source: Default::default(), origin: DerivedBodies::origin() }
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

        /// `Top { t } { m: Mid { rr: t * 3.0 }, n: Mid { rr: t * 3.0 }, o: Mid { rr: t * 4.0 } }`, each placement's
        /// expression written apart, and `Mid { rr } { l: Leaf { r: rr * 2.0 } }`.
        fn repeated() -> Ir {
            let mut b = IrBuilder::new();
            let leaf = b.body(DerivedBodies::spec("Leaf", vec![DerivedBodies::param("r")], Vec::new()));
            let mid = b.body(DerivedBodies::spec("Mid", vec![DerivedBodies::param("rr")], vec![DerivedBodies::placed("l", leaf)]));
            let placed = ["m", "n", "o"].map(|name| DerivedBodies::placed(name, mid)).to_vec();
            let top = b.body(DerivedBodies::spec("Top", vec![DerivedBodies::param("t")], placed));
            let scaled = |b: &mut IrBuilder, body, child, factor: f64| {
                let factor = b.expression(Expression::Real(IrReal::new(factor)), ValueType::F64, DerivedBodies::origin());
                let read = b.expression(Expression::Param(0), ValueType::F64, DerivedBodies::origin());
                let product = b.expression(Expression::Binary { operator: piperine_ir::BinaryOp::Mul, left: read, right: factor }, ValueType::F64, DerivedBodies::origin());
                b.child_param(body, child, 0, ChildValue::Expression(product)).expect("a body this builder handed out");
            };
            scaled(&mut b, mid, 0, 2.0);
            scaled(&mut b, top, 0, 3.0);
            scaled(&mut b, top, 1, 3.0);
            scaled(&mut b, top, 2, 4.0);
            let t = b.instance(DerivedBodies::instance("Top", "Top", top, None, vec![DerivedBodies::real(1.0)]));
            for name in ["m", "n", "o"] {
                let m = b.instance(DerivedBodies::instance(&format!("Top.{name}"), name, mid, Some(t), vec![DerivedBodies::real(3.0)]));
                b.instance(DerivedBodies::instance(&format!("Top.{name}.l"), "l", leaf, Some(m), vec![DerivedBodies::real(6.0)]));
            }
            b.finish(t)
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
    fn bindings_that_compute_the_same_share_a_function() {
        // `m.rr` and `n.rr` are `t * 3.0` written twice, `o.rr` is `t * 4.0`, and the three leaves derive from one
        // body's placement: six bindings, three functions
        let plan = DerivePlan::of(&DerivedBodies::repeated());
        let numbered: Vec<(&str, u32)> = plan.bindings().iter().map(|b| (b.child.as_str(), b.function_index)).collect();
        assert_eq!(numbered, [("Top.m", 0), ("Top.m.l", 1), ("Top.n", 0), ("Top.n.l", 1), ("Top.o", 2), ("Top.o.l", 1)]);
        assert_eq!(plan.functions().map(|b| b.child.as_str()).collect::<Vec<_>>(), ["Top.m", "Top.m.l", "Top.o"]);
        assert_eq!(plan.readers("Top", "t"), [0, 2, 4]);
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
