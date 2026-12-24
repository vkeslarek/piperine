//! The exits an optional node left out takes (§1.7.6, §1.8.14): `let n = b?;` and `let Some(n) = b else { .. };`. Whether the node is
//! given is known where the code is lowered (`analog/optional_nodes.rs`), so the statement of one left out is the exit, and nothing
//! after it in its block is lowered.

use piperine_ir::{ExpressionId as LoweredExpr, IrOrigin};

use super::ValueLowering;
use crate::elaboration::analog::optional_nodes::OptionalNode;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementKind, StatementNode};

impl ValueLowering<'_, '_, '_> {
    /// The optional node `expr` is the `?` of, when it is one.
    fn tried_node(&self, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        let BodyExpressionKind::Try(operand) = self.state.design.expression_node(self.peel_parentheses(expr)).kind else { return None };
        self.is_optional_node(self.typed(operand).as_ref()).then_some(operand)
    }

    /// Whether `expr` is the `?` of an optional node.
    pub(super) fn tries_a_node(&self, expr: BodyExpressionId) -> bool {
        self.tried_node(expr).is_some()
    }

    /// Whether `expr` is the `?` of an optional node left out.
    fn leaves_by_a_node(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> bool {
        let Some(operand) = self.tried_node(expr) else { return false };
        matches!(self.analog().optional_node(scope, operand), Ok(OptionalNode::LeftOut))
    }

    /// The `?` of an optional node left out that the statement `statement` is, binds, or drives its branch through.
    fn leaving_operand(&mut self, scope: &ElaboratorScope, statement: &StatementNode) -> Option<BodyExpressionId> {
        let read = match &statement.kind {
            BodyStatementKind::Let { initial_value: Some(source), else_: None, .. } => vec![*source],
            BodyStatementKind::Expression { expression, .. } => vec![*expression],
            BodyStatementKind::Contribution { left, .. } => match &self.state.design.expression_node(*left).kind {
                BodyExpressionKind::Call { arguments, .. } => arguments.iter().map(|argument| argument.value).collect(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        read.into_iter().find(|operand| self.leaves_by_a_node(scope, *operand))
    }

    /// Whether the statement `statement` leaves by an optional node left out: by its `?`, or by the pattern its `else` stands for.
    pub(super) fn leaves_by_a_node_here(&mut self, scope: &ElaboratorScope, statement: &StatementNode) -> bool {
        match &statement.kind {
            BodyStatementKind::Let { pattern, initial_value: Some(source), else_: Some(_), .. } => self.holds_optional_node(self.typed(*source).as_ref()) && self.analog().fails_to_match(scope, *pattern, *source),
            _ => self.leaving_operand(scope, statement).is_some(),
        }
    }

    /// The exit the statement `statement` is ([`Self::leaves_by_a_node_here`]): the `return None` of its `?`, or its `else` block. `None`
    /// after a diagnostic.
    pub(super) fn lower_node_exit_of(&mut self, scope: &mut ElaboratorScope, statement: &StatementNode) -> Option<LoweredExpr> {
        if let BodyStatementKind::Let { else_: Some(otherwise), .. } = &statement.kind {
            let file = self.state.design.declaration_data(statement.owner).file;
            return self.lower_block(scope, file, &otherwise.statements, otherwise.span);
        }
        let leaving = self.leaving_operand(scope, statement)?;
        let origin = self.expression_origin(leaving);
        self.lower_node_exit(scope, leaving, origin)
    }

    /// `return None`, what the `?` `expr` of an optional node left out does. `None` after a diagnostic.
    fn lower_node_exit(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let result = self.left_result(scope, self.state.design.expression_node(expr).span)?;
        let nothing = self.option_value(&result, None, origin.clone())?;
        self.try_exit(scope, nothing, origin)
    }

    /// The exit of the first of `operands` that is the `?` of an optional node left out: the expression that reads them leaves before
    /// it does. `None` when there is none, `Some(None)` after a diagnostic.
    pub(in crate::elaboration) fn exit_of_a_node(&mut self, scope: &mut ElaboratorScope, operands: &[BodyExpressionId]) -> Option<Option<LoweredExpr>> {
        let leaving = operands.iter().copied().find(|operand| self.leaves_by_a_node(scope, *operand))?;
        let origin = self.expression_origin(leaving);
        Some(self.lower_node_exit(scope, leaving, origin))
    }
}
