//! The exits an optional node left out takes (§1.7.6, §1.8.14): `let n = b?;`, `let Some(n) = b else { .. };` and
//! `let n = match b { Some(n) => n, None => return x };`. Whether the node is given is known where the code is lowered
//! (`analog/optional_nodes.rs`), so the statement of one left out is the exit, and nothing after it in its block is lowered. An `if`
//! that asks for the node (`if b.is_none() { return x; }`) folds, and is the exit its arm is (`ValueLowering::end_code_of_a_call`).

use piperine_ir::{ExpressionId as LoweredExpr, IrOrigin};

use super::ValueLowering;
use crate::elaboration::analog::optional_nodes::OptionalNode;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementKind, BodyWalk, PatternId, StatementNode};

/// The arm a choice over an optional node takes, one that is an exit.
struct LeavingArm {
    /// The pattern of the arm and the value it is matched to, for the names the exit reads; `None` for an `else`.
    matched: Option<(PatternId, BodyExpressionId)>,
    /// The exit.
    body: BodyExpressionId,
}

impl ValueLowering<'_, '_, '_> {
    /// The optional node `expr` is the `?` of, when it is one.
    fn tried_node(&self, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        let BodyExpressionKind::Try(operand) = self.state.design.expression_node(self.state.design.inside_parentheses(expr)).kind else { return None };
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

    /// The `?` of an optional node left out that the statement `statement` is or binds.
    fn leaving_operand(&mut self, scope: &ElaboratorScope, statement: &StatementNode) -> Option<BodyExpressionId> {
        let read = match &statement.kind {
            BodyStatementKind::Let { initial_value: Some(source), else_: None, .. } => *source,
            BodyStatementKind::Expression { expression, .. } => *expression,
            _ => return None,
        };
        self.leaves_by_a_node(scope, read).then_some(read)
    }

    /// The exit a `let` binds its names to: the arm the `match` or the `if let` `source` takes over an optional node, when it is written
    /// as an exit. `None` for a choice that gives a value or does not fold.
    fn leaving_arm(&mut self, scope: &ElaboratorScope, source: BodyExpressionId) -> Option<LeavingArm> {
        let taken = match self.state.design.expression_node(self.state.design.inside_parentheses(source)).kind.clone() {
            BodyExpressionKind::Match { scrutinee, arms } if self.holds_optional_node(self.typed(scrutinee).as_ref()) => {
                let mut taken = None;
                for arm in arms {
                    if self.analog().holds_for(scope, arm.pattern, scrutinee)? {
                        taken = arm.guard.is_none().then_some(LeavingArm { matched: Some((arm.pattern, scrutinee)), body: arm.body });
                        break;
                    }
                }
                taken?
            }
            BodyExpressionKind::If { condition, else_: Some(otherwise), .. } => {
                let BodyExpressionKind::Let { pattern, expression } = self.state.design.expression_node(self.state.design.inside_parentheses(condition)).kind else { return None };
                if !self.holds_optional_node(self.typed(expression).as_ref()) || self.analog().holds_for(scope, pattern, expression)? {
                    return None;
                }
                LeavingArm { matched: None, body: otherwise }
            }
            _ => return None,
        };
        BodyWalk::new(self.state.design).always_leaves(taken.body).then_some(taken)
    }

    /// Whether the statement `statement` leaves by an optional node: by the `?` of one left out, by the pattern its `else` stands for, or
    /// by the arm it takes.
    pub(super) fn leaves_by_a_node_here(&mut self, scope: &ElaboratorScope, statement: &StatementNode) -> bool {
        match &statement.kind {
            BodyStatementKind::Let { pattern, initial_value: Some(source), else_: Some(_), .. } => self.holds_optional_node(self.typed(*source).as_ref()) && self.analog().holds_for(scope, *pattern, *source) == Some(false),
            BodyStatementKind::Let { initial_value: Some(source), else_: None, .. } if self.leaving_arm(scope, *source).is_some() => true,
            _ => self.leaving_operand(scope, statement).is_some(),
        }
    }

    /// The exit the statement `statement` is ([`Self::leaves_by_a_node_here`]): the `return None` of its `?`, its `else` block, or the
    /// arm it takes. `None` after a diagnostic.
    pub(super) fn lower_node_exit_of(&mut self, scope: &mut ElaboratorScope, statement: &StatementNode) -> Option<LoweredExpr> {
        if let BodyStatementKind::Let { else_: Some(otherwise), .. } = &statement.kind {
            let file = self.state.design.declaration_data(statement.owner).file;
            return self.lower_block(scope, file, &otherwise.statements, otherwise.span);
        }
        if let BodyStatementKind::Let { initial_value: Some(source), .. } = &statement.kind
            && let Some(taken) = self.leaving_arm(scope, *source)
        {
            if let Some((pattern, matched)) = taken.matched {
                self.analog().bind_matched(scope, pattern, matched)?;
            }
            return self.lower_expression(scope, taken.body);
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
