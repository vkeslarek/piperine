//! A node chosen at elaboration (§1.4.7, user decision of 2026-11-24): an `if`, a `match` or a block whose result is a node
//! and whose value does not depend on the run names the node it folds to, wherever a node goes (a probe, a contribution
//! target, a connection). Its conditions read params, constants, generation indexes and the `let`s of its blocks, which fold
//! here; the params it reads are structural (`structural.rs`), so each body variant folds it to one node. A choice the run
//! makes is refused by the checker (`E0133`) where it makes structure, and one that does not fold here (a function that reads
//! the run) is refused with the same code. A call of a function that returns a node names the node its body gives for the
//! arguments of the call: its choices, its `let`s and each `return` whose condition folds.
//!
//! A probe makes no structure: of a node chosen at run time it is lowered through the choice itself, each arm's node giving
//! the probe (or the `ddx`) of that node, so the choice's conditions and scrutinees are evaluated once. A function that gives the
//! node is inlined there and gives the probe the same way.

use super::AnalogLowering;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use piperine_ir::{ExpressionId as LoweredExpr, IrOrigin, Terminal, TypeConstant, ValueType};

use crate::elaboration::constants::{Bindings, ConstTree};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::bundle_references::BundleStart;
use crate::msl::Span;
use crate::pom::{BodyArm, BlockNode, BundlePlace, DeclarationId, DeclarationKind, FnData, BodyExpressionId, BodyExpressionKind, BodyPatternKind, LanguageItem, PatternId, PomResolution, BodyStatementKind};
use crate::types::{Callee, CheckedType};

/// One node argument of a probe.
#[derive(Clone, Copy)]
pub(in crate::elaboration) enum NodeOperand {
    /// The argument as written.
    Written(BodyExpressionId),
    /// The terminal an arm of a choice gave.
    Taken(Terminal),
}

/// What a probe of nodes gives.
#[derive(Clone, Copy)]
pub(in crate::elaboration) enum ProbePurpose {
    /// Its value: a potential, or with `flow` a flow.
    Read {
        /// Whether the flow is read.
        flow: bool,
    },
    /// The derivative of a value against it (`ddx`).
    Derivative {
        /// The value differentiated.
        value: BodyExpressionId,
        /// The `ddx` call.
        span: Span,
    },
    /// The history of the potential, read by a function over a carrier (`histories.rs`).
    History {
        /// The function.
        item: LanguageItem,
    },
}

/// A probe being lowered over its node arguments.
#[derive(Clone)]
pub(in crate::elaboration) struct NodeProbe {
    /// The probe call.
    pub(in crate::elaboration) probe: BodyExpressionId,
    /// Its node arguments.
    pub(in crate::elaboration) operands: Vec<NodeOperand>,
    /// What it gives.
    pub(in crate::elaboration) purpose: ProbePurpose,
    /// The type of what it gives.
    pub(in crate::elaboration) value_type: ValueType,
    /// Where it is written.
    pub(in crate::elaboration) origin: IrOrigin,
}

/// The probe a run-time choice is being lowered for, and the argument the choice stands at: an arm that names a node gives
/// the probe of it.
#[derive(Clone)]
pub(in crate::elaboration) struct ChosenOperand {
    /// The probe.
    probe: NodeProbe,
    /// The argument chosen.
    at: usize,
    /// The expressions of the choice that give a node: the choices, and the arms that name one.
    nodes: BTreeSet<BodyExpressionId>,
}

impl ChosenOperand {
    /// The type of what the probe gives: the result of a function that gives the node, inlined for it.
    pub(in crate::elaboration) fn value_type(&self) -> ValueType {
        self.probe.value_type.clone()
    }

    /// The type the expression `expr` of the choice is lowered at, what the probe gives; `None` where `expr` is no part of
    /// the choice that gives a node (a condition, a statement of an arm).
    pub(in crate::elaboration) fn value_type_of(&self, expr: BodyExpressionId) -> Option<ValueType> {
        self.nodes.contains(&expr).then(|| self.probe.value_type.clone())
    }
}

/// What a node argument chosen at run time is made of.
pub(super) struct ChoiceWalk {
    /// The outermost choice.
    root: BodyExpressionId,
    /// Every expression of the choice that gives a node.
    nodes: BTreeSet<BodyExpressionId>,
    /// The node expressions its arms name.
    leaves: Vec<BodyExpressionId>,
}

