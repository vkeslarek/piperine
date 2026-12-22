//! What the type table says of an expression, a binding or a written type, and of the instance being lowered: the one read of it (`ConstEval::typed`) and the IR types and widths that follow.

use std::collections::BTreeMap;
use piperine_ir::{ValueType};
use crate::elaboration::functions::instances::ConcreteValue;
use crate::elaboration::value::expressions::ValueTypes;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId};
use crate::types::{CheckedType, ConstTerm, GenericSignature, GenericValue, Length, Nominal, Substitution};
use super::Elaboration;

impl<'d, 't> Elaboration<'d, 't> {
    /// The type the checker gave `expr`, with the generic parameters of the instance being lowered
    /// replaced by their arguments: the one read of the type table of an expression (`ConstEval::typed`).
    pub(in crate::elaboration) fn typed(&self, expr: BodyExpressionId) -> Option<CheckedType> {
        self.state.constants.typed(expr).map(|ty| self.with_hand_written_widths(&ty))
    }

    /// The type of the binding `binding` under the substitution.
    pub(in crate::elaboration) fn typed_local(&self, binding: DeclarationId) -> Option<CheckedType> {
        self.state.constants.typed_local(binding).map(|ty| self.with_hand_written_widths(&ty))
    }

    /// The type the type node `ty` writes, under the substitution.
    pub(in crate::elaboration) fn typed_written(&self, ty: crate::pom::BodyTypeId) -> Option<CheckedType> {
        self.state.constants.typed_written(ty).map(|ty| self.with_hand_written_widths(&ty))
    }

    /// The IR type of a type of the subset; `None` when no value has it in the IR.
    pub(in crate::elaboration) fn value_type(&self, ty: &CheckedType) -> Option<ValueType> {
        ValueTypes { arena: &self.state.values.type_arena, design: self.state.design }.of(ty)
    }

    /// The IR type of what value code computes, binds or returns of type `ty`: [`Self::value_type`], and for a `str` the
    /// index of its text in the design's table (`ValueType::Text`). A `str` param has no IR value: it is bound to its text
    /// where the function is inlined.
    pub(in crate::elaboration) fn computed_value_type(&self, ty: &CheckedType) -> Option<ValueType> {
        if matches!(ty, CheckedType::Str) { Some(ValueType::Text) } else { self.value_type(ty) }
    }

    /// The IR type of a value of `ty` held as one value: [`Self::value_type`], and for an `Option` the packed pair
    /// (`ValueType::Option`), as a carrier, a param or an observable holds it.
    pub(in crate::elaboration) fn stored_value_type(&self, ty: &CheckedType) -> Option<ValueType> {
        let types = ValueTypes { arena: &self.state.values.type_arena, design: self.state.design };
        types.of(ty).or_else(|| types.packed_option(ty))
    }

    /// `ty` with each `[_; T::WIDTH]` that is still generic (the consts evaluator folds the built-in layouts) folded
    /// to the `WIDTH` of the hand-written `impl Repr` of the type `T` is given.
    pub(in crate::elaboration) fn with_hand_written_widths(&self, ty: &CheckedType) -> CheckedType {
        match ty {
            CheckedType::Array(element, Length::Generic(ConstTerm::Width(parameter))) => {
                let element = Box::new(self.with_hand_written_widths(element));
                let width = match self.state.constants.substitution().get(*parameter) {
                    Some(GenericValue::Type(given)) => self.level_count(given),
                    _ => None,
                };
                match width {
                    Some(levels) => CheckedType::Array(element, Length::Fixed(u64::from(levels))),
                    None => CheckedType::Array(element, Length::Generic(ConstTerm::Width(*parameter))),
                }
            }
            CheckedType::Array(element, length) => CheckedType::Array(Box::new(self.with_hand_written_widths(element)), length.clone()),
            CheckedType::Tuple(items) => CheckedType::Tuple(items.iter().map(|item| self.with_hand_written_widths(item)).collect()),
            CheckedType::Enum(nominal) => CheckedType::Enum(Nominal {
                declaration: nominal.declaration,
                arguments: nominal.arguments.iter().map(|argument| match argument {
                    GenericValue::Type(held) => GenericValue::Type(self.with_hand_written_widths(held)),
                    other => other.clone(),
                }).collect(),
            }),
            other => other.clone(),
        }
    }

    /// The number of levels of the `Repr` of `ty` (§2): the width of its hand-written `impl`, else the count its layout
    /// gives (rules 2 to 6). `None` for a type with no laid-out value type.
    pub(in crate::elaboration) fn level_count(&self, ty: &CheckedType) -> Option<u32> {
        let hand_written = self.state.impls.hand_written_repr(ty).map(|entry| entry.declaration).and_then(|owner| self.hand_written_width(owner, &self.hand_written_arguments(owner, ty)?));
        hand_written.or_else(|| self.state.types.repr_levels(ty))
    }

    /// The arguments the `impl Repr` `owner` takes for the type `ty` it is written for: what its parameters stand for
    /// (`impl<T: Repr> Repr for Pair<T>` meeting `Pair<u8>` gives `u8`), in the order of its parameters; empty for an
    /// `impl` with none. `None` when a parameter stays open.
    pub(in crate::elaboration) fn hand_written_arguments(&self, owner: DeclarationId, ty: &CheckedType) -> Option<Vec<ConcreteValue>> {
        let encode = self.state.impls.library_item(owner, crate::pom::LanguageItem::ReprEncode)?;
        if !self.is_generic_impl_item(encode) {
            return Some(Vec::new());
        }
        let found = self.state.types.impl_arguments(encode, ty)?;
        found
            .into_iter()
            .map(|value| match value {
                GenericValue::Type(argument) => Some(ConcreteValue::Type(argument)),
                GenericValue::Const(ConstTerm::Value(count)) => Some(ConcreteValue::Const(count)),
                _ => None,
            })
            .collect()
    }

