//! A node chosen at elaboration (§1.4.7, user decision of 2026-11-24): an `if`, a `match` or a block whose result is a node
//! and whose value does not depend on the run names the node it folds to, wherever a node goes (a probe, a contribution
//! target, a connection). Its conditions read params, constants, generation indexes and the `let`s of its blocks, which fold
//! here; the params it reads are structural (`structural.rs`), so each body variant folds it to one node. A choice the run
//! makes is refused by the checker (`E0133`) where it makes structure, and one that does not fold here (a function that reads
//! the run) is refused with the same code.
//!
//! A probe makes no structure: of a node chosen at run time it is lowered through the choice itself, each arm's node giving
//! the probe (or the `ddx`) of that node, so the choice's conditions and scrutinees are evaluated once.

use super::AnalogLowering;
use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{ExpressionId as LoweredExpr, IrOrigin, Terminal, TypeConstant, ValueType};

use crate::elaboration::constants::Bindings;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Span;
use crate::pom::{BodyArm, BlockNode, DeclarationId, BodyExpressionId, BodyExpressionKind, BodyPatternKind, LanguageItem, PomResolution, BodyStatementKind};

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

impl ChoiceWalk {
    /// The outermost choice, the handles that name it followed.
    pub(super) fn root(&self) -> BodyExpressionId {
        self.root
    }
}

/// What folding a choice has bound so far: the constants of the `let`s of its blocks, and the `let`s that name a node.
struct ChoiceScope {
    /// The params, generation indexes and folded `let`s the conditions read.
    bindings: Bindings,
    /// Each `let` of a block bound to a node, to its initializer.
    nodes: BTreeMap<DeclarationId, BodyExpressionId>,
    /// The `let`s whose value binding was tried already, each once: a `let` that reads itself (`s = !s`), directly or through
    /// others, is not followed again, so the fold ends.
    followed: Vec<DeclarationId>,
}

