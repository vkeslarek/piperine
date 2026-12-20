//! A left-out parameter (§3.2.2): a parameter may be left out when its type implements the `std` trait `Omittable`, and its
//! value is then `Omittable::omitted()` of that type. The checker names no type for this: `Option` is optional because `std`
//! writes `impl<T> Omittable for T?`, and a model's own impl makes its type optional the same way.

use crate::pom::{DeclarationId, DeclarationKind, LanguageItem};
use crate::types::generics::bounds::BoundCheck;
use crate::types::generics::inference::Inference;
use crate::types::{CheckedType, GenericValue, Instantiation, Substitution};

use super::ExpressionTyping;

impl ExpressionTyping<'_, '_> {
    /// The `omitted` function a left-out parameter of type `ty` takes its value from (§3.2.2), with the arguments of its
    /// `impl` when the `impl` is generic: `None` when `ty` does not implement `Omittable`, so a parameter of it is required.
    pub(in crate::types) fn omission(&mut self, ty: &CheckedType) -> Option<Instantiation> {
        let trait_item = self.state.design.language_items().declaration(LanguageItem::OmittableOmitted)?;
        let table = std::rc::Rc::clone(&self.state.traits);
        let function = table.implementation(trait_item, ty, &mut |candidate, bound| BoundCheck::new(self).satisfies(candidate, bound))?;
        let substitution = self.impl_substitution_for(function, ty);
        Some(Instantiation { item: function, arguments: self.impl_arguments_of(function, &substitution) })
    }

    /// The arguments of the generic `impl` that `function` is written in, read from the type `ty` it is implemented for
    /// (`impl<T> Omittable for T?` meeting `f64?` gives `T = f64`); empty for a function of an `impl` with no parameters.
    pub(in crate::types) fn impl_substitution_for(&mut self, function: DeclarationId, ty: &CheckedType) -> Substitution {
        let Some(owner) = self.generic_impl_owner(function) else { return Substitution::new() };
        let DeclarationKind::Impl(data) = &self.state.design.declaration_data(owner).kind else { return Substitution::new() };
        let self_type = data.self_value_type;
        let Some(declared) = self.lower_type_quietly(self_type) else { return Substitution::new() };
        let signature = self.generics().generic_signature(owner);
        let mut inference = Inference::new(&signature);
        inference.unify(&declared, ty);
        inference.found().clone()
    }

    /// The arguments of the generic `impl` of the `Lift` function `function` that lifts a value of type `found` into `ty`: those
    /// its self type gives (`impl_substitution_for`), then those only the type it accepts, `accepts`, writes, learned from
    /// `found` as a call learns its parameters (`M` of `impl<const M: usize> Lift<Int<M>> for L` given `7i16` is `16`; given
    /// an integer literal no use fixed, the literal's own width, which the end of the body settles, §1.4.9).
    pub(in crate::types) fn lift_arguments_for(&mut self, function: DeclarationId, (ty, accepts): (&CheckedType, &CheckedType), found: &CheckedType) -> Vec<GenericValue> {
        let mut substitution = self.impl_substitution_for(function, ty);
        if let Some(owner) = self.generic_impl_owner(function) {
            let signature = self.generics().generic_signature(owner);
            let mut inference = Inference::new(&signature);
            inference.unify(accepts, found);
            for (parameter, value) in inference.found().entries() {
                if substitution.get(parameter).is_none() {
                    substitution.bind(parameter, value.clone());
                }
            }
        }
        self.impl_arguments_of(function, &substitution)
    }

    /// The type `accepts`, which the `Lift` function `function` takes, read for an argument of type `found`: each parameter of
    /// its generic `impl` that the self type left open is a fresh variable that takes what `found` holds at its place, as a
    /// call learns its parameters (`Int<M>` of `impl<const M: usize> Lift<Int<M>> for L` weighed for an `Int<N>` is `Int<N>`,
    /// §3.2.3, §1.4.9). Nothing else in `accepts` is opened.
    pub(in crate::types) fn accepted_for(&mut self, function: DeclarationId, accepts: &CheckedType, found: &CheckedType) -> CheckedType {
        let Some(owner) = self.generic_impl_owner(function) else { return accepts.clone() };
        let signature = self.generics().generic_signature(owner);
        let mut inference = Inference::new(&signature);
        inference.unify(accepts, found);
        inference.found().apply(accepts)
    }

    /// The arguments `substitution` gives the parameters of the generic `impl` `function` is written in, in their order;
    /// none for a function of an `impl` with no parameters.
    pub(in crate::types) fn impl_arguments_of(&mut self, function: DeclarationId, substitution: &Substitution) -> Vec<GenericValue> {
        let Some(owner) = self.generic_impl_owner(function) else { return Vec::new() };
        let signature = self.generics().generic_signature(owner);
        signature.parameters().iter().filter_map(|parameter| substitution.get(parameter.declaration).cloned()).collect()
    }

    /// The generic `impl` (one with parameters) that `function` is written in.
    fn generic_impl_owner(&self, function: DeclarationId) -> Option<DeclarationId> {
        let owner = self.state.design.declaration_data(function).parent?;
        (matches!(self.state.design.declaration_data(owner).kind, DeclarationKind::Impl(_)) && self.state.design.declaration_data(owner).generics_span.is_some()).then_some(owner)
    }
}
