//! `DerivePlan`: the param values a design derives from other params (feature `host-ii`, X9).
//! A placement `Child(..) { r: r_top }` gives its child a param that is an expression over the
//! parent's params (`ChildValue::Expression`, kept beside the child by the IR), and a param nothing bound holds its default,
//! an expression over the earlier params of its own instance (`LiveDefault`, §8.1.16); the instance table holds
//! only the constant each folds to. A host `set` of a param such an expression reads must recompute
//! what derives from it, so the plan lists every such binding, with the params each one reads: a parent before its children
//! and, inside an instance, what its placement gives before the defaults it holds. A chain derives in one pass.
//!
//! Bindings that evaluate one expression share one generated function (`DeriveFunction`): a body placed many times has one per
//! expression, not one per instance.

use std::cell::Cell;
use std::collections::HashMap;

use piperine_ir::{BodyId, ChildValue, Expression, ExpressionId, InstanceHandle, Ir, ValueType};

use crate::child_index::ChildIndex;

thread_local! {
    /// How many derive plans this thread has computed: what `DerivePlan::computed_on_this_thread` reads.
    static COMPUTED: Cell<u64> = const { Cell::new(0) };
}

/// What gives a derived param its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeriveSource {
    /// The placement's block: an expression over the parent's params (§8.1.19).
    Placement,
    /// The param's own default: an expression over the earlier params of the same instance (§8.1.16).
    Default,
}

/// One derived param: `child`'s `param` is `expression` over the params of `parent`.
#[derive(Clone, Debug, PartialEq)]
pub struct DeriveBinding {
    /// What gives the param: its placement or its own default.
    pub source: DeriveSource,
    /// The index of the generated function that computes it, shared by every binding of the same expression
    /// (`DerivePlan::functions`).
    pub function_index: u32,
    /// The path of the instance whose params the expression reads: `child` itself for a default.
    pub parent: String,
    /// The body whose params the expression reads: that of `parent`.
    pub body: BodyId,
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

/// One generated function of the plan: an expression over the params of a body, whatever the number of instances it gives a
/// param of.
#[derive(Clone, Debug, PartialEq)]
pub struct DeriveFunction {
    /// Its index: its place in `DerivePlan::functions`.
    pub index: u32,
    /// The body whose params the expression reads.
    pub body: BodyId,
    /// The expression, over the params of `body`.
    pub expression: ExpressionId,
    /// The type of the param it gives.
    pub value_type: ValueType,
    /// The position in `DerivePlan::bindings` of the first binding that uses it.
    pub first: usize,
}

/// Every derived param of a design, in the order a write recomputes them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DerivePlan {
    bindings: Vec<DeriveBinding>,
    functions: Vec<DeriveFunction>,
}

impl DerivePlan {
    /// The derived bindings of `ir`, the instances in the IR's order (a parent before its children): for each, one per
    /// `ChildValue::Expression` of its placement, in the order they were set, then one per default it holds, in the order of
    /// its params. A child is found among its parent's children by name, through one `ChildIndex`.
    pub fn of(ir: &Ir) -> DerivePlan {
        COMPUTED.with(|computed| computed.set(computed.get() + 1));
        let children = ChildIndex::of(ir);
        let mut collected = DeriveCollection::of(ir);
        for instance in ir.instances() {
            collected.placement(&children, instance);
            collected.defaults(instance);
        }
        collected.plan
    }

    /// How many derive plans `DerivePlan::of` has computed on the calling thread since it started: an open computes
    /// one, and its print, its load and its bind read that one.
    pub fn computed_on_this_thread() -> u64 {
        COMPUTED.with(Cell::get)
    }

    /// The bindings, in the order a write recomputes them.
    pub fn bindings(&self) -> &[DeriveBinding] {
        &self.bindings
    }

    /// The generated functions, `DeriveBinding::function_index` the index of each, in the order the bindings first use them.
    pub fn functions(&self) -> &[DeriveFunction] {
        &self.functions
    }

    /// Whether the design derives nothing.
    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    /// The positions in `bindings` of those that read `param` of `instance`, placements and defaults alike.
    pub fn readers(&self, instance: &str, param: &str) -> Vec<usize> {
        self.bindings.iter().enumerate().filter(|(_, binding)| binding.parent == instance && binding.reads.iter().any(|read| read == param)).map(|(position, _)| position).collect()
    }

