//! `ddt` wherever a probe goes (Part IV §14.5, ABI §6.1; analog-structure mechanism 3).
//!
//! A `ddt` is a **whole addend** when it is written as a leaf of the top-level `+`/`-` chain of an unconditional contribution,
//! directly or through a body `let` that binds the bare call and is read only so (§8.2.25: the `let` is its expression at each
//! read, so the rows are the inline form's). `contribute.rs` lowers those as `Ddt` addends, with no unknown of their own.
//!
//! Every other `ddt` is a **derivative site**: its rate is the private pin `d<k>.rate` that every read lowers to
//! (`Expression::History`) in the `analog` block, a body `let`, an event argument or a reaction. One branch is one site of the
//! body (`CarrierHistories`), whatever the number of the calls that read it (§5.3.12). Its state is the potential of the branch,
//! read at every accepted solution whatever control flow surrounds the call (§14 rule 9, `histories.rs`).

use super::AnalogLowering;
use super::histories::HistoryBranch;
use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Expression, ExpressionId as LoweredExpr, HistoryOperator, HistoryRole, HistorySite, HistorySiteId, IrOrigin, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyPatternKind};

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
        let binding = self.state.design.path_declaration(expr)?;
        rules.lets.contains(&binding).then(|| self.body_let_value(binding).map(|v| self.state.design.inside_parentheses(v))).flatten()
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
        let written = self.module_expressions(module);
        candidates.into_iter().filter(|binding| written.iter().filter(|e| self.state.design.path_declaration(**e) == Some(*binding)).all(|e| leaves.contains(e))).collect()
    }

    /// The binding a `let` child of a module declares, when its value is a bare call of `ddt`.
    fn ddt_let_binding(&self, child: DeclarationId) -> Option<DeclarationId> {
        let DeclarationKind::Let(l) = &self.state.design.declaration_data(child).kind else { return None };
        let BodyPatternKind::Identifier { binding, sub: None, .. } = &self.state.design.pattern_node(l.pattern).kind else { return None };
        let value = self.state.design.inside_parentheses(l.value);
        self.is_ddt(value).then_some(*binding)
    }

    /// The leaves of the top-level `+`/`-` chain of `expr` that are whole addends or names.
    fn leaf_expressions(&self, rules: &LeafRules, expr: BodyExpressionId, out: &mut Vec<BodyExpressionId>) {
        let inner = self.state.design.inside_parentheses(expr);
        match &self.state.design.expression_node(inner).kind {
            BodyExpressionKind::Binary { op: crate::pom::BinaryOperator::Add | crate::pom::BinaryOperator::Sub, left: lhs, right: rhs } => {
                self.leaf_expressions(rules, *lhs, out);
                self.leaf_expressions(rules, *rhs, out);
            }
            BodyExpressionKind::Unary { op: crate::pom::SyntaxUnaryOperator::Neg, expression: operand } => self.leaf_expressions(rules, *operand, out),
            _ => out.push(inner),
        }
    }

    /// A `ddt` call that is no whole addend, over the branch `branch`: `Expression::History` of the branch's site. The site is made
    /// the first time the branch is read in the model, and once more for the host; `None` after a diagnostic.
    pub(super) fn lower_derivative(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, branch: HistoryBranch, origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(site) = self.derivative_sites().get(&branch).copied() {
            self.note_site_read(scope, HistoryOperator::Derivative, site);
            return Some(self.emit(Expression::History(HistoryOperator::Derivative.site(site)), ValueType::F64, origin));
        }
        let state = self.lower_site_inputs(scope, |this, scope| this.carrier_potential(scope, call, branch, origin.clone()))?;
        // the state is the carrier's, whichever module reads it first
        self.read_by_every_module(state);
        let abstol = self.state_tolerance(branch).map(|tolerance| self.tolerance_constant(tolerance, origin.clone()));
        let id = self.add_history_site(HistorySite::new(HistoryOperator::Derivative, "", state, origin.clone()).with(HistoryRole::AbsoluteTolerance, abstol));
        let site = id.index;
        self.derivative_sites().insert(branch, site);
        self.note_site_read(scope, HistoryOperator::Derivative, site);
        Some(self.emit(Expression::History(HistoryOperator::Derivative.site(site)), ValueType::F64, origin))
    }

    /// Adds `site` to the history sites of the body, named by its identity: `d0`, `delay0`.
    pub(super) fn add_history_site(&mut self, mut site: HistorySite) -> HistorySiteId {
        let sites = &mut self.state.digital.structure.history_sites;
        let id = sites.next(site.operator);
        site.name = if id.operator == HistoryOperator::Derivative { format!("d{}", id.index) } else { id.to_string() };
        sites.add(site)
    }

    /// The derivative sites by branch: those of the model, or those of what the host observes while that is lowered.
    fn derivative_sites(&mut self) -> &mut BTreeMap<HistoryBranch, u32> {
        let histories = &mut self.state.digital.structure.histories;
        if histories.is_observed { &mut histories.observed_derivatives } else { &mut histories.derivatives }
    }

    /// Notes a read of the site `site` of `operator` in code of the model outside the `analog` blocks.
    pub(super) fn note_site_read(&mut self, scope: &ElaboratorScope, operator: HistoryOperator, site: u32) {
        if !scope.analog.in_analog_block && !self.state.digital.structure.histories.is_observed {
            self.state.digital.structure.histories.sites_read_outside.insert((operator, site));
        }
    }
}
