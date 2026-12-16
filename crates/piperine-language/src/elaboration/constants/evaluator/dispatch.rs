//! Static dispatch through a bound in the constant evaluator (§3.7.8, §3.1.4): `n.vth()` of a parameter `N: Mosfet` runs
//! the `impl` of the concrete type the instance being evaluated names, or the trait's own default body.

use super::{ConstEval, ConstFault};
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, PomResolution};
use crate::types::{ArgumentMatch, Callee, GenericBound, GenericSignature, GenericValue, Substitution, CheckedType};

impl ConstEval<'_, '_> {
    /// The item that runs for the call `expr` of the trait function `item` through a bound, on a receiver of type `receiver`:
    /// of the `impl`s of the trait that apply to the type, the first whose arguments fit those the bound gives the trait, by
    /// the one comparison of generic arguments (`C: Convert<f64>` picks `impl Convert<f64> for Cell`, not `impl Convert<u8>
    /// for Cell`; `X: A<3, u8>` picks `impl<T> A<3, T> for S`, not `impl A<2, u8> for S`); the trait's own body when that
    /// `impl` leaves the function out and the trait gives one.
    pub(in crate::elaboration) fn bound_implementation(&mut self, expr: BodyExpressionId, item: DeclarationId, receiver: &CheckedType) -> Option<DeclarationId> {
        let wanted: Vec<GenericValue> = self.types.bound_arguments(expr).to_vec();
        let trait_decl = self.design.declaration_data(item).parent?;
        let name = self.design.declaration_data(item).name.as_ref()?.text.clone();
        let (chosen, _) = self.chosen_impl(trait_decl, receiver, &wanted)?;
        self.item_of(chosen, item, &name)
    }

    /// The arguments of the generic `impl` the call `expr` through a bound runs on a receiver of type `receiver`, by its
    /// parameters in order: what the receiver fixes and what the comparison with the bound's arguments bound (`T = u8` of
    /// `impl<T> A<3, T> for S` met through `X: A<3, u8>`). `None` for any other call, or when one parameter is left open.
    pub(in crate::elaboration) fn bound_impl_arguments(&self, expr: BodyExpressionId, receiver: &CheckedType) -> Option<Vec<GenericValue>> {
        let Some(Callee::Bound { item }) = self.types.callee(expr) else { return None };
        let trait_decl = self.design.declaration_data(item).parent?;
        let (chosen, found) = self.chosen_impl(trait_decl, receiver, self.types.bound_arguments(expr))?;
        GenericSignature::of(self.design, chosen).parameters().iter().map(|parameter| found.get(parameter.declaration).cloned()).collect()
    }

    /// The arguments of the trait `trait_decl` that the `impl` the call `expr` runs on `receiver` gives it, read under what the
    /// comparison bound its parameters to: the trait's own parameters in a default body that call runs (`impl A<3, u8>` gives
    /// `[3, u8]`). Empty when no `impl` is chosen or the check read no header for it.
    pub(in crate::elaboration) fn trait_arguments_of_call(&self, expr: BodyExpressionId, trait_decl: DeclarationId, receiver: &CheckedType) -> Vec<GenericValue> {
        let Some((chosen, found)) = self.chosen_impl(trait_decl, receiver, self.types.bound_arguments(expr)) else { return Vec::new() };
        self.types.impl_header(chosen).map_or_else(Vec::new, |header| header.trait_arguments.iter().map(|value| found.folded_value(self.design, value)).collect())
    }

    /// The `const` that `W::GIVEN` reads in an instance, `W` a type parameter bound by the trait that declares `GIVEN` (§3.7.1): the
    /// one the `impl` of the trait for the type the substitution gives `W` writes, chosen by the arguments the bound of `W` gives
    /// the trait as a call through the bound chooses it, or the trait's own value when that `impl` leaves it out. `Self::GIVEN` in
    /// a default body reads the `impl` the call was dispatched to, by the trait's own parameters under the call's arguments.
    /// `Ok(None)` when `expr` is no such path, or `W` has no type here. The checker proved one `impl` fits by the same
    /// comparison, so none, or two, is an internal error (`P0004`), never the trait's own value.
    pub(in crate::elaboration) fn trait_constant(&self, expr: BodyExpressionId) -> Result<Option<DeclarationId>, ConstFault> {
        let BodyExpressionKind::Path(path) = &self.design.expression_node(expr).kind else { return Ok(None) };
        let [owner, member] = self.design.path_node(*path).segments.as_slice() else { return Ok(None) };
        let (PomResolution::Declaration(parameter), PomResolution::Declaration(item)) = (owner.resolution, member.resolution) else { return Ok(None) };
        let Some(trait_decl) = self.design.declaration_data(item).parent.filter(|parent| matches!(self.design.declaration_data(*parent).kind, DeclarationKind::Trait(_))) else { return Ok(None) };
        let Some(GenericValue::Type(receiver)) = self.substitution.get(parameter) else { return Ok(None) };
        let missed = |what: &str| ConstFault::Internal { expression: expr, what: format!("the trait constant read here {what}") };
        let wanted = if parameter == trait_decl {
            // `Self` of a default body: the trait's own parameters, which the instance binds to the arguments of the call's `impl`
            GenericSignature::of(self.design, trait_decl).parameters().iter().map(|own| self.substitution.get(own.declaration).cloned()).collect::<Option<Vec<GenericValue>>>().ok_or_else(|| missed("has no arguments of its trait"))?
        } else {
            // two bounds of the trait on `W` are `E0164` at the check (§3.7.8)
            match self.types.parameter_bounds(parameter, trait_decl) {
                [] => Vec::new(),
                [one] => one.clone(),
                _ => return Err(missed("has two bounds of its trait, which the check refuses")),
            }
        };
        let (chosen, _) = self.chosen_impl(trait_decl, receiver, &wanted).ok_or_else(|| missed("is given by no single `impl` of the type the check proved has one"))?;
        let name = self.design.declaration_data(item).name.as_ref().map(|name| name.text.clone()).ok_or_else(|| missed("has no name"))?;
        self.item_of(chosen, item, &name).map(Some).ok_or_else(|| missed("has no value in its `impl` nor in its trait"))
    }

