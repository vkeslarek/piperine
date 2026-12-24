//! A contribution `lhs +> rhs` lowered to `Contribute`: its branch (one per instance and
//! unordered terminal pair, oriented by its first contribution, `branches.rs`) and the right side split into addends (ABI §6.1).
//!
//! The split flattens the top-level chain of `+`, `-` and unary `-` of a contribution into
//! signed leaves, parentheses transparent. Only a chain that holds a `ddt` leaf is flattened: a
//! sub-sum with no `ddt` in it is one leaf, kept as written, so no floating-point sum is
//! re-associated. Each `ddt(a, b)` leaf is its own addend (value: the potential of the branch); each maximal run of other leaves
//! is one direct addend, re-joined in source order; each `ddt` leaf is also recorded where it is written
//! (`WholeDerivative`), so a report names the `ddt` itself. A `ddt` that is not a whole addend (off the
//! top of the chain, under a condition, over a node the run chooses) reaches value lowering, which makes it a
//! derivative site (`derivatives.rs`).

use super::AnalogLowering;
use piperine_ir::{Addend, BinaryOp, Branch, BranchKind, Expression, ExpressionId as LoweredExpr, Operator, QuantityRole, Statement, StatementId as LoweredStmt, Terminal, ValueType, WholeDerivative};

use super::derivatives::LeafRules;
use crate::elaboration::elaborator::ElaboratorScope;
use super::selectors::ContributionRecord;
use crate::msl::{Diagnostic, Span};
use crate::pom::{self, BinaryOperator, BodyExpressionId, BodyExpressionKind, LanguageItem, SyntaxUnaryOperator};

/// A signed leaf of the top-level chain of a contribution's right side.
#[derive(Clone, Copy)]
struct ChainTerm {
    negated: bool,
    expression: BodyExpressionId,
    ddt: bool,
}

