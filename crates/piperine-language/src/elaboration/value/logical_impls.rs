//! `||` and `&&` of a model's own type: the call of its `impl` of `LogicalOr` or `LogicalAnd`, the right operand passed as the
//! closure the trait function takes (H.10).

use super::ValueLowering;
use piperine_ir::{ExpressionId as LoweredExpr, Expression, IrOrigin};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::functions::instances::ConcreteValue;
use crate::pom::{BodyExpressionId, DeclarationId};
use crate::refusal::forms::ValueForm;
use crate::types::{Capture, CheckedType};

impl ValueLowering<'_, '_, '_> {
    /// `lhs || rhs` or `lhs && rhs` where the checker chose the `impl` function `function` (`Callee::Method`): `function(lhs, || rhs)`, the
    /// closure a function value of type `Fn() -> Rhs` that the instance of `function` takes for its `F`. The closure reads what it
    /// captures where it is written, so the right operand runs only where the `impl` calls it. `None` after a diagnostic.
    pub(super) fn lower_logical_call(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, function: DeclarationId, operands: (BodyExpressionId, BodyExpressionId), origin: IrOrigin) -> Option<LoweredExpr> {
        let (lhs, rhs) = operands;
        let span = self.state.design.expression_node(expr).span;
        // a value that is differentiated expands a call where it stands, which has no place for a closure argument
        if scope.analog.differentiated {
            self.refuse(scope.values.file, span, ValueForm::LoweredMethodCall);
            return None;
        }
        let mut instance = if self.is_generic_impl_item(function) { self.method_impl_arguments(scope, expr, function, lhs)? } else { Vec::new() };
        let result = self.typed(rhs)?;
        instance.push(ConcreteValue::Type(CheckedType::Fn(Vec::new(), Box::new(result), Capture::nothing())));
        let under = self.instance_substitution(function, &instance);
        if let Some(inlined) = self.digital().inline_logical_call(scope, (function, &under), operands, &origin) {
            return inlined;
        }
        let receiver = self.lower_expression(scope, lhs)?;
        let closure = self.lower_closure(scope, expr, &[], rhs, origin.clone())?;
        let (id, ret) = self.functions().request_instance(function, instance)?;
        Some(self.emit(Expression::Call { function: id, arguments: vec![receiver, closure] }, ret, origin))
    }

    /// `lhs || rhs` or `lhs && rhs` where `lhs` has a type parameter whose bound gives the logical trait (`Callee::Bound { item }`):
    /// the `impl` function the instance picks for the concrete type, called as `lower_logical_call` calls a chosen one, the right
    /// operand its closure. `None` after a diagnostic.
    pub(super) fn lower_bound_logical_call(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, item: DeclarationId, operands: (BodyExpressionId, BodyExpressionId), origin: IrOrigin) -> Option<LoweredExpr> {
        let receiver_type = self.typed(operands.0)?;
        let Some(function) = self.bound_implementation(expr, item, &receiver_type) else {
            self.internal_error("the checker met this bound with an impl the instance does not have");
            return None;
        };
        self.lower_logical_call(scope, expr, function, operands, origin)
    }
}
