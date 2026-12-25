//! `last_accepted(a, b)` (Part IV §14.15, ABI §6.1.2): one site per branch of the body, whose output is the private pin
//! `last_accepted<k>.value`; every read of a call is `Expression::History` paired with whether a time point precedes.
//!
//! The potential of the branch is computed at the top of the block, as that of a `ddt` is (`histories.rs`): it is evaluated at every
//! accepted solution whatever control flow surrounds the call. The result is an `Option<f64>`: `Some` in a transient
//! analysis of a solve, `None` in every other analysis and in the equilibrium solves of the transient (§14.15). The
//! front end writes that choice as `analysis(Transient) && !is_static()`; the value the solver keeps is the pin's.

use super::AnalogLowering;
use super::histories::HistoryBranch;
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, HistoryOperator, HistorySite, IrOrigin, UnaryOp, ValueAnalysisKind, ValueEnvironment, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::BodyExpressionId;

impl AnalogLowering<'_, '_, '_> {
    /// A `last_accepted` call over the branch `branch` read as a value: the `Option<f64>` (`ty`), `Some` of the site's pin when the analysis is a
    /// transient one at a time point; `None` after a diagnostic.
    pub(super) fn lower_last_accepted_option(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, branch: HistoryBranch, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let value = self.lower_last_accepted_site(scope, call, branch, origin.clone())?;
        let transient = self.emit(Expression::Environment(ValueEnvironment::Analysis(ValueAnalysisKind::Transient)), ValueType::Bool, origin.clone());
        let at_rest = self.emit(Expression::Environment(ValueEnvironment::Static), ValueType::Bool, origin.clone());
        let moving = self.emit(Expression::Unary { operator: UnaryOp::Not, expression: at_rest }, ValueType::Bool, origin.clone());
        let present = self.emit(Expression::Binary { operator: BinaryOp::And, left: transient, right: moving }, ValueType::Bool, origin.clone());
        self.values().option_when(&ty, present, value, origin)
    }

    /// The site of the branch, made the first time it is read in the body: `Expression::History`. A read of the branch while
    /// its potential is lowered (feedback, §14.15.3) is the same read.
    fn lower_last_accepted_site(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, branch: HistoryBranch, origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(site) = self.state.digital.structure.histories.last_accepted.get(&branch).copied() {
            return Some(self.emit(Expression::History(HistoryOperator::LastAccepted.site(site)), ValueType::F64, origin));
        }
        // the site is made before its input is lowered: a potential defined from its own last value (legal feedback by §14.15.3)
        // reads the site, whose value is that of the last accepted point; the input holds the site's own read until it is lowered
        let id = self.state.digital.structure.history_sites.next(HistoryOperator::LastAccepted);
        let read = self.emit(Expression::History(id), ValueType::F64, origin.clone());
        let site = self.add_history_site(HistorySite::new(HistoryOperator::LastAccepted, "", read, origin.clone())).index;
        self.state.digital.structure.histories.last_accepted.insert(branch, site);
        let input = self.lower_site_inputs(scope, |this, scope| this.carrier_potential(scope, call, branch, origin.clone()))?;
        if let Some(given) = self.state.digital.structure.history_sites.get_mut(id) {
            given.input = input;
        }
        Some(self.emit(Expression::History(id), ValueType::F64, origin))
    }
}
