//! A hand-written `impl Repr for T` (part I §2 rules 2 and 4): the layout of a type whose
//! encoding is not the derived one, such as a one-hot or a Gray code. The `impl` gives a
//! `const WIDTH: u32`, an `encode` to `[bool; WIDTH]` and a `decode` back to `Option<Self>`; the
//! type then has `Repr` of `WIDTH` levels, so a carrier may hold it and `T::WIDTH` reads it.

use crate::pom::{DeclarationId, DeclarationKind, LanguageItem, BodyTypeId};

use super::TraitTyping;
use crate::types::generics::bounds::BoundCheck;
use crate::types::{Capture, CheckedType, FoldValues};

impl TraitTyping<'_, '_> {
    /// The three items of `Repr` a hand-written `impl` defines (§2).
    const REPR_ITEMS: [LanguageItem; 3] = [LanguageItem::ReprWidth, LanguageItem::ReprEncode, LanguageItem::ReprDecode];

    /// Whether `ty` implements `Repr` (§2): what a carrier holds and the bound `Repr` asks. A type that reads a parameter has it by the
    /// `impl`s and the bounds alone; one that reads none has a number of levels too.
    pub(in crate::types) fn has_repr(&mut self, ty: &CheckedType) -> bool {
        // a float literal's width nothing fixed has its default (§1.4.2): the layout needs a width
        let ty = &self.state.literals.defaulted(ty);
        self.is_given_repr(ty) && (ty.has_param() || self.repr_levels(ty).is_some())
    }