/// A call a chosen node is followed into.
#[derive(Default)]
struct NodeCall {
    /// The function called; `None` where the probe is written.
    function: Option<DeclarationId>,
    /// The argument each parameter takes.
    given: BTreeMap<DeclarationId, BodyExpressionId>,
    /// The call the arguments are written in.
    caller: Option<Rc<NodeCall>>,
}

impl NodeCall {
    /// Whether `function` is being followed already, here or in a call around this one.
    fn runs(&self, function: DeclarationId) -> bool {
        self.function == Some(function) || self.caller.as_ref().is_some_and(|caller| caller.runs(function))
    }
}

/// The deepest nesting of calls a node is followed through: a recursion whose decisions fold ends before it.
const DEEPEST_CALL: usize = 64;

/// What a choice, a call or a name of a node or of a bundle folds to.
#[derive(Debug, Clone)]
pub(in crate::elaboration) struct FoldedNode {
    /// The expression that names it, where the choice is written.
    pub(in crate::elaboration) expression: BodyExpressionId,
    /// Its place, when `expression` is a field of a parameter or a `let` of a function called, which names nothing outside it.
    pub(in crate::elaboration) place: Option<BundlePlace>,
}

impl FoldedNode {
    /// The node `expression` names where the choice is written.
    fn named(expression: BodyExpressionId) -> FoldedNode {
        FoldedNode { expression, place: None }
    }
}

/// What a part of a body gives when a node is folded through it.
enum NodeFlow {
    /// Its value is this node.
    Gives(FoldedNode),
    /// It leaves the function with this node.
    Leaves(FoldedNode),
    /// It gives no node: what follows it runs.
    Continues,
    /// A decision in it does not fold.
    Undecided,
}

/// What folding a choice has bound so far: the constants of the `let`s of its blocks, and the `let`s that name a node.
struct ChoiceScope<'s> {
    /// Where the choice is written.
    scope: &'s ElaboratorScope,
    /// How many calls the choice being folded stands in.
    calls: usize,
    /// The params, generation indexes and folded `let`s the conditions read.
    bindings: Bindings,
    /// Each `let` of a block bound to a node or a bundle, to what it folds to, or to its initializer.
    nodes: BTreeMap<DeclarationId, FoldedNode>,
    /// The `let`s whose value binding was tried already, each once: a `let` that reads itself (`s = !s`), directly or through
    /// others, is not followed again, so the fold ends.
    followed: Vec<DeclarationId>,
}

