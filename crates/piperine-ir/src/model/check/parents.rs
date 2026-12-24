//! The shape of the code (`ParentCheck`): an expression is a tree, so each expression and each statement stands in one place.
//! A value used twice is a local. Every pass over the IR relies on it: a rewrite in place reaches one position, and the size of what
//! a pass writes follows the size of what it reads.
//!
//! The places are counted over what the bodies and the functions reach; an expression a builder left behind is no part of the
//! design and counts nothing. A table that names an expression of the code (`WholeDerivative`, `PartialDerivative`) does not hold it.

use super::{BrokenInvariants, IrReader};
use crate::ids::{ExpressionId, StatementId};
use crate::model::{BodyData, ChildValue, EventSource, Projection};

/// The count of the places each expression and each statement stands in.
pub(super) struct ParentCheck<'a, 'f> {
    /// The IR under check.
    pub(super) reader: IrReader<'a>,
    /// Where a shared expression is reported.
    pub(super) findings: &'f mut BrokenInvariants,
}

/// What a walk of the code has met.
struct PlacedNodes {
    /// Whether each expression was met.
    expressions: Vec<bool>,
    /// Whether each statement was met.
    statements: Vec<bool>,
    /// The expressions met whose operands and statements are not walked yet.
    pending: Vec<ExpressionId>,
}

impl ParentCheck<'_, '_> {
    /// Reports each expression and each statement with a second parent, once per place after the first.
    pub(super) fn run(mut self) {
        let ir = self.reader.ir;
        let mut placed = PlacedNodes { expressions: vec![false; ir.expressions.len()], statements: vec![false; ir.statements.len()], pending: Vec::new() };
        for body in &ir.bodies {
            let item = format!("body {}", body.name);
            for statement in Self::root_statements(body) {
                self.statement(&mut placed, &item, statement);
            }
            for expression in Self::root_expressions(body) {
                self.expression(&mut placed, &item, expression);
            }
            self.walk(&mut placed, &item);
        }
        for function in &ir.functions {
            let item = format!("function {}", function.name);
            self.expression(&mut placed, &item, function.body);
            self.walk(&mut placed, &item);
        }
    }

    /// The top-level statements of the code of `body`.
    fn root_statements(body: &BodyData) -> impl Iterator<Item = StatementId> + '_ {
        let reactions = body.reactions.iter().flat_map(|reaction| &reaction.statements);
        body.analog.iter().flatten().chain(&body.observation).chain(reactions).copied()
    }

    /// The expressions the tables of `body` hold.
    fn root_expressions(body: &BodyData) -> Vec<ExpressionId> {
        let mut roots: Vec<ExpressionId> = body.params.iter().filter_map(|param| param.check).collect();
        roots.extend(body.live_defaults.iter().map(|default| default.expression));
        roots.extend(body.child_params.iter().flatten().filter_map(|(_, value)| match value {
            ChildValue::Expression(expression) => Some(*expression),
            ChildValue::Const(_) => None,
        }));
        roots.extend(body.limits.iter().chain(&body.stimuli).filter_map(|site| site.enabled));
        roots.extend(body.derivatives.iter().flat_map(|site| [site.state].into_iter().chain(site.abstol)));
        roots.extend(body.delays.iter().flat_map(|site| [site.input, site.time].into_iter().chain(site.maximum)));
        roots.extend(body.convolutions.iter().flat_map(|site| {
            [site.input, site.second_integral, site.steady, site.response].into_iter().chain(site.relative_tolerance).chain(site.absolute_tolerance)
        }));
        roots.extend(body.last_accepted.iter().map(|site| site.input));
        roots.extend(body.noise_sources.iter().map(|source| source.density));
        roots.extend(body.observables.iter().map(|observable| observable.expression));
        roots.extend(body.drives.iter().flat_map(|drive| {
            let indexes = drive.path.iter().filter_map(|step| match step {
                Projection::Index(index) => Some(*index),
                Projection::Field(_) => None,
            });
            [drive.value].into_iter().chain(drive.after).chain(indexes)
        }));
        roots.extend(body.events.iter().flat_map(|event| {
            let source = match event.source {
                EventSource::Cross { expression, ttol, etol } => [Some(expression), ttol, etol],
                EventSource::At(instant) => [Some(instant), None, None],
                EventSource::Changed(_) | EventSource::ParamChanged(_) | EventSource::Settle | EventSource::ElementChanged { .. } => [None; 3],
            };
            source.into_iter().flatten().chain(event.guard)
        }));
        roots
    }

    /// Walks what the pending expressions hold, until none is left.
    fn walk(&mut self, placed: &mut PlacedNodes, item: &str) {
        let ir = self.reader.ir;
        while let Some(expression) = placed.pending.pop() {
            let Some(data) = ir.expressions.get(expression.index()) else { continue };
            for operand in data.kind.operands() {
                self.expression(placed, item, operand);
            }
            for statement in data.kind.statements() {
                self.statement(placed, item, *statement);
            }
        }
    }

    /// Places `expression`: reported when it stands somewhere already.
    fn expression(&mut self, placed: &mut PlacedNodes, item: &str, expression: ExpressionId) {
        let Some(met) = placed.expressions.get_mut(expression.index()) else { return };
        if std::mem::replace(met, true) {
            let origin = self.reader.expression_origin(expression);
            self.findings.report(item.to_string(), origin, format!("expression {} has two parents: a value used twice is a local", expression.index()));
            return;
        }
        placed.pending.push(expression);
    }

    /// Places `statement` and the expressions it evaluates: reported when it stands somewhere already.
    fn statement(&mut self, placed: &mut PlacedNodes, item: &str, statement: StatementId) {
        let Some(met) = placed.statements.get_mut(statement.index()) else { return };
        let data = &self.reader.ir.statements[statement.index()];
        if std::mem::replace(met, true) {
            let origin = self.reader.statement_origin(data);
            self.findings.report(item.to_string(), origin, format!("statement {} stands in two places", statement.index()));
            return;
        }
        for operand in data.operands() {
            self.expression(placed, item, operand);
        }
    }
}
