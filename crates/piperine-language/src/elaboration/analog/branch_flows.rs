//! The flow of a branch the module gives no potential contribution (§11 rule 1, §14.2.3): a local of the `analog` block
//! that every flow contribution to the branch adds to where it stands, in a loop, in a `match` arm or holding a site. A
//! read of the flow reads the local, so it sees the contributions made before it; a contribution that follows a read of
//! the branch, or that is the read's own, is a cycle with no unknown in it (`E0353`).

use super::AnalogLowering;
use super::state::FlowSum;
use piperine_ir::{Addend, BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, Local, Place, Statement, StatementId as LoweredStmt, Terminal, UnaryOp, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BodyExpressionKind, BodyStatementKind, DeclarationId, DeclarationKind, QuantityRole};

/// The leaves of a derivative read as values: each flow leaf is replaced by the sum of the contributions it stands for.
struct LeafValues {
    /// The branch of each leaf and the sum that replaces its flow.
    sums: Vec<(u32, LoweredExpr)>,
    /// What each expression already visited was rewritten to.
    done: std::collections::HashMap<LoweredExpr, LoweredExpr>,
}

impl AnalogLowering<'_, '_, '_> {
    /// `derivative` with every read of the flow of a leaf branch of this scope (`flow_leaves`) replaced by the sum of the
    /// contributions to it: the derivative of the leaf against itself is 1, and a value the derivative reads is the sum
    /// (§14.2.3). `None` after a diagnostic.
    pub(super) fn with_leaf_values(&mut self, scope: &mut ElaboratorScope, derivative: LoweredExpr, span: Span, origin: &IrOrigin) -> Option<LoweredExpr> {
        let mut leaves = scope.analog.flow_leaves.clone();
        leaves.sort_unstable();
        leaves.dedup();
        let mut values = LeafValues { sums: Vec::new(), done: std::collections::HashMap::new() };
        for branch in leaves {
            let ends = scope.analog.branches.get(branch as usize).map(|b| (b.plus, b.minus))?;
            let sum = self.flow_sum(scope, ends.0, ends.1, span, origin)?;
            values.sums.push((branch, sum));
        }
        Some(self.rewrite_leaves(derivative, &mut values))
    }

    /// `expression` with the flow reads of `values` replaced; an expression with no such read is itself.
    fn rewrite_leaves(&mut self, expression: LoweredExpr, values: &mut LeafValues) -> LoweredExpr {
        if let Some(done) = values.done.get(&expression) {
            return *done;
        }
        let Some(kind) = self.state.builder.expression_kind(expression).cloned() else { return expression };
        let rewritten = match &kind {
            Expression::Flow { branch } => values.sums.iter().find(|(leaf, _)| leaf == branch).map_or(expression, |(_, sum)| *sum),
            _ => self.rewrite_operands(expression, &kind, values),
        };
        values.done.insert(expression, rewritten);
        rewritten
    }

    /// `expression` rebuilt over rewritten operands, itself when none changed.
    fn rewrite_operands(&mut self, expression: LoweredExpr, kind: &Expression, values: &mut LeafValues) -> LoweredExpr {
        let operands = kind.operands();
        let rewritten: Vec<LoweredExpr> = operands.iter().map(|operand| self.rewrite_leaves(*operand, values)).collect();
        if rewritten == operands {
            return expression;
        }
        let Some(rebuilt) = kind.with_operands(&rewritten) else { return expression };
        let value_type = self.state.builder.expression_type(expression).cloned().unwrap_or(ValueType::F64);
        let Some(origin) = self.state.builder.expression_origin(expression).cloned() else { return expression };
        self.emit(rebuilt, value_type, origin)
    }

    /// The flow of the branch between `plus` and `minus` as a read of its local, negated when the branch was made the
    /// other way round; the flow is read, so a contribution that follows is `E0353`. `None` after a diagnostic: the
    /// module reads the flow where the `analog` block holds no local for it.
    pub(super) fn flow_sum(&mut self, scope: &mut ElaboratorScope, plus: Terminal, minus: Terminal, span: Span, origin: &IrOrigin) -> Option<LoweredExpr> {
        let Some(at) = scope.analog.flow_sums.iter().position(|sum| Self::same_branch((sum.plus, sum.minus), (plus, minus))) else {
            let message = "the flow of a branch without a potential contribution is read where the analog block holds no sum of it".to_string();
            self.report(scope.values.file, Diagnostic::new("E0353", message, span, "no unknown holds the flow here"));
            return None;
        };
        scope.analog.flow_sums[at].read = true;
        let local = scope.analog.flow_sums[at].local;
        let value = self.emit(Expression::Local(local), ValueType::F64, origin.clone());
        let reversed = scope.analog.branches.iter().find(|b| Self::same_branch((b.plus, b.minus), (plus, minus))).is_some_and(|b| b.plus != plus);
        if !reversed {
            return Some(value);
        }
        Some(self.emit(Expression::Unary { operator: UnaryOp::Neg, expression: value }, ValueType::F64, origin.clone()))
    }

    /// Whether the two pairs of terminals are one branch, named either way round.
    fn same_branch(left: (Terminal, Terminal), right: (Terminal, Terminal)) -> bool {
        left == right || left == (right.1, right.0)
    }

    /// The locals that sum the flows `module` reads of branches it gives no potential contribution, each as the `let` that
    /// starts it at 0.0; they stand first in the `analog` code, before any contribution.
    pub(super) fn open_flow_sums(&mut self, scope: &mut ElaboratorScope, module: DeclarationId) -> Vec<LoweredStmt> {
        let mut statements = Vec::new();
        for (plus, minus) in self.flow_read_branches(scope, module) {
            if scope.analog.flow_sums.iter().any(|sum| Self::same_branch((sum.plus, sum.minus), (plus, minus))) || self.written_potential(scope, plus, minus).is_some() {
                continue;
            }
            let local = scope.values.locals.len() as u32;
            scope.values.locals.push(Local { name: format!("flow${local}"), value_type: ValueType::F64, mutable: true });
            scope.analog.flow_sums.push(FlowSum { plus, minus, local, read: false });
            let origin = self.state.locator.origin(scope.values.file, self.state.design.declaration_data(module).span);
            let zero = self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), ValueType::F64, origin);
            statements.push(self.statement(Statement::Let { local, initial_value: zero }));
        }
        statements
    }

    /// The branches whose flow an expression of `module` reads: a call of a flow quantity that is no left side of a
    /// contribution.
    fn flow_read_branches(&mut self, scope: &ElaboratorScope, module: DeclarationId) -> Vec<(Terminal, Terminal)> {
        let mut written = std::collections::BTreeSet::new();
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return Vec::new() };
        for block in data.behaviors.clone() {
            let DeclarationKind::Behavior(behavior) = &self.state.design.declaration_data(block).kind.clone() else { continue };
            for statement in crate::pom::BodyWalk::new(self.state.design).nested_statements(&behavior.body) {
                if let BodyStatementKind::Contribution { left, .. } = self.state.design.statement_node(statement).kind {
                    written.insert(left);
                }
            }
        }
        let mut found = Vec::new();
        for expression in self.module_expressions(module) {
            let BodyExpressionKind::Call { callee, arguments, .. } = self.state.design.expression_node(expression).kind.clone() else { continue };
            if written.contains(&expression) || self.quantity_role(callee) != Some(QuantityRole::Flow) {
                continue;
            }
            let terminals: Option<Vec<Terminal>> = arguments.iter().map(|argument| self.lower_terminal(scope, argument.value)).collect();
            match terminals.as_deref() {
                Some([plus]) => found.push((*plus, Terminal::Ground)),
                Some([plus, minus]) => found.push((*plus, *minus)),
                _ => {}
            }
        }
        found
    }

    /// The statement that adds the `addends` of a flow contribution to the branch `(plus, minus)` to the local of its
    /// sum, appended to `out`; `false` after `E0353` when the flow was read before this contribution.
    pub(super) fn accumulate_flow(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, ends: (Terminal, Terminal), addends: &[Addend], span: Span) -> bool {
        let Some(sum) = scope.analog.flow_sums.iter().find(|sum| Self::same_branch((sum.plus, sum.minus), ends)).copied() else { return true };
        if sum.read {
            let message = "a contribution to a branch follows a read of the flow of that branch, which has no potential contribution: the flow is read after every contribution to it (§11 rule 1)".to_string();
            self.report(scope.values.file, Diagnostic::new("E0353", message, span, "a cycle with no unknown in it"));
            return false;
        }
        let origin = self.state.locator.origin(scope.values.file, span);
        let mut total: Option<LoweredExpr> = None;
        for addend in addends {
            let value = if addend.negated { self.emit(Expression::Unary { operator: UnaryOp::Neg, expression: addend.value }, ValueType::F64, origin.clone()) } else { addend.value };
            total = Some(match total {
                Some(so_far) => self.emit(Expression::Binary { operator: BinaryOp::Add, left: so_far, right: value }, ValueType::F64, origin.clone()),
                None => value,
            });
        }
        let Some(value) = total else { return true };
        out.push(self.statement(Statement::Assign { place: Place { local: sum.local, path: Vec::new() }, operator: Some(BinaryOp::Add), value }));
        true
    }

    /// Whether the flow of the branch `(plus, minus)` has a local that sums it.
    pub(super) fn sums_flow(&self, scope: &ElaboratorScope, ends: (Terminal, Terminal)) -> bool {
        scope.analog.flow_sums.iter().any(|sum| Self::same_branch((sum.plus, sum.minus), ends))
    }
}
