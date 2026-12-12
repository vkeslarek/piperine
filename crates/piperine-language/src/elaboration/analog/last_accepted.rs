//! `last_accepted(x)` (Part IV §14.15, ABI §6.1.2): one site per call per frame, whose output is the private pin
//! `last_accepted<k>.value`; every read of the call is `Expr::LastAccepted(k)` paired with whether a time point precedes.
//!
//! `x` is lowered *standalone*, as a delay's input is (§14 rule 9): a core module's inputs are evaluated at every
//! accepted solution whatever control flow surrounds the call. The result is an `Option<f64>`: `Some` in a transient
//! analysis of a solve, `None` in every other analysis and in the equilibrium solves of the transient (§14.15). The
//! front end writes that choice as `analysis(Transient) && !is_static()`; the value the solver keeps is the pin's.

use super::AnalogLowering;
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, UnaryOp, ValueAnalysisKind, ValueEnvironment, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::compound::Pair;
use crate::pom::BodyExpressionId;
use crate::refusal::forms::AnalogForm;
use piperine_ir::LastAcceptedSite;

impl AnalogLowering<'_, '_, '_> {
    /// A `last_accepted` placement read as a value: the packed `Option<f64>`; `None` after a diagnostic.
    pub(super) fn lower_last_accepted_option(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, args: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let pair = self.lower_last_accepted_halves(scope, call, args, origin.clone())?;
        Some(self.emit(Expression::OptionPack { is: pair.is, value: pair.value }, ty, origin))
    }

    /// The two halves an `Option` operation reads of a `last_accepted` placement; `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_last_accepted_pair(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, origin: IrOrigin) -> Option<Pair> {
        let crate::pom::BodyExpressionKind::Call { arguments, .. } = self.state.design.expression_node(call).kind.clone() else { return None };
        let args: Vec<BodyExpressionId> = match self.state.types.binding(call) {
            Some(slots) => slots.iter().map_while(|slot| *slot).collect(),
            None => arguments.iter().map(|argument| argument.value).collect(),
        };
        self.lower_last_accepted_halves(scope, call, &args, origin)
    }

    /// The flag and the value of the call: whether the analysis is a transient one at a time point, and the site's pin.
    fn lower_last_accepted_halves(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, args: &[BodyExpressionId], origin: IrOrigin) -> Option<Pair> {
        let value = self.lower_last_accepted_site(scope, call, args, origin.clone())?;
        let transient = self.emit(Expression::Environment(ValueEnvironment::Analysis(ValueAnalysisKind::Transient)), ValueType::Bool, origin.clone());
        let at_rest = self.emit(Expression::Environment(ValueEnvironment::Static), ValueType::Bool, origin.clone());
        let moving = self.emit(Expression::Unary { operator: UnaryOp::Not, expression: at_rest }, ValueType::Bool, origin.clone());
        let is = self.emit(Expression::Binary { operator: BinaryOp::And, left: transient, right: moving }, ValueType::Bool, origin);
        Some(Pair { is, value, literal: None })
    }

    /// The site of the call, made the first time it is read in the frame: `Expr::LastAccepted(k)`. A read of the call while
    /// its input is lowered (feedback, §14.15.3) is the same read.
    fn lower_last_accepted_site(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, args: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(site) = self.state.structure.frames[scope.values.frame].last_accepted.get(&call).copied() {
            return Some(self.emit(Expression::LastAccepted(site), ValueType::F64, origin));
        }
        let span = self.state.design.expression_node(call).span;
        let [input] = args else { return None };
        // the site is made before its input is lowered: an input that reads the call's own result (a body `let` read in its
        // own value, legal feedback by §14.15.3) reads the site, whose value is that of the last accepted point; the input
        // holds the site's own read until it is lowered
        let site = self.state.digital.structure.last_accepted.len() as u32;
        let read = self.emit(Expression::LastAccepted(site), ValueType::F64, origin.clone());
        self.state.digital.structure.last_accepted.push(LastAcceptedSite { name: format!("last_accepted{site}"), input: read, origin });
        self.state.structure.frames[scope.values.frame].last_accepted.insert(call, site);
        let mut standalone = Self::standalone_scope(scope);
        standalone.analog.at_solution = true;
        standalone.analog.value_input = true;
        let input = self.values().lower_expression(&mut standalone, *input)?;
        scope.adopt_standalone(&mut standalone);
        if !standalone.values.locals.is_empty() {
            self.refuse_with(scope.values.file, span, AnalogForm::CorePrimitive, ["`last_accepted` whose input binds a local".to_string()]);
            return None;
        }
        self.state.digital.structure.last_accepted[site as usize].input = input;
        Some(read)
    }
}
