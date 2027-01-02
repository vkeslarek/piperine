//! The commits, emits and traces found by a depth-first walk of statements and selected operands.
//! A block's statements precede its value and `then` precedes `else`. Assignment-place indices
//! and the condition of a bound step are not traversed. Commits, emits and traces share the count.
//!
//! The walk is iterative, so nesting depth costs no native stack, and skips an id out of range:
//! `Ir::check` names it.

use std::collections::HashSet;

use crate::ids::{ExpressionId, StatementId};
use crate::model::{CommitTarget, EmitField, Expression, Ir, Statement};

/// One step of the walk.
enum StatementStep {
    /// Visit a statement and its operands.
    Statement(StatementId),
    /// Visit an expression and its contents.
    Expression(ExpressionId),
    /// Count a commit, emit or trace after its operands have been walked.
    Count(StatementId),
}

/// Collects write and trace sites in traversal order.
pub(crate) struct Statements;

impl Statements {
    /// Whether a trace of `statements` stands where one evaluation may run it more than once: in a loop, or in a closure.
    pub(crate) fn repeat_a_trace(ir: &Ir, statements: &[StatementId]) -> bool {
        let mut stack: Vec<(StatementId, bool)> = statements.iter().map(|statement| (*statement, false)).collect();
        let mut seen: HashSet<(ExpressionId, bool)> = HashSet::new();
        while let Some((id, repeated)) = stack.pop() {
            let Some(statement) = ir.statements.get(id.index()) else { continue };
            if repeated && matches!(statement, Statement::Trace { .. }) {
                return true;
            }
            let mut expressions: Vec<(ExpressionId, bool)> = statement.operands().into_iter().map(|operand| (operand, repeated)).collect();
            while let Some((expression, repeated)) = expressions.pop() {
                if !seen.insert((expression, repeated)) {
                    continue;
                }
                let Some(data) = ir.expressions.get(expression.index()) else { continue };
                let repeats = matches!(data.kind, Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::Closure { .. });
                expressions.extend(data.kind.operands().into_iter().map(|operand| (operand, repeated || repeats)));
                stack.extend(data.kind.statements().iter().map(|statement| (*statement, repeated || repeats)));
            }
        }
        false
    }

    /// The commits, emits and traces found by walking `statements` and selected operands, in order.
    pub(crate) fn of(ir: &Ir, statements: &[StatementId]) -> Vec<StatementId> {
        Self::walk(ir, statements, false)
    }

    /// Every statement the walk of `statements` visits, `let`s and assignments among them, in order.
    pub(crate) fn every(ir: &Ir, statements: &[StatementId]) -> Vec<StatementId> {
        Self::walk(ir, statements, true)
    }

    /// The walk of `statements`: the sites it finds, or each statement it visits when `every`.
    fn walk(ir: &Ir, statements: &[StatementId], every: bool) -> Vec<StatementId> {
        let mut out = Vec::new();
        let mut stack: Vec<StatementStep> = statements.iter().rev().map(|s| StatementStep::Statement(*s)).collect();
        while let Some(step) = stack.pop() {
            let mut next: Vec<StatementStep> = Vec::new();
            match step {
                StatementStep::Count(id) => {
                    if !every {
                        out.push(id);
                    }
                }
                StatementStep::Statement(id) => {
                    let statement = ir.statements.get(id.index());
                    if every && statement.is_some() {
                        out.push(id);
                    }
                    next.extend(statement.map(|statement| Self::parts(id, statement)).into_iter().flatten());
                }
                StatementStep::Expression(id) => {
                    let Some(data) = ir.expressions.get(id.index()) else { continue };
                    match &data.kind {
                        // the statements of a block run before its value
                        Expression::Block { statements, value } => {
                            next.extend(statements.iter().map(|s| StatementStep::Statement(*s)));
                            next.extend(value.iter().map(|v| StatementStep::Expression(*v)));
                        }
                        // A loop body is walked once: a commit in a loop is one statement (§12.1.14).
                        form => {
                            next.extend(form.operands().into_iter().map(StatementStep::Expression));
                            next.extend(form.statements().iter().map(|s| StatementStep::Statement(*s)));
                        }
                    }
                }
            }
            // `next` holds the follow-up steps in evaluation order.
            stack.extend(next.into_iter().rev());
        }
        out
    }

    /// What the walk takes after the statement `id`: its expressions in order, and the statement again where its count
    /// is taken once they are walked.
    fn parts(id: StatementId, statement: &Statement) -> Vec<StatementStep> {
        let mut next = Vec::new();
        match statement {
            Statement::Let { initial_value, .. } | Statement::Assign { value: initial_value, .. } => next.push(StatementStep::Expression(*initial_value)),
            Statement::Expression(e) | Statement::BoundStep { value: e, .. } => next.push(StatementStep::Expression(*e)),
            Statement::Contribute { addends, .. } => next.extend(addends.iter().map(|a| StatementStep::Expression(a.value))),
            Statement::Commit { value, after, target, .. } => {
                next.extend([*value].into_iter().chain(*after).chain(target.iter().flat_map(CommitTarget::index_operands)).map(StatementStep::Expression));
                next.push(StatementStep::Count(id));
            }
            Statement::Emit { fields, .. } => {
                next.extend(fields.iter().filter_map(|f| match f {
                    EmitField::Value { value, .. } => Some(StatementStep::Expression(*value)),
                    EmitField::Text { .. } => None,
                }));
                next.push(StatementStep::Count(id));
            }
            // a trace is counted too: the `analog` block holds no reaction statement, so the count of
            // its statements finds each site's text (`Body::trace_texts`)
            Statement::Trace { fields, .. } => {
                next.extend(fields.iter().filter_map(|f| match f {
                    EmitField::Value { value, .. } => Some(StatementStep::Expression(*value)),
                    EmitField::Text { .. } => None,
                }));
                next.push(StatementStep::Count(id));
            }
        }
        next
    }
}
