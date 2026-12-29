//! [`NoiseResponses`]: the rates that are 0 in every analysis that injects no noise, and the `analog` block written again with
//! them read as 0 (derivatives design 6.10).
//!
//! A rate is a noise response when what it differentiates moves with noise sources and with noise responses alone. A block
//! whose written partials are refused for their size may still be written without what only such a rate reaches: the factors
//! it multiplies, and their `ddx`. The block so written stands for the body's own only where the caller asks no partial
//! against a noise response and reads each of them as 0; the device tests both.

use std::collections::{BTreeMap, BTreeSet};

use crate::build::IrBuilder;
use crate::FaultFree;
use crate::ids::{ExpressionId, StatementId};
use crate::model::{BinaryOp, Expression, HistoryOperator, HistorySiteId, Statement, UnaryOp};

use super::lane_analysis::{LaneAnalysis, UnitWalk};
use super::ReadColumn;

/// The noise responses of one body and the code written with each read as 0.
pub(super) struct NoiseResponses {
    /// The history sites whose output is a noise response.
    pub(super) sites: BTreeSet<HistorySiteId>,
    /// What stands for each expression already written.
    expressions: BTreeMap<ExpressionId, ExpressionId>,
    /// What stands for each statement already written.
    statements: BTreeMap<StatementId, StatementId>,
}

impl NoiseResponses {
    /// The noise responses among `rates`, each a `ddt` site with its input, of the block `statements` over `locals` locals
    /// by the reads `columns`.
    pub(super) fn of(builder: &IrBuilder, locals: usize, statements: &[StatementId], rates: &[(HistorySiteId, ExpressionId)], columns: &[ReadColumn]) -> Self {
        let rates: Vec<_> = rates.iter().filter(|(site, _)| site.operator == HistoryOperator::Derivative).copied().collect();
        let inputs: Vec<ExpressionId> = rates.iter().map(|(_, input)| *input).collect();
        let mut analysis = LaneAnalysis::of(builder, locals, statements, &inputs, columns);
        let mut unit = std::mem::take(&mut analysis.body);
        let moved: Vec<(HistorySiteId, Vec<ReadColumn>)> = rates
            .iter()
            .map(|(site, input)| {
                let lanes = UnitWalk::of(builder, &mut analysis, &mut unit).expression(*input).lanes();
                (*site, lanes.iter().filter_map(|lane| columns.get(lane as usize).copied()).collect())
            })
            .collect();
        // the largest set of rates that move with sources of noise and with each other
        let mut sites: BTreeSet<HistorySiteId> = moved.iter().filter(|(_, reads)| !reads.is_empty()).map(|(site, _)| *site).collect();
        loop {
            let before = sites.len();
            for (site, reads) in &moved {
                let responds = reads.iter().all(|read| match read {
                    ReadColumn::Noise(_) => true,
                    ReadColumn::History(other) => sites.contains(other),
                    _ => false,
                });
                if !responds {
                    sites.remove(site);
                }
            }
            if sites.len() == before {
                break;
            }
        }
        NoiseResponses { sites, expressions: BTreeMap::new(), statements: BTreeMap::new() }
    }

    /// Those of the block's `statements` whose work is read, `roots` being read after them: a `let` that no later statement
    /// and no root reads, and that can raise no fault, is left out, with what only it read. A factor of a noise response,
    /// now read by nothing, goes so, and the `ddx` that fed it, whose tangents would otherwise be written and compiled.
    pub(super) fn live(builder: &IrBuilder, statements: &[StatementId], roots: &[ExpressionId]) -> Vec<StatementId> {
        let mut read = BTreeSet::new();
        let mut met = BTreeSet::new();
        Self::reads(builder, &mut read, &mut met, Vec::new(), roots.to_vec());
        let mut free = FaultFree::default();
        let mut live: Vec<StatementId> = Vec::new();
        for statement in statements.iter().rev() {
            if let Some(Statement::Let { local, initial_value }) = builder.statement_kind(*statement)
                && !read.contains(local)
                && (Self::calls_a_tangent(builder, *initial_value) || !builder.whole_value_can_fault(&mut free, *initial_value))
            {
                continue;
            }
            Self::reads(builder, &mut read, &mut met, vec![*statement], Vec::new());
            live.push(*statement);
        }
        live.reverse();
        live
    }

    /// `statements` with each value read out of the pair of a tangent call taken from a call of the function itself, where
    /// nothing else reads the pair: a `ddx` that fed a factor now read by nothing bound the value with its tangent, and
    /// the tangent, left dead in the pair, would be written, differentiated and compiled.
    pub(super) fn plain_values(builder: &mut IrBuilder, statements: &[StatementId], roots: &[ExpressionId]) -> Vec<StatementId> {
        let value_of = |builder: &IrBuilder, statement: StatementId| {
            let Some(Statement::Let { local, initial_value }) = builder.statement_kind(statement) else { return None };
            let Some(Expression::Field { expression, index: 0 }) = builder.expression_kind(*initial_value) else { return None };
            let Some(Expression::Local(pair)) = builder.expression_kind(*expression) else { return None };
            Some((*local, *initial_value, *pair))
        };
        // the pairs something else reads
        let others: Vec<StatementId> = statements.iter().copied().filter(|statement| value_of(builder, *statement).is_none()).collect();
        let (mut read, mut met) = (BTreeSet::new(), BTreeSet::new());
        Self::reads(builder, &mut read, &mut met, others, roots.to_vec());
        let mut calls = BTreeMap::new();
        for statement in statements {
            if let Some(Statement::Let { local, initial_value }) = builder.statement_kind(*statement)
                && let Some(Expression::Call { function, arguments }) = builder.expression_kind(*initial_value)
                && let Some(original) = builder.function_data(*function).and_then(|data| data.tangent_of)
            {
                calls.insert(*local, (original, arguments.clone()));
            }
        }
        statements
            .iter()
            .map(|statement| {
                let Some((local, value, pair)) = value_of(builder, *statement) else { return *statement };
                let Some((function, arguments)) = calls.get(&pair).filter(|_| !read.contains(&pair)) else { return *statement };
                let Some((count, value_type)) = builder.function_data(*function).map(|data| (data.params.len(), data.return_type.clone())) else { return *statement };
                let Some(origin) = builder.expression_origin(value).cloned() else { return *statement };
                let call = Expression::Call { function: *function, arguments: arguments.iter().take(count).copied().collect() };
                let initial_value = builder.expression(call, value_type, origin);
                builder.statement(Statement::Let { local, initial_value })
            })
            .collect()
    }

