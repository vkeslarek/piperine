//! Static dispatch through a bound in the constant evaluator (§3.7.8, §3.1.4): `n.vth()` of a parameter `N: Mosfet` runs
//! the `impl` of the concrete type the instance being evaluated names, or the trait's own default body.

use super::ConstEval;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, PomResolution};
use crate::types::{ArgumentMatch, Callee, GenericBound, GenericSignature, GenericValue, ImplTable, Substitution, CheckedType};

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
    /// the trait as a call through the bound chooses it, or the trait's own value when that `impl` leaves it out. `None` when
    /// `expr` is no such path, or `W` has no type here.
    pub(in crate::elaboration) fn parameter_constant(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.design.expression_node(expr).kind else { return None };
        let [owner, member] = self.design.path_node(*path).segments.as_slice() else { return None };
        let (PomResolution::Declaration(parameter), PomResolution::Declaration(item)) = (owner.resolution, member.resolution) else { return None };
        let trait_decl = self.design.declaration_data(item).parent.filter(|parent| matches!(self.design.declaration_data(*parent).kind, DeclarationKind::Trait(_)))?;
        let GenericValue::Type(receiver) = self.substitution.get(parameter)? else { return None };
        let wanted = self.types.parameter_bound(parameter, trait_decl).to_vec();
        let (chosen, _) = self.chosen_impl(trait_decl, receiver, &wanted)?;
        let name = self.design.declaration_data(item).name.as_ref()?.text.clone();
        self.item_of(chosen, item, &name)
    }

    /// Of the `impl`s of the trait `trait_decl` that apply to `receiver`, the first whose header fits the arguments `wanted` (read
    /// under the instance's substitution, constants folded), with what the comparison bound its parameters to; the first that
    /// applies when none are wanted.
    fn chosen_impl(&self, trait_decl: DeclarationId, receiver: &CheckedType, wanted: &[GenericValue]) -> Option<(DeclarationId, Substitution)> {
        let wanted: Vec<GenericValue> = wanted.iter().map(|value| self.substitution.folded_value(self.design, value)).collect();
        let table = &self.impls;
        let entries: Vec<DeclarationId> = table.implementing(receiver, trait_decl, &mut |ty, bound| Self::bound_holds(table, ty, bound)).into_iter().map(|entry| entry.declaration).collect();
        entries.into_iter().find_map(|entry| match self.types.impl_header(entry) {
            Some(_) => self.header_fits(entry, receiver, &wanted).map(|found| (entry, found)),
            None => wanted.is_empty().then(|| (entry, Substitution::new())),
        })
    }

    /// What the `impl` `entry` binds its parameters to when its self type fits `receiver` and it gives it the trait arguments
    /// `wanted`: its own parameters free, those its self type fixes bound first to what `receiver` gives them, each admitting what its bounds admit. `None`
    /// when the arguments do not fit, or the check read no header for it.
    fn header_fits(&self, entry: DeclarationId, receiver: &CheckedType, wanted: &[GenericValue]) -> Option<Substitution> {
        let header = self.types.impl_header(entry)?;
        let signature = GenericSignature::of(self.design, entry);
        let table = &self.impls;
        let mut admits = |parameter: DeclarationId, value: &GenericValue| match value {
            GenericValue::Type(ty) => signature.parameters().iter().filter(|own| own.declaration == parameter).flat_map(|own| own.bounds.iter()).all(|bound| Self::bound_holds(table, ty, bound)),
            _ => true,
        };
        let free: Vec<DeclarationId> = signature.parameters().iter().map(|parameter| parameter.declaration).collect();
        let mut matching = ArgumentMatch::new(self.design, free, &mut admits);
        matching.learn(&signature, &header.self_type, receiver);
        if !matching.self_types(&header.self_type, receiver) {
            return None;
        }
        matching.arguments(&header.trait_arguments, wanted).then(|| matching.found().clone())
    }

    /// The item `name` that runs for the trait item `item` in the `impl` `chosen`: the `impl`'s own, else the trait's default.
    fn item_of(&self, chosen: DeclarationId, item: DeclarationId, name: &str) -> Option<DeclarationId> {
        match self.impls.item(chosen, name) {
            Some(own) => Some(own),
            None if self.impls.has_default(item) => Some(item),
            None => None,
        }
    }

    /// Whether `ty` satisfies `bound` for choosing among the `impl`s of the design: a trait bound is met by an `impl`
    /// (blanket ones included); the checker has judged every other bound before the instance exists.
    fn bound_holds(table: &ImplTable<'_>, ty: &CheckedType, bound: &GenericBound) -> bool {
        match bound {
            GenericBound::Trait { declaration: decl, .. } => table.implements(ty, *decl, &mut |candidate, inner| Self::bound_holds(table, candidate, inner)),
            _ => true,
        }
    }
}
