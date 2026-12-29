//! `Body::contributions`: every contribution of a body's `analog` block with the conditions that
//! enclose it, in source order (analog-structure, mechanism 1).
//!
//! A contribution may sit in the arms of an `if` (a `match` lowers to a chain of them) and in a
//! nested block, anywhere inside the `analog` block but in a closure; the *selector* of a
//! contribution is the conjunction of the conditions of the arms that enclose it (§11). The IR
//! does not store a selector: this one walk reads it off the structure, and the plan and the
//! printer share it. The walk is iterative, so nesting depth costs no native
//! stack, and skips an id out of range: `Ir::check` names it. An expression or a statement
//! shared by two parents is walked once, at its first place (a shared sum can have exponentially
//! many paths, as `dependencies` knows).

use std::collections::HashSet;

use crate::ids::{ExpressionId, StatementId};
use crate::model::{Addend, Expression, Ir, QuantityRole, Statement};

/// One enclosing condition of a contribution: the `if` condition `expression`, and whether the
/// contribution sits in the arm taken when it holds (`then`) or when it does not (`else`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Condition {
    /// The enclosing `if` condition.
    pub expression: ExpressionId,
    /// Whether the contribution is in the arm taken when the condition holds.
    pub holds: bool,
}

/// A contribution statement of the `analog` block and the conditions that enclose it, outermost
/// first. An empty list is an unconditional contribution.
#[derive(Debug, Clone, PartialEq)]
pub struct IrContribution<'a> {
    /// The contribution statement in the IR arena.
    pub statement: StatementId,
    /// The index of the contributed branch in the body.
    pub branch: u32,
    /// The branch quantity receiving the addends.
    pub quantity: QuantityRole,
    /// The values contributed to the branch quantity.
    pub addends: &'a [Addend],
    /// The enclosing arm conditions, outermost first.
    pub conditions: Vec<Condition>,
}

/// One step of the walk.
enum ContributionStep {
    /// Walk a statement and its operands.
    Statement(StatementId),
    /// Walk an expression and its contents.
    Expression(ExpressionId),
    /// A contribution whose operands are walked: it is listed now.
    List(StatementId),
    /// The walk enters the arm of an `if` under `condition`.
    Enter(Condition),
    /// The walk leaves the arm it entered last.
    Leave,
}

/// The walk over the statements of one `analog` block.
pub(crate) struct Contributions<'a> {
    ir: &'a Ir,
}

impl<'a> Contributions<'a> {
    /// A walk over the statements of `ir`.
    pub(crate) fn new(ir: &'a Ir) -> Self {
        Contributions { ir }
    }

    /// The contributions among `statements` and among what they hold, in source order.
    pub(crate) fn of(&self, statements: &[StatementId]) -> Vec<IrContribution<'a>> {
        let mut out = Vec::new();
        let mut conditions: Vec<Condition> = Vec::new();
        let mut seen_stmts: HashSet<StatementId> = HashSet::new();
        let mut seen_exprs: HashSet<ExpressionId> = HashSet::new();
        let mut stack: Vec<ContributionStep> = statements.iter().rev().map(|s| ContributionStep::Statement(*s)).collect();
        while let Some(step) = stack.pop() {
            let mut next: Vec<ContributionStep> = Vec::new();
            match step {
                ContributionStep::Enter(condition) => conditions.push(condition),
                ContributionStep::Leave => {
                    conditions.pop();
                }
                ContributionStep::List(id) => {
                    if let Some(Statement::Contribute { branch, quantity, addends }) = self.ir.statements.get(id.index()) {
                        out.push(IrContribution { statement: id, branch: *branch, quantity: *quantity, addends, conditions: conditions.clone() });
                    }
                }
                ContributionStep::Statement(id) => {
                    let Some(statement) = self.ir.statements.get(id.index()) else { continue };
                    if !seen_stmts.insert(id) {
                        continue;
                    }
                    next.extend(statement.operands().into_iter().map(ContributionStep::Expression));
                    if matches!(statement, Statement::Contribute { .. }) {
                        next.push(ContributionStep::List(id));
                    }
                }
                ContributionStep::Expression(id) => {
                    let Some(data) = self.ir.expressions.get(id.index()) else { continue };
                    if !seen_exprs.insert(id) {
                        continue;
                    }
                    match &data.kind {
                        Expression::If { condition: cond, then, otherwise } => {
                            next.push(ContributionStep::Expression(*cond));
                            for (arm, holds) in [(*then, true), (*otherwise, false)] {
                                next.extend([ContributionStep::Enter(Condition { expression: *cond, holds }), ContributionStep::Expression(arm), ContributionStep::Leave]);
                            }
                        }
                        Expression::Block { statements, value } => {
                            next.extend(statements.iter().map(|s| ContributionStep::Statement(*s)));
                            next.extend(value.iter().map(|v| ContributionStep::Expression(*v)));
                        }
                        // A closure's body and a dispatch's arms are not the analog block's own statements: a
                        // contribution there is refused by `Ir::check`, so the walk does not enter them.
                        Expression::Closure { .. } | Expression::Dispatch { .. } => {}
                        // A loop's statements are its own (`Ir::check` refuses a contribution in one); only its
                        // operands are walked here.
                        form => next.extend(form.operands().into_iter().map(ContributionStep::Expression)),
                    }
                }
            }
            // `next` holds the follow-up steps in evaluation order.
            stack.extend(next.into_iter().rev());
        }
        out
    }
}
