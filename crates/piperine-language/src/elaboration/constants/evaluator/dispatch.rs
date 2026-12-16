//! Static dispatch through a bound in the constant evaluator (§3.7.8, §3.1.4): `n.vth()` of a parameter `N: Mosfet` runs
//! the `impl` of the concrete type the instance being evaluated names, or the trait's own default body.

use super::{Bindings, ConstEval, ConstFault};
use super::control::FnValue;
use piperine_ir::TypeConstant;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, PomResolution};
use crate::refusal::forms::GenericsForm;
use crate::types::{GenericBound, GenericSignature, GenericValue, ImplTable, Substitution, CheckedType};

impl ConstEval<'_, '_> {
    /// The call `expr` of the trait function `item` with no `self` through the bound of its `Self`, `own` in the instance being
    /// evaluated (`T::default()`): the function of the `impl` for `own`, evaluated under the arguments `own` gives that `impl`,
    /// or the trait's own body with `Self` as `own`.
    pub(super) fn bound_function_call(&mut self, expr: BodyExpressionId, item: DeclarationId, own: CheckedType, args: &[BodyExpressionId], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let target = self.bound_implementation(expr, item, &own);
        // a type whose `Default` is derived or the core's writes no function: its default is the core's (H.8 rule 4)
        if self.design.language_items().item(item) == Some(crate::pom::LanguageItem::DefaultFunction) && target.is_none_or(|target| target == item) {
            return self.default_value(expr, &own);
        }
        let Some(target) = target else { return Err(ConstFault::refused(expr, GenericsForm::MethodCallThroughBoundThatNoImpl)) };
        let owner = self.design.declaration_data(target).parent;
        let substitution = match owner.map(|owner| &self.design.declaration_data(owner).kind) {
            Some(DeclarationKind::Trait(_)) => {
                let mut substitution = Substitution::new();
                if let Some(trait_decl) = owner {
                    substitution.bind(trait_decl, GenericValue::Type(own));
                }
                substitution
            }
            Some(DeclarationKind::Impl(_)) if owner.is_some_and(|owner| self.design.declaration_data(owner).generics_span.is_some()) => {
                let Some(arguments) = self.types.impl_arguments_of_self(target, &own) else { return Err(ConstFault::refused(expr, GenericsForm::MethodOfGenericImplWhoseParametersReceiver)) };
                let Some(owner) = owner else { return Err(ConstFault::refused(expr, GenericsForm::MethodCallThroughBoundThatNoImpl)) };
                Substitution::of(&GenericSignature::of(self.design, owner), &arguments)
            }
            _ => Substitution::new(),
        };
        let arguments = self.bound_arguments(expr, args, bindings)?;
        let outer = self.set_substitution(substitution);
        let result = self.apply_value(expr, FnValue::Named(target), arguments, bindings);
        self.set_substitution(outer);
        result
    }

    /// The item that runs for the call `expr` of the trait function `item` through a bound, on a receiver of type `receiver`:
    /// of the `impl`s of the trait that apply to the type, the first written with the arguments the bound names
    /// (`C: Convert<f64>` picks `impl Convert<f64> for Cell`, not `impl Convert<u8> for Cell`); the trait's own body
    /// when that `impl` leaves the function out and the trait gives one.
    pub(in crate::elaboration) fn bound_implementation(&mut self, expr: BodyExpressionId, item: DeclarationId, receiver: &CheckedType) -> Option<DeclarationId> {
        let wanted: Vec<CheckedType> = self.types.bound_arguments(expr).iter().map(|ty| self.substitution().apply(ty)).collect();
        let trait_decl = self.design.declaration_data(item).parent?;
        let name = self.design.declaration_data(item).name.as_ref()?.text.clone();
        let table = &self.impls;
        let entries: Vec<(DeclarationId, Vec<crate::pom::BodyTypeId>)> = table.implementing(receiver, trait_decl, &mut |ty, bound| Self::bound_holds(table, ty, bound)).into_iter().map(|entry| (entry.declaration, entry.trait_arguments.clone())).collect();
        let chosen = entries.into_iter().find(|(_, arguments)| {
            wanted.is_empty() || {
                let given: Option<Vec<CheckedType>> = arguments.iter().map(|argument| self.typed_written(*argument)).collect();
                given.is_some_and(|given| given == wanted)
            }
        })?;
        match self.impls.item(chosen.0, &name) {
            Some(own) => Some(own),
            None if self.impls.has_default(item) => Some(item),
            None => None,
        }
    }

    /// The `const` that `W::GIVEN` reads in an instance, `W` a type parameter bound by the trait that declares `GIVEN` (§3.7.1): the
    /// one the `impl` of the trait for the type the substitution gives `W` writes, or the trait's own value when that `impl` leaves
    /// it out. `None` when `expr` is no such path, or `W` has no type here.
    pub(in crate::elaboration) fn parameter_constant(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.design.expression_node(expr).kind else { return None };
        let [owner, member] = self.design.path_node(*path).segments.as_slice() else { return None };
        let (PomResolution::Declaration(parameter), PomResolution::Declaration(item)) = (owner.resolution, member.resolution) else { return None };
        let trait_decl = self.design.declaration_data(item).parent.filter(|parent| matches!(self.design.declaration_data(*parent).kind, DeclarationKind::Trait(_)))?;
        let GenericValue::Type(receiver) = self.substitution.get(parameter)? else { return None };
        let table = &self.impls;
        let entry = table.implementing(receiver, trait_decl, &mut |ty, bound| Self::bound_holds(table, ty, bound)).into_iter().next()?;
        let name = self.design.declaration_data(item).name.as_ref()?.text.as_str();
        match self.impls.item(entry.declaration, name) {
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
