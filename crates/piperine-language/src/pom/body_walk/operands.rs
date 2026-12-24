//! The `BodyWalk` methods of `pom::operands`.

use crate::pom::body::{BlockNode, BodyExpressionKind, BodyStatementKind};
use crate::pom::ids::{BodyExpressionId, BodyStatementId};
use crate::pom::{BinaryOperator, BodyWalk};
use crate::stack::Stack;

impl BodyWalk<'_> {
    /// The expressions the value of `expression` is one of, one step down: what the parentheses hold, the tail of a block, the arms of
    /// a choice and the value of each `break` of a `loop` (§1.8.10). None for an expression that makes its value itself, and for an
    /// `if` with no `else`, whose value is `()`.
    pub(crate) fn value_sources(&self, expression: BodyExpressionId) -> Vec<BodyExpressionId> {
        let design = self.design();
        match &design.expression_node(expression).kind {
            BodyExpressionKind::Parenthesized(inner) => vec![*inner],
            BodyExpressionKind::Block(block) => design.block_tail(block).into_iter().collect(),
            BodyExpressionKind::If { then, else_: Some(otherwise), .. } => design.block_tail(then).into_iter().chain([*otherwise]).collect(),
            BodyExpressionKind::Match { arms, .. } => arms.iter().map(|arm| arm.body).collect(),
            BodyExpressionKind::Loop { body } => self.breaks_of_loop(body),
            _ => Vec::new(),
        }
    }

    /// The operands of `expression` in the order they run. The code a choice, a loop, a block or a closure holds is no operand:
    /// it runs when it is chosen, once per pass, as its own statements or when it is called, and the right side of `&&` and `||` is
    /// such a closure (Appendix H.10). An assignment runs its right side before what finds its place. Each is given without the
    /// parentheses around it.
    pub(crate) fn operands(&self, expression: BodyExpressionId) -> Vec<BodyExpressionId> {
        self.written_operands(expression).into_iter().map(|operand| self.design().inside_parentheses(operand)).collect()
    }

    /// [`Self::operands`] as they are written.
    pub(in crate::pom) fn written_operands(&self, expression: BodyExpressionId) -> Vec<BodyExpressionId> {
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
    pub(in crate::pom) fn place_operands(&self, place: BodyExpressionId, operands: &mut Vec<BodyExpressionId>) {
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
    pub(in crate::pom) fn holds_an_exit(&self, expression: BodyExpressionId, returns: bool) -> bool {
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
    pub(in crate::pom) fn block_always_leaves(&self, block: &BlockNode) -> bool {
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
