//! Methods and associated items in the elaborator (part I §3.1, §3.7): a method call is a
//! call of the method's IR function with the receiver first, as `self` is the first parameter; a
//! function a trait's default body gives is instantiated for the type of the receiver, which stands
//! for `Self`. `Type::f(..)` is an ordinary call and `Type::NAME` a folded constant, which the call
//! and the constant folder already lower.

use super::ValueLowering;
use piperine_ir::{Expression, ExpressionId as LoweredExpr};

use crate::elaboration::functions::instances::ConcreteValue;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::functions::variants::Half;
use crate::refusal::forms::{GenericsForm, ValueForm};
use crate::pom::{DeclarationId, BodyExpressionId};
use crate::types::CheckedType;

impl ValueLowering<'_, '_, '_> {
    /// The call `receiver.f(arguments)` of the method `function`: the receiver and the arguments lowered
    /// in the order of its parameters, a `Call` of the method's variant (for a function of a trait, the instance for the type
    /// of the receiver). `None` after a diagnostic.
    pub(super) fn lower_method_call(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, function: DeclarationId, receiver: BodyExpressionId, arguments: &[BodyExpressionId], origin: piperine_ir::IrOrigin) -> Option<LoweredExpr> {
        // the `encode` of a built-in or a derived layout has no body: the engine moves the levels unchanged (§2 rule 8)
        if self.is_engine_repr_function(function, crate::pom::LanguageItem::ReprEncode) {
            let (ty, result, span) = (self.typed(receiver)?, self.typed(expr), self.state.design.expression_node(expr).span);
            return self.encode_levels(scope, receiver, &ty, result, span, origin);
        }
        let mut impl_arguments = if self.is_generic_impl_item(function) { self.method_impl_arguments(scope, expr, function, receiver)? } else { Vec::new() };
        // a generic method runs for its own arguments too, after its `impl`'s (§3.8.5)
        if let Some(own) = self.state.types.method_arguments(expr).map(<[_]>::to_vec) {
            let span = self.state.design.expression_node(expr).span;
            for value in &own {
                impl_arguments.push(self.functions().concrete_argument(value, scope.values.file, span)?);
            }
        }
        // the receiver and the arguments in the slots of the method's parameters, by the checker's one binder (§3.2); an
        // operator's operands, bound by position, when the call records none
        let slots: Vec<Option<BodyExpressionId>> = match self.state.types.binding(expr) {
            Some(slots) => slots.to_vec(),
            None => std::iter::once(receiver).chain(arguments.iter().copied()).map(Some).collect(),
        };
        // a method called in a value that is differentiated is expanded where it stands (`expansion.rs`)
        if scope.analog.differentiated {
            let instance = if self.is_trait_function(function) { vec![ConcreteValue::Type(self.typed(receiver)?)] } else { impl_arguments };
            return self.analog().expand_method_call(scope, expr, function, slots, instance);
        }
        // a method with a handle for `self` (an `impl` on a nature) is inlined at the call (`handles.rs`)
        if self.digital().is_inlined(function) {
            return self.digital().inline_emitting_value(scope, (expr, &slots), function, origin);
        }
        // an `Event` has no value in the IR yet: one passed as `self` to a method of an `impl` for `Event` is refused by its own
        // row, owned by T279 (an `Event` bound, passed and returned like any value)
        if matches!(self.typed(receiver), Some(CheckedType::Event)) {
            let span = self.state.design.expression_node(receiver).span;
            self.refuse(scope.values.file, span, ValueForm::EventPassedAsSelf);
            return None;
        }
        // an `Option` parameter takes its two halves, one left out `(false, zero)`, as a function's does (`lower_arguments`)
        let lowered = self.lower_slots(scope, expr, function, &slots)?;
        // a trait's own function runs for the type of its receiver, which is `Self` there
        let instance = if self.is_trait_function(function) { vec![ConcreteValue::Type(self.typed(receiver)?)] } else { impl_arguments };
        let (id, ret) = self.functions().request_instance(function, instance, Half::Whole)?;
        Some(self.emit(Expression::Call { function: id, arguments: lowered }, ret, origin))
    }

    /// Whether `function` is the function `item` (`encode` or `decode`) of `Repr` with no body of its own: the trait's (a derive
    /// gives it) or the intrinsic one an `impl` of `std` writes for a built-in type (§2 rule 8).
    pub(in crate::elaboration) fn is_engine_repr_function(&self, function: DeclarationId, item: crate::pom::LanguageItem) -> bool {
        let data = self.state.design.declaration_data(function);
        let bodiless = matches!(&data.kind, crate::pom::DeclarationKind::Fn(declared) if declared.body.is_none());
        let owner_trait = data.parent.and_then(|parent| match &self.state.design.declaration_data(parent).kind {
            crate::pom::DeclarationKind::Trait(_) => Some(parent),
            _ => self.state.impls.trait_of_impl(parent),
        });
        bodiless && self.state.design.is_library_name(data.name.as_ref().map_or("", |name| name.text.as_str()), item) && owner_trait.is_some_and(|owner| self.state.design.language_items().item(owner) == Some(crate::pom::LanguageItem::Repr))
    }

    /// The arguments the generic `impl` of the method `function` takes from the type of `receiver`, concrete. `None`
    /// after a diagnostic.
    pub(in crate::elaboration) fn method_impl_arguments(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId, function: DeclarationId, receiver: BodyExpressionId) -> Option<Vec<ConcreteValue>> {
        let receiver_type = self.typed(receiver)?;
        let span = self.state.design.expression_node(expr).span;
        let Some(values) = self.call_impl_arguments(expr, function, &receiver_type) else {
            self.refuse(scope.values.file, span, GenericsForm::MethodOfGenericImplWhoseParametersReceiver);
            return None;
        };
        values.iter().map(|value| self.functions().concrete_argument(value, scope.values.file, span)).collect()
    }

    /// The arguments of the generic `impl` of `function` at the call `expr` on a receiver of type `receiver_type`: what the
    /// receiver gives, else the instantiation the check recorded for the call, whose arguments gave the parameters the receiver
    /// leaves open (`M` of `a.shl(k)`, §3.8.5). `None` when neither gives every parameter.
    pub(in crate::elaboration) fn call_impl_arguments(&self, expr: BodyExpressionId, function: DeclarationId, receiver_type: &CheckedType) -> Option<Vec<crate::types::GenericValue>> {
        self.state.types.impl_arguments(function, receiver_type).or_else(|| {
            let owner = self.state.design.declaration_data(function).parent?;
            self.state.types.instantiation(expr).filter(|instantiation| instantiation.item == owner).map(|instantiation| instantiation.arguments.clone())
        })
    }

    /// The call `receiver.f(arguments)` through a bound (`Callee::Bound { item }`, the trait's own function): the
    /// receiver's type is concrete in the instance being lowered, so the call is the `impl`'s item for that type, or
    /// the trait's default body with `Self` bound to it (static dispatch). `None` after a diagnostic.
    pub(super) fn lower_bound_call(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, item: DeclarationId, receiver: BodyExpressionId, arguments: &[BodyExpressionId], origin: piperine_ir::IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        let receiver_type = self.typed(receiver)?;
        let Some(target) = self.bound_implementation(expr, item, &receiver_type) else {
            self.refuse(scope.values.file, span, GenericsForm::MethodCallThroughBoundThatNoImpl);
            return None;
        };
        self.lower_method_call(scope, expr, target, receiver, arguments, origin)
    }

    /// The call `expr` of the trait function `item` with no `self`, through a bound of the type parameter that is its `Self`
    /// (`T::default()`): that parameter's type is concrete in the instance being lowered, so the call is the function the
    /// `impl` for that type writes, with the `impl`'s arguments that type gives, or the trait's default body with `Self` bound
    /// to it. `None` after a diagnostic.
    pub(super) fn lower_bound_function_call(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, item: DeclarationId, origin: piperine_ir::IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        let own = self.state.constants.bound_self(expr)?;
        let target = self.bound_implementation(expr, item, &own);
        // a type whose `Default` is derived or the core's writes no function: its default is the IR's (H.8 rule 4)
        if self.state.design.language_items().item(item) == Some(crate::pom::LanguageItem::DefaultFunction) && target.is_none_or(|target| target == item) {
            let ty = self.value_type(&own)?;
            return Some(self.emit(Expression::Default(ty.clone()), ty, origin));
        }
        let Some(target) = target else {
            self.refuse(scope.values.file, span, GenericsForm::MethodCallThroughBoundThatNoImpl);
            return None;
        };
        let instance = if self.is_trait_function(target) {
            vec![ConcreteValue::Type(own)]
        } else if self.is_generic_impl_item(target) {
            let Some(values) = self.state.types.impl_arguments_of_self(target, &own) else {
                self.refuse(scope.values.file, span, GenericsForm::MethodOfGenericImplWhoseParametersReceiver);
                return None;
            };
            values.iter().map(|value| self.functions().concrete_argument(value, scope.values.file, span)).collect::<Option<Vec<_>>>()?
        } else {
            Vec::new()
        };
        let slots = self.state.types.binding(expr).map(<[_]>::to_vec).unwrap_or_default();
        let lowered = self.lower_slots(scope, expr, target, &slots)?;
        let (id, ret) = self.functions().request_instance(target, instance, Half::Whole)?;
        Some(self.emit(Expression::Call { function: id, arguments: lowered }, ret, origin))
    }

    /// The item that runs for the call `expr` of the trait function `item` through a bound on a receiver of type `receiver`
    /// (`consts/dispatch.rs`).
    pub(in crate::elaboration) fn bound_implementation(&mut self, expr: BodyExpressionId, item: DeclarationId, receiver: &CheckedType) -> Option<DeclarationId> {
        self.state.constants.bound_implementation(expr, item, receiver)
    }

}
