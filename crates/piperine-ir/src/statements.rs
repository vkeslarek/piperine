//! The commits, emits and traces found by a depth-first walk of statements and selected operands.
//! A block's statements precede its value and `then` precedes `else`. Assignment-place indices
//! and the condition of a bound step are not traversed. Commits, emits and traces share the count.
//!
//! The walk is iterative, so nesting depth costs no native stack, and skips an id out of range:
//! `Ir::check` names it.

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
    /// The commits, emits and traces found by walking `statements` and selected operands, in order.
    pub(crate) fn of(ir: &Ir, statements: &[StatementId]) -> Vec<StatementId> {
        let mut out = Vec::new();
        let mut stack: Vec<StatementStep> = statements.iter().rev().map(|s| StatementStep::Statement(*s)).collect();
        while let Some(step) = stack.pop() {
            let mut next: Vec<StatementStep> = Vec::new();
            match step {
                StatementStep::Count(id) => out.push(id),
                StatementStep::Statement(id) => match ir.statements.get(id.index()) {
                    Some(Statement::Let { initial_value, .. } | Statement::Assign { value: initial_value, .. }) => next.push(StatementStep::Expression(*initial_value)),
                    Some(Statement::Expression(e) | Statement::BoundStep { value: e, .. }) => next.push(StatementStep::Expression(*e)),
                    Some(Statement::Contribute { addends, .. }) => next.extend(addends.iter().map(|a| StatementStep::Expression(a.value))),
                    Some(Statement::Commit { value, after, target, .. }) => {
                        next.extend([*value].into_iter().chain(*after).chain(target.iter().flat_map(CommitTarget::index_operands)).map(StatementStep::Expression));
                        next.push(StatementStep::Count(id));
                    }
                    Some(Statement::Emit { fields, .. }) => {
                        next.extend(fields.iter().filter_map(|f| match f {
                            EmitField::Value { value, .. } => Some(StatementStep::Expression(*value)),
                            EmitField::Text { .. } => None,
                        }));
                        next.push(StatementStep::Count(id));
                    }
                    // a trace is counted too: the `analog` block holds no reaction statement, so the count of
                    // its statements finds each site's text (`Body::trace_texts`)
                    Some(Statement::Trace { fields, .. }) => {
                        next.extend(fields.iter().filter_map(|f| match f {
                            EmitField::Value { value, .. } => Some(StatementStep::Expression(*value)),
                            EmitField::Text { .. } => None,
                        }));
                        next.push(StatementStep::Count(id));
                    }
                    None => {}
                },
                StatementStep::Expression(id) => {
                    let Some(data) = ir.expressions.get(id.index()) else { continue };
                    match &data.kind {
                        Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Local(_) | Expression::Param(_) | Expression::Probe { .. } | Expression::Environment(_) => {}
                        Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) | Expression::Carrier(_) | Expression::Flow { .. } | Expression::Previous(_) | Expression::Fired(_) | Expression::Derivative(_) | Expression::Delay(_) | Expression::Convolution(_) | Expression::LastAccepted(_) | Expression::Noise(_) | Expression::ParamPrevious(_) | Expression::Others(_) | Expression::Resolve { .. } => {}
                        Expression::Unwrap { is, value, .. } => next.extend([StatementStep::Expression(*is), StatementStep::Expression(*value)]),
                        Expression::Unary { expression, .. } | Expression::Cast { expression, .. } => next.push(StatementStep::Expression(*expression)),
                        Expression::Binary { left: lhs, right: rhs, .. } => next.extend([StatementStep::Expression(*lhs), StatementStep::Expression(*rhs)]),
                        Expression::Same { first: a, second: b } => next.extend([StatementStep::Expression(*a), StatementStep::Expression(*b)]),
                        Expression::LevelCast { expression, .. } => next.push(StatementStep::Expression(*expression)),
                        Expression::If { condition: cond, then, otherwise } => next.extend([StatementStep::Expression(*cond), StatementStep::Expression(*then), StatementStep::Expression(*otherwise)]),
                        Expression::Call { arguments: args, .. } | Expression::Math { arguments: args, .. } => next.extend(args.iter().map(|a| StatementStep::Expression(*a))),
                        Expression::Closure { body, .. } => next.push(StatementStep::Expression(*body)),
                        // A loop body is walked once: a commit in a loop is one statement (§12.1.14).
                        Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::Break(_) | Expression::Continue | Expression::Return(_) | Expression::FunctionRef(_) | Expression::CallValue { .. } | Expression::Dispatch { .. } | Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Field { .. } | Expression::Index { .. } | Expression::Length(_) | Expression::IsVariant { .. } | Expression::VariantField { .. } | Expression::OptionPack { .. } | Expression::OptionPart { .. } | Expression::Default(_) | Expression::Table { .. } | Expression::TableSlope { .. } | Expression::TableDerivative { .. } | Expression::CarrierElement { .. } | Expression::ElementPrevious { .. } | Expression::ElementChanged { .. } => {
                            next.extend(data.kind.operands().into_iter().map(StatementStep::Expression));
                            next.extend(data.kind.statements().iter().map(|s| StatementStep::Statement(*s)));
                        }
                        Expression::Limit { unlimited: x, limiter: f, seed, .. } => next.extend([*x, *f].into_iter().chain(*seed).map(StatementStep::Expression)),
                        Expression::Stimulus { magnitude: mag, phase, .. } => next.extend([*mag].into_iter().chain(*phase).map(StatementStep::Expression)),
                        Expression::SessionParameter { .. } => {}
                        Expression::Method { receiver, arguments: args, .. } => next.extend([*receiver].into_iter().chain(args.iter().copied()).map(StatementStep::Expression)),
                        Expression::Block { statements, value } => {
                            next.extend(statements.iter().map(|s| StatementStep::Statement(*s)));
                            next.extend(value.iter().map(|v| StatementStep::Expression(*v)));
                        }
                    }
                }
            }
            // `next` holds the follow-up steps in evaluation order.
            stack.extend(next.into_iter().rev());
        }
        out
    }
}
