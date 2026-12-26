//! What an expression reads when its value is constant during an analysis: parameters and the session temperature alone,
//! directly or through `let`s of the reactions, through forms that cannot fault. Whoever evaluates such an expression apart
//! from where the source wrote it (the promised least delay of a commit, ABI §7.5) gets the value the source computes there.

use std::collections::{BTreeMap, BTreeSet};

use crate::ids::{ExpressionId, StatementId};
use crate::model::{Expression, Statement, ValueEnvironment};

use crate::statements::Statements;

use super::Body;

/// What a constant expression reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParameterReads {
    /// The params, by index.
    pub params: BTreeSet<u32>,
    /// Whether the session temperature is read.
    pub temperature: bool,
    /// The `let` statements the value is computed through, each after those it reads.
    pub lets: Vec<StatementId>,
    /// The reaction those are of, whose table of locals the expression indexes; `None` when `lets` is empty.
    pub reaction: Option<u32>,
}

/// One step left of the walk of `Body::parameter_reads`.
#[derive(Clone, Copy)]
enum Visit {
    /// An expression, with whether it stands in a function's body, where a local is the function's own.
    Expression(ExpressionId, bool),
    /// A `let` whose value is walked: it is evaluated after what it reads.
    Bound(StatementId),
}

/// The locals of the reaction that commits after an expression which one `let` binds and nothing writes again, each with
/// that statement and its value. A definition has no `let` of a reaction, so it has none.
struct BoundOnce {
    /// The reaction, when one commits after the expression.
    reaction: Option<u32>,
    /// By local.
    locals: BTreeMap<u32, (StatementId, ExpressionId)>,
}

impl BoundOnce {
    /// Those of the reaction of `body` that commits after `after`.
    fn of(body: Body<'_>, after: ExpressionId) -> BoundOnce {
        let commits_after = |statements: &[StatementId]| statements.iter().any(|id| matches!(body.ir().statement(*id), Statement::Commit { after: Some(delay), .. } if *delay == after));
        let statements_of = |reaction: &crate::model::DigitalReaction| Statements::every(body.ir(), &reaction.statements);
        let found = body.reactions().iter().enumerate().map(|(at, reaction)| (at as u32, statements_of(reaction))).find(|(_, statements)| commits_after(statements));
        let Some((reaction, statements)) = found else { return BoundOnce { reaction: None, locals: BTreeMap::new() } };
        let mut bound = BTreeMap::new();
        let mut written_again = BTreeSet::new();
        for id in statements {
            match body.ir().statement(id) {
                Statement::Let { local, initial_value } => {
                    if bound.insert(*local, (id, *initial_value)).is_some() {
                        written_again.insert(*local);
                    }
                }
                Statement::Assign { place, .. } => {
                    written_again.insert(place.local);
                }
                _ => {}
            }
        }
        let locals = body.reactions().get(reaction as usize).map_or(&[][..], |reaction| reaction.locals.as_slice());
        let mutable = |local: u32| locals.get(local as usize).is_none_or(|declared| declared.mutable);
        bound.retain(|local, _| !written_again.contains(local) && !mutable(*local));
        BoundOnce { reaction: Some(reaction), locals: bound }
    }
}

impl<'a> Body<'a> {
    /// What `expression`, written in a reaction or a definition of this body, reads, when its value depends on nothing but
    /// params and the session temperature and evaluating it anywhere can fault nowhere. `None` for one that reads anything
    /// else (a carrier, a potential, the time, a local that is written again or bound by no `let`), that could fault, or
    /// that holds a form not judged here.
    pub fn parameter_reads(&self, expression: ExpressionId) -> Option<ParameterReads> {
        let ir = self.ir();
        if ir.moved_expression_can_fault(expression) {
            return None;
        }
        let mut reads = ParameterReads::default();
        // worked out when a local is first met
        let mut locals: Option<BoundOnce> = None;
        let mut open = vec![Visit::Expression(expression, false)];
        let mut seen = BTreeSet::new();
        while let Some(visit) = open.pop() {
            let (at, in_function) = match visit {
                Visit::Expression(at, in_function) => (at, in_function),
                Visit::Bound(statement) => {
                    if !reads.lets.contains(&statement) {
                        reads.lets.push(statement);
                    }
                    continue;
                }
            };
            if let Expression::Local(local) = ir.expression(at)
                && !in_function
            {
                let bound = locals.get_or_insert_with(|| BoundOnce::of(*self, expression));
                let (statement, value) = *bound.locals.get(local)?;
                reads.reaction = bound.reaction;
                if reads.lets.contains(&statement) {
                    continue;
                }
                if ir.moved_expression_can_fault(value) {
                    return None;
                }
                open.push(Visit::Bound(statement));
                open.push(Visit::Expression(value, false));
                continue;
            }
            if !seen.insert((at, in_function)) {
                continue;
            }
            match ir.expression(at) {
                Expression::Param(param) => {
                    reads.params.insert(*param);
                }
                Expression::Environment(ValueEnvironment::Temperature) => reads.temperature = true,
                Expression::Local(_) if in_function => {}
                Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) => {}
                form @ (Expression::Unary { .. }
                | Expression::Binary { .. }
                | Expression::If { .. }
                | Expression::Cast { .. }
                | Expression::Method { .. }
                | Expression::Tuple(_)
                | Expression::Array(_)
                | Expression::ArrayRepeat { .. }
                | Expression::StructOf { .. }
                | Expression::VariantOf { .. }
                | Expression::Field { .. }
                | Expression::Length(_)
                | Expression::IsVariant { .. }) => open.extend(form.operands().into_iter().map(|operand| Visit::Expression(operand, in_function))),
                Expression::Call { function, arguments } => {
                    open.push(Visit::Expression(ir.function(*function).body(), true));
                    open.extend(arguments.iter().map(|argument| Visit::Expression(*argument, in_function)));
                }
                Expression::Block { statements, value } if in_function => {
                    open.extend(value.iter().map(|value| Visit::Expression(*value, true)));
                    let operands = statements.iter().flat_map(|statement| Statement::operands(ir.statement(*statement)));
                    open.extend(operands.map(|operand| Visit::Expression(operand, true)));
                }
                _ => return None,
            }
        }
        Some(reads)
    }
}
