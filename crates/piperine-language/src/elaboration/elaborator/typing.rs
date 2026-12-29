//! What the type table says of an expression, a binding or a written type, and of the instance being lowered: the one read of it (`ConstEval::typed`) and the IR types and widths that follow.

use piperine_ir::{ValueType};
use crate::elaboration::functions::instances::ConcreteValue;
use crate::elaboration::value::expressions::ValueTypes;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId};
use crate::types::{CheckedType, ConstTerm, FoldValues, GenericSignature, GenericValue, Substitution};
use super::Elaboration;

impl<'d, 't> Elaboration<'d, 't> {
    /// The type the checker gave `expr`, with the generic parameters of the instance being lowered
    /// replaced by their arguments: the one read of the type table of an expression (`ConstEval::typed`).
    pub(in crate::elaboration) fn typed(&self, expr: BodyExpressionId) -> Option<CheckedType> {
        self.state.constants.typed(expr).map(|ty| self.with_hand_written_widths(&ty))
    }

    /// The type of what `expr` folds to, through its lift (`ConstEval::folded_type`), read as [`Self::typed`] reads its own.
    pub(in crate::elaboration) fn folded_type(&self, expr: BodyExpressionId) -> Option<CheckedType> {
        self.state.constants.folded_type(expr).map(|ty| self.with_hand_written_widths(&ty))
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
        ValueTypes { arena: &self.state.values.type_arena, numbered: &self.state.values.numbered_types, types: self.state.types }.of(ty)
    }

    /// Whether a value of the function type `ty` is held as the number of the function it is (`numbered_functions.rs`).
    pub(in crate::elaboration) fn numbers_functions_of(&self, ty: &CheckedType) -> bool {
        self.state.values.numbered_types.holds(self.state.types, ty)
    }

    /// Whether `expr` gives a function value held as the number of the function it is.
    pub(in crate::elaboration) fn is_numbered(&self, expr: BodyExpressionId) -> bool {
        !self.state.values.numbered_types.is_empty() && self.typed(expr).is_some_and(|ty| self.numbers_functions_of(&ty))
    }

    /// Whether `function`, its generic arguments those of the substitution in force, takes or gives a function value held as a number:
    /// only the body that calls it knows the functions.
    pub(in crate::elaboration) fn passes_numbered_functions(&self, function: DeclarationId) -> bool {
        let numbered = &self.state.values.numbered_types;
        if numbered.is_empty() {
            return false;
        }
        let data = self.state.design.declaration_data(function);
        let DeclarationKind::Fn(signature) = &data.kind else { return false };
        let taken = data.children.iter().copied().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).filter_map(|parameter| self.typed_local(parameter));
        let given = signature.return_type.and_then(|written| self.typed_written(written));
        taken.chain(given).any(|ty| numbered.mentions(self.state.types, &ty))
    }

    /// The IR type of what value code computes, binds or returns of type `ty`: [`Self::value_type`], and for a `str` the
    /// index of its text in the design's table (`ValueType::Text`). A `str` param has no IR value: it is bound to its text
    /// where the function is inlined.
    pub(in crate::elaboration) fn computed_value_type(&self, ty: &CheckedType) -> Option<ValueType> {
        if matches!(ty, CheckedType::Str) { Some(ValueType::Text) } else { self.value_type(ty) }
    }

    /// `ty` with each `T::WIDTH` that is still generic (the consts evaluator folds the built-in layouts), the length of an array
    /// or an argument of a generic type, folded to the `WIDTH` of the hand-written `impl Repr` of the type `T` is given.
    pub(in crate::elaboration) fn with_hand_written_widths(&self, ty: &CheckedType) -> CheckedType {
        self.with_widths_of(self.state.constants.substitution(), ty)
    }

    /// `ty` with each `T::WIDTH` it holds replaced by the level count of the type `substitution` gives `T`.
    pub(in crate::elaboration) fn with_widths_of(&self, substitution: &Substitution, ty: &CheckedType) -> CheckedType {
        ty.reading_terms(&|term| self.width_read_by(substitution, term))
    }

    /// The integer the const term `term` is where it is, or reads, the level count of a type `substitution` gives.
    fn width_read_by(&self, substitution: &Substitution, term: &ConstTerm) -> Option<i128> {
        match term {
            ConstTerm::Value(number) => Some(*number),
            ConstTerm::Width(ty) => {
                let given = substitution.instantiate(&self.state.types, ty);
                if given.has_param() { None } else { self.level_count(&given).map(i128::from) }
            }
            ConstTerm::Given(given) => {
                let given_type = |ty: &CheckedType| {
                    let ty = substitution.apply(ty);
                    let levels = self.level_count(&ty);
                    (ty, levels)
                };
                let values = given.values(&|argument| self.width_read_by(substitution, argument), &given_type);
                self.state.types.fold_with(given.expression(), values).and_then(|count| i128::try_from(count).ok())
            }
            _ => None,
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
        let mut values = FoldValues::default();
        for (parameter, argument) in signature.parameters().iter().zip(arguments) {
            match argument {
                ConcreteValue::Type(ty) => values.bind_type(parameter.declaration, ty.clone(), self.level_count(ty)),
                ConcreteValue::Const(count) => u128::try_from(*count).into_iter().for_each(|count| values.bind_number(parameter.declaration, count)),
                _ => {}
            }
        }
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
        if let (true, Some((ConcreteValue::Type(ty), rest))) = (self.state.design.is_trait_function(function), arguments.split_first())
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
