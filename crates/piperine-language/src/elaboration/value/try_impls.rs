//! `?` on a value of a model's own type: the call of its `impl Try`, `match Try::branch(x) { Continue(v) => v, Break(r) => return r }`
//! (H.10), on the lowering a function with an early exit has.

use super::ValueLowering;
use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrOrigin, Local, Statement, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Span;
use crate::pom::{BodyExpressionId, DeclarationId};
use crate::refusal::forms::ValueForm;

/// The index of `ControlFlow::Continue` in the enum `std::traits` declares.
const CONTINUE: u32 = 0;
/// The index of `ControlFlow::Break` in the enum `std::traits` declares.
const BREAK: u32 = 1;

impl ValueLowering<'_, '_, '_> {
    /// `operand?` where the checker chose the `impl` function `function` of `Try` (`Callee::Method`): the call of it, held in a local,
    /// then the payload of `Continue`, or the function returns the payload of `Break`. `None` after a diagnostic.
    pub(super) fn lower_try_impl(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, function: DeclarationId, operand: BodyExpressionId, span: Span, origin: IrOrigin) -> Option<LoweredExpr> {
        // an inlined function leaves through the temporaries of its pair, and a function returning an `Option` returns two halves
        let result = scope.values.result.clone().filter(|result| result.payload.is_none() && scope.values.inline_exits.is_empty());
        let Some(result) = result else {
            self.refuse(scope.values.file, span, ValueForm::OutsideFunctionThatReturnsOption);
            return None;
        };
        let flow = self.lower_method_call(scope, expr, function, operand, &[], origin.clone())?;
        let flow_type = self.type_of(flow);
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: "branch".to_string(), value_type: flow_type.clone(), mutable: false });
        let bound = self.statement(Statement::Let { local, initial_value: flow });
        let held = self.emit(Expression::Local(local), flow_type, origin.clone());
        let continues = self.emit(Expression::IsVariant { expression: held, variant: CONTINUE }, ValueType::Bool, origin.clone());
        let payload_type = self.typed(expr).and_then(|ty| self.value_type(&ty))?;
        let payload = self.emit(Expression::VariantField { expression: held, variant: CONTINUE, field: 0 }, payload_type.clone(), origin.clone());
        let broken = self.emit(Expression::VariantField { expression: held, variant: BREAK, field: 0 }, result.value_type.clone(), origin.clone());
        let exit = self.emit_exit(Expression::Return(Some(broken)), origin.clone());
        let exit = self.fit_to(exit, &payload_type);
        let branch = self.emit(Expression::If { condition: continues, then: payload, otherwise: exit }, payload_type.clone(), origin.clone());
        Some(self.emit(Expression::Block { statements: vec![bound], value: Some(branch) }, payload_type, origin))
    }
}