    /// Whether an `impl`, a derive or a bound gives `ty` its `Repr`: a tuple and an array have it when each part does (§2 rule 1), a derive
    /// when each field does (rule 3), read at the arguments of `ty`, any other type by an `impl` whose own bounds hold, a parameter by its.
    fn is_given_repr(&mut self, ty: &CheckedType) -> bool {
        match ty {
            CheckedType::Unit => true,
            CheckedType::Array(element, _) => self.is_given_repr(element),
            CheckedType::Tuple(items) => items.iter().all(|item| self.is_given_repr(item)),
            CheckedType::Param(param) => BoundCheck::new(self).parameter_has(*param, LanguageItem::Repr),
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) if self.expressions().derives(nominal.declaration, LanguageItem::Repr) => {
                // the tag of an enum is settled by its declaration, whatever its arguments are
                let settled = matches!(ty, CheckedType::Struct(_)) || self.expressions().settled_tag_levels(nominal.declaration).is_some();
                settled && self.parts_of(nominal).iter().all(|(_, part)| self.is_given_repr(part))
            }
            other => BoundCheck::new(self).has_fitting_impl(LanguageItem::Repr, other),
        }
    }

    /// The number of levels of `ty` when its `Repr` is written by hand: the folded `WIDTH` of its
    /// `impl Repr`. `None` for a type with no such `impl`, or a `WIDTH` that has no value.
    pub(super) fn hand_written_levels(&mut self, ty: &CheckedType) -> Option<u32> {
        let entry = self.state.traits.hand_written_repr(ty)?.clone();
        let width = self.state.traits.library_item(entry.declaration, LanguageItem::ReprWidth)?;
        let DeclarationKind::Const(data) = &self.state.design.declaration_data(width).kind else { return None };
        let value = data.value?;
        let file = self.state.design.declaration_data(width).file;
        let values = self.impl_widths(entry.declaration, ty)?;
        // the header says what a type gives the `impl`'s parameters wherever the count is read again (`Types::repr_levels`)
        BoundCheck::new(self).record_impl_header(entry.declaration);
        // the initializer is typed with what it calls before it is evaluated
        self.expressions().type_deferred(file, value);
        u32::try_from(self.state.result.fold_with(value, values)?).ok()
    }

    /// What the parameters of the `impl` `owner` take for the type `ty` it is written for: the level count of each
    /// type argument (`impl<T: Repr> Repr for Pair<T>` meeting `Pair<u8>` gives `T` 8, what `T::WIDTH` reads) and the
    /// value of each const argument. Empty for an `impl` with no parameters; `None` when a parameter stays open or
    /// its argument has no `Repr`.
    fn impl_widths(&mut self, owner: DeclarationId, ty: &CheckedType) -> Option<FoldValues> {
        let mut values = FoldValues::default();
        if self.state.design.declaration_data(owner).generics_span.is_none() {
            return Some(values);
        }
        let DeclarationKind::Impl(data) = &self.state.design.declaration_data(owner).kind else { return None };
        let self_ty = data.self_value_type;
        let declared = self.expressions().lower_type_quietly(self_ty)?;
        let signature = crate::types::GenericSignature::of(self.state.design, owner);
        let mut inference = crate::types::generics::inference::Inference::new(&signature);
        inference.unify(&declared, ty);
        for parameter in signature.parameters() {
            match inference.found().get(parameter.declaration)? {
                crate::types::GenericValue::Type(argument) => {
                    let argument = argument.clone();
                    let levels = self.repr_levels(&argument)?;
                    values.bind_type(parameter.declaration, argument, Some(levels));
                }
                crate::types::GenericValue::Const(crate::types::ConstTerm::Value(count)) => {
                    values.bind_number(parameter.declaration, u128::try_from(*count).ok()?);
                }
                _ => return None,
            }
        }
        Some(values)
    }

    /// Puts the `impl Repr` of every type the check used so far whose layout is written by hand, with its `WIDTH`, `encode` and
    /// `decode`, on the worklist, and says whether one was not there yet. The type's entry in the IR names both functions
    /// whether or not a carrier holds the type (a param, a part of a carried value and a call of `encode` read them too), so the
    /// elaborator lowers both for each type of [`Types::aggregate_types`](crate::types::Types::aggregate_types).
    pub(in crate::types) fn reach_hand_written_reprs(&mut self) -> bool {
        let used = self.state.result.aggregate_types();
        let written = |entry: &&crate::types::ImplEntry| entry.language_trait == Some(LanguageItem::Repr) && !entry.derived && !self.state.design.is_declared_in_std(entry.declaration);
        let of_used = |entry: &&crate::types::ImplEntry| matches!(entry.target, crate::types::ImplTarget::Declared(target) if used.binary_search(&target).is_ok());
        let owners: Vec<DeclarationId> = self.state.traits.impls().iter().filter(written).filter(of_used).map(|entry| entry.declaration).collect();
        let before = self.state.result.reached.len();
        for owner in owners {
            self.reach(owner);
            let items: Vec<DeclarationId> = Self::REPR_ITEMS.iter().filter_map(|item| self.state.traits.library_item(owner, *item)).collect();
            for item in items {
                self.reach(item);
            }
        }
        self.state.result.reached.len() > before
    }

    /// Holds the `impl Repr for T` `decl` to §2: it defines `WIDTH`, `encode` and `decode` and no other
    /// item, `WIDTH` is a `u32`, `encode` takes `Self` and returns `[bool; WIDTH]`, `decode` takes
    /// `[bool; WIDTH]` and returns `Option<Self>`. Each is `E0187` naming `Repr` and the type.
    pub(super) fn repr_impl_rules(&mut self, decl: DeclarationId, self_ty: BodyTypeId) {
        let (file, span) = (self.state.design.declaration_data(decl).file, self.state.design.declaration_data(decl).span);
        let Some(own) = self.expressions().lower_type(self_ty) else { return };
        let head = format!("`impl Repr for {}`", own.source_name(self.state.design));
        let repr = self.state.design.language_items().declaration(LanguageItem::Repr);
        for item in Self::REPR_ITEMS {
            if self.state.traits.library_item(decl, item).is_none() {
                let name = self.state.design.language_items().declaration(item).and_then(|declaration| self.state.design.declaration_data(declaration).name.as_ref()).map_or_else(String::new, |name| name.text.clone());
                self.coded(file, "E0187", span, format!("{head} leaves out `{name}`, which §2 requires"), "an item of `Repr` left out");
            }
        }
        let children = self.state.design.declaration_data(decl).children.clone();
        for child in children {
            let item = self.state.design.declaration_data(child);
            let (item_file, item_span, name) = (item.file, item.span, item.name.as_ref().map_or_else(String::new, |n| n.text.clone()));
            if !matches!(item.kind, DeclarationKind::Fn(_) | DeclarationKind::Const(_)) {
                continue;
            }
            if repr.and_then(|repr| self.state.traits.item(repr, &name)).is_none() {
                self.coded(item_file, "E0187", item_span, format!("{head} defines `{name}`, which `Repr` does not have (§2)"), "an item `Repr` lacks");
            }
        }
        let Some(width) = self.hand_written_levels(&own) else { return };
        let levels = CheckedType::array(CheckedType::Bool, u64::from(width));
        let Some(decoded) = CheckedType::optional(self.state.design, own.clone()) else { return };
        let expected = [(LanguageItem::ReprEncode, CheckedType::Fn(vec![own.clone()], Box::new(levels.clone()), Capture::nothing())), (LanguageItem::ReprDecode, CheckedType::Fn(vec![levels], Box::new(decoded), Capture::nothing()))];
        for (wanted_item, wanted) in expected {
            let Some(item) = self.state.traits.library_item(decl, wanted_item) else { continue };
            let name = self.state.design.declaration_data(item).name.as_ref().map_or_else(String::new, |name| name.text.clone());
            let Some((params, ret)) = self.expressions().declared_signature(item) else { continue };
            let found = CheckedType::Fn(params, Box::new(ret), Capture::nothing());
            if !found.fits(&wanted) {
                let (item_file, item_span) = (self.state.design.declaration_data(item).file, self.state.design.declaration_data(item).span);
                self.checker.coded(item_file, "E0187", item_span, format!("{head}: `{name}` has the type `{}`, §2 gives it `{}`", found.name(self.checker.state.design), wanted.name(self.checker.state.design)), "a signature §2 does not give");
            }
        }
    }
}
