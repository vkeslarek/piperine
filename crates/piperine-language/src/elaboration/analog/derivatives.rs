//! `ddt` wherever a probe goes (Part IV §14.5, ABI §6.1; analog-structure mechanism 3).
//!
//! A `ddt` is a **whole addend** when it is written as a leaf of the top-level `+`/`-` chain of an unconditional contribution,
//! directly or through a body `let` that binds the bare call and is read only so (§8.2.25: the `let` is its expression at each
//! read, so the rows are the inline form's). `contribute.rs` lowers those as `Ddt` addends, with no unknown of their own.
//!
//! Every other `ddt` is a **derivative site**: its rate is the private pin `d<k>.rate` that every read lowers to
//! (`Expr::Derivative(k)`) in the `analog` block, a body `let`, an event argument or a reaction. One branch is one site of the
//! body (`CarrierHistories`), whatever the number of the calls that read it (§5.3.12). Its state is lowered *standalone*
//! (`histories.rs`), in a scope with no locals, a block-local `let` it reads inlined from its source expression
//! (`ValueScope::let_sources`), a `match` scrutinee read again at each test.

use super::AnalogLowering;
use super::histories::HistoryBranch;
use std::collections::BTreeSet;

use piperine_ir::{Derivative, Expression, ExpressionId as LoweredExpr, IrOrigin, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::AnalogForm;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyPatternKind, PomResolution};

/// What makes a `ddt` leaf of a contribution a whole addend: the contribution is unconditional,
/// and the body `let`s that bind a bare `ddt` call and are read only as whole addends.
pub(super) struct LeafRules<'a> {
    pub(super) whole_addends: bool,
    pub(in crate::elaboration) lets: &'a BTreeSet<DeclarationId>,
}

