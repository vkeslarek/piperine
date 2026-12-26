//! A node chosen at elaboration (§1.4.7, user decision of 2026-11-24): an `if`, a `match` or a block whose result is a node
//! and whose value does not depend on the run names the node it folds to, wherever a node goes (a probe, a contribution
//! target, a connection). A node is a constant of the evaluator (`constants/evaluator/nodes.rs`), which folds the choice as it folds any
//! value; the params it reads are structural (`structural.rs`), so each body variant folds it to one node. A choice the run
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

use piperine_ir::{ExpressionId as LoweredExpr, IrOrigin, Terminal, ValueType};

use crate::elaboration::constants::{CompositeKind, ConstTree};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::bundle_references::BundleStart;
use crate::msl::Span;
use crate::pom::{BundlePlace, DeclarationId, DeclarationKind, FnData, BodyExpressionId, BodyExpressionKind, LanguageItem, PomResolution};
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

impl AnalogLowering<'_, '_, '_> {
    /// The node expression the choice `expr` folds to in `scope`: the arm its condition or scrutinee selects, the result of a
    /// block, through every choice nested in them. `None` when `expr` is no choice; `Some(None)` after a diagnostic.
    pub(in crate::elaboration) fn chosen_node(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<Option<FoldedNode>> {
        let chosen = self.folded_node(scope, expr)?;
        if chosen.is_none() && !self.refuse_panic(scope, expr) {
            // a condition that does not fold reads what only the run knows, through a function the checker cannot see into
            let message = "a node chosen by a condition that does not fold at elaboration chooses hardware at run time: a node is hardware, chosen at elaboration or named (§1.4.7)".to_string();
            let span = self.state.design.expression_node(expr).span;
            let file = self.state.design.declaration_data(self.state.design.expression_node(expr).owner).file;
            self.report(file, crate::msl::Diagnostic::new("E0133", message, span, "a node chosen at run time"));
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
        self.named_hardware(scope, name).filter(|bound| *bound != node)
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
        if !self.state.types.is_probe_choice(root) && !(chooses && self.known_node(scope, root).is_none()) {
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
                for arm in self.state.design.block_tail(then).into_iter().chain(*else_) {
                    self.walk_node_choice(scope, arm, call, walk);
                }
            }
            BodyExpressionKind::Match { arms, .. } => {
                for arm in arms {
                    self.walk_node_choice(scope, arm.body, call, walk);
                }
            }
            BodyExpressionKind::Block(block) => {
                if let Some(tail) = self.state.design.block_tail(block) {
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
        for value in self.state.design.block_tail(body).into_iter().chain(returned) {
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
            !self.design_index().owned_by(owner).iter().any(|expression| {
                let node = design.expression_node(*expression);
                node.span.start >= end && matches!(&node.kind, BodyExpressionKind::Assign { left, .. } if self.state.design.bindings_read_in(*left).contains(&read))
            })
        })
    }

    /// [`Self::chosen_node`] with no diagnostic: `Some(None)` for a choice that does not fold.
    pub(in crate::elaboration) fn folded_node(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<Option<FoldedNode>> {
        let chooses = matches!(self.state.design.expression_node(expr).kind, BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Block(_) | BodyExpressionKind::Loop { .. });
        if !chooses && self.node_function(expr).is_none() && !(self.reads_an_optional(expr) && self.names_hardware(self.typed(expr).as_ref())) {
            return None;
        }
        Some(self.known_node(scope, expr))
    }

    /// The node `expr` names once every choice in it is folded in `scope`. `None` when one does not fold.
    fn known_node(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<FoldedNode> {
        let bindings = self.scope_bindings(scope);
        let value = self.state.constants.value_with_nodes(expr, &bindings).ok()?;
        self.node_of_value(scope, &value)
    }

    /// The node the folded `value` is. A field or an element of a bundle a function names is found by the place of that bundle, for a
    /// later call of the function binds its names again. `None` for a value that is no node, and for a part of a bundle the run chooses.
    pub(super) fn node_of_value(&mut self, scope: &ElaboratorScope, value: &ConstTree) -> Option<FoldedNode> {
        let ConstTree::Composite { kind: CompositeKind::Node(expression), parts } = value else { return None };
        let Some(bundle) = parts.first() else { return Some(FoldedNode::named(*expression)) };
        let bundle = self.node_of_value(scope, bundle)?;
        let start = match bundle.place {
            Some(place) => BundleStart::Place(place),
            None => self.structure().bundle_start(scope, bundle.expression),
        };
        match start {
            BundleStart::Place(place) => Some(FoldedNode { expression: *expression, place: self.state.design.bundle_place_through(*expression, place) }),
            BundleStart::Chosen(_) => None,
            BundleStart::NoBundle => Some(FoldedNode::named(*expression)),
        }
    }

    /// Whether a name of type `ty` is one of hardware chosen as a node is: a node or a bundle.
    fn names_hardware(&self, ty: Option<&CheckedType>) -> bool {
        matches!(ty, Some(CheckedType::Node(_) | CheckedType::AnyNode)) || self.is_bundle(ty)
    }

    /// The function with a body the call `expr` calls, when its result is a node or a bundle.
    pub(in crate::elaboration) fn node_function(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let Some(Callee::Function(function) | Callee::Method(function)) = self.state.types.callee(expr) else { return None };
        if !self.names_hardware(self.typed(expr).as_ref()) {
            return None;
        }
        matches!(&self.state.design.declaration_data(function).kind, DeclarationKind::Fn(written) if written.body.is_some()).then_some(function)
    }
}
