//! The flow of a branch the module gives no potential contribution (§11 rule 1, §14.2.3): its value is the sum of the
//! module's flow contributions to the branch, read where the `analog` block writes them, and a contribution to the
//! branch that reads that flow is a cycle with no unknown in it (`E0353`).

use super::AnalogLowering;
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, Terminal, UnaryOp, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BehaviorKind, BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, DeclarationKind, QuantityRole};
use crate::refusal::forms::AnalogForm;

/// The leaves of a derivative read as values: each flow leaf is replaced by the sum of the contributions it stands for.
struct LeafValues {
    /// The branch of each leaf and the sum that replaces its flow.
    sums: Vec<(u32, LoweredExpr)>,
    /// What each expression already visited was rewritten to.
    done: std::collections::HashMap<LoweredExpr, LoweredExpr>,
}

/// One flow contribution of the module to a branch, as the `analog` block writes it.
struct FlowContribution {
    /// The contributed expression.
    value: BodyExpressionId,
    /// Whether the contribution names the branch the other way round than the read does.
    negated: bool,
    /// The conditions of the arms the contribution sits in, outermost first, each with whether the arm is the `then` arm.
    conditions: Vec<(BodyExpressionId, bool)>,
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

    /// The sum of the module's flow contributions to the branch between `plus` and `minus`, as one expression; a
    /// contribution under an `if` counts where its condition holds and a branch nothing contributes to has the flow 0.
    /// `None` after a diagnostic: `E0353` when a contribution reads the flow it contributes to.
    pub(super) fn flow_sum(&mut self, scope: &mut ElaboratorScope, plus: Terminal, minus: Terminal, span: Span, origin: &IrOrigin) -> Option<LoweredExpr> {
        if scope.analog.summing.iter().any(|(a, b)| (*a, *b) == (plus, minus) || (*a, *b) == (minus, plus)) {
            let message = "a contribution to a branch reads the flow of that branch, which has no potential contribution: the flow is the sum of the contributions that read it (§11 rule 1)".to_string();
            self.report(scope.values.file, Diagnostic::new("E0353", message, span, "a cycle with no unknown in it"));
            return None;
        }
        let contributions = self.flow_contributions(scope, plus, minus, span)?;
        scope.analog.summing.push((plus, minus));
        let summed = self.sum_contributions(scope, &contributions, span, origin);
        scope.analog.summing.pop();
        summed
    }

