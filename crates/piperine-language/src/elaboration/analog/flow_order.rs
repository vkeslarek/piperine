//! The order of the statements of an `analog` block whose code adds to the local of a flow sum (`branch_flows.rs`): the
//! contributions commute (§11 rule 1), so a read of the flow sees every contribution to the branch wherever it stands.
//! The statements that add to a flow, and the statements they depend on, move ahead of the rest, each statement kept
//! once. A statement that reads the flow it adds to, or a read that stands among its own adds, is a cycle with no
//! unknown in it (`E0353`).

use std::collections::BTreeSet;

use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrBuilder, Statement, StatementId as LoweredStmt};

use super::AnalogLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::{Diagnostic, Span};
use crate::refusal::forms::AnalogForm;

/// What one statement of the block reads, writes and adds to, as the flow sums see it.
#[derive(Default)]
struct StatementFacts {
    /// The locals the statement reads, flow sums apart.
    reads: BTreeSet<u32>,
    /// The locals the statement writes, flow sums apart.
    writes: BTreeSet<u32>,
    /// The flow sums the statement reads.
    flow_reads: BTreeSet<u32>,
    /// The flow sums the statement adds to.
    adds: BTreeSet<u32>,
    /// Whether the statement has an effect whose order is observable (a `trace`, an `emit`, a commit).
    effects: bool,
    /// Whether the statement reads a flow sum and adds to it afterwards on one path of its own.
    cycle: bool,
}

/// The walk of one statement over the locals it touches, in evaluation order; the two arms of an `if` are two paths.
struct FactsWalk<'a> {
    /// The builder that holds the lowered code.
    builder: &'a IrBuilder,
    /// The locals that are flow sums.
    flows: &'a [u32],
    /// What the walk found so far.
    facts: StatementFacts,
    /// The flow sums read on the path being walked.
    path_reads: BTreeSet<u32>,
}

