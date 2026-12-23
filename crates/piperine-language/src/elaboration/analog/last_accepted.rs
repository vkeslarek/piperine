//! `last_accepted(a, b)` (Part IV §14.15, ABI §6.1.2): one site per branch of the body, whose output is the private pin
//! `last_accepted<k>.value`; every read of a call is `Expr::LastAccepted(k)` paired with whether a time point precedes.
//!
//! The potential of the branch is lowered *standalone*, as a delay's input is (§14 rule 9): it is evaluated at every
//! accepted solution whatever control flow surrounds the call. The result is an `Option<f64>`: `Some` in a transient
//! analysis of a solve, `None` in every other analysis and in the equilibrium solves of the transient (§14.15). The
//! front end writes that choice as `analysis(Transient) && !is_static()`; the value the solver keeps is the pin's.

use super::AnalogLowering;
use super::histories::HistoryBranch;
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, UnaryOp, ValueAnalysisKind, ValueEnvironment, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::BodyExpressionId;
use crate::refusal::forms::AnalogForm;
use piperine_ir::LastAcceptedSite;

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

    /// The site of the branch, made the first time it is read in the body: `Expr::LastAccepted(k)`. A read of the branch while
    /// its potential is lowered (feedback, §14.15.3) is the same read.
    fn lower_last_accepted_site(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, branch: HistoryBranch, origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(site) = self.state.digital.structure.histories.last_accepted.get(&branch).copied() {
            return Some(self.emit(Expression::LastAccepted(site), ValueType::F64, origin));
        }
        let span = self.state.design.expression_node(call).span;
        // the site is made before its input is lowered: a potential defined from its own last value (legal feedback by §14.15.3)
        // reads the site, whose value is that of the last accepted point; the input holds the site's own read until it is lowered
        let site = self.state.digital.structure.last_accepted.len() as u32;
        let read = self.emit(Expression::LastAccepted(site), ValueType::F64, origin.clone());
        self.state.digital.structure.last_accepted.push(LastAcceptedSite { name: format!("last_accepted{site}"), input: read, origin: origin.clone() });
        self.state.digital.structure.histories.last_accepted.insert(branch, site);
        let mut standalone = Self::standalone_scope(scope);
        standalone.analog.at_solution = true;
        standalone.analog.value_input = true;
        let input = self.carrier_potential(&mut standalone, call, branch, origin)?;
        scope.adopt_standalone(&mut standalone);
        if !standalone.values.locals.is_empty() {
            self.refuse_with(scope.values.file, span, AnalogForm::CorePrimitive, ["`last_accepted` whose input binds a local".to_string()]);
            return None;
        }
        self.state.digital.structure.last_accepted[site as usize].input = input;
        Some(read)
    }
}
