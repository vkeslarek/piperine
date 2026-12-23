//! Reaction bodies (part IV §12.1): a `digital` block's reaction body is lowered
//! statement by statement in source order, `let`, `if`, calls and probes as value code, and
//! each commit `place <- value [after d];` as a `Commit` of its carrier with its `after`. A
//! commit inside an `if` is a statement of the `if`'s block.

use super::DigitalLowering;
use piperine_ir::{Expression, Statement, StatementId as LoweredStmt, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::BodyExpressionId;

impl DigitalLowering<'_, '_, '_> {
    /// `place <- value [after delay];`, appended to `out`; `false` after a diagnostic. The
    /// checker allows a commit in a reaction body only.
    pub(in crate::elaboration) fn lower_commit(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, place: BodyExpressionId, value: BodyExpressionId, after: Option<BodyExpressionId>) -> bool {
        // a commit through a `let` of a reference type writes what it stands for (`references.rs`)
        match self.committed_reference(scope, place) {
            Some((Some(bound), _)) => return self.lower_commit(scope, out, bound, value, after),
            Some((None, Some(reference))) => return self.lower_commit_through(scope, out, &reference, place, value, after),
            _ => {}
        }
        // no element of an empty array exists. Under a condition the commit fails the run that reaches it (§1 rule 11), and a
        // condition that never holds (`if D > 0 { ys[0] <- acc; }` at `D = 0`) leaves it unreached
        if scope.digital.in_reaction && !scope.analog.conditions.is_empty() && self.writes_empty_array(scope, place) {
            let span = self.state.design.expression_node(place).span;
            let origin = self.state.locator.origin(scope.values.file, span);
            let text = self.state.builder.text("the element is out of range for an array of 0 carriers (§1 rule 11)");
            let why = self.emit(Expression::Integer(i128::from(text)), ValueType::Text, origin.clone());
            let fault = self.values().emit_panic(why, &ValueType::Unit, origin);
            out.push(self.statement(Statement::Expression(fault)));
            return self.values().lower_expression(scope, value).is_some();
        }
        let target = self.place_target(scope, place);
        if let Some(target) = &target {
            self.record_drive_site(target, super::drive_overlaps::DriveWay::Commit, scope.values.file, self.state.design.expression_node(place).span);
        }
        let value = self.values().lower_expression(scope, value);
        let after = match after {
            Some(after) => self.values().lower_expression(scope, after).map(Some),
            None => Some(None),
        };
        match (target, value, after) {
            (Some(target), Some(value), Some(after)) => {
                self.state.digital.structure.committed.insert(target.carrier);
                out.push(self.statement(Statement::Commit { carrier: target.carrier, value, after, target: target.commit_target() }));
                true
            }
            _ => false,
        }
    }
}
