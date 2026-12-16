//! Calls of an associated function written in an `impl` (`Logic::from(b)`, `Pair::new(a, b)`): which function a name
//! stands for when several `impl`s of `From` write it (the one whose source type the argument has, Appendix H.8
//! rule 8), and the arguments of a generic `impl` read from the call (`impl<const N: usize> From<UInt<N>> for
//! Logic<N>` meeting a `u4` gives `N = 4`), recorded as the instantiation of the `impl` the elaborator runs.

use crate::pom::{BodyArgument, BodyExpressionId, BodyExpressionKind, BodyTypeId, DeclarationId, DeclarationKind, GenericArgumentNode, GenericArgumentsNode};

use super::ExpressionTyping;
use super::call::CallParameters;
use crate::types::generics::inference::Inference;
use crate::types::{CheckedType, GenericValue, Instantiation};

impl ExpressionTyping<'_, '_> {
    /// The generic `impl` (one with parameters of its own) `function` is written in, when `function` has none of its own.
    pub(super) fn generic_impl_of(&self, function: DeclarationId) -> Option<DeclarationId> {
        let owner = self.state.design.declaration_data(function).parent?;
        let own_generics = self.state.design.declaration_data(function).generics_span.is_some();
        (matches!(self.state.design.declaration_data(owner).kind, DeclarationKind::Impl(_)) && self.state.design.declaration_data(owner).generics_span.is_some() && !own_generics).then_some(owner)
    }

    /// The function a call of `function` means: `Logic::from` names the `from` of the first `impl From<_> for Logic`,
    /// and the call is of the one whose source type the argument has (H.8 rule 8). Any other function is itself.
    pub(super) fn overload_of(&mut self, function: DeclarationId, args: &[BodyArgument]) -> DeclarationId {
        let Some(owner) = self.state.design.declaration_data(function).parent else { return function };
        let table = std::rc::Rc::clone(&self.state.traits);
        let Some(entry) = table.impls().iter().find(|entry| entry.declaration == owner && entry.language_trait == Some(crate::pom::LanguageItem::From)) else { return function };
        let DeclarationKind::Impl(data) = &self.state.design.declaration_data(owner).kind else { return function };
        let Some(self_ty) = self.lower_type_quietly(data.self_value_type) else { return function };
        let candidates = table.library_functions(crate::pom::LanguageItem::FromFunction, &self_ty);
        if candidates.len() < 2 || entry.trait_arguments.is_empty() {
            return function;
        }
        let [only] = args else { return function };
        let Some(given) = self.infer(only.value) else { return function };
        candidates.into_iter().find(|candidate| self.accepts_first_parameter(*candidate, &given)).unwrap_or(function)
    }

    /// Whether the first parameter of the `impl` function `function` takes a value of type `given` once the `impl`'s
    /// parameters are read from it.
    fn accepts_first_parameter(&mut self, function: DeclarationId, given: &CheckedType) -> bool {
        let Some((params, _)) = self.declared_signature(function) else { return false };
        let Some(wanted) = params.first() else { return false };
        let Some(owner) = self.generic_impl_of(function) else { return given.fits(wanted) };
        let signature = self.generics().generic_signature(owner);
        let mut inference = Inference::new(&signature);
        inference.unify(wanted, given);
        given.fits(&inference.found().apply(wanted))
    }

    /// The type a written type is, without a diagnostic of its own: `None` when it has none.
    pub(in crate::types) fn lower_type_quietly(&mut self, ty: BodyTypeId) -> Option<CheckedType> {
        self.state.result.written.get(&ty).cloned().or_else(|| self.lower_type(ty))
    }

    /// A call of `function`, written in the generic `impl` `owner`: the arguments of the `impl` are read from the type
    /// the call is expected to have and then from the types of the call's arguments (§1.4.4), an `impl` parameter with a default
    /// takes it, and the call is recorded as an instantiation of the `impl`.
    pub(super) fn associated_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, function: DeclarationId, owner: DeclarationId, args: &[BodyArgument]) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let (params, ret) = self.declared_signature(function)?;
        let signature = self.generics().generic_signature(owner);
        let mut inference = Inference::new(&signature);
        self.learn_from_type_segment(&mut inference, callee, owner);
        self.generics().learn_from_expected(&mut inference, expr, &ret);
        let (aligned, given) = CallParameters::declared(self, function, 0, &params).aligned(&params, args);
        self.generics().learn_from_arguments(&mut inference, &aligned, &given);
        let substitution = self.generics().complete_arguments(&mut inference, &signature, owner, function, file, span)?;
        let arguments = signature.parameters().iter().filter_map(|parameter| substitution.get(parameter.declaration).cloned()).collect();
        self.state.result.instantiations.insert(expr, Instantiation { item: owner, arguments });
        let params: Vec<CheckedType> = params.iter().map(|param| substitution.apply(param)).collect();
        let ret = substitution.apply(&ret);
        self.finish_call(expr, callee, function, params, ret, args)
    }

    /// What the type segment of the callee path writes (`Option::<u8>::default()`, `W::<16>::mk(..)`): its generic arguments are the arguments of the
    /// type the `impl` `owner` is written for, so each one, a type or a const, gives its parameter.
    fn learn_from_type_segment(&mut self, inference: &mut Inference<'_>, callee: BodyExpressionId, owner: DeclarationId) {
        let design = self.state.design;
        let BodyExpressionKind::Path(path) = &design.expression_node(callee).kind else { return };
        let segments = &design.path_node(*path).segments;
        let Some(GenericArgumentsNode::Angle { arguments, .. }) = segments.len().checked_sub(2).and_then(|index| segments[index].arguments.clone()) else { return };
        let DeclarationKind::Impl(data) = &design.declaration_data(owner).kind else { return };
        let declared_arguments: Vec<GenericValue> = match self.lower_type_quietly(data.self_value_type) {
            Some(CheckedType::Struct(nominal) | CheckedType::Enum(nominal)) => nominal.arguments,
            Some(CheckedType::Option(payload)) => vec![GenericValue::Type(*payload)],
            _ => return,
        };
        let file = self.file_of_expression(callee);
        for (declared, written) in declared_arguments.iter().zip(arguments) {
            let written = match written {
                GenericArgumentNode::Type(written) => self.lower_type_quietly(written).map(GenericValue::Type),
                GenericArgumentNode::Const(written) => self.generics().const_term(written, file).map(GenericValue::Const),
            };
            if let Some(written) = written {
                inference.unify_value(declared, &written);
            }
        }
    }
}