    /// The binding of the placement that gives `param` of `instance`, if one does: a host cannot set such a param.
    pub fn giving(&self, instance: &str, param: &str) -> Option<&DeriveBinding> {
        self.deriving(instance, param).filter(|binding| binding.source == DeriveSource::Placement)
    }

    /// The binding of the default `param` of `instance` holds, if nothing bound it and its default reads a live param.
    pub fn defaulting(&self, instance: &str, param: &str) -> Option<&DeriveBinding> {
        self.deriving(instance, param).filter(|binding| binding.source == DeriveSource::Default)
    }

    /// The binding that gives `param` of `instance`, a placement's or a default's: a param has one at most, a default being
    /// what stands when nothing bound it.
    pub fn deriving(&self, instance: &str, param: &str) -> Option<&DeriveBinding> {
        self.bindings.iter().find(|binding| binding.child == instance && binding.param == param)
    }
}

/// The plan as it is collected, with the function each expression met so far has.
struct DeriveCollection<'a> {
    /// The design.
    ir: &'a Ir,
    /// What has been collected.
    plan: DerivePlan,
    /// The function of each expression over the params of a body.
    met: HashMap<(BodyId, ExpressionId), u32>,
    /// The names of the params each function reads, by its index.
    reads: Vec<Vec<String>>,
}