    /// The folded `WIDTH` of the `impl Repr` `owner` for `arguments`: the level count of each type argument and the value
    /// of each const argument stand where the `impl`'s parameters are named (`2 * T::WIDTH`).
    pub(in crate::elaboration) fn hand_written_width(&self, owner: DeclarationId, arguments: &[ConcreteValue]) -> Option<u32> {
        let width = self.state.impls.library_item(owner, crate::pom::LanguageItem::ReprWidth)?;
        let DeclarationKind::Const(data) = &self.state.design.declaration_data(width).kind else { return None };
        let signature = GenericSignature::of(self.state.design, owner);
        let values: BTreeMap<DeclarationId, u128> = signature
            .parameters()
            .iter()
            .zip(arguments)
            .filter_map(|(parameter, argument)| match argument {
                ConcreteValue::Type(ty) => self.level_count(ty).map(|levels| (parameter.declaration, u128::from(levels))),
                ConcreteValue::Const(count) => u128::try_from(*count).ok().map(|count| (parameter.declaration, count)),
                _ => None,
            })
            .collect();
        u32::try_from(self.state.types.fold_with(data.value?, values)?).ok()
    }

    /// The function type a closure or a function name has: what the parameter bound by `Fn(A) -> R` is in the
    /// instance (D9: the instance takes the callable as a function value, called by `f(x)` like any local of
    /// function type). `None` for an argument that is no callable.
    pub(in crate::elaboration) fn callable_type(&self, value: &ConcreteValue) -> Option<CheckedType> {
        match value {
            ConcreteValue::Closure(closure) => self.typed(*closure),
            ConcreteValue::Function(function) => {
                let data = self.state.design.declaration_data(*function);
                let DeclarationKind::Fn(signature) = &data.kind else { return None };
                let inputs: Option<Vec<CheckedType>> = data.children.iter().copied().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).map(|param| self.typed_local(param)).collect();
                let output = signature.return_type.and_then(|ret| self.typed_written(ret)).unwrap_or(CheckedType::Unit);
                Some(CheckedType::Fn(inputs?, Box::new(output), crate::types::Capture::nothing()))
            }
            _ => None,
        }
    }

    /// Whether `function` runs for recorded arguments: it has generic parameters of its own, or it is a method of a generic `impl`.
    pub(in crate::elaboration) fn runs_for_arguments(&self, function: DeclarationId) -> bool {
        let design = self.state.design;
        let in_generic_impl = design.declaration_data(function).parent.is_some_and(|owner| matches!(design.declaration_data(owner).kind, DeclarationKind::Impl(_)) && design.declaration_data(owner).generics_span.is_some());
        design.declaration_data(function).generics_span.is_some() || in_generic_impl
    }

    /// What the generic parameters of `function` are replaced by in the body of the instance with `arguments`: a
    /// type for a type parameter and a value for a const one; a closure or a function has no type to give yet.
    pub(in crate::elaboration) fn instance_substitution(&self, function: DeclarationId, arguments: &[ConcreteValue]) -> Substitution {
        let mut substitution = Substitution::new();
        // a method of a generic `impl` takes the parameters of the `impl`, then its own (§3.8.5)
        let generic_impl = self.state.design.declaration_data(function).parent.filter(|owner| matches!(self.state.design.declaration_data(*owner).kind, DeclarationKind::Impl(_)) && self.state.design.declaration_data(*owner).generics_span.is_some());
        let mut parameters = generic_impl.map(|owner| GenericSignature::of(self.state.design, owner).parameters().to_vec()).unwrap_or_default();
        let mut arguments = arguments;
        // a function a trait declares runs for one type, which is `Self`, its first argument, and for the arguments the chosen
        // `impl` gives the trait's own parameters, the ones after it (§3.7.8)
        if let (true, Some((ConcreteValue::Type(ty), rest))) = (self.is_trait_function(function), arguments.split_first())
            && let Some(owner) = self.state.design.declaration_data(function).parent
        {
            substitution.bind(owner, GenericValue::Type(ty.clone()));
            parameters.extend(GenericSignature::of(self.state.design, owner).parameters().iter().cloned());
            arguments = rest;
        }
        parameters.extend(GenericSignature::of(self.state.design, function).parameters().iter().cloned());
        for (parameter, argument) in parameters.iter().zip(arguments) {
            match argument {
                ConcreteValue::Type(ty) => substitution.bind(parameter.declaration, GenericValue::Type(ty.clone())),
                ConcreteValue::Const(value) => substitution.bind(parameter.declaration, GenericValue::Const(ConstTerm::Value(*value))),
                ConcreteValue::Bool(flag) => substitution.bind(parameter.declaration, GenericValue::Const(ConstTerm::Bool(*flag))),
                // a closure or a function stands for its function type: the parameter that takes it is a function value
                ConcreteValue::Function(_) | ConcreteValue::Closure(_) => {
                    if let Some(ty) = self.callable_type(argument) {
                        substitution.bind(parameter.declaration, GenericValue::Type(ty));
                    }
                }
            }
        }
        substitution
    }
}