impl AnalogLowering<'_, '_, '_> {
    /// The node expression the choice `expr` folds to in `scope`: the arm its condition or scrutinee selects, the result of a
    /// block, through every choice nested in them. `None` when `expr` is no choice; `Some(None)` after a diagnostic.
    pub(in crate::elaboration) fn chosen_node(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<Option<BodyExpressionId>> {
        let chosen = self.folded_node(scope, expr)?;
        if chosen.is_none() {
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
        if let Some(bound) = self.bound_node(scope, leaf) {
            return self.values().lower_expression(scope, bound);
        }
        let terminal = self.lower_terminal(scope, leaf)?;
        let chosen = scope.values.chosen_operand.take()?;
        let mut probe = chosen.probe.clone();
        probe.operands[chosen.at] = NodeOperand::Taken(terminal);
        let lowered = self.lower_node_probe(scope, probe);
        scope.values.chosen_operand = Some(chosen);
        lowered
    }

    /// The expression the handle `node` names was bound to, when it names one.
    fn bound_node(&self, scope: &ElaboratorScope, node: BodyExpressionId) -> Option<BodyExpressionId> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(node).kind else { return None };
        let PomResolution::Declaration(name) = self.state.design.path_node(*path).segments.last()?.resolution else { return None };
        scope.digital.handles.get(&name).copied().filter(|bound| *bound != node)
    }

    /// The choice the node argument `operand` makes at run time, itself or through the handles it names: one the checker
    /// found to read the run, or one that does not fold (a condition that calls a function reading the run).
    pub(super) fn run_time_choice(&mut self, scope: &ElaboratorScope, operand: BodyExpressionId) -> Option<ChoiceWalk> {
        let mut nodes = BTreeSet::new();
        let mut at = operand;
        let root = loop {
            if !nodes.insert(at) {
                return None;
            }
            match &self.state.design.expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) => at = *inner,
                _ => match self.bound_node(scope, at) {
                    Some(bound) => at = bound,
                    None => break at,
                },
            }
        };
        let chooses = matches!(self.state.design.expression_node(root).kind, BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Block(_));
        if !self.state.types.is_probe_choice(root) && !(chooses && !self.folds(scope, root)) {
            return None;
        }
        // the walk starts again at the root: what led to it is lowered by no one
        let mut walk = ChoiceWalk { root, nodes: BTreeSet::new(), leaves: Vec::new() };
        let mut open = vec![root];
        while let Some(at) = open.pop() {
            if !walk.nodes.insert(at) {
                continue;
            }
            match &self.state.design.expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) => open.push(*inner),
                BodyExpressionKind::If { then, else_, .. } => open.extend(self.tail_of(then).into_iter().chain(*else_)),
                BodyExpressionKind::Match { arms, .. } => open.extend(arms.iter().map(|arm| arm.body)),
                BodyExpressionKind::Block(block) => open.extend(self.tail_of(block)),
                _ => match self.bound_node(scope, at) {
                    Some(bound) => open.push(bound),
                    None => walk.leaves.push(at),
                },
            }
        }
        Some(walk)
    }

    /// Whether the choice `expr` folds to a node at elaboration.
    fn folds(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> bool {
        let mut within = ChoiceScope { bindings: self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled), nodes: BTreeMap::new(), followed: Vec::new() };
        let reported = self.state.diagnostics.len();
        let folded = self.fold_choice(&mut within, expr).is_some();
        self.state.diagnostics.truncate(reported);
        folded
    }

    /// Every list of terminals the node arguments of the probe `probe` can name, one for each node each choice can take.
    pub(super) fn probe_terminals(&mut self, scope: &ElaboratorScope, probe: BodyExpressionId) -> Vec<Vec<Terminal>> {
        let mut lists: Vec<Vec<Terminal>> = vec![Vec::new()];
        for operand in self.probe_nodes(probe).unwrap_or_default() {
            let leaves = match self.run_time_choice(scope, operand) {
                Some(walk) => walk.leaves,
                None => vec![operand],
            };
            let terminals: Vec<Terminal> = leaves.into_iter().filter_map(|leaf| self.lower_terminal(scope, leaf)).collect();
            lists = lists.iter().flat_map(|list| terminals.iter().map(|terminal| list.iter().copied().chain([*terminal]).collect())).collect();
        }
        lists
    }

    /// The value `block` ends with.
    fn tail_of(&self, block: &BlockNode) -> Option<BodyExpressionId> {
        match self.state.design.statement_node(*block.statements.last()?).kind {
            BodyStatementKind::Expression { expression, semi: false } => Some(expression),
            _ => None,
        }
    }

    /// [`Self::chosen_node`] with no diagnostic: `Some(None)` for a choice that does not fold.
    pub(super) fn folded_node(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<Option<BodyExpressionId>> {
        if !matches!(self.state.design.expression_node(expr).kind, BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Block(_)) {
            return None;
        }
        let mut within = ChoiceScope { bindings: self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled), nodes: BTreeMap::new(), followed: Vec::new() };
        Some(self.fold_choice(&mut within, expr))
    }

    /// The node expression `expr` names once every choice in it is folded: itself when it is no choice.
    fn fold_choice(&mut self, within: &mut ChoiceScope, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        let expr = self.peel_parentheses(expr);
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::If { condition: cond, then, else_ } => match self.choice_value(within, cond) {
                Ok(TypeConstant::Bool(true)) => self.fold_block(within, &then),
                Ok(TypeConstant::Bool(false)) => self.fold_choice(within, else_?),
                _ => None,
            },
            BodyExpressionKind::Match { scrutinee, arms } => {
                let body = self.selected_arm(within, scrutinee, &arms)?;
                self.fold_choice(within, body)
            }
            BodyExpressionKind::Block(block) => self.fold_block(within, &block),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(local)) if let Some(init) = within.nodes.get(&local).copied() => self.fold_choice(within, init),
                _ => Some(expr),
            },
            _ => Some(expr),
        }
    }

    /// The node the block `block` results in: its `let`s bound first (a node to its initializer, a value to its constant).
    fn fold_block(&mut self, within: &mut ChoiceScope, block: &BlockNode) -> Option<BodyExpressionId> {
        let (last, statements) = block.statements.split_last()?;
        for statement in statements {
            let BodyStatementKind::Let { pattern: pat, initial_value: Some(init), .. } = &self.state.design.statement_node(*statement).kind else { continue };
            let BodyPatternKind::Identifier { binding, sub: None, .. } = &self.state.design.pattern_node(*pat).kind else { continue };
            let (binding, init) = (*binding, *init);
            if matches!(self.typed_local(binding), Some(crate::types::CheckedType::Node(_) | crate::types::CheckedType::AnyNode)) {
                within.nodes.insert(binding, init);
            } else if let Ok(value) = self.state.constants.value(init, &within.bindings) {
                within.bindings.bind(binding, value);
            }
        }
        match &self.state.design.statement_node(*last).kind {
            BodyStatementKind::Expression { expression: expr, semi: false } => self.fold_choice(within, *expr),
            _ => None,
        }
    }

    /// The constant `expr` folds to, the `let`s it reads bound first to the constants of their initializers (§1.4.7: a `let` of
    /// params and constants is one).
    fn choice_value(&mut self, within: &mut ChoiceScope, expr: BodyExpressionId) -> Result<TypeConstant, crate::elaboration::constants::ConstFault> {
        self.bind_read_lets(within, expr);
        self.state.constants.value_in_a_scope_of_its_own(expr, &within.bindings)
    }

    /// Binds every `let` `expr` reads that is not bound yet to the constant of its initializer, the `let`s that initializer reads
    /// first, or, for one a body assigns, to the value its statements leave it where `expr` reads it (`value_where_read`); one
    /// that does not fold stays unbound, so what reads it does not fold either.
    fn bind_read_lets(&mut self, within: &mut ChoiceScope, expr: BodyExpressionId) {
        for local in self.read_bindings(expr) {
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
    fn value_where_read(&mut self, within: &mut ChoiceScope, local: DeclarationId, at: BodyExpressionId) -> Option<TypeConstant> {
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
                inside.into_iter().any(|expr| matches!(&this.state.design.expression_node(expr).kind, BodyExpressionKind::Assign { left: lhs, .. } if this.read_bindings(*lhs).contains(&local) && this.state.design.expression_node(expr).span.end <= read.start))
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

    /// The body of the arm of a `match` over `scrutinee` that its constant selects: the first whose pattern holds and whose guard
    /// is true. `None` when the scrutinee or a guard does not fold, or no arm matches.
    fn selected_arm(&mut self, within: &mut ChoiceScope, scrutinee: BodyExpressionId, arms: &[BodyArm]) -> Option<BodyExpressionId> {
        let subject = self.choice_value(within, scrutinee).ok()?;
        for arm in arms {
            if !self.structure().constant_pattern_holds(&within.bindings, arm.pattern, subject)? {
                continue;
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