impl<'a> DeriveCollection<'a> {
    /// A collection over `ir` that holds nothing yet.
    fn of(ir: &'a Ir) -> DeriveCollection<'a> {
        DeriveCollection { ir, plan: DerivePlan::default(), met: HashMap::new(), reads: Vec::new() }
    }

    /// The params the placement of `child` gives it as expressions over the params of its parent.
    fn placement(&mut self, children: &ChildIndex, child: InstanceHandle<'a>) {
        let Some(parent) = child.parent() else { return };
        let Some(placed) = children.position(parent.body().id(), child.name()) else { return };
        for (param, value) in parent.body().child_params(placed) {
            let ChildValue::Expression(expression) = value else { continue };
            self.bind(DeriveSource::Placement, parent, child, *param, *expression);
        }
    }

    /// The params of `instance` that hold their default.
    fn defaults(&mut self, instance: InstanceHandle<'a>) {
        for param in instance.live_defaults() {
            let Some(default) = instance.body().live_default(*param) else { continue };
            self.bind(DeriveSource::Default, instance, instance, *param, default.expression);
        }
    }

    /// Adds the binding of param `index` of `child` to `expression` over the params of `reader`.
    fn bind(&mut self, source: DeriveSource, reader: InstanceHandle<'a>, child: InstanceHandle<'a>, index: u32, expression: ExpressionId) {
        let Some(param) = child.body().params().get(index as usize) else { return };
        let function_index = self.function(reader, expression, &param.value_type);
        self.plan.bindings.push(DeriveBinding {
            source,
            function_index,
            parent: reader.path().to_string(),
            body: reader.body().id(),
            child: child.path().to_string(),
            param: param.name.clone(),
            param_index: index,
            value_type: param.value_type.clone(),
            reads: self.reads[function_index as usize].clone(),
            expression,
        });
    }

    /// The function of `expression` over the params of the body of `reader`: the one a binding before has, or a new one the
    /// next binding is the first of.
    fn function(&mut self, reader: InstanceHandle<'a>, expression: ExpressionId, value_type: &ValueType) -> u32 {
        let body = reader.body();
        if let Some(index) = self.met.get(&(body.id(), expression)) {
            return *index;
        }
        let index = self.plan.functions.len() as u32;
        let read = DeriveParamReads::of(self.ir, expression);
        self.reads.push(body.params().iter().enumerate().filter(|(at, _)| read.contains(&(*at as u32))).map(|(_, param)| param.name.clone()).collect());
        self.plan.functions.push(DeriveFunction { index, body: body.id(), expression, value_type: value_type.clone(), first: self.plan.bindings.len() });
        self.met.insert((body.id(), expression), index);
        index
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
    use piperine_ir_fixtures::live_defaults::LiveDefaults;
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

    /// The bindings of `LiveDefaults::placed()`, each as the param it gives, the instance it reads and its source.
    const PLACED: [(&str, &str, DeriveSource); 7] = [
        ("Top.m.r", "Top", DeriveSource::Placement),
        ("Top.m.g", "Top.m", DeriveSource::Default),
        ("Top.m.g2", "Top.m", DeriveSource::Default),
        ("Top.m.l.x", "Top.m", DeriveSource::Placement),
        ("Top.n.g", "Top.n", DeriveSource::Default),
        ("Top.n.g2", "Top.n", DeriveSource::Default),
        ("Top.n.l.x", "Top.n", DeriveSource::Placement),
    ];

    #[test]
    fn a_held_default_is_a_binding_of_its_own_instance() {
        // LPD-03: `R` alone holds `g = 1.0 / r` and `g2 = 2.0 * g`, a chain in the order of the params
        let ir = LiveDefaults::ir();
        let plan = DerivePlan::of(&ir);
        let held: Vec<(&str, &[String])> = plan.bindings().iter().map(|b| (b.param.as_str(), b.reads.as_slice())).collect();
        assert_eq!(held, [("g", ["r".to_string()].as_slice()), ("g2", ["g".to_string()].as_slice())]);
        for binding in plan.bindings() {
            assert_eq!((binding.parent.as_str(), binding.child.as_str(), binding.source), ("R", "R", DeriveSource::Default));
            assert_eq!(binding.body, ir.top().body().id());
        }
        assert_eq!(plan.bindings().iter().map(|b| b.param_index).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn a_placement_comes_before_the_defaults_and_both_before_the_children() {
        // LPD-03: the default of `Top.m.g` reads the `r` its placement gives, and the placement of the leaf reads `g`
        let plan = DerivePlan::of(&LiveDefaults::placed());
        let order: Vec<(String, &str, DeriveSource)> = plan.bindings().iter().map(|b| (format!("{}.{}", b.child, b.param), b.parent.as_str(), b.source)).collect();
        assert_eq!(order, PLACED.map(|(param, parent, source)| (param.to_string(), parent, source)));
    }

    #[test]
    fn the_instances_of_a_body_share_one_function_per_expression() {
        // LPD-05: `Top.m` and `Top.n` hold the same two defaults and place the same leaf
        let ir = LiveDefaults::placed();
        let plan = DerivePlan::of(&ir);
        assert_eq!(plan.bindings().iter().map(|b| b.function_index).collect::<Vec<_>>(), [0, 1, 2, 3, 1, 2, 3]);
        let functions = plan.functions();
        assert_eq!(functions.iter().map(|f| (f.index, f.first)).collect::<Vec<_>>(), [(0, 0), (1, 1), (2, 2), (3, 3)]);
        for binding in plan.bindings() {
            let function = &functions[binding.function_index as usize];
            assert_eq!((function.body, function.expression, &function.value_type), (binding.body, binding.expression, &binding.value_type));
        }
        let names: Vec<&str> = functions.iter().map(|f| ir.body(f.body).name()).collect();
        assert_eq!(names, ["Top", "Mid", "Mid", "Mid"]);
    }

    #[test]
    fn a_default_is_not_given_by_a_placement() {
        // LPD-07: a host may set a param that holds its default, so `giving`, which refuses one, does not name it
        let plan = DerivePlan::of(&LiveDefaults::placed());
        let position = |binding: Option<&DeriveBinding>| binding.and_then(|b| plan.bindings().iter().position(|held| held == b));
        assert_eq!((position(plan.giving("Top.m", "g")), position(plan.defaulting("Top.m", "g")), position(plan.deriving("Top.m", "g"))), (None, Some(1), Some(1)));
        assert_eq!((position(plan.giving("Top.m", "r")), position(plan.defaulting("Top.m", "r")), position(plan.deriving("Top.m", "r"))), (Some(0), None, Some(0)));
        assert!(plan.deriving("Top.n", "r").is_none(), "`Top.n.r` holds a default that reads no param");
    }

    #[test]
    fn the_readers_of_a_param_are_placements_and_defaults() {
        // LPD-05: `g` of `Top.n` is read by the default of `g2` and by the placement of the leaf
        let plan = DerivePlan::of(&LiveDefaults::placed());
        assert_eq!(plan.readers("Top.n", "g"), [5, 6]);
        assert_eq!(plan.readers("Top.n", "r"), [4]);
        assert!(plan.readers("Top.n", "g2").is_empty());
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
