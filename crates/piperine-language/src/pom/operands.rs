//! The operands of an expression: the subexpressions that run whenever it does, before it gives its value (§1.5.18), and
//! whether one of them never gives a value (§1.5.16).

use super::body::{BlockNode, BodyExpressionKind, BodyStatementKind};
use super::ids::{BodyExpressionId, BodyStatementId};
use super::{BinaryOperator, BodyWalk, Design};
use crate::stack::Stack;

impl Design {
    /// `expression` without the parentheses around it.
    pub(crate) fn inside_parentheses(&self, mut expression: BodyExpressionId) -> BodyExpressionId {
        while let BodyExpressionKind::Parenthesized(inner) = self.expression_node(expression).kind {
            expression = inner;
        }
        expression
    }

    /// The expression `block` gives as its value: its last statement, when no `;` ends it.
    pub(crate) fn block_tail(&self, block: &BlockNode) -> Option<BodyExpressionId> {
        match self.statement_node(*block.statements.last()?).kind {
            BodyStatementKind::Expression { expression, semi: false } => Some(expression),
            _ => None,
        }
    }
}

impl BodyWalk<'_> {
    /// The operands of `expression` in the order they run. The code a choice, a loop, a block or a closure holds is no operand:
    /// it runs when it is chosen, once per pass, as its own statements or when it is called, and the right side of `&&` and `||` is
    /// such a closure (Appendix H.10). An assignment runs its right side before what finds its place. Each is given without the
    /// parentheses around it.
    pub(crate) fn operands(&self, expression: BodyExpressionId) -> Vec<BodyExpressionId> {
        self.written_operands(expression).into_iter().map(|operand| self.design().inside_parentheses(operand)).collect()
    }

    /// [`Self::operands`] as they are written.
    fn written_operands(&self, expression: BodyExpressionId) -> Vec<BodyExpressionId> {
        let kind = &self.design().expression_node(expression).kind;
        match kind {
            BodyExpressionKind::If { condition, .. } => vec![self.tested(*condition)],
            BodyExpressionKind::Match { scrutinee, .. } => vec![*scrutinee],
            BodyExpressionKind::For { iter, .. } => vec![*iter],
            BodyExpressionKind::Binary { op: BinaryOperator::And | BinaryOperator::Or, left, .. } => vec![*left],
            BodyExpressionKind::Assign { left, right, .. } => {
                let mut operands = vec![*right];
                self.place_operands(*left, &mut operands);
                operands
            }
            // a callee written as a name runs nothing
            BodyExpressionKind::Call { callee, .. } if matches!(self.design().expression_node(*callee).kind, BodyExpressionKind::Path(_)) => self.expression_children(kind).split_off(1),
            BodyExpressionKind::Block(_) | BodyExpressionKind::Loop { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::Closure { .. } => Vec::new(),
            _ => self.expression_children(kind),
        }
    }

    /// The value the condition `condition` tests: the subject of a `let`, else the condition.
    pub(crate) fn tested(&self, condition: BodyExpressionId) -> BodyExpressionId {
        let mut at = condition;
        loop {
            match &self.design().expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) => at = *inner,
                BodyExpressionKind::Let { expression, .. } => return *expression,
                _ => return condition,
            }
        }
    }

    /// Adds to `operands` what runs to find the place `place`: the index of each element on its path, the outermost aggregate first.
    fn place_operands(&self, place: BodyExpressionId, operands: &mut Vec<BodyExpressionId>) {
        let mut indexes = Vec::new();
        let mut at = place;
        loop {
            match &self.design().expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Field { expression: inner, .. } => at = *inner,
                BodyExpressionKind::Index { expression, index } => {
                    indexes.push(*index);
                    at = *expression;
                }
                _ => break,
            }
        }
        operands.extend(indexes.into_iter().rev());
    }

    /// Whether running `expression` may leave the loop around it: a `break` or a `continue` of no loop inside it.
    pub(crate) fn leaves_a_loop(&self, expression: BodyExpressionId) -> bool {
        self.holds_an_exit(expression, false)
    }

    /// Whether running `expression` may leave the code around it: a `return`, a `break` or a `continue` of nothing inside it.
    pub(crate) fn leaves(&self, expression: BodyExpressionId) -> bool {
        self.holds_an_exit(expression, true)
    }

    /// Whether `expression` holds a `break` or a `continue` of a loop outside it or, when `returns` asks, a `return`. The exits of a
    /// closure are its own, those of the right side of `&&` and `||`
    /// too. The condition of a `while` and the sequence of a `for` stand outside their loop (§1.8.10).
    fn holds_an_exit(&self, expression: BodyExpressionId, returns: bool) -> bool {
        let mut open = vec![(expression, false)];
        while let Some((at, in_loop)) = open.pop() {
            let kind = &self.design().expression_node(at).kind;
            let children = match kind {
                BodyExpressionKind::Return(_) if returns => return true,
                BodyExpressionKind::Break(_) | BodyExpressionKind::Continue if !in_loop => return true,
                BodyExpressionKind::Closure { .. } => Vec::new(),
                BodyExpressionKind::Binary { op: BinaryOperator::And | BinaryOperator::Or, left, .. } => vec![*left],
                _ => self.expression_children(kind),
            };
            let outside = match kind {
                BodyExpressionKind::For { iter: outside, .. } | BodyExpressionKind::While { condition: outside, .. } => Some(*outside),
                _ => None,
            };
            let loops = matches!(kind, BodyExpressionKind::For { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::Loop { .. });
            open.extend(children.into_iter().map(|child| (child, in_loop || (loops && Some(child) != outside))));
        }
        false
    }

    /// What runs once `expression` does, whatever it chooses: its operands, and for a `while` what its condition tests first.
    pub(crate) fn run_first(&self, expression: BodyExpressionId) -> Vec<BodyExpressionId> {
        match self.design().expression_node(expression).kind {
            BodyExpressionKind::While { condition, .. } => vec![self.design().inside_parentheses(self.tested(condition))],
            _ => self.operands(expression),
        }
    }

    /// Whether an operand of `expression` is written as an exit, so `expression` never gives its value: it is its operands up to that one.
    pub(crate) fn an_operand_leaves(&self, expression: BodyExpressionId) -> bool {
        self.run_first(expression).into_iter().any(|operand| self.always_leaves(operand))
    }

    /// Whether `expression` is written as an exit: a `return`, a `break` or a `continue`, a block that runs one, a choice each of
    /// whose arms is one, or a form one of whose operands is.
    pub(crate) fn always_leaves(&self, expression: BodyExpressionId) -> bool {
        let written = match &self.design().expression_node(expression).kind {
            BodyExpressionKind::Return(_) | BodyExpressionKind::Break(_) | BodyExpressionKind::Continue => true,
            BodyExpressionKind::Block(block) => self.block_always_leaves(block),
            BodyExpressionKind::If { then, else_: Some(otherwise), .. } => self.block_always_leaves(then) && self.always_leaves(*otherwise),
            BodyExpressionKind::Match { arms, .. } => !arms.is_empty() && arms.iter().all(|arm| self.always_leaves(arm.body)),
            _ => false,
        };
        written || Stack::deep(|| self.an_operand_leaves(expression))
    }

    /// Whether a statement of `block` is written as an exit.
    fn block_always_leaves(&self, block: &BlockNode) -> bool {
        block.statements.iter().any(|statement| self.statement_always_leaves(*statement))
    }

    /// Whether a value the statement `statement` reads is written as an exit, so nothing after it in its block runs.
    pub(crate) fn statement_always_leaves(&self, statement: BodyStatementId) -> bool {
        match self.design().statement_node(statement).kind {
            BodyStatementKind::Expression { expression: value, .. } | BodyStatementKind::Let { initial_value: Some(value), .. } | BodyStatementKind::Contribution { right: value, .. } => self.always_leaves(value),
            BodyStatementKind::Commit { value, after, .. } => std::iter::once(value).chain(after).any(|value| self.always_leaves(value)),
            _ => false,
        }
    }
}
