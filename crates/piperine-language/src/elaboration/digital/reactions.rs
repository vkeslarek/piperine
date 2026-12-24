//! Reaction bodies (part IV §12.1): a `digital` block's reaction body is lowered
//! statement by statement in source order, `let`, `if`, calls and probes as value code, and
//! each commit `place <- value [after d];` as a `Commit` of its carrier with its `after`. A
//! commit inside an `if` is a statement of the `if`'s block.

use super::DigitalLowering;
use super::element_commits::{ElementCommitStep, PlaceTarget};
use super::references::BoundReference;
use super::signal_where::SignalCommit;
use piperine_ir::{ExpressionId as LoweredExpr, IrOrigin, Statement, StatementId as LoweredStmt, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::BodyExpressionId;

/// The value or the delay of a commit.
#[derive(Clone, Copy)]
pub(super) enum CommitOperand {
    /// As the commit writes it.
    Written(BodyExpressionId),
    /// Evaluated already: the part of an array that one of its elements takes.
    Lowered(LoweredExpr),
}

/// What a commit gives its place.
#[derive(Clone, Copy)]
pub(super) struct CommitOperands {
    /// The value.
    pub(super) value: CommitOperand,
    /// The delay after `after`, if any.
    pub(super) after: Option<CommitOperand>,
}

impl DigitalLowering<'_, '_, '_> {
    /// `place <- value [after delay];`, appended to `out`; `false` after a diagnostic. The
    /// checker allows a commit in a reaction body only.
    pub(in crate::elaboration) fn lower_commit(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, place: BodyExpressionId, value: BodyExpressionId, after: Option<BodyExpressionId>) -> bool {
        // an inner array the run picks whole is written element by element: what picks it is evaluated once, before the value
        let named = self.written_element(scope, place);
        if self.picked_array(scope, named).is_some() && self.hold_indexes(scope, out, named).is_none() {
            return false;
        }
        self.commit_operands(scope, out, place, CommitOperands { value: CommitOperand::Written(value), after: after.map(CommitOperand::Written) })
    }

    /// The commit of `operands` to `place`, appended to `out`; `false` after a diagnostic.
    pub(super) fn commit_operands(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, place: BodyExpressionId, operands: CommitOperands) -> bool {
        let place = self.written_element(scope, place);
        // a commit through a `let` of a reference type writes what it stands for (`references.rs`)
        if let Some((Some(bound), _)) = self.committed_reference(scope, place) {
            return self.commit_operands(scope, out, bound, operands);
        }
        if self.is_written_array(place) {
            return self.commit_written_array(scope, out, place, operands);
        }
        if let Some((array, indexes)) = self.picked_array(scope, place) {
            return self.commit_picked_array(scope, out, (place, array, &indexes), operands);
        }
        if let Some((carrier, below)) = self.place_through_a_reference(scope, place) {
            return match self.reference_at(scope, out, carrier) {
                Some(Some(reference)) => self.lower_commit_through(scope, out, &reference, (place, &below), operands),
                Some(None) => {
                    self.unknown_reference(scope, carrier);
                    false
                }
                None => false,
            };
        }
        // an array of carriers of no element has nothing to commit to
        if self.is_empty_place(scope, place) {
            return true;
        }
        // no element of an empty array exists. Under a condition the commit fails the run that reaches it (§1 rule 11), and a
        // condition that never holds (`if D > 0 { ys[0] <- acc; }` at `D = 0`) leaves it unreached
        if scope.digital.in_reaction && !scope.analog.conditions.is_empty() && self.writes_empty_array(scope, place) {
            let origin = self.state.locator.origin(scope.values.file, self.state.design.expression_node(place).span);
            let fault = self.fault_of_no_element(&ValueType::Unit, &origin);
            out.push(self.statement(Statement::Expression(fault)));
            return self.commit_operand(scope, operands.value).is_some();
        }
        let target = self.place_target(scope, place);
        if let Some(target) = &target {
            self.record_drive_site(target, super::drive_overlaps::DriveWay::Commit, scope.values.file, self.state.design.expression_node(place).span);
        }
        let value = self.commit_operand(scope, operands.value);
        let after = match operands.after {
            Some(after) => self.commit_operand(scope, after).map(Some),
            None => Some(None),
        };
        match (target, value, after) {
            (Some(target), Some(value), Some(after)) => self.commit_target(scope, out, (place, &target), (value, after)),
            _ => false,
        }
    }

    /// The commit of `value` after `after` to `target`, the place `place` names, appended to `out`; `false` after a diagnostic.
    pub(super) fn commit_target(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, (place, target): (BodyExpressionId, &PlaceTarget), (value, after): (LoweredExpr, Option<LoweredExpr>)) -> bool {
        self.state.digital.structure.committed.extend(target.written_carriers());
        let origin = self.expression_origin(place);
        if let Some(count) = target.separate {
            let span = self.state.design.expression_node(place).span;
            if !self.positions_within_limit(scope, target.carrier, target.commit_target().as_ref(), span) {
                return false;
            }
            self.commit_separate(scope, out, (target, count), (value, after), &origin);
            return true;
        }
        if let Some(run) = &target.run {
            self.commit_run(scope, out, (target, run), (value, after), &origin);
            return true;
        }
        // an array takes no `where` (§5.1.11), so only the commit of one carrier is guarded
        let span = self.state.design.expression_node(place).span;
        let commit = SignalCommit { carrier: target.carrier, value, after, target: target.commit_target() };
        let Some(statement) = self.guarded_commit(scope, commit, (span, &origin)) else { return false };
        out.push(statement);
        true
    }

    /// The commit of `operands` through the reference `reference`, the value and the delay evaluated once, as one commit of each
    /// place under the condition that chose it: of the part the steps `below` name of the carrier, where the place `place` names one.
    /// `false` after a diagnostic.
    fn lower_commit_through(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, reference: &BoundReference, (place, below): (BodyExpressionId, &[ElementCommitStep]), operands: CommitOperands) -> bool {
        let span = self.state.design.expression_node(place).span;
        let origin = self.expression_origin(place);
        let Some(held) = self.held_operands(scope, out, operands, &origin) else { return false };
        let Some(statement) = self.commit_statement(scope, reference, (span, &origin), below, held) else { return false };
        out.push(statement);
        true
    }

    /// The value and the delay `operands` give, each held by a local whose `let` is appended to `out`. `None` after a diagnostic.
    pub(super) fn held_operands(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, operands: CommitOperands, origin: &IrOrigin) -> Option<(LoweredExpr, Option<LoweredExpr>)> {
        let value = self.commit_operand(scope, operands.value)?;
        let value = self.held(scope, out, "reference.value", value, origin);
        let after = match operands.after {
            Some(after) => {
                let after = self.commit_operand(scope, after)?;
                Some(self.held(scope, out, "reference.delay", after, origin))
            }
            None => None,
        };
        Some((value, after))
    }

    /// The value of `operand`. `None` after a diagnostic.
    fn commit_operand(&mut self, scope: &mut ElaboratorScope, operand: CommitOperand) -> Option<LoweredExpr> {
        match operand {
            CommitOperand::Written(written) => self.values().lower_expression(scope, written),
            CommitOperand::Lowered(lowered) => Some(lowered),
        }
    }
}