    /// The sum of `contributions` as lowered values, each guarded by its conditions.
    fn sum_contributions(&mut self, scope: &mut ElaboratorScope, contributions: &[FlowContribution], span: Span, origin: &IrOrigin) -> Option<LoweredExpr> {
        let mut total = self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), ValueType::F64, origin.clone());
        for contribution in contributions {
            let before = self.state.builder.expression_count();
            let mut value = self.values().lower_expression(scope, contribution.value)?;
            if contribution.negated {
                value = self.emit(Expression::Unary { operator: UnaryOp::Neg, expression: value }, ValueType::F64, origin.clone());
            }
            for (condition, holds) in contribution.conditions.iter().rev() {
                let condition = self.values().lower_expression(scope, *condition)?;
                let zero = self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), ValueType::F64, origin.clone());
                let (then, otherwise) = if *holds { (value, zero) } else { (zero, value) };
                value = self.emit(Expression::If { condition, then, otherwise }, ValueType::F64, origin.clone());
            }
            if self.adds_a_site(before) {
                self.refuse(scope.values.file, span, AnalogForm::FlowProbeOfBranchWithoutPotentialContribution);
                return None;
            }
            total = self.emit(Expression::Binary { operator: BinaryOp::Add, left: total, right: value }, ValueType::F64, origin.clone());
        }
        Some(total)
    }

    /// Whether an expression added since the builder held `before` expressions is a site of the block (a `ddt`, a delay, a
    /// `limit`...): reading a contribution again would make the site twice.
    fn adds_a_site(&self, before: usize) -> bool {
        (before..self.state.builder.expression_count()).any(|at| {
            let kind = self.state.builder.expression_kind(piperine_ir::ExpressionId(at as u32));
            matches!(kind, Some(Expression::Derivative(_) | Expression::Delay(_) | Expression::Convolution(_) | Expression::Noise(_) | Expression::Limit { .. } | Expression::Stimulus { .. }))
        })
    }

    /// The flow contributions to the branch between `plus` and `minus` in the `analog` blocks of the module; `None`
    /// after a refusal when one sits where no condition of an `if` describes it (a loop, a `match`).
    fn flow_contributions(&mut self, scope: &ElaboratorScope, plus: Terminal, minus: Terminal, span: Span) -> Option<Vec<FlowContribution>> {
        let module = self.state.structure.frames.get(scope.values.frame)?.module;
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return None };
        let mut found = Vec::new();
        let mut written = 0;
        for block in data.behaviors.clone() {
            let DeclarationKind::Behavior(behavior) = &self.state.design.declaration_data(block).kind.clone() else { continue };
            if behavior.kind != BehaviorKind::Analog {
                continue;
            }
            self.collect_statements(scope, &behavior.body, &mut Vec::new(), (plus, minus), &mut found);
            let nested = crate::pom::BodyWalk::new(self.state.design).nested_statements(&behavior.body);
            for statement in nested {
                written += usize::from(self.flow_contribution_sign(scope, statement, (plus, minus)).is_some());
            }
        }
        if written != found.len() {
            self.refuse(scope.values.file, span, AnalogForm::FlowProbeOfBranchWithoutPotentialContribution);
            return None;
        }
        Some(found)
    }

    /// Collect into `found` the contributions of `statements` to the branch `ends`, with the `conditions` they sit in.
    fn collect_statements(&mut self, scope: &ElaboratorScope, statements: &[BodyStatementId], conditions: &mut Vec<(BodyExpressionId, bool)>, ends: (Terminal, Terminal), found: &mut Vec<FlowContribution>) {
        for statement in statements {
            match self.state.design.statement_node(*statement).kind.clone() {
                BodyStatementKind::Contribution { right, .. } => {
                    if let Some(negated) = self.flow_contribution_sign(scope, *statement, ends) {
                        found.push(FlowContribution { value: right, negated, conditions: conditions.clone() });
                    }
                }
                BodyStatementKind::Expression { expression, .. } => self.collect_expression(scope, expression, conditions, ends, found),
                _ => {}
            }
        }
    }

    /// Collect the contributions of an `if` or a block expression.
    fn collect_expression(&mut self, scope: &ElaboratorScope, expression: BodyExpressionId, conditions: &mut Vec<(BodyExpressionId, bool)>, ends: (Terminal, Terminal), found: &mut Vec<FlowContribution>) {
        match self.state.design.expression_node(expression).kind.clone() {
            BodyExpressionKind::Block(block) => self.collect_statements(scope, &block.statements, conditions, ends, found),
            BodyExpressionKind::If { condition, then, else_ } => {
                conditions.push((condition, true));
                self.collect_statements(scope, &then.statements, conditions, ends, found);
                conditions.pop();
                if let Some(otherwise) = else_ {
                    conditions.push((condition, false));
                    self.collect_expression(scope, otherwise, conditions, ends, found);
                    conditions.pop();
                }
            }
            _ => {}
        }
    }

    /// Whether `statement` is a flow contribution to the branch `ends`: `Some(negated)` when it is, `negated` for the
    /// branch named the other way round.
    fn flow_contribution_sign(&mut self, scope: &ElaboratorScope, statement: BodyStatementId, ends: (Terminal, Terminal)) -> Option<bool> {
        let BodyStatementKind::Contribution { left, .. } = self.state.design.statement_node(statement).kind.clone() else { return None };
        let BodyExpressionKind::Call { callee, arguments, .. } = self.state.design.expression_node(left).kind.clone() else { return None };
        if self.quantity_role(callee) != Some(QuantityRole::Flow) {
            return None;
        }
        let mut terminals = Vec::new();
        for argument in &arguments {
            terminals.push(self.lower_terminal(scope, argument.value)?);
        }
        let (plus, minus) = match terminals[..] {
            [plus] => (plus, Terminal::Ground),
            [plus, minus] => (plus, minus),
            _ => return None,
        };
        if (plus, minus) == ends {
            Some(false)
        } else if (minus, plus) == ends {
            Some(true)
        } else {
            None
        }
    }
}
