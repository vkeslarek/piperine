//! A hand-written `impl Repr for T` (part I §2 rules 2 and 4, GN-05): the layout of a type whose
//! encoding is not the derived one, such as a one-hot or a Gray code. The `impl` gives a
//! `const WIDTH: u32`, an `encode` to `[bool; WIDTH]` and a `decode` back to `Option<Self>`; the
//! type then has `Repr` of `WIDTH` levels, so a carrier may hold it and `T::WIDTH` reads it.

use crate::pom::{DeclarationId, DeclarationKind, LanguageItem, BodyTypeId};

use super::TraitTyping;
use crate::types::{Length, CheckedType, Types};

impl TraitTyping<'_, '_> {
    /// The three items of `Repr` a hand-written `impl` defines (§2).
    const REPR_ITEMS: [LanguageItem; 3] = [LanguageItem::ReprWidth, LanguageItem::ReprEncode, LanguageItem::ReprDecode];

    /// The number of levels of `ty` when its `Repr` is written by hand: the folded `WIDTH` of its
    /// `impl Repr`. `None` for a type with no such `impl`, or a `WIDTH` the folder cannot read.
    pub(super) fn hand_written_levels(&mut self, ty: &CheckedType) -> Option<u32> {
        let entry = self.state.traits.hand_written_repr(ty)?.clone();
        let width = self.state.traits.library_item(entry.declaration, LanguageItem::ReprWidth)?;
        let DeclarationKind::Const(data) = &self.state.design.declaration_data(width).kind else { return None };
        let value = data.value?;
        let values = self.impl_widths(entry.declaration, ty)?;
        u32::try_from(crate::types::value::lengths::IntegerFolder::with_values(self.state.design, values).fold(value, u8::MAX)?).ok()
    }

    /// What the parameters of the `impl` `owner` take for the type `ty` it is written for: the level count of each
    /// type argument (`impl<T: Repr> Repr for Pair<T>` meeting `Pair<u8>` gives `T` 8, what `T::WIDTH` reads) and the
    /// value of each const argument. Empty for an `impl` with no parameters; `None` when a parameter stays open or
    /// its argument has no `Repr`.
    fn impl_widths(&mut self, owner: DeclarationId, ty: &CheckedType) -> Option<std::collections::BTreeMap<DeclarationId, u128>> {
        let mut values = std::collections::BTreeMap::new();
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
                    let levels = self.repr_levels(&argument.clone())?;
                    values.insert(parameter.declaration, u128::from(levels));
                }
                crate::types::GenericValue::Const(crate::types::ConstTerm::Value(count)) => {
                    values.insert(parameter.declaration, u128::try_from(*count).ok()?);
                }
                _ => return None,
            }
        }
        Some(values)
    }

    /// Puts the `impl Repr` of `ty`, with its `WIDTH`, `encode` and `decode`, on the worklist: a carrier of the type
    /// commits by `encode` and reads by `decode` (§2 rule 4), so the elaborator lowers both, and a type the run
    /// never carries leaves them unreached. A type with a derived layout has none.
    pub(in crate::types) fn reach_hand_written_repr(&mut self, ty: &CheckedType) {
        let Some(owner) = self.state.traits.hand_written_repr(ty).map(|entry| entry.declaration) else { return };
        self.reach(owner);
        let items: Vec<DeclarationId> = Self::REPR_ITEMS.iter().filter_map(|item| self.state.traits.library_item(owner, *item)).collect();
        for item in items {
            self.reach(item);
        }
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
        let expected = [(LanguageItem::ReprEncode, CheckedType::Fn(vec![own.clone()], Box::new(levels.clone()))), (LanguageItem::ReprDecode, CheckedType::Fn(vec![levels], Box::new(CheckedType::Option(Box::new(own.clone())))))];
        for (wanted_item, wanted) in expected {
            let Some(item) = self.state.traits.library_item(decl, wanted_item) else { continue };
            let name = self.state.design.declaration_data(item).name.as_ref().map_or_else(String::new, |name| name.text.clone());
            let Some((params, ret)) = self.expressions().declared_signature(item) else { continue };
            let found = CheckedType::Fn(params, Box::new(ret));
            if !found.fits(&wanted) {
                let (item_file, item_span) = (self.state.design.declaration_data(item).file, self.state.design.declaration_data(item).span);
                self.checker.coded(item_file, "E0187", item_span, format!("{head}: `{name}` has the type `{}`, §2 gives it `{}`", found.name(self.checker.state.design), wanted.name(self.checker.state.design)), "a signature §2 does not give");
            }
        }
    }
}

impl Types<'_> {
    /// The number of levels of `ty`'s derived `Repr` (§2 rules 2 to 6): the scalars, a tuple, an array and an `Option` from
    /// their parts, a struct its fields end to end, an enum its tag then its widest payload. `None` for a type with no
    /// `Repr` among the types the check reached, and for one whose layout is written by hand (the elaborator reads that
    /// width from the `impl`).
    pub fn repr_levels(&self, ty: &CheckedType) -> Option<u32> {
        let sum = |parts: &[CheckedType]| parts.iter().try_fold(0u32, |total, part| total.checked_add(self.repr_levels(part)?));
        match ty {
            CheckedType::Tuple(items) => sum(items),
            CheckedType::Array(element, Length::Fixed(length)) => u32::try_from(*length).ok()?.checked_mul(self.repr_levels(element)?),
            CheckedType::Option(inner) => self.repr_levels(inner)?.checked_add(1),
            CheckedType::Struct(nominal) => sum(&self.instance_fields(nominal.declaration, nominal).into_iter().map(|field| field.value_type).collect::<Vec<_>>()),
            CheckedType::Enum(nominal) => {
                let tag = self.enum_tag(nominal.declaration)?.tag_levels;
                let variants = self.design.declaration_data(nominal.declaration).children.iter().copied().filter(|child| matches!(self.design.declaration_data(*child).kind, DeclarationKind::Variant(_)));
                let widest = variants.map(|variant| sum(&self.instance_fields(variant, nominal).into_iter().map(|field| field.value_type).collect::<Vec<_>>())).try_fold(0u32, |widest, payload| Some(widest.max(payload?)))?;
                tag.checked_add(widest)
            }
            other => other.levels(self.design),
        }
    }
}
