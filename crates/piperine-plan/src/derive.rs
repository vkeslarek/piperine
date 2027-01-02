//! `DerivePlan`: the param values a design derives from other params (feature `host-ii`, X9).
//! A placement `Child(..) { r: r_top }` gives its child a param that is an expression over the
//! parent's params (`ChildValue::Expression`, kept beside the child by the IR), and a param nothing bound holds its default,
//! an expression over the earlier params of its own instance (`LiveDefault`, §8.1.16); the instance table holds
//! only the constant each folds to. A host `set` of a param such an expression reads must recompute
//! what derives from it, so the plan lists every such binding, with the params each one reads: a parent before its
//! children and, inside an instance, what its placement gives before the defaults it holds. A chain derives in one pass.
//!
//! The generated function is not the binding's own: the bindings of one parent body whose expressions have one shape
//! and whose params have one type share it, so that the source grows with what the design says, not with the
//! instances it places.

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};

use piperine_ir::{InstanceRead, BodyId, ChildValue, Expression, ExpressionId, InstanceId, Ir, ValueType};

use crate::child_index::ChildIndex;
use crate::expression_shape::ExpressionShapes;
use crate::gradient::RoundedCast;

thread_local! {
    /// How many derive plans this thread has computed: what `DerivePlan::computed_on_this_thread` reads.
    static COMPUTED: Cell<u64> = const { Cell::new(0) };
    /// How many params of a parent this thread has looked at: what `DerivePlan::params_visited_on_this_thread` reads.
    static VISITED: Cell<u64> = const { Cell::new(0) };
}

/// What gives a derived param its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeriveSource {
    /// The placement's block: an expression over the parent's params (§8.1.19).
    Placement,
    /// The param's own default: an expression over the earlier params of the same instance (§8.1.16).
    Default,
}

/// One derived param: `child`'s `param` is `expr` over the params of `parent`.
#[derive(Clone, Debug, PartialEq)]
pub struct DeriveBinding {
    /// What gives the param: its placement or its own default.
    pub source: DeriveSource,
    /// The index of the generated function that computes it, which the bindings that compute the same share.
    pub function_index: u32,
    /// The body of the instance whose params the expression reads.
    pub parent_body: BodyId,
    /// The path of the instance whose params the expression reads: `child` itself for a default.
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
    /// The params of the parent's instances the expression reads (§8.2.8), in the order of `Body::instance_reads`: the function
    /// takes their bytes after those of the parent's params.
    pub sibling_reads: Vec<SiblingRead>,
    /// The expression, over the parent body's params.
    pub expression: ExpressionId,
}

/// A public param of a placed instance a derived value reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiblingRead {
    /// The path of the instance that holds it.
    pub instance: String,
    /// Its name.
    pub param: String,
    /// Its place among the instance reads of the parent body.
    pub place: usize,
}

impl DeriveBinding {
    /// Every param the expression reads, each by the path of its instance and its name.
    pub fn inputs(&self) -> impl Iterator<Item = (&str, &str)> {
        let of_parent = self.reads.iter().map(|read| (self.parent.as_str(), read.as_str()));
        of_parent.chain(self.sibling_reads.iter().map(|read| (read.instance.as_str(), read.param.as_str())))
    }

    /// Whether the param it gives follows `param` of `instance`, one it reads, through a cast to `f16`, `f32` or `f128`: a difference of the function that
    /// computes it reads the rounding, 0 for a small move.
    pub fn rounds(&self, ir: &Ir, instance: &str, param: &str) -> bool {
        let Some(parent) = ir.instance_at(&self.parent).map(|instance| instance.body()) else { return false };
        let index = if instance == self.parent {
            parent.params().iter().position(|held| held.name == param)
        } else {
            self.sibling_reads.iter().find(|read| read.instance == instance && read.param == param).map(|read| parent.params().len() + read.place)
        };
        index.is_some_and(|index| RoundedCast::of_a_given_param(parent, self.expression, index))
    }
}