impl AnalogLowering<'_, '_, '_> {
    /// The node expression the choice `expr` folds to in `scope`: the arm its condition or scrutinee selects, the result of a
    /// block, through every choice nested in them. `None` when `expr` is no choice; `Some(None)` after a diagnostic.
    pub(in crate::elaboration) fn chosen_node(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<Option<FoldedNode>> {
        let chosen = self.folded_node(scope, expr)?;
        if chosen.is_none() && !self.refuse_panic(scope, expr) {
            // a condition that does not fold reads what only the run knows, through a function the checker cannot see into
            let message = "a node chosen by a condition that does not fold at elaboration chooses hardware at run time: a node is hardware, chosen at elaboration or named (§1.4.7)".to_string();
            let span = self.state.design.expression_node(expr).span;
            self.report(scope.values.file, crate::msl::Diagnostic::new("E0133", message, span, "a node chosen at run time"));
        }
        Some(chosen)
    }

    /// The probe `probe`: over its terminals, or, at an argument chosen at run time, the choice itself with each of its nodes
    /// replaced by the probe of it.
    pub(super) fn lower_node_probe(&mut self, scope: &mut ElaboratorScope, probe: NodeProbe) -> Option<LoweredExpr> {
        for (at, operand) in probe.operands.iter().enumerate() {
            let NodeOperand::Written(written) = operand else { continue };
            // a node field of a bundle the run chose: the probe of that field of each
            if let Some(name) = self.structure().run_chosen_bundle(scope, *written) {
                return self.structure().lower_over_bundle(scope, name, |structure, scope| structure.analog().lower_node_probe(scope, probe.clone()));
            }
            if let Some(walk) = self.run_time_choice(scope, *written) {
                let chosen = ChosenOperand { probe: probe.clone(), at, nodes: walk.nodes };
                let outer = scope.values.chosen_operand.replace(chosen);
                let lowered = self.values().lower_expression(scope, walk.root);
                scope.values.chosen_operand = outer;
                return lowered;
            }
        }
        let mut terminals = Vec::with_capacity(probe.operands.len());
        for operand in &probe.operands {
            terminals.push(match operand {
                NodeOperand::Written(written) => self.lower_terminal(scope, *written)?,
                NodeOperand::Taken(terminal) => *terminal,
            });
        }
        match probe.purpose {
            ProbePurpose::Read { flow } => self.probe_read(scope, probe.probe, &terminals, flow, probe.value_type, probe.origin),
            ProbePurpose::History { item } => self.history_read(scope, (probe.probe, item), &terminals, probe.value_type, probe.origin),
            ProbePurpose::Derivative { value, span } => self.derivative_of(scope, value, probe.probe, &terminals, span, probe.origin),
        }
    }

    /// An arm of the choice being lowered that names the node `leaf`: the probe of it.
    pub(in crate::elaboration) fn lower_chosen_node(&mut self, scope: &mut ElaboratorScope, leaf: BodyExpressionId) -> Option<LoweredExpr> {
        // the name of a handle stands for the expression it was bound to, which may choose again
        if let Some(bound) = self.bound_node(scope, leaf)
            && scope.values.chosen_operand.as_ref().is_some_and(|chosen| chosen.nodes.contains(&bound))
        {
            return self.values().lower_expression(scope, bound);
        }
        let operand = match self.structure().run_chosen_bundle(scope, leaf) {
            Some(_) => NodeOperand::Written(leaf),
            None => NodeOperand::Taken(self.lower_terminal(scope, leaf)?),
        };
        let chosen = scope.values.chosen_operand.take()?;
        let mut probe = chosen.probe.clone();
        probe.operands[chosen.at] = operand;
        let lowered = self.lower_node_probe(scope, probe);
        scope.values.chosen_operand = Some(chosen);
        lowered
    }

    /// The expression the handle `node` names was bound to, when it names one.
    pub(super) fn bound_node(&self, scope: &ElaboratorScope, node: BodyExpressionId) -> Option<BodyExpressionId> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(node).kind else { return None };
        let PomResolution::Declaration(name) = self.state.design.path_node(*path).segments.last()?.resolution else { return None };
        scope.digital.handles.get(&name).copied().filter(|bound| *bound != node)
    }

    /// The choice the node argument `operand` makes at run time, itself or through the handles it names: one the checker
    /// found to read the run, or one that does not fold (a condition that calls a function reading the run).
    pub(super) fn run_time_choice(&mut self, scope: &ElaboratorScope, operand: BodyExpressionId) -> Option<ChoiceWalk> {
        // an optional node known here chooses nothing
        if self.is_optional_node(self.typed(operand).as_ref()) && self.optional_node(scope, operand).is_ok() {
            return None;
        }
        let mut nodes = BTreeSet::new();
        let mut at = self.digital().written_element(scope, operand);
        let root = loop {
            if !nodes.insert(at) {
                return None;
            }
            match &self.state.design.expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) => at = *inner,
                _ => match self.bound_node(scope, at) {
                    Some(bound) if self.chooses_as_bound(bound) => at = bound,
                    _ => break at,
                },
            }
        };
        let chooses = matches!(self.state.design.expression_node(root).kind, BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Block(_)) || self.node_function(root).is_some();
        if !self.state.types.is_probe_choice(root) && !(chooses && !self.folds(scope, root)) {
            return None;
        }
        // the walk starts again at the root: what led to it is lowered by no one
        let mut walk = ChoiceWalk { root, nodes: BTreeSet::new(), leaves: Vec::new() };
        self.walk_node_choice(scope, root, &Rc::default(), &mut walk);
        Some(walk)
    }

    /// Adds `at`, an expression that gives the node chosen, to `walk`, and those that give it its value: through parentheses,
    /// blocks, the arms of choices, the functions called, each with what `call` gives its parameters, and the names bound to a node.
    fn walk_node_choice(&self, scope: &ElaboratorScope, at: BodyExpressionId, call: &Rc<NodeCall>, walk: &mut ChoiceWalk) {
        // an arm that leaves its function gives no value: the value it leaves with is one of the function's
        if self.typed(at) == Some(CheckedType::Never) {
            return;
        }
        walk.nodes.insert(at);
        match &self.state.design.expression_node(at).kind {
            BodyExpressionKind::Parenthesized(inner) => self.walk_node_choice(scope, *inner, call, walk),
            BodyExpressionKind::If { then, else_, .. } => {
                for arm in self.tail_of(then).into_iter().chain(*else_) {
                    self.walk_node_choice(scope, arm, call, walk);
                }
            }
            BodyExpressionKind::Match { arms, .. } => {
                for arm in arms {
                    self.walk_node_choice(scope, arm.body, call, walk);
                }
            }
            BodyExpressionKind::Block(block) => {
                if let Some(tail) = self.tail_of(block) {
                    self.walk_node_choice(scope, tail, call, walk);
                }
            }
            BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } if let Some(function) = self.node_function(at).filter(|function| !call.runs(*function)) => self.walk_returned(scope, (at, function), call, walk),
            _ => match self.node_name(scope, at, call) {
                Some((bound, caller)) => self.walk_node_choice(scope, bound, &caller, walk),
                None => walk.leaves.push(at),
            },
        }
    }

    /// Adds the nodes the body of `function`, which the expression `at` calls, gives to `walk`: its last expression and the value of
    /// each `return`.
    fn walk_returned(&self, scope: &ElaboratorScope, (at, function): (BodyExpressionId, DeclarationId), call: &Rc<NodeCall>, walk: &mut ChoiceWalk) {
        let data = self.state.design.declaration_data(function);
        let DeclarationKind::Fn(FnData { body: Some(body), .. }) = &data.kind else { return };
        let parameters = data.children.iter().copied().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_)));
        let slots = self.written_slots(at);
        let given = parameters.zip(slots).filter_map(|(parameter, slot)| slot.map(|argument| (parameter, argument))).collect();
        let inside = Rc::new(NodeCall { function: Some(function), given, caller: Some(Rc::clone(call)) });
        let returned = self.body_expressions(body).into_iter().filter_map(|expression| match self.state.design.expression_node(expression).kind {
            BodyExpressionKind::Return(Some(value)) if self.names_hardware(self.typed(value).as_ref()) => Some(value),
            _ => None,
        });
        for value in self.tail_of(body).into_iter().chain(returned) {
            self.walk_node_choice(scope, value, &inside, walk);
        }
    }

    /// The arguments of the call `at`, one per parameter of its callee.
    fn written_slots(&self, at: BodyExpressionId) -> Vec<Option<BodyExpressionId>> {
        self.state.types.binding(at).map(<[_]>::to_vec).unwrap_or_default()
    }

    /// The expression the name `at` of a node stands for, and the call it is written in: the argument of a parameter, what a handle
    /// was bound to, or the initializer of a `let` of a function not entered yet. A `let` whose choice would read another value now
    /// is not followed ([`Self::chooses_as_bound`]).
    fn node_name(&self, scope: &ElaboratorScope, at: BodyExpressionId, call: &Rc<NodeCall>) -> Option<(BodyExpressionId, Rc<NodeCall>)> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(at).kind else { return None };
        let PomResolution::Declaration(name) = self.state.design.path_node(*path).segments.last()?.resolution else { return None };
        if let Some(argument) = call.given.get(&name) {
            return Some((*argument, call.caller.clone().unwrap_or_default()));
        }
        let bound = match self.bound_node(scope, at) {
            Some(bound) => bound,
            None if call.function.is_some() && self.names_hardware(self.typed_local(name).as_ref()) => self.let_initializer(name)?,
            None => return None,
        };
        self.chooses_as_bound(bound).then(|| (bound, Rc::clone(call)))
    }

    /// Whether the choice or the chain `initializer` of a `let`, lowered where the name is read, chooses as it did at the `let`: no
    /// local it reads is assigned after it.
    pub(in crate::elaboration) fn chooses_as_bound(&self, initializer: BodyExpressionId) -> bool {
        let design = self.state.design;
        let (owner, end) = (design.expression_node(initializer).owner, design.expression_node(initializer).span.end);
        self.state.design.bindings_read_in(initializer).into_iter().filter(|read| self.state.types.is_assigned(*read)).all(|read| {
            !(0..design.expression_count() as u32).map(BodyExpressionId).any(|expression| {
                let node = design.expression_node(expression);
                node.owner == owner && node.span.start >= end && matches!(&node.kind, BodyExpressionKind::Assign { left, .. } if self.state.design.bindings_read_in(*left).contains(&read))
            })
        })
    }

    /// Whether the choice `expr` folds to a node at elaboration.
    fn folds(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> bool {
        let mut within = ChoiceScope { scope, calls: 0, bindings: self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled), nodes: BTreeMap::new(), followed: Vec::new() };
        let reported = self.state.diagnostics.len();
        let folded = self.fold_choice(&mut within, expr).is_some();
        self.state.diagnostics.truncate(reported);
        folded
    }

    /// The value `block` ends with.
    fn tail_of(&self, block: &BlockNode) -> Option<BodyExpressionId> {
        match self.state.design.statement_node(*block.statements.last()?).kind {
            BodyStatementKind::Expression { expression, semi: false } => Some(expression),
            _ => None,
        }
    }

    /// [`Self::chosen_node`] with no diagnostic: `Some(None)` for a choice that does not fold.
    pub(in crate::elaboration) fn folded_node(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<Option<FoldedNode>> {
        let chooses = matches!(self.state.design.expression_node(expr).kind, BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Block(_) | BodyExpressionKind::Loop { .. });
        if !chooses && self.node_function(expr).is_none() && !(self.reads_an_optional(expr) && self.names_hardware(self.typed(expr).as_ref())) {
            return None;
        }
        let mut within = ChoiceScope { scope, calls: 0, bindings: self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled), nodes: BTreeMap::new(), followed: Vec::new() };
        Some(self.fold_choice(&mut within, expr))
    }

    /// Whether a name of type `ty` is one of hardware chosen as a node is: a node or a bundle.
    fn names_hardware(&self, ty: Option<&CheckedType>) -> bool {
        matches!(ty, Some(CheckedType::Node(_) | CheckedType::AnyNode)) || self.is_bundle(ty)
    }

    /// Whether the argument `argument` is a node or an optional one.
    fn names_an_argument_node(&self, argument: BodyExpressionId) -> bool {
        let ty = self.typed(argument);
        matches!(ty, Some(CheckedType::Node(_) | CheckedType::AnyNode)) || self.is_optional_node(ty.as_ref())
    }

    /// The function with a body the call `expr` calls, when its result is a node or a bundle.
    pub(in crate::elaboration) fn node_function(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let Some(Callee::Function(function) | Callee::Method(function)) = self.state.types.callee(expr) else { return None };
        if !self.names_hardware(self.typed(expr).as_ref()) {
            return None;
        }
        matches!(&self.state.design.declaration_data(function).kind, DeclarationKind::Fn(written) if written.body.is_some()).then_some(function)
    }

    /// The node expression `expr` names once every choice in it is folded: itself when it is no choice.
    fn fold_choice(&mut self, within: &mut ChoiceScope<'_>, expr: BodyExpressionId) -> Option<FoldedNode> {
        match self.fold_flow(within, expr) {
            NodeFlow::Gives(node) | NodeFlow::Leaves(node) => Some(node),
            NodeFlow::Continues | NodeFlow::Undecided => None,
        }
    }

    /// What `expr` gives once every choice in it is folded: a node, itself when it is no choice, or the leaving of its function.
    fn fold_flow(&mut self, within: &mut ChoiceScope<'_>, expr: BodyExpressionId) -> NodeFlow {
        let expr = self.peel_parentheses(expr);
        if self.reads_an_optional(expr) {
            return self.fold_held(within, expr).and_then(|held| held.as_node()).map_or(NodeFlow::Undecided, |node| NodeFlow::Gives(FoldedNode::named(node)));
        }
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::If { condition: cond, then, else_ } => match (self.choice_value(within, cond), else_) {
                (Ok(TypeConstant::Bool(true)), _) => self.fold_block(within, &then),
                (Ok(TypeConstant::Bool(false)), Some(else_)) => self.fold_flow(within, else_),
                (Ok(TypeConstant::Bool(false)), None) => NodeFlow::Continues,
                _ => NodeFlow::Undecided,
            },
            BodyExpressionKind::Match { scrutinee, arms } => match self.selected_arm(within, scrutinee, &arms) {
                Some(body) => self.fold_flow(within, body),
                None => NodeFlow::Undecided,
            },
            BodyExpressionKind::Block(block) => self.fold_block(within, &block),
            BodyExpressionKind::Return(Some(value)) => match self.fold_flow(within, value) {
                NodeFlow::Gives(node) | NodeFlow::Leaves(node) => NodeFlow::Leaves(node),
                other => other,
            },
            // what a loop does before it leaves the function is not followed
            BodyExpressionKind::For { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::Loop { .. } => NodeFlow::Undecided,
            BodyExpressionKind::Path(path) => match self.state.design.path_node(path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(local)) if let Some(bound) = within.nodes.get(&local).cloned().filter(|bound| bound.expression != expr) => match bound.place {
                    Some(_) => NodeFlow::Gives(bound),
                    None => self.fold_flow(within, bound.expression),
                },
                _ => NodeFlow::Gives(FoldedNode::named(expr)),
            },
            BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } if let Some(function) = self.node_function(expr) => self.fold_returned_node(within, expr, function),
            BodyExpressionKind::Field { .. } | BodyExpressionKind::Index { .. } => self.fold_field(within, expr),
            _ => NodeFlow::Gives(FoldedNode::named(expr)),
        }
    }

    /// The value of `expr`, a node an optional one decides or a value with one in a part, over the names bound so far. `None` when it
    /// does not fold, or when a name stands for the field of a bundle, whose place no expression names.
    fn fold_held(&mut self, within: &mut ChoiceScope<'_>, expr: BodyExpressionId) -> Option<ConstTree> {
        self.bind_read_lets(within, expr);
        let mut bindings = within.bindings.clone().naming_nodes();
        for (name, node) in &within.nodes {
            if node.place.is_some() {
                return None;
            }
            bindings.bind_nodes(*name, ConstTree::node(node.expression));
        }
        self.state.constants.value_with_nodes(expr, &bindings).ok()
    }

    /// The optional node the argument `argument` gives a parameter, for the fold of a call. `None` when it does not fold.
    fn fold_optional_argument(&mut self, within: &mut ChoiceScope<'_>, argument: BodyExpressionId) -> Option<ConstTree> {
        if self.is_optional_node(self.typed(argument).as_ref()) {
            return self.fold_held(within, argument);
        }
        let node = self.fold_choice(within, argument).filter(|node| node.place.is_none())?;
        Some(ConstTree::optional(Some(ConstTree::node(node.expression))))
    }

    /// What the field or element `expr` folds to: itself, but where the bundle it is read of is a name of the function followed or
    /// what a choice or a call gives, whose place is found where it stands: a later call of the same function binds its names again.
    fn fold_field(&mut self, within: &mut ChoiceScope<'_>, expr: BodyExpressionId) -> NodeFlow {
        let start = self.state.design.bundle_chain_start(expr);
        let bound = match &self.state.design.expression_node(start).kind {
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(local)) => within.nodes.get(&local).cloned(),
                _ => None,
            },
            _ if self.is_bundle(self.typed(start).as_ref()) => match self.fold_choice(within, start) {
                Some(folded) => Some(folded),
                None => return NodeFlow::Undecided,
            },
            _ => None,
        };
        let Some(bound) = bound else { return NodeFlow::Gives(FoldedNode::named(expr)) };
        let place = match bound.place {
            Some(place) => BundleStart::Place(place),
            None => self.structure().bundle_start(within.scope, bound.expression),
        };
        match place {
            BundleStart::Place(place) => NodeFlow::Gives(FoldedNode { expression: expr, place: self.state.design.bundle_place_through(expr, place) }),
            BundleStart::Chosen(_) => NodeFlow::Undecided,
            BundleStart::NoBundle => NodeFlow::Gives(FoldedNode::named(expr)),
        }
    }

    /// The node the call `call` of `function` gives: its body folded with each parameter bound to its argument, a node to the
    /// node it names and a value to its constant. The arguments are all read before any parameter is bound, so a call given as
    /// an argument of the same function changes none of them.
    fn fold_returned_node(&mut self, within: &mut ChoiceScope<'_>, call: BodyExpressionId, function: DeclarationId) -> NodeFlow {
        let data = self.state.design.declaration_data(function).clone();
        let DeclarationKind::Fn(FnData { body: Some(body), .. }) = &data.kind else { return NodeFlow::Undecided };
        if within.calls >= DEEPEST_CALL {
            return NodeFlow::Undecided;
        }
        let parameters: Vec<DeclarationId> = data.children.iter().copied().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).collect();
        let slots = self.values().call_slots(call);
        let (mut nodes, mut values, mut optional) = (Vec::new(), Vec::new(), Vec::new());
        for (parameter, slot) in parameters.into_iter().zip(slots) {
            let may_be_left_out = self.typed_local(parameter).is_some_and(|taken| taken.is_optional(self.state.design));
            match slot {
                None if may_be_left_out => optional.push((parameter, ConstTree::optional(None))),
                Some(argument) if may_be_left_out && self.names_an_argument_node(argument) => match self.fold_optional_argument(within, argument) {
                    Some(held) => optional.push((parameter, held)),
                    None => return NodeFlow::Undecided,
                },
                Some(argument) if self.state.types.handle(parameter) => match self.fold_choice(within, argument) {
                    Some(node) => nodes.push((parameter, node)),
                    None => return NodeFlow::Undecided,
                },
                Some(argument) => values.push((parameter, self.choice_value(within, argument).ok())),
                None => values.push((parameter, None)),
            }
        }
        within.nodes.extend(nodes);
        for (parameter, value) in values {
            within.bindings.unbind(parameter);
            if let Some(value) = value {
                within.bindings.bind(parameter, value);
            }
        }
        for (parameter, held) in optional {
            within.bindings.bind_nodes(parameter, held);
        }
        within.calls += 1;
        let flow = self.fold_block(within, body);
        within.calls -= 1;
        match flow {
            NodeFlow::Leaves(node) => NodeFlow::Gives(node),
            other => other,
        }
    }

    /// What the block `block` gives: its `let`s bound first (a node to its initializer, a value to its constant), each statement
    /// that may leave the function followed.
    fn fold_block(&mut self, within: &mut ChoiceScope<'_>, block: &BlockNode) -> NodeFlow {
        let count = block.statements.len();
        for (index, statement) in block.statements.iter().enumerate() {
            let flow = match self.state.design.statement_node(*statement).kind.clone() {
                BodyStatementKind::Let { pattern: pat, initial_value: Some(init), .. } => {
                    let BodyPatternKind::Identifier { binding, sub: None, .. } = self.state.design.pattern_node(pat).kind.clone() else { continue };
                    self.fold_let(within, binding, init)
                }
                BodyStatementKind::Expression { expression, semi } if index + 1 == count && !semi => return self.fold_flow(within, expression),
                BodyStatementKind::Expression { expression, .. } if self.values().leaves_early(expression) => match self.fold_flow(within, expression) {
                    NodeFlow::Gives(_) => NodeFlow::Continues,
                    other => other,
                },
                _ => NodeFlow::Continues,
            };
            if !matches!(flow, NodeFlow::Continues) {
                return flow;
            }
        }
        NodeFlow::Continues
    }

    /// Binds the `let` `binding` of `init`: a node to what gives it, a value to its constant when it folds. What it gives when its
    /// initializer leaves the function.
    fn fold_let(&mut self, within: &mut ChoiceScope<'_>, binding: DeclarationId, init: BodyExpressionId) -> NodeFlow {
        if self.names_hardware(self.typed_local(binding).as_ref()) {
            // folded where it stands: a later call of the same function binds its parameters again
            return match self.fold_flow(within, init) {
                NodeFlow::Gives(node) => {
                    within.nodes.insert(binding, node);
                    NodeFlow::Continues
                }
                // a node no read of the result asks for may stay undecided
                NodeFlow::Undecided if !self.values().leaves_early(init) => {
                    within.nodes.insert(binding, FoldedNode::named(init));
                    NodeFlow::Continues
                }
                other => other,
            };
        }
        if self.holds_optional_node(self.typed_local(binding).as_ref()) {
            let held = if self.state.types.is_assigned(binding) { None } else { self.fold_held(within, init) };
            within.bindings.unbind(binding);
            if let Some(held) = held {
                within.bindings.bind_nodes(binding, held);
            }
            return NodeFlow::Continues;
        }
        // bound again by each call of the function that holds it; one the body assigns is run to where it is read (`value_where_read`)
        within.bindings.unbind(binding);
        within.followed.retain(|followed| *followed != binding);
        if !self.state.types.is_assigned(binding)
            && let Ok(value) = self.state.constants.value(init, &within.bindings)
        {
            within.bindings.bind(binding, value);
        }
        NodeFlow::Continues
    }

    /// The constant `expr` folds to, the `let`s it reads bound first to the constants of their initializers (§1.4.7: a `let` of
    /// params and constants is one).
    fn choice_value(&mut self, within: &mut ChoiceScope<'_>, expr: BodyExpressionId) -> Result<TypeConstant, crate::elaboration::constants::ConstFault> {
        self.bind_read_lets(within, expr);
        self.state.constants.value_in_a_scope_of_its_own(expr, &within.bindings)
    }

    /// Binds every `let` `expr` reads that is not bound yet to the constant of its initializer, the `let`s that initializer reads
    /// first, or, for one a body assigns, to the value its statements leave it where `expr` reads it (`value_where_read`); one
    /// that does not fold stays unbound, so what reads it does not fold either.
    fn bind_read_lets(&mut self, within: &mut ChoiceScope<'_>, expr: BodyExpressionId) {
        for local in self.state.design.bindings_read_in(expr) {
            if within.bindings.get(local).is_some() || within.followed.contains(&local) {
                continue;
            }
            within.followed.push(local);
            if self.state.types.is_assigned(local) {
                if let Some(value) = self.value_where_read(within, local, expr) {
                    within.bindings.bind(local, value);
                }
                continue;
            }
            let Some(init) = self.let_initializer(local) else { continue };
            self.bind_read_lets(within, init);
            if let Ok(value) = self.state.constants.value(init, &within.bindings) {
                within.bindings.bind(local, value);
            }
        }
    }

    /// The value the `let` `local`, which its body assigns, holds where `at` reads it (§1.4.7; the checker judged its initializer,
    /// every value assigned to it and the conditions around those constant): the statements of its block from its `let` to the
    /// one that holds `at` run at elaboration, the `let`s they read from outside bound first. `None` when they do not fold, or
    /// when the statement that holds `at` assigns `local` before it (a choice nested in a block with an assignment).
    fn value_where_read(&mut self, within: &mut ChoiceScope<'_>, local: DeclarationId, at: BodyExpressionId) -> Option<TypeConstant> {
        let (stmts, from) = self.block_declaring(local)?;
        let read = self.state.design.expression_node(at).span;
        let holds = |span: crate::msl::Span| span.start <= read.start && read.end <= span.end;
        let to = stmts.iter().position(|stmt| holds(self.state.design.statement_node(*stmt).span))?;
        if to <= from {
            return None;
        }
        let assigned_before = |this: &Self, stmt: crate::pom::BodyStatementId| {
            crate::pom::BodyWalk::new(this.state.design).statement_children(stmt).into_iter().any(|child| {
                let mut inside = Vec::new();
                crate::pom::BodyWalk::new(this.state.design).descendants_depth_first(child, &mut inside);
                inside.into_iter().any(|expr| matches!(&this.state.design.expression_node(expr).kind, BodyExpressionKind::Assign { left: lhs, .. } if this.state.design.bindings_read_in(*lhs).contains(&local) && this.state.design.expression_node(expr).span.end <= read.start))
            })
        };
        if assigned_before(self, stmts[to]) {
            return None;
        }
        for stmt in &stmts[from..to] {
            for child in crate::pom::BodyWalk::new(self.state.design).statement_children(*stmt) {
                self.bind_read_lets(within, child);
            }
        }
        self.state.constants.local_after(at, &stmts[from..to], local, &within.bindings)
    }

    /// The name the pattern `pattern` binds to the whole value it is given, when it is only a name and no constant's.
    fn bound_whole(&self, pattern: PatternId) -> Option<DeclarationId> {
        match self.state.design.pattern_node(pattern).kind {
            BodyPatternKind::Identifier { binding, resolution: PomResolution::Unresolved, sub: None, .. } => Some(binding),
            _ => None,
        }
    }

    /// The body of the arm of a `match` over `scrutinee` that its constant selects: the first whose pattern holds and whose guard
    /// is true. `None` when the scrutinee or a guard does not fold, or no arm matches.
    fn selected_arm(&mut self, within: &mut ChoiceScope<'_>, scrutinee: BodyExpressionId, arms: &[BodyArm]) -> Option<BodyExpressionId> {
        let subject = self.choice_value(within, scrutinee).ok()?;
        for arm in arms {
            match self.bound_whole(arm.pattern) {
                Some(binding) => {
                    within.bindings.unbind(binding);
                    within.bindings.bind(binding, subject);
                }
                None if self.structure().constant_pattern_holds(&within.bindings, arm.pattern, subject)? => {}
                None => continue,
            }
            let guarded = match arm.guard {
                Some(guard) => match self.choice_value(within, guard) {
                    Ok(TypeConstant::Bool(holds)) => holds,
                    _ => return None,
                },
                None => true,
            };
            if guarded {
                return Some(arm.body);
            }
        }
        None
    }
}