impl FactsWalk<'_> {
    /// The facts of the statement `id`.
    fn of(builder: &IrBuilder, flows: &[u32], id: LoweredStmt) -> StatementFacts {
        let mut walk = FactsWalk { builder, flows, facts: StatementFacts::default(), path_reads: BTreeSet::new() };
        walk.statement(id);
        walk.facts
    }

    /// A read of `local`.
    fn read(&mut self, local: u32) {
        if self.flows.contains(&local) {
            self.facts.flow_reads.insert(local);
            self.path_reads.insert(local);
        } else {
            self.facts.reads.insert(local);
        }
    }

    /// A write of `local`.
    fn write(&mut self, local: u32) {
        if !self.flows.contains(&local) {
            self.facts.writes.insert(local);
        }
    }

    /// The reads, writes and adds of the expression `id`.
    fn expression(&mut self, id: LoweredExpr) {
        let Some(kind) = self.builder.expression_kind(id).cloned() else { return };
        match &kind {
            Expression::Local(local) => self.read(*local),
            Expression::If { condition, then, otherwise } => {
                self.expression(*condition);
                let before = self.path_reads.clone();
                self.expression(*then);
                let after_then = std::mem::replace(&mut self.path_reads, before);
                self.expression(*otherwise);
                self.path_reads.extend(after_then);
            }
            _ => {
                if let Expression::ForRange { local, .. } = &kind {
                    self.write(*local);
                }
                for operand in kind.operands() {
                    self.expression(operand);
                }
                for statement in kind.statements() {
                    self.statement(*statement);
                }
            }
        }
    }

    /// The reads, writes and adds of the statement `id`.
    fn statement(&mut self, id: LoweredStmt) {
        let Some(statement) = self.builder.statement_kind(id).cloned() else { return };
        for operand in statement.operands() {
            self.expression(operand);
        }
        match &statement {
            Statement::Let { local, .. } => self.write(*local),
            Statement::Assign { place, operator, .. } if self.flows.contains(&place.local) && *operator == Some(BinaryOp::Add) => {
                self.facts.cycle |= self.path_reads.contains(&place.local);
                self.facts.adds.insert(place.local);
            }
            Statement::Assign { place, .. } => self.write(place.local),
            Statement::Emit { .. } | Statement::Trace { .. } | Statement::Commit { .. } => self.facts.effects = true,
            _ => {}
        }
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// `statements` with those that add to a flow sum, and those they depend on, ahead of the rest, each in its own
    /// order; `None` after a diagnostic. `fixed` statements, the openings of the sums, stay first.
    pub(super) fn order_flow_sums(&mut self, scope: &ElaboratorScope, statements: Vec<LoweredStmt>, fixed: usize, span: Span) -> Option<Vec<LoweredStmt>> {
        if scope.analog.flow_sums.is_empty() {
            return Some(statements);
        }
        let flows: Vec<u32> = scope.analog.flow_sums.iter().map(|sum| sum.local).collect();
        let (head, body) = statements.split_at(fixed);
        let facts: Vec<StatementFacts> = body.iter().map(|id| FactsWalk::of(&self.state.builder, &flows, *id)).collect();
        let slice = Self::flow_slice(&facts);
        let order: Vec<usize> = (0..body.len()).filter(|k| slice[*k]).chain((0..body.len()).filter(|k| !slice[*k])).collect();
        if !self.flow_order_holds(scope, &facts, &order, &slice, span) {
            return None;
        }
        Some(head.iter().copied().chain(order.into_iter().map(|k| body[k])).collect())
    }

    /// Which statements move ahead: those that add to a flow sum and, closed under what they need, the earlier statements
    /// they read from, write after, or are read by.
    fn flow_slice(facts: &[StatementFacts]) -> Vec<bool> {
        let mut slice: Vec<bool> = facts.iter().map(|f| !f.adds.is_empty()).collect();
        loop {
            let mut grown = false;
            for later in 0..facts.len() {
                if !slice[later] {
                    continue;
                }
                for earlier in 0..later {
                    if !slice[earlier] && Self::depends(&facts[earlier], &facts[later]) {
                        slice[earlier] = true;
                        grown = true;
                    }
                }
            }
            if !grown {
                return slice;
            }
        }
    }

    /// Whether `later` cannot run before `earlier`: it reads what `earlier` writes, writes what it reads or writes.
    fn depends(earlier: &StatementFacts, later: &StatementFacts) -> bool {
        !earlier.writes.is_disjoint(&later.reads) || !earlier.writes.is_disjoint(&later.writes) || !earlier.reads.is_disjoint(&later.writes)
    }

    /// Whether the new `order` keeps the effects in their order and lets every read of a flow sum follow every add to it;
    /// reports `E0353` or the refusal when not.
    fn flow_order_holds(&mut self, scope: &ElaboratorScope, facts: &[StatementFacts], order: &[usize], slice: &[bool], span: Span) -> bool {
        let moved_effect = (0..facts.len()).any(|late| slice[late] && facts[late].effects && (0..late).any(|early| !slice[early] && facts[early].effects));
        if moved_effect {
            self.refuse(scope.values.file, span, AnalogForm::FlowContributionMovesAheadOfEffect);
            return false;
        }
        let position = |statement: usize| order.iter().position(|k| *k == statement).unwrap_or(usize::MAX);
        let cycle = facts.iter().enumerate().any(|(at, fact)| {
            fact.cycle || fact.flow_reads.iter().any(|flow| facts.iter().enumerate().any(|(other, added)| other != at && added.adds.contains(flow) && position(other) > position(at)))
        });
        if cycle {
            let message = "a contribution to a branch depends on the flow of that branch, which has no potential contribution: the flow is the sum of every contribution to it (§11 rule 1)".to_string();
            self.report(scope.values.file, Diagnostic::new("E0353", message, span, "a cycle with no unknown in it"));
        }
        !cycle
    }
}