impl AnalogLowering<'_, '_, '_> {
    /// A contribution statement `lhs +> rhs`, appended to `out`; `false` after a diagnostic.
    pub(in crate::elaboration) fn lower_contribution(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, lhs: BodyExpressionId, rhs: BodyExpressionId, span: Span) -> bool {
        // the contribution that defines an explicit node gives the solver nothing (`explicit_nodes.rs`)
        if let Some(lowered) = self.lower_explicit_definition(scope, out, lhs) {
            return lowered;
        }
        // code that computes a part of the block again contributes nothing (`signal_values.rs`)
        if scope.analog.slice.is_some() {
            return self.assign_signal_copy(scope, out, lhs, rhs);
        }
        let Some((role, plus, minus)) = self.contribution_target(scope, lhs) else { return false };
        if plus == minus {
            let at = self.state.design.expression_node(lhs).span;
            self.report(scope.values.file, Diagnostic::new("E0241", "a contribution to a branch from a node to itself", at, "both nodes are the same node"));
            return false;
        }
        // A merged branch is no branch: its two nodes are one (`structural.rs`).
        if scope.analog.merged.iter().any(|(a, b)| (*a, *b) == (plus, minus) || (*a, *b) == (minus, plus)) {
            return true;
        }
        // The branch's kind is decided once every contribution is lowered (`selectors.rs`); until
        // then it is the kind of the first contribution.
        let kind = match role {
            QuantityRole::Flow => BranchKind::Flow,
            QuantityRole::Potential => BranchKind::Potential,
        };
        let frame = scope.values.frame;
        let (branch, reversed) = match scope.analog.branches.between(frame, plus, minus) {
            Some(found) => (found.index, found.reversed),
            None => (scope.analog.branches.add(frame, Branch { plus, minus, kind }), false),
        };
        scope.analog.contributions.push(ContributionRecord { branch, quantity: role, conditions: scope.analog.conditions.clone(), file: scope.values.file, span, called_from: scope.values.called_from });
        // A potential contribution is split like a flow one: its `ddt` leaves are `Ddt` addends
        // (amendment A5; ABI §6.1 hoists them onto the branch's equation row).
        let mut leaves = Vec::new();
        let summed = role == QuantityRole::Flow && Self::sum_of(scope, frame, (plus, minus)).is_some();
        let rules = LeafRules { whole_addends: scope.analog.conditions.is_empty() && !summed, lets: &scope.analog.addend_lets.clone() };
        self.flatten(&rules, rhs, false, &mut leaves);
        for leaf in &mut leaves {
            leaf.ddt = leaf.ddt && !self.reads_a_chosen_carrier(scope, leaf.expression);
        }
        let Some(mut addends) = self.addends(scope, &leaves, reversed) else { return false };
        if summed {
            self.hold_addends(scope, out, &mut addends);
            self.accumulate_flow(scope, out, branch, &addends, span);
        }
        // the potential of joined copies is that of one, their flow the sum of theirs (`multiplicity.rs`)
        let joined = match role {
            QuantityRole::Flow => self.flow_of_every_copy(scope, addends),
            QuantityRole::Potential => Some(addends),
        };
        let Some(addends) = joined else { return false };
        out.push(self.statement(Statement::Contribute { branch, quantity: role, addends }));
        true
    }

    /// Makes the value of each of `addends` one that is computed once, by a `let` of `out` when it computes anything: the
    /// contribution and the sum of the flow of its branch both read it.
    fn hold_addends(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, addends: &mut [Addend]) {
        for addend in addends {
            let origin = self.state.values.expression_origins[addend.value.index()].clone();
            addend.value = self.values().read_once(scope, out, "term", addend.value, &origin);
        }
    }

    /// The quantity and the terminals the left side names: `i(a, b)`, `v(a)`, `flow(a, b)`.
    pub(super) fn contribution_target(&mut self, scope: &ElaboratorScope, lhs: BodyExpressionId) -> Option<(QuantityRole, Terminal, Terminal)> {
        let node = self.state.design.expression_node(lhs).clone();
        let BodyExpressionKind::Call { callee, arguments: args, .. } = &node.kind else {
            self.broken_invariant(scope.values.file, node.span, "a contribution target that is not a probe reached lowering");
            return None;
        };
        let Some(role) = self.quantity_role(*callee) else {
            self.broken_invariant(scope.values.file, node.span, "a contribution target that is not a probe reached lowering");
            return None;
        };
        let role = match role {
            pom::ProbeRole::Flow => QuantityRole::Flow,
            pom::ProbeRole::Potential => QuantityRole::Potential,
        };
        let mut terminals = Vec::new();
        for arg in args {
            terminals.push(self.lower_terminal(scope, arg.value)?);
        }
        match terminals[..] {
            [plus] => Some((role, plus, Terminal::Ground)),
            [plus, minus] => Some((role, plus, minus)),
            _ => {
                self.broken_invariant(scope.values.file, node.span, "a contribution to a probe of more than two nodes reached lowering");
                None
            }
        }
    }

    /// The signed leaves of `expr`, negated when `negated`, appended in source order.
    fn flatten(&self, rules: &LeafRules, expr: BodyExpressionId, negated: bool, out: &mut Vec<ChainTerm>) {
        let inner = self.state.design.inside_parentheses(expr);
        if let Some(call) = self.whole_addend(rules, inner) {
            out.push(ChainTerm { negated, expression: call, ddt: true });
            return;
        }
        if !self.holds_ddt_leaf(rules, inner) {
            out.push(ChainTerm { negated, expression: inner, ddt: false });
            return;
        }
        match &self.state.design.expression_node(inner).kind {
            BodyExpressionKind::Binary { op: BinaryOperator::Add, left: lhs, right: rhs } => {
                self.flatten(rules, *lhs, negated, out);
                self.flatten(rules, *rhs, negated, out);
            }
            BodyExpressionKind::Binary { op: BinaryOperator::Sub, left: lhs, right: rhs } => {
                self.flatten(rules, *lhs, negated, out);
                self.flatten(rules, *rhs, !negated, out);
            }
            BodyExpressionKind::Unary { op: SyntaxUnaryOperator::Neg, expression: operand } => self.flatten(rules, *operand, !negated, out),
            // `holds_ddt_leaf` is true only through the three forms above.
            _ => out.push(ChainTerm { negated, expression: inner, ddt: false }),
        }
    }

    /// Whether `expr` has a `ddt` call among the leaves of its top-level chain of `+`, `-` and
    /// unary `-`.
    fn holds_ddt_leaf(&self, rules: &LeafRules, expr: BodyExpressionId) -> bool {
        let inner = self.state.design.inside_parentheses(expr);
        if self.whole_addend(rules, inner).is_some() {
            return true;
        }
        match &self.state.design.expression_node(inner).kind {
            BodyExpressionKind::Binary { op: BinaryOperator::Add | BinaryOperator::Sub, left: lhs, right: rhs } => self.holds_ddt_leaf(rules, *lhs) || self.holds_ddt_leaf(rules, *rhs),
            BodyExpressionKind::Unary { op: SyntaxUnaryOperator::Neg, expression: operand } => self.holds_ddt_leaf(rules, *operand),
            _ => false,
        }
    }

    /// Whether `expr` is a call of the core function `ddt`.
    pub(super) fn is_ddt(&self, expr: BodyExpressionId) -> bool {
        matches!(self.state.design.expression_node(expr).kind, BodyExpressionKind::Call { .. }) && self.state.types.core_item(expr) == Some(LanguageItem::Ddt)
    }

    /// The addends of `leaves`: one per `ddt` leaf, one per maximal run of the others. Every
    /// addend is negated once more when the contribution names its branch reversed.
    fn addends(&mut self, scope: &mut ElaboratorScope, leaves: &[ChainTerm], reversed: bool) -> Option<Vec<Addend>> {
        let mut addends = Vec::new();
        let mut ok = true;
        let mut start = 0;
        while start < leaves.len() {
            let leaf = leaves[start];
            if leaf.ddt {
                match self.whole_addend_state(scope, leaf.expression) {
                    Some((value, abstol)) => {
                        let origin = self.expression_origin(leaf.expression);
                        self.state.digital.structure.whole_derivatives.push(WholeDerivative { value, abstol, origin });
                        addends.push(Addend { operator: Operator::Ddt, negated: leaf.negated ^ reversed, value });
                    }
                    None => ok = false,
                }
                start += 1;
                continue;
            }
            let end = leaves[start..].iter().position(|l| l.ddt).map_or(leaves.len(), |k| start + k);
            match self.direct_run(scope, &leaves[start..end]) {
                Some(value) => addends.push(Addend { operator: Operator::Direct, negated: leaf.negated ^ reversed, value }),
                None => ok = false,
            }
            start = end;
        }
        ok.then_some(addends)
    }

    /// One run of non-`ddt` leaves re-joined in order, signed relative to its first leaf: the
    /// addend carries the first leaf's sign, a leaf of the same sign is added, of the other
    /// subtracted.
    fn direct_run(&mut self, scope: &mut ElaboratorScope, run: &[ChainTerm]) -> Option<LoweredExpr> {
        let first = run[0];
        let origin = self.expression_origin(first.expression);
        let mut value = self.values().lower_expression(scope, first.expression);
        for leaf in &run[1..] {
            let rhs = self.values().lower_expression(scope, leaf.expression);
            let op = if leaf.negated == first.negated { BinaryOp::Add } else { BinaryOp::Sub };
            value = match (value, rhs) {
                (Some(lhs), Some(rhs)) => Some(self.emit(Expression::Binary { operator: op, left: lhs, right: rhs }, ValueType::F64, origin.clone())),
                _ => None,
            };
        }
        value
    }
}