    /// Whether `value` is a call a `ddx` made of a tangent function. It faults where the call of the function itself does,
    /// with the same arguments, and that call is judged by its own statement.
    fn calls_a_tangent(builder: &IrBuilder, value: ExpressionId) -> bool {
        matches!(builder.expression_kind(value), Some(Expression::Call { function, .. }) if builder.function_data(*function).is_some_and(|data| data.tangent_of.is_some()))
    }

    /// Adds to `read` each local `statements` and `expressions` read, those under them included.
    fn reads(builder: &IrBuilder, read: &mut BTreeSet<u32>, met: &mut BTreeSet<ExpressionId>, mut statements: Vec<StatementId>, mut expressions: Vec<ExpressionId>) {
        loop {
            if let Some(statement) = statements.pop().and_then(|id| builder.statement_kind(id)) {
                // a write of a part of a local, or an operator on it, reads what it held
                if let Statement::Assign { place, operator, .. } = statement
                    && (operator.is_some() || !place.path.is_empty())
                {
                    read.insert(place.local);
                }
                expressions.extend(statement.operands());
            } else if let Some(at) = expressions.pop() {
                if !met.insert(at) {
                    continue;
                }
                let Some(kind) = builder.expression_kind(at) else { continue };
                if let Expression::Local(local) = kind {
                    read.insert(*local);
                }
                statements.extend_from_slice(kind.statements());
                expressions.extend(kind.operands());
            } else {
                return;
            }
        }
    }

    /// The statement that stands for `statement` where each noise response is 0: itself where it reads none.
    pub(super) fn statement(&mut self, builder: &mut IrBuilder, statement: StatementId) -> StatementId {
        if let Some(written) = self.statements.get(&statement) {
            return *written;
        }
        let Some(mut data) = builder.statement_kind(statement).cloned() else { return statement };
        let mut changed = false;
        for operand in data.operands_mut() {
            let written = self.expression(builder, *operand);
            changed |= written != *operand;
            *operand = written;
        }
        let written = if changed { builder.statement(data) } else { statement };
        self.statements.insert(statement, written);
        written
    }

    /// The expression that stands for `expression` where each noise response is 0. A product with such a 0 is 0 and a sum
    /// with one is its other part, so that the factor is read no more.
    pub(super) fn expression(&mut self, builder: &mut IrBuilder, expression: ExpressionId) -> ExpressionId {
        if let Some(written) = self.expressions.get(&expression) {
            return *written;
        }
        let written = self.rewrite(builder, expression).unwrap_or(expression);
        self.expressions.insert(expression, written);
        written
    }

    /// The expression written for `expression`, `None` where it stands as it is.
    fn rewrite(&mut self, builder: &mut IrBuilder, expression: ExpressionId) -> Option<ExpressionId> {
        let data = builder.expression_data(expression)?;
        let (kind, value_type, origin) = (data.kind.clone(), data.value_type.clone(), data.origin.clone());
        if matches!(&kind, Expression::History(site) if self.sites.contains(site)) {
            return Some(builder.expression(Expression::Real(0.0.into()), value_type, origin));
        }
        // a source's density is computed by its own function: the value here is the source's read alone, and what only
        // the density reads is left unread
        if let Expression::Block { value: Some(value), .. } = &kind
            && matches!(builder.expression_kind(*value), Some(Expression::Noise(_)))
        {
            return Some(*value);
        }
        let before = kind.operands();
        let operands: Vec<ExpressionId> = before.iter().map(|operand| self.expression(builder, *operand)).collect();
        let held = kind.statements().to_vec();
        let statements: Vec<StatementId> = held.iter().map(|statement| self.statement(builder, *statement)).collect();
        if operands == before && statements == held {
            return None;
        }
        let zero = |id: ExpressionId| matches!(builder.expression_kind(id), Some(Expression::Real(value)) if *value == 0.0.into());
        match &kind {
            Expression::Binary { operator: BinaryOp::Mul, left, right } if (zero(operands[0]) && operands[0] != *left) || (zero(operands[1]) && operands[1] != *right) => {
                Some(if zero(operands[0]) { operands[0] } else { operands[1] })
            }
            Expression::Binary { operator: BinaryOp::Add, left, .. } if zero(operands[0]) && operands[0] != *left => Some(operands[1]),
            Expression::Binary { operator: BinaryOp::Add, right, .. } if zero(operands[1]) && operands[1] != *right => Some(operands[0]),
            Expression::Binary { operator: BinaryOp::Sub, right, .. } if zero(operands[1]) && operands[1] != *right => Some(operands[0]),
            Expression::Unary { operator: UnaryOp::Neg, expression } if zero(operands[0]) && operands[0] != *expression => Some(operands[0]),
            _ => {
                let kind = kind.with_operands(&operands)?.with_statements(statements);
                Some(builder.expression(kind, value_type, origin))
            }
        }
    }
}