    /// Of the `impl`s of the trait `trait_decl` that apply to `receiver`, the first whose header fits the arguments `wanted` (read
    /// under the instance's substitution, constants folded), with what the comparison bound its parameters to; a derive, which
    /// has no header, when none are wanted.
    fn chosen_impl(&self, trait_decl: DeclarationId, receiver: &CheckedType, wanted: &[GenericValue]) -> Option<(DeclarationId, Substitution)> {
        let wanted: Vec<GenericValue> = wanted.iter().map(|value| self.substitution.folded_value(self.design, value)).collect();
        self.matching_impl(trait_decl, receiver, &wanted, &[])
    }

    /// The one `impl` of the trait `trait_decl` that applies to `receiver` and whose header fits `wanted`: none chosen when two
    /// fit (an empty `wanted` never picks among several headed `impl`s), whatever their order.
    fn matching_impl(&self, trait_decl: DeclarationId, receiver: &CheckedType, wanted: &[GenericValue], open: &[DeclarationId]) -> Option<(DeclarationId, Substitution)> {
        let mut fitting = self.impls_that_fit(trait_decl, receiver, wanted, open);
        (fitting.len() == 1).then(|| fitting.remove(0))
    }

    /// Every `impl` of the trait `trait_decl` that applies to `receiver` and whose header fits `wanted`, the parameters `open`
    /// (those of the item a bound is written in) matching any argument, with what the comparison bound; a derive, which has no
    /// header, when none are wanted. An `impl` the check read no header for is never one.
    fn impls_that_fit(&self, trait_decl: DeclarationId, receiver: &CheckedType, wanted: &[GenericValue], open: &[DeclarationId]) -> Vec<(DeclarationId, Substitution)> {
        let entries: Vec<DeclarationId> = self.impls.implementing(receiver, trait_decl, &mut |ty, bound| self.bound_holds(ty, bound)).into_iter().map(|entry| entry.declaration).collect();
        entries.into_iter().filter_map(|entry| match self.types.impl_header(entry) {
            Some(_) => self.header_fits(entry, receiver, wanted, open).map(|found| (entry, found)),
            None => (wanted.is_empty() && !matches!(self.design.declaration_data(entry).kind, DeclarationKind::Impl(_))).then(|| (entry, Substitution::new())),
        }).collect()
    }

    /// What the `impl` `entry` binds its parameters to when its self type fits `receiver` and it gives it the trait arguments
    /// `wanted`: its own parameters free, those its self type fixes bound first to what `receiver` gives them, each admitting what its bounds admit. `None`
    /// when the arguments do not fit, or the check read no header for it.
    fn header_fits(&self, entry: DeclarationId, receiver: &CheckedType, wanted: &[GenericValue], open: &[DeclarationId]) -> Option<Substitution> {
        let header = self.types.impl_header(entry)?;
        let signature = GenericSignature::of(self.design, entry);
        let mut admits = |parameter: DeclarationId, value: &GenericValue| match value {
            GenericValue::Type(ty) => signature.parameters().iter().filter(|own| own.declaration == parameter).flat_map(|own| own.bounds.iter()).all(|bound| self.bound_holds(ty, bound)),
            _ => true,
        };
        let free: Vec<DeclarationId> = signature.parameters().iter().map(|parameter| parameter.declaration).chain(open.iter().copied()).collect();
        let mut matching = ArgumentMatch::new(self.design, free, &mut admits);
        matching.learn(&signature, &header.self_type, receiver);
        // every argument is compared before any is judged, and a constant still pending never chooses an `impl`
        let fits = matching.self_types(&header.self_type, receiver) && matching.arguments(&header.trait_arguments, wanted);
        (fits && matching.verdict().fits()).then(|| matching.found().clone())
    }

    /// The item `name` that runs for the trait item `item` in the `impl` `chosen`: the `impl`'s own, else the trait's default.
    fn item_of(&self, chosen: DeclarationId, item: DeclarationId, name: &str) -> Option<DeclarationId> {
        match self.impls.item(chosen, name) {
            Some(own) => Some(own),
            None if self.impls.has_default(item) => Some(item),
            None => None,
        }
    }

    /// Whether `ty` satisfies `bound` for choosing among the `impl`s of the design: a trait bound is met by an `impl` (blanket
    /// ones included) whose header fits the arguments the bound writes, by the one comparison (`T: P<u8>` is not met by
    /// `impl P<u16> for X`); a parameter of the item the bound is written in matches any argument. The checker has judged
    /// every other bound before the instance exists.
    fn bound_holds(&self, ty: &CheckedType, bound: &GenericBound) -> bool {
        let GenericBound::Trait { declaration, .. } = bound else { return true };
        match self.types.bound_values(bound) {
            Some(written) => !self.impls_that_fit(*declaration, ty, &written.values, &written.parameters).is_empty(),
            None => !self.impls_that_fit(*declaration, ty, &[], &[]).is_empty(),
        }
    }
}
