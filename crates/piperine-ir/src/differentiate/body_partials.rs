//! The partials of the `analog` block of a body (derivatives design 6.4): [`Differentiation::of_partials`] finds the
//! roots a term, a site or the host reads, writes the block with their tangents, and keeps the result as the side table
//! `Body::partials`. The block of the body is not changed.

use std::collections::BTreeSet;

use crate::build::IrBuilder;
use crate::ids::{BodyId, ExpressionId, StatementId};
use crate::model::{HistoryRole, HistorySiteId};
use crate::model::{EventSource, Expression, Statement};

use super::noise_responses::NoiseResponses;
use super::partials::{PartialCode, ReadColumn};
use super::root_reads::RootReads;
use super::{Differentiation, NotDifferentiable};

/// What the body keeps of its partials.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum BodyPartials {
    /// The block with the tangents of its roots, and the tables of them: one code for each function that reads partials,
    /// each narrowed to what its own roots read ([`RootReads`]).
    Written {
        /// The code of the `terms`: its roots are what the contributions, the history sites, the limits and the crossings read.
        terms: PartialCode,
        /// The code of the readouts: its roots are the explicit nodes, the values `signals` has partials of. `None` where the
        /// body has none, where the code of its terms reads noise responses as 0, or where it is not written for its size.
        explicit_node_values: Option<PartialCode>,
    },
    /// The form that could not be differentiated, by name: no partial of the block is written.
    Refused(String),
}