/// One param that is an expression over other params: one a placement gives over the params of its placer, or one that holds
/// its default over the params before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Derivation {
    /// What gives the param.
    pub(crate) source: DeriveSource,
    /// The instance whose params the expression reads: `child` itself for a default.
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
            let count = child.body().params().len();
            if let Some(parent) = child.parent()
                && let Some(placed) = children.position(parent.body().id(), child.name())
            {
                for (param, value) in parent.body().child_params(placed) {
                    let ChildValue::Expression(expression) = value else { continue };
                    if count > *param as usize {
                        derivations.push(Derivation { source: DeriveSource::Placement, parent: parent.id(), child: child.id(), param: *param, expression: *expression });
                    }
                }
            }
            for param in child.live_defaults().iter().filter(|param| count > **param as usize) {
                let Some(default) = child.body().live_default(*param) else { continue };
                derivations.push(Derivation { source: DeriveSource::Default, parent: child.id(), child: child.id(), param: *param, expression: default.expression });
            }
        }
        Derivation::ordered(ir, derivations)
    }

    /// `derivations`, in instance order, with each after those that give what it reads of a sibling instance: a design with no
    /// such read keeps the order it was made in, where a param already comes before those derived from it.
    fn ordered(ir: &Ir, derivations: Vec<Derivation>) -> Vec<Derivation> {
        if ir.instances().all(|instance| instance.body().instance_reads().is_empty()) {
            return derivations;
        }
        let giver: HashMap<(InstanceId, u32), usize> = derivations.iter().enumerate().map(|(at, derivation)| ((derivation.child, derivation.param), at)).collect();
        let mut waits = vec![0usize; derivations.len()];
        let mut unblocks: Vec<Vec<usize>> = vec![Vec::new(); derivations.len()];
        for (at, derivation) in derivations.iter().enumerate() {
            for read in derivation.inputs(ir) {
                if let Some(before) = giver.get(&read).copied().filter(|before| *before != at) {
                    waits[at] += 1;
                    unblocks[before].push(at);
                }
            }
        }
        // the first made of those that wait for nothing comes next
        let mut ready: BTreeSet<usize> = (0..derivations.len()).filter(|at| waits[*at] == 0).collect();
        let mut ordered = Vec::with_capacity(derivations.len());
        while let Some(at) = ready.pop_first() {
            ordered.push(derivations[at]);
            for next in &unblocks[at] {
                waits[*next] -= 1;
                if waits[*next] == 0 {
                    ready.insert(*next);
                }
            }
        }
        // values that read one another are refused at elaboration (`E0332`)
        assert_eq!(ordered.len(), derivations.len(), "a derived value reads itself");
        ordered
    }

    /// The params the expression reads, each by its instance and its index.
    fn inputs(&self, ir: &Ir) -> Vec<(InstanceId, u32)> {
        let parent = ir.instance(self.parent);
        DeriveParamReads::of(ir, self.expression)
            .into_iter()
            .filter_map(|index| match InstanceRead::place(index) {
                None => Some((self.parent, index)),
                Some(place) => parent.body().instance_reads().get(place).and_then(|read| Some((Derivation::sibling(ir, parent.path(), &read.instance)?, read.param))),
            })
            .collect()
    }

    /// The instance placed as `name` by the instance at `path`.
    pub(crate) fn sibling(ir: &Ir, path: &str, name: &str) -> Option<InstanceId> {
        ir.instance_at(&format!("{path}.{name}")).map(|instance| instance.id())
    }

    /// The binding of the derivation, computed by the function `function_index`, by the names a host uses.
    fn binding(&self, ir: &Ir, function_index: u32) -> DeriveBinding {
        let (parent, child) = (ir.instance(self.parent), ir.instance(self.child));
        let param = &child.body().params()[self.param as usize];
        // in the order the body declares them, each once: what is read is visited, never every param of the body
        let mut read = DeriveParamReads::of(ir, self.expression);
        read.sort_unstable();
        read.dedup();
        DeriveBinding {
            source: self.source,
            function_index,
            parent_body: parent.body().id(),
            parent: parent.path().to_string(),
            child: child.path().to_string(),
            param: param.name.clone(),
            param_index: self.param,
            value_type: param.value_type.clone(),
            sibling_reads: read
                .iter()
                .filter_map(|index| InstanceRead::place(*index))
                .filter_map(|place| {
                    let read = parent.body().instance_reads().get(place)?;
                    Some(SiblingRead { instance: format!("{}.{}", parent.path(), read.instance), param: read.name.clone(), place })
                })
                .collect(),
            reads: read.iter().filter_map(|index| parent.body().params().get(*index as usize)).inspect(|_| DerivePlan::visit_param()).map(|param| param.name.clone()).collect(),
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
    /// The position of the binding that gives a param, by instance path and then param name.
    giving: Positions<usize>,
    /// The positions of the bindings that read a param, by instance path and then param name.
    reading: Positions<Vec<usize>>,
}

/// What a plan knows of a param, by the path of its instance and then its name: looked up without building a key, so that a
/// design of many derived params costs no more for each.
type Positions<T> = HashMap<String, HashMap<String, T>>;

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
        let bindings: Vec<DeriveBinding> = Derivation::of(ir)
            .iter()
            .enumerate()
            .map(|(position, derivation)| {
                let mut binding = derivation.binding(ir, 0);
                binding.function_index = numbering.number(position, &binding, ir.instance(derivation.child).body().id());
                binding
            })
            .collect();
        let (mut giving, mut reading) = (Positions::<usize>::new(), Positions::<Vec<usize>>::new());
        for (position, binding) in bindings.iter().enumerate() {
            giving.entry(binding.child.clone()).or_default().insert(binding.param.clone(), position);
            for (instance, param) in binding.inputs() {
                reading.entry(instance.to_string()).or_default().entry(param.to_string()).or_default().push(position);
            }
        }
        DerivePlan { bindings, functions: numbering.functions, giving, reading }
    }

    /// How many derive plans `DerivePlan::of` has computed on the calling thread since it started: an open computes
    /// one, and its print, its load and its bind read that one.
    pub fn computed_on_this_thread() -> u64 {
        COMPUTED.with(Cell::get)
    }

    /// How many params of a parent the derivations made on the calling thread have looked at, one for each param each
    /// time: it grows with what the defaults and placements read, never with what their modules declare beside that.
    pub fn params_visited_on_this_thread() -> u64 {
        VISITED.with(Cell::get)
    }

    /// Counts one param of a parent looked at for a derivation: each place that walks them calls it inside its walk.
    pub fn visit_param() {
        VISITED.with(|visited| visited.set(visited.get() + 1));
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

    /// The positions in `bindings` of those that read `param` of `instance`, placements and defaults alike, in plan order.
    pub fn readers(&self, instance: &str, param: &str) -> &[usize] {
        self.reading.get(instance).and_then(|params| params.get(param)).map_or(&[], Vec::as_slice)
    }

    /// The binding of the placement that gives `param` of `instance`, if one does: a host cannot set such a param.
    pub fn giving(&self, instance: &str, param: &str) -> Option<&DeriveBinding> {
        self.deriving(instance, param).filter(|binding| binding.source == DeriveSource::Placement)
    }

    /// The binding of the default `param` of `instance` holds, if nothing bound it and its default reads a live param.
    pub fn holding_default(&self, instance: &str, param: &str) -> Option<&DeriveBinding> {
        self.deriving(instance, param).filter(|binding| binding.source == DeriveSource::Default)
    }

    /// The position in `bindings` of the default `param` of `instance` holds, if it holds one.
    pub fn default_position(&self, instance: &str, param: &str) -> Option<usize> {
        self.holding_default(instance, param)?;
        self.giving.get(instance).and_then(|params| params.get(param)).copied()
    }

    /// The binding that gives `param` of `instance`, a placement's or a default's: a param has one at most, a default being
    /// what stands when nothing bound it.
    pub fn deriving(&self, instance: &str, param: &str) -> Option<&DeriveBinding> {
        self.giving.get(instance).and_then(|params| params.get(param)).map(|position| &self.bindings[*position])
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
            assert_eq!(binding.parent_body, ir.top().body().id());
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
        let functions: Vec<&DeriveBinding> = plan.functions().collect();
        for binding in plan.bindings() {
            let function = functions[binding.function_index as usize];
            assert_eq!((function.parent_body, &function.value_type), (binding.parent_body, &binding.value_type));
        }
        let names: Vec<&str> = functions.iter().map(|f| ir.body(f.parent_body).name()).collect();
        assert_eq!(names, ["Top", "Mid", "Mid", "Mid"]);
    }

    #[test]
    fn a_default_is_not_given_by_a_placement() {
        // LPD-07: a host may set a param that holds its default, so `giving`, which refuses one, does not name it
        let plan = DerivePlan::of(&LiveDefaults::placed());
        let position = |binding: Option<&DeriveBinding>| binding.and_then(|b| plan.bindings().iter().position(|held| held == b));
        assert_eq!((position(plan.giving("Top.m", "g")), position(plan.holding_default("Top.m", "g")), position(plan.deriving("Top.m", "g"))), (None, Some(1), Some(1)));
        assert_eq!((position(plan.giving("Top.m", "r")), position(plan.holding_default("Top.m", "r")), position(plan.deriving("Top.m", "r"))), (Some(0), None, Some(0)));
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
