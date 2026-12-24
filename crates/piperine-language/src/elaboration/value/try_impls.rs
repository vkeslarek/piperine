//! `?` on a value: the call of its type's `impl Try` (an `Option`'s among them), `match Try::branch(x) { Continue(v) => v, Break(r) =>
//! return r }` (H.10), on the lowering a function with an early exit has.

use super::ValueLowering;
use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrOrigin, Local, Statement, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Span;
use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind};
use crate::types::CheckedType;


impl ValueLowering<'_, '_, '_> {
    /// `operand?` where the checker chose the `impl` function `function` of `Try` (`Callee::Method`): the call of it, held in a local,
    /// then the payload of `Continue`, or the function returns the payload of `Break`. `None` after a diagnostic.
    pub(super) fn lower_try_impl(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, function: DeclarationId, operand: BodyExpressionId, span: Span, origin: IrOrigin) -> Option<LoweredExpr> {
        let result = self.left_result(scope, span)?;
        let Some((continues_at, breaks_at)) = self.control_flow_variants(function) else {
            self.broken_invariant(scope.values.file, span, "`?` outside a function that returns an `Option` reached lowering");
            return None;
        };
        let flow = self.lower_method_call(scope, expr, function, operand, &[], origin.clone())?;
        let flow_type = self.type_of(flow);
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: "branch".to_string(), value_type: flow_type.clone(), mutable: false });
        let bound = self.statement(Statement::Let { local, initial_value: flow });
        let held = self.emit(Expression::Local(local), flow_type, origin.clone());
        let continues = self.emit(Expression::IsVariant { expression: held, variant: continues_at }, ValueType::Bool, origin.clone());
        let payload_type = self.typed(expr).and_then(|ty| self.value_type(&ty))?;
        let payload = self.emit(Expression::VariantField { expression: held, variant: continues_at, field: 0 }, payload_type.clone(), origin.clone());
        let broken = self.emit(Expression::VariantField { expression: held, variant: breaks_at, field: 0 }, result, origin.clone());
        let exit = self.try_exit(scope, broken, origin.clone())?;
        let exit = self.fit_to(exit, &payload_type);
        let branch = self.emit(Expression::If { condition: continues, then: payload, otherwise: exit }, payload_type.clone(), origin.clone());
        Some(self.emit(Expression::Block { statements: vec![bound], value: Some(branch) }, payload_type, origin))
    }

    /// The type of what a `?` at `span` leaves with: the result of the innermost function or closure. `None` after a diagnostic.
    pub(super) fn left_result(&mut self, scope: &ElaboratorScope, span: Span) -> Option<ValueType> {
        // a `?` in a closure leaves the closure, whose result `scope.values.result` holds while its body lowers (`closures.rs`); one in an
        // inlined function leaves through its result temporary (`returns.rs`)
        let result = match scope.values.inline_exits.is_empty() {
            true => scope.values.result.as_ref().map(|result| result.value_type.clone()),
            false => self.inlined_result_type(scope),
        };
        if result.is_none() {
            self.broken_invariant(scope.values.file, span, "`?` outside a function that returns an `Option` reached lowering");
        }
        result
    }

    /// The positions of `Continue` and `Break` among the variants of the enum `branch` returns, read from its declaration. `None` when
    /// `branch` does not return an enum that names both.
    fn control_flow_variants(&self, branch: DeclarationId) -> Option<(u32, u32)> {
        let DeclarationKind::Fn(signature) = &self.state.design.declaration_data(branch).kind else { return None };
        let CheckedType::Enum(flow) = self.typed_written(signature.return_type?)? else { return None };
        Some((self.state.design.variant_position(flow.declaration, "Continue")?, self.state.design.variant_position(flow.declaration, "Break")?))
    }
}