impl Differentiation<'_> {
    /// Writes the partials of the `analog` block of `body` by every differentiable read the body declares, and keeps them
    /// in the body. A body without a block keeps none.
    pub fn of_partials(builder: &mut IrBuilder, body: BodyId) {
        let Some(block) = BlockToDifferentiate::of(builder, body) else { return };
        let terms = match block.terms(builder) {
            // a large block is written without its noise responses where it has any
            Ok(code) if code.tangent_statements > Self::MOST_STATEMENTS_WITH_NOISE_RESPONSES => Ok(block.without_noise_responses(builder).unwrap_or(code)),
            Ok(code) => Ok(code),
            Err(refused) => block.without_noise_responses(builder).ok_or_else(|| refused.form.to_string()),
        };
        let partials = match terms {
            Ok(terms) => {
                let explicit_node_values = if terms.quiet.is_empty() { block.explicit_node_values(builder) } else { None };
                BodyPartials::Written { terms, explicit_node_values }
            }
            Err(refused) => BodyPartials::Refused(refused),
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
    /// The explicit nodes, whose partials the function of the readouts writes.
    observed: Vec<ExpressionId>,
    /// Every differentiable read the body declares.
    columns: Vec<ReadColumn>,
    /// The input of each history site over the body's locals.
    inputs: Vec<(HistorySiteId, ExpressionId)>,
    /// The values read after the block by a site or a crossing.
    after: Vec<ExpressionId>,
    /// The values the terms read after the block and take no partial of: the time of a delay and its longest time.
    read_after: Vec<ExpressionId>,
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
        let inputs: Vec<(HistorySiteId, ExpressionId)> = data.history_sites.iter().filter(|(_, site)| site.locals.is_empty()).map(|(id, site)| (id, site.input)).collect();
        let history_inputs = inputs.iter().map(|(_, input)| *input);
        let delays = data.history_sites.iter().filter(|(_, site)| site.locals.is_empty());
        let read_after = delays.flat_map(|(_, site)| [HistoryRole::Time, HistoryRole::Maximum].into_iter().filter_map(|role| site.computed(role).map(|(_, argument)| argument))).collect();
        let read_after = Self::once(read_after);
        let crossings = data.events.iter().filter_map(|event| match event.source {
            EventSource::Cross { expression, .. } => Some(expression),
            _ => None,
        });
        // the explicit nodes: a small-signal analysis asks their partials from `signals`; an operating-point variable has none
        let observed = data.observables.iter().filter(|observable| observable.signal_nature().is_some()).map(|observable| observable.expression);
        let observed = observed.filter(|expression| builder.expression_data(*expression).is_some_and(|data| data.value_type.is_float()));
        let after: Vec<ExpressionId> = history_inputs.chain(crossings).collect();
        let observed = Self::once(observed.collect());
        let observation = data.observation.clone();
        Some(BlockToDifferentiate { locals: data.locals.clone(), statements, observation, observed, columns, inputs, after, read_after })
    }

    /// `roots`, each once, in order.
    fn once(mut roots: Vec<ExpressionId>) -> Vec<ExpressionId> {
        let mut seen = BTreeSet::new();
        roots.retain(|root| seen.insert(*root));
        roots
    }

    /// The code of the `terms`: the block narrowed to what they read, with the tangents of those roots.
    fn terms(&self, builder: &mut IrBuilder) -> Result<PartialCode, NotDifferentiable> {
        let roots = Self::once(self.after.iter().copied().chain(Self::inside(builder, &self.statements)).collect());
        self.narrowed(builder, &self.statements, &[], &roots, &self.read_after, true)
    }

    /// The code of the readouts: the block and the observation narrowed to what the explicit nodes read.
    fn explicit_node_values(&self, builder: &mut IrBuilder) -> Option<PartialCode> {
        if self.observed.is_empty() {
            return None;
        }
        self.narrowed(builder, &self.statements, &self.observation, &self.observed, &[], false).ok()
    }

    /// `statements` and `observation` narrowed to what `roots` and `values` read, written with the tangents of the roots
    /// alone; the tables name each of them by the expression given.
    fn narrowed(&self, builder: &mut IrBuilder, statements: &[StatementId], observation: &[StatementId], roots: &[ExpressionId], values: &[ExpressionId], contributions: bool) -> Result<PartialCode, NotDifferentiable> {
        let read: Vec<ExpressionId> = roots.iter().chain(values).copied().collect();
        let mut narrowing = RootReads::find(builder, self.locals.clone(), statements, observation, &read, contributions);
        let statements = narrowing.statements(builder, statements);
        let observation = narrowing.statements(builder, observation);
        let renamed: Vec<(ExpressionId, ExpressionId)> = roots.iter().map(|root| (*root, narrowing.expression(builder, *root))).collect();
        let written: Vec<ExpressionId> = renamed.iter().map(|(_, written)| *written).collect();
        let values: Vec<(ExpressionId, ExpressionId)> = values.iter().map(|value| (*value, narrowing.expression(builder, *value))).collect();
        let locals = std::mem::take(&mut narrowing.locals);
        let mut code = Differentiation::with_values_only(builder, locals, &statements, &observation, &written, &self.columns, narrowing.values_only())?;
        Self::rename(&mut code, &renamed);
        // a value that is no root is named where the narrowing wrote it anew, and has no partial
        for (value, written) in values.into_iter().filter(|(value, written)| value != written) {
            code.roots.entry(value).or_insert(written);
        }
        Ok(code)
    }

    /// Names in the tables of `code` each root by the first of its pair, where the code was written for the second.
    fn rename(code: &mut PartialCode, renamed: &[(ExpressionId, ExpressionId)]) {
        let renamed: Vec<(ExpressionId, ExpressionId)> = renamed.iter().copied().filter(|(root, written)| root != written).collect();
        for (root, written) in &renamed {
            if let Some(held) = code.roots.get(written).copied() {
                code.roots.insert(*root, held);
            }
            if let Some(partials) = code.partials.get(written).cloned() {
                code.partials.insert(*root, partials);
            }
        }
        // each root has one entry
        let kept: BTreeSet<ExpressionId> = renamed.iter().map(|(root, _)| *root).collect();
        for (_, written) in renamed.iter().filter(|(_, written)| !kept.contains(written)) {
            code.roots.remove(written);
            code.partials.remove(written);
        }
    }

    /// The block written with its noise responses read as 0, for a large block or one refused as it stands: its terms alone, without the
    /// body's observation or the observables, which the dual numbers give. `None` where the body has no noise response, a
    /// history site over its own locals, or the block so written is refused too.
    fn without_noise_responses(&self, builder: &mut IrBuilder) -> Option<PartialCode> {
        let mut responses = NoiseResponses::of(builder, self.locals.len(), &self.statements, &self.inputs, &self.columns);
        if responses.sites.is_empty() {
            return None;
        }
        let statements: Vec<StatementId> = self.statements.iter().map(|statement| responses.statement(builder, *statement)).collect();
        // the roots a site or a crossing reads after the block, each with the expression that stands for it
        let outside: Vec<(ExpressionId, ExpressionId)> = self.after.iter().map(|root| (*root, responses.expression(builder, *root))).collect();
        let after: Vec<ExpressionId> = outside.iter().map(|(_, written)| *written).collect();
        let values: Vec<(ExpressionId, ExpressionId)> = self.read_after.iter().map(|value| (*value, responses.expression(builder, *value))).collect();
        let read_after: Vec<ExpressionId> = values.iter().map(|(_, written)| *written).collect();
        let read: Vec<ExpressionId> = after.iter().chain(&read_after).copied().collect();
        let statements = NoiseResponses::live(builder, &statements, &read);
        let statements = NoiseResponses::plain_values(builder, &statements, &read);
        let statements = NoiseResponses::live(builder, &statements, &read);
        let roots = Self::once(after.into_iter().chain(Self::inside(builder, &statements)).collect());
        let mut code = self.narrowed(builder, &statements, &[], &roots, &read_after, true).ok()?;
        Self::rename(&mut code, &outside);
        for (value, stood) in values.into_iter().filter(|(value, stood)| value != stood) {
            let written = code.roots.get(&stood).copied().unwrap_or(stood);
            code.roots.insert(value, written);
        }
        code.quiet = responses.sites.into_iter().collect();
        Some(code)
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
