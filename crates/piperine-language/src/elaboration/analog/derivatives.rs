//! `ddt` wherever a core module goes (Part IV §14.5, ABI §6.1; analog-structure mechanism 3).
//!
//! A `ddt` is a **whole addend** when it is written as a leaf of the top-level `+`/`-` chain of an
//! unconditional contribution with one argument, directly or through a body `let` that binds the
//! bare call and is read only so (§8.2.25: the `let` is its expression at each read, so the rows
//! are the inline form's). `contribute.rs` lowers those as `Ddt` addends, as before this feature.
//!
//! Every other `ddt` is a **derivative site**: its rate is the private pin `d<k>.rate` that every
//! read lowers to (`Expr::Derivative(k)`) in the `analog` block, a body `let`, an event argument or
//! a reaction. One `ddt` call of a frame is one site (`Frame::derivatives`), so a body `let` read in
//! `analog` and in a reaction is one instance (§8.3.3). The state (and the `abstol`) of a site is lowered where the call
//! stands and read at every accepted solution whatever control flow surrounds it (§14 rule 9, `site_shadow.rs`).

use super::AnalogLowering;
use super::site_shadow::MarkedSite;
use std::collections::BTreeSet;

use piperine_ir::{Derivative, Expression, ExpressionId as LoweredExpr, IrOrigin, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyPatternKind, PomResolution};

/// What makes a `ddt` leaf of a contribution a whole addend: the contribution is unconditional,
/// and the body `let`s that bind a bare `ddt` call and are read only as whole addends.
pub(super) struct LeafRules<'a> {
    pub(super) whole_addends: bool,
    pub(in crate::elaboration) lets: &'a BTreeSet<DeclarationId>,
}

impl AnalogLowering<'_, '_, '_> {
    /// The `ddt` call that `expr`, a leaf of a contribution, is as a whole addend: itself when it is
    /// a call with one argument, or the call of the body `let` it names when that `let` is read only
    /// as a whole addend. `None` when the leaf is no whole addend (it is lowered as a value).
    pub(super) fn whole_addend(&self, rules: &LeafRules, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        if !rules.whole_addends {
            return None;
        }
        if self.is_ddt(expr) {
            return self.has_one_argument(expr).then_some(expr);
        }
        let binding = self.read_binding(expr)?;
        rules.lets.contains(&binding).then(|| self.body_let_value(binding).map(|v| self.peel_parentheses(v))).flatten()
    }

    /// Whether the call `expr` takes exactly one argument (no `abstol`).
    fn has_one_argument(&self, expr: BodyExpressionId) -> bool {
        matches!(&self.state.design.expression_node(expr).kind, BodyExpressionKind::Call { arguments: args, .. } if args.len() == 1)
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
        (self.is_ddt(value) && self.has_one_argument(value)).then_some(*binding)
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

    /// A `ddt` call that is no whole addend, as the site it is: `Expr::Derivative(k)`. The site is made the first time the call
    /// is read in the frame, its state and `abstol` the block's own values (`site_inputs.rs`); `None` after a diagnostic.
    pub(super) fn lower_derivative(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, args: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(site) = self.state.structure.frames[scope.values.frame].derivatives.get(&call).copied() {
            return Some(self.emit(Expression::Derivative(site), ValueType::F64, origin));
        }
        let [state, rest @ ..] = args else { return None };
        let (state, abstol) = self.lower_site_inputs(scope, |this, scope| {
            let state = this.lower_site_value(scope, *state)?;
            let abstol = match rest {
                [tolerance] => Some(this.values().lower_payload(scope, *tolerance)?),
                _ => None,
            };
            Some((state, abstol))
        })?;
        let site = self.state.digital.structure.derivatives.len() as u32;
        self.state.digital.structure.derivatives.push(Derivative { name: format!("d{site}"), state, abstol, origin: origin.clone() });
        self.state.structure.frames[scope.values.frame].derivatives.insert(call, site);
        let inputs = [state].into_iter().chain(abstol).collect();
        Some(self.site_call(scope, MarkedSite::Derivative(site), inputs, Expression::Derivative(site), origin))
    }
}