impl AnalogLowering<'_, '_, '_> {
    /// The `ddt` call that `expr`, a leaf of a contribution, is as a whole addend: itself when it is such a call, or the call of the
    /// body `let` it names when that `let` is read only as a whole addend. `None` when the leaf is no whole addend (it is lowered as
    /// a value).
    pub(super) fn whole_addend(&self, rules: &LeafRules, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        if !rules.whole_addends {
            return None;
        }
        if self.is_ddt(expr) {
            return Some(expr);
        }
        let binding = self.read_binding(expr)?;
        rules.lets.contains(&binding).then(|| self.body_let_value(binding).map(|v| self.peel_parentheses(v))).flatten()
    }

    /// The binding the path `expr` reads, if it is one.
    fn read_binding(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expr).kind else { return None };
        match self.state.design.path_node(*path).segments.last().map(|s| s.resolution)? {
            PomResolution::Declaration(decl) if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Binding(_)) => Some(decl),
            _ => None,
        }
    }

    /// The body `let`s of `module` that bind a bare `ddt(x)` call and whose every read, in `module`,
    /// is a whole addend of an unconditional contribution (keys folded as `scope.keys`).
    pub(in crate::elaboration) fn addend_only_ddt_lets(&mut self, scope: &ElaboratorScope, module: DeclarationId) -> BTreeSet<DeclarationId> {
        let candidates: Vec<DeclarationId> = self.state.design.declaration_data(module).children.iter().copied().filter_map(|child| self.ddt_let_binding(child)).collect();
        if candidates.is_empty() {
            return BTreeSet::new();
        }
        let all: BTreeSet<DeclarationId> = candidates.iter().copied().collect();
        let rules = LeafRules { whole_addends: true, lets: &all };
        let mut leaves: BTreeSet<BodyExpressionId> = BTreeSet::new();
        for contribution in self.structure().written_contributions(module, &scope.values.keys).into_iter().filter(|c| c.conditions.is_empty()) {
            let mut found = Vec::new();
            self.leaf_expressions(&rules, contribution.right, &mut found);
            leaves.extend(found);
        }
        candidates.into_iter().filter(|binding| self.module_expressions(module).into_iter().filter(|e| self.read_binding(*e) == Some(*binding)).all(|e| leaves.contains(&e))).collect()
    }

    /// The binding a `let` child of a module declares, when its value is a bare call of `ddt`.
    fn ddt_let_binding(&self, child: DeclarationId) -> Option<DeclarationId> {
        let DeclarationKind::Let(l) = &self.state.design.declaration_data(child).kind else { return None };
        let BodyPatternKind::Identifier { binding, sub: None, .. } = &self.state.design.pattern_node(l.pattern).kind else { return None };
        let value = self.peel_parentheses(l.value);
        self.is_ddt(value).then_some(*binding)
    }

    /// The leaves of the top-level `+`/`-` chain of `expr` that are whole addends or names.
    fn leaf_expressions(&self, rules: &LeafRules, expr: BodyExpressionId, out: &mut Vec<BodyExpressionId>) {
        let inner = self.peel_parentheses(expr);
        match &self.state.design.expression_node(inner).kind {
            BodyExpressionKind::Binary { op: crate::pom::BinaryOperator::Add | crate::pom::BinaryOperator::Sub, left: lhs, right: rhs } => {
                self.leaf_expressions(rules, *lhs, out);
                self.leaf_expressions(rules, *rhs, out);
            }
            BodyExpressionKind::Unary { op: crate::pom::SyntaxUnaryOperator::Neg, expression: operand } => self.leaf_expressions(rules, *operand, out),
            _ => out.push(inner),
        }
    }

    /// A `ddt` call that is no whole addend, over the branch `branch`: `Expr::Derivative(k)` of the branch's site. The site is made
    /// the first time the branch is read in the body and its state is lowered standalone; `None` after a diagnostic.
    pub(super) fn lower_derivative(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, branch: HistoryBranch, origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(site) = self.state.digital.structure.histories.derivatives.get(&branch).copied() {
            return Some(self.emit(Expression::Derivative(site), ValueType::F64, origin));
        }
        let span = self.state.design.expression_node(call).span;
        let mut standalone = Self::standalone_scope(scope);
        standalone.analog.value_input = true;
        // the locals the state binds (the chains of `let`s it reads) take the ids after the table's own
        standalone.values.locals = scope.values.locals.clone();
        let state = self.carrier_potential(&mut standalone, call, branch, origin.clone())?;
        let abstol = self.state_tolerance(branch).map(|tolerance| self.tolerance_constant(tolerance, origin.clone()));
        scope.adopt_standalone(&mut standalone);
        // a local that no block of the state binds has nowhere to stand
        if standalone.values.locals.len() != scope.values.locals.len() + standalone.values.named.block_bound() {
            self.refuse(scope.values.file, span, AnalogForm::ClosureOrOptionBindingInsideDdtState);
            return None;
        }
        scope.values.locals = standalone.values.locals;
        let site = self.state.digital.structure.derivatives.len() as u32;
        self.state.digital.structure.derivatives.push(Derivative { name: format!("d{site}"), state, abstol, origin: origin.clone() });
        self.state.digital.structure.histories.derivatives.insert(branch, site);
        Some(self.emit(Expression::Derivative(site), ValueType::F64, origin))
    }

    /// A scope that reads what `scope` names but holds no local (§14 rule 9): a block-local `let`
    /// is read as its source expression, a `match` scrutinee is read at each test.
    pub(in crate::elaboration) fn standalone_scope(scope: &ElaboratorScope) -> ElaboratorScope {
        let mut standalone = ElaboratorScope::sub_scope(scope);
        standalone.digital.no_locals = true;
        standalone.values.inline_lets = true;
        standalone.analog.in_analog_code = scope.analog.in_analog_code;
        standalone.analog.at_solution = scope.analog.at_solution;
        standalone.analog.value_input = scope.analog.value_input;
        standalone.analog.differentiated = scope.analog.differentiated;
        standalone.values.keys = scope.values.keys.clone();
        standalone.values.let_sources = scope.values.let_sources.clone();
        standalone.values.assigned_values = scope.values.assigned_values.clone();
        standalone.values.let_environment = scope.values.let_environment.clone();
        standalone.values.element_names = scope.values.element_names.clone();
        standalone.values.unreadable = scope.values.unreadable.clone();
        standalone.values.replay_held = scope.values.replay_held.clone();
        standalone.values.loop_values = scope.values.loop_values.clone();
        standalone.values.pattern_values = scope.values.pattern_values.clone();
        // the names of a `fn` being expanded are read in a value nested in it
        standalone.analog.values = scope.analog.values.clone();
        standalone.analog.limit_results = scope.analog.limit_results.clone();
        standalone.analog.limit_calls = scope.analog.limit_calls.clone();
        standalone.analog.expanded_calls = scope.analog.expanded_calls.clone();
        standalone.analog.read_limit_sites = scope.analog.read_limit_sites;
        standalone.digital.texts = scope.digital.texts.clone();
        standalone.digital.handles = scope.digital.handles.clone();
        standalone.digital.references = scope.digital.references.clone();
        standalone.values.unrolled = scope.values.unrolled.clone();
        // what is being expanded and what the expansion runs under are the same in a value nested in it
        standalone.analog.expanding = scope.analog.expanding.clone();
        standalone.analog.forks = scope.analog.forks;
        standalone.analog.symbolic_calls = scope.analog.symbolic_calls;
        standalone.analog.kept_call = scope.analog.kept_call;
        standalone.analog.branch_conditions = scope.analog.branch_conditions.clone();
        standalone.analog.observed = scope.analog.observed;
        standalone.analog.bounds = scope.analog.bounds;
        // the stimulus sites and the branches of the enclosing scope stay numbered as they are: one the code adds is the next
        standalone.analog.stimuli = scope.analog.stimuli.clone();
        standalone.analog.branches = scope.analog.branches.clone();
        // the sums of the flows of branches with no potential contribution: the input of a core module reads them as the block does
        standalone.analog.flow_sums = scope.analog.flow_sums.clone();
        standalone.analog.flow_reads_pending = true;
        standalone
    }
}
