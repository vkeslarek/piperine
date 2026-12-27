//! The partials of the `analog` block of a body (derivatives design 6.4): [`Differentiation::of_partials`] finds the
//! roots a term, a site or the host reads, writes the block with their tangents, and keeps the result as the side table
//! `Body::partials`. The block of the body is not changed.

use std::collections::BTreeSet;

use crate::build::IrBuilder;
use crate::ids::{BodyId, ExpressionId, StatementId};
use crate::model::{EventSource, Expression, ObservableScope, Statement};

use super::partials::{PartialCode, ReadColumn};
use super::Differentiation;

/// What the body keeps of its partials.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum BodyPartials {
    /// The block with the tangents of its roots, and the table of them.
    Written(PartialCode),
    /// The form that could not be differentiated, by name: no partial of the block is written.
    Refused(String),
}

impl Differentiation<'_> {
    /// Writes the partials of the `analog` block of `body` by every differentiable read the body declares, and keeps them
    /// in the body. A body without a block keeps none.
    pub fn of_partials(builder: &mut IrBuilder, body: BodyId) {
        let Some(block) = BlockToDifferentiate::of(builder, body) else { return };
        let written = Self::with_partials(builder, block.locals, &block.statements, &block.observation, &block.roots, &block.columns);
        let partials = match written {
            Ok(code) => BodyPartials::Written(code),
            Err(refused) => BodyPartials::Refused(refused.form.to_string()),
        };
        builder.keep_partials(body, partials);
    }
}

/// What the partials of one body are written from.
struct BlockToDifferentiate {
    locals: Vec<crate::model::Local>,
    statements: Vec<StatementId>,
    /// The statements of the body's observation, run at an accepted solution alone.
    observation: Vec<StatementId>,
    /// The values a term, a site or the host reads.
    roots: Vec<ExpressionId>,
    /// Every differentiable read the body declares.
    columns: Vec<ReadColumn>,
}

impl BlockToDifferentiate {
    /// The block of `body`, its roots and its columns; `None` for a body without an `analog` block.
    fn of(builder: &IrBuilder, body: BodyId) -> Option<Self> {
        let data = builder.body_parts(body)?;
        let statements = data.analog.clone()?;
        let count = |len: usize| 0..len as u32;
        let columns = count(data.nodes.len())
            .map(ReadColumn::Node)
            .chain(count(data.branches.len()).map(ReadColumn::Flow))
            .chain(data.history_sites.iter().map(|(id, _)| ReadColumn::History(id)))
            .chain(count(data.limits.len()).map(ReadColumn::Limit))
            .chain(count(data.stimuli.len()).map(ReadColumn::Stimulus))
            .chain(count(data.noise_sources.len()).map(ReadColumn::Noise))
            .collect();
        let history_inputs = data.history_sites.iter().filter(|(_, site)| site.locals.is_empty()).filter_map(|(_, site)| site.arguments().next().map(|(_, input)| input));
        let crossings = data.events.iter().filter_map(|event| match event.source {
            EventSource::Cross { expression, .. } => Some(expression),
            _ => None,
        });
        // the `let`s of the block and the explicit nodes: a small-signal analysis asks the partials of both
        let observed = data.observables.iter().filter(|observable| observable.scope != ObservableScope::Body).map(|observable| observable.expression);
        let observed = observed.filter(|expression| builder.expression_data(*expression).is_some_and(|data| data.value_type.is_float()));
        let mut roots: Vec<ExpressionId> = history_inputs.chain(crossings).chain(observed).collect();
        roots.extend(Self::inside(builder, &statements));
        let observation = data.observation.clone();
        let mut seen = BTreeSet::new();
        roots.retain(|root| seen.insert(*root));
        Some(BlockToDifferentiate { locals: data.locals.clone(), statements, observation, roots, columns })
    }

    /// The roots the statements hold: the value of each addend of a contribution and the input of each `limit`.
    fn inside(builder: &IrBuilder, statements: &[StatementId]) -> Vec<ExpressionId> {
        let mut roots = Vec::new();
        let mut open_statements = statements.to_vec();
        let mut open_expressions = Vec::new();
        let mut met = BTreeSet::new();
        loop {
            if let Some(statement) = open_statements.pop().and_then(|id| builder.statement_kind(id)) {
                if let Statement::Contribute { addends, .. } = statement {
                    roots.extend(addends.iter().map(|addend| addend.value));
                }
                open_expressions.extend(statement.operands());
            } else if let Some(at) = open_expressions.pop() {
                if !met.insert(at) {
                    continue;
                }
                let Some(kind) = builder.expression_kind(at) else { continue };
                if let Expression::Limit { unlimited, .. } = kind {
                    roots.push(*unlimited);
                }
                open_statements.extend_from_slice(kind.statements());
                open_expressions.extend(kind.operands());
            } else {
                return roots;
            }
        }
    }
}
