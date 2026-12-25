//! The traits of Appendix H.8 and the types that implement them (docs/spec Part I, H.8 rules 2 to 7).
//!
//! A struct or an enum implements a trait exactly when it derives it, and a derive holds only when
//! every field implements the trait (rule 6) and the traits it requires are derived too (`Eq` and
//! `PartialOrd` need `PartialEq`, `Ord` needs both). The primitive types implement them by the impls `std` writes (rule 7).
//! `Default` is never derived on an enum (rule 4). `Clone` and `Copy` are not traits: a value is
//! copied where it is used (§1.4.6). A derive is an `impl` of its trait (rule 6), an entry of the table of `impl_table.rs`: what holds
//! here is that its parts have the trait.

use crate::msl::Span;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, FileId, LanguageItem, PomResolution};

use crate::types::value::aggregate::FieldType;
use super::TraitTyping;
use crate::types::generics::bounds::BoundCheck;
use crate::types::{Nominal, CheckedType};

impl TraitTyping<'_, '_> {
    /// The first part of `ty` that lacks the trait `trait_declaration`, its name and its type: an item of a tuple or an array
    /// (P1.12; `()` has none), a field of a struct or an enum read at the arguments of `ty` (`Wrap<f64>` with a field `G<T>` reads
    /// `G<f64>`; a variant's field is named `Variant.field`). `None` when every part has it. A part that reaches the type being
    /// judged again holds by that derive (H.8 rule 6).
    pub(in crate::types) fn part_without(&mut self, ty: &CheckedType, trait_declaration: DeclarationId) -> Option<(String, CheckedType)> {
        let parts = match ty {
            CheckedType::Array(element, _) => vec![("0".to_string(), (**element).clone())],
            CheckedType::Tuple(items) => items.iter().enumerate().map(|(index, item)| (index.to_string(), item.clone())).collect(),
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => {
                let key = (nominal.declaration, trait_declaration);
                if self.state.generics.derives_judged.contains(&key) {
                    return None;
                }
                self.state.generics.derives_judged.push(key);
                let missing = self.parts_of(nominal).into_iter().find(|(_, part)| !self.has_trait(part, trait_declaration));
                self.state.generics.derives_judged.retain(|judged| *judged != key);
                return missing;
            }
            _ => Vec::new(),
        };
        parts.into_iter().find(|(_, part)| !self.has_trait(part, trait_declaration))
    }

    /// Whether `ty` has the trait `trait_declaration` as a bound that writes the trait alone asks it.
    fn has_trait(&mut self, ty: &CheckedType, trait_declaration: DeclarationId) -> bool {
        BoundCheck::new(self).implements_trait(ty, trait_declaration, Vec::new())
    }

    /// The parts of the instance `nominal`, each named and read at its arguments: a struct's fields, an enum's variants' fields.
    fn parts_of(&mut self, nominal: &Nominal) -> Vec<(String, CheckedType)> {
        let substitution = self.generics().nominal_substitution(nominal);
        let owners: Vec<(Option<String>, DeclarationId)> = match self.state.design.declaration_data(nominal.declaration).kind {
            DeclarationKind::Enum(_) => self.expressions().variants_of(nominal.declaration).into_iter().map(|variant| (self.state.design.declaration_data(variant).name.as_ref().map(|name| name.text.clone()), variant)).collect(),
            _ => vec![(None, nominal.declaration)],
        };
        let mut parts = Vec::new();
        for (variant, owner) in owners {
            for (index, field) in self.expressions().fields_of(owner).unwrap_or_default().into_iter().enumerate() {
                // a positional field is named by its index (`Some.0`)
                let own = field.name.clone().unwrap_or_else(|| index.to_string());
                let name = variant.as_ref().map_or_else(|| own.clone(), |variant| format!("{variant}.{own}"));
                parts.push((name, self.generics().substitute(&substitution, &field.value_type)));
            }
        }
        parts
    }

    /// Judges every derive of the struct or enum `decl` whose fields are `fields` (H.8 rules 4 and
    /// 6): a required trait left out, a field without the trait and `Default` on an enum are
    /// `E0187` naming the trait, as a written `impl` that does not hold is (§3.7.3), and a field without
    /// `Default` names the field and its type. `false` when one is refused.
    pub(in crate::types) fn judge_derives(&mut self, decl: DeclarationId, file: FileId, span: Span, fields: &[FieldType]) -> bool {
        let is_enum = matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Enum(_));
        let name = if is_enum { CheckedType::enumeration(decl) } else { CheckedType::structure(decl) }.name(self.state.design);
        let mut clean = true;
        // `Repr` has its own rule (`judge_repr`)
        for which in LanguageItem::DERIVABLE_TRAITS.into_iter().filter(|item| *item != LanguageItem::Repr && self.state.result.derives(decl, *item)).collect::<Vec<_>>() {
            let Some(trait_declaration) = self.state.design.language_items().declaration(which) else { continue };
            let trait_name = self.generics().library_trait_name(which);
            if is_enum && which == LanguageItem::Default {
                self.derive_refused(file, span, format!("`#[derive(Default)]` on {name}: an enum does not derive `Default` (H.8 rule 4)"));
                clean = false;
            }
            let required: Vec<LanguageItem> = self.state.traits.supertraits(trait_declaration).into_iter().filter_map(|required| self.state.design.language_items().item(required)).collect();
            if let Some(missing) = required.into_iter().find(|needed| !self.state.result.derives(decl, *needed)) {
                let missing = self.generics().library_trait_name(missing);
                self.derive_refused(file, span, format!("`#[derive({trait_name})]` on {name} needs `#[derive({missing})]` too (H.8 rules 2 and 3)"));
                clean = false;
            }
            if let Some(field) = fields.iter().find(|field| !field.value_type.has_param() && !self.has_trait(&field.value_type, trait_declaration)) {
                let type_name = field.value_type.name(self.state.design);
                if which == LanguageItem::PartialEq && !self.state.traits.library_functions(LanguageItem::EqualFunction, &field.value_type).is_empty() {
                    let field_name = field.name.as_deref().unwrap_or("a positional field");
                    let message = format!("`#[derive(PartialEq)]` on {name}: the field `{field_name}` of type `{type_name}` compares with an `impl PartialEq` whose result is not a `bool`, so the derived `==` has no `bool` to give (H.10, §22.1.2 rule 5)");
                    self.coded(file, "E0187", span, message, "a field whose `==` is not a `bool`");
                } else if which == LanguageItem::Default {
                    let field_name = field.name.as_deref().unwrap_or("a positional field");
                    let message = format!("`#[derive(Default)]` on {name}: the field `{field_name}` of type `{type_name}` does not implement `Default` (H.8 rule 4)");
                    self.coded(file, "E0187", span, message, "a field without a default");
                } else {
                    self.derive_refused(file, span, format!("`#[derive({trait_name})]` on {name}: a field of type `{type_name}` does not implement `{trait_name}` (H.8 rule 6)"));
                }
                clean = false;
            }
        }
        clean
    }

    /// Brings every written `impl PartialEq` that a derived `==` over `ty` compares a part by into the check: the `eq` of a part that
    /// writes one, found through the fields of a struct, of every variant of an enum, the items of a tuple and the element of an
    /// array (H.8 rule 2: each part through its own impl), and every `impl PartialEq` for a type parameter.
    pub(in crate::types) fn reach_part_equal_functions(&mut self, ty: &CheckedType) {
        match ty {
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => {
                let table = std::rc::Rc::clone(&self.state.traits);
                // every impl the type's head has (one per float width of an open field): the elaborator runs the one its type settled to
                let written = table.library_functions(LanguageItem::EqualFunction, ty);
                let is_written = !written.is_empty();
                written.into_iter().for_each(|function| self.reach(function));
                // an `impl` with another `Rhs` (`impl PartialEq<u8> for S`) stands beside the derive, which compares the parts
                if is_written && !self.expressions().derives(nominal.declaration, LanguageItem::PartialEq) {
                    return;
                }
                let design = self.state.design;
                let owners: Vec<DeclarationId> = if matches!(ty, CheckedType::Struct(_)) { vec![nominal.declaration] } else { design.declaration_data(nominal.declaration).children.iter().copied().filter(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::Variant(_))).collect() };
                let parts: Vec<CheckedType> = owners.into_iter().flat_map(|owner| self.state.result.instance_fields(owner, nominal)).map(|field| field.value_type).collect();
                parts.iter().for_each(|part| self.reach_part_equal_functions(part));
            }
            CheckedType::Tuple(items) => items.iter().for_each(|item| self.reach_part_equal_functions(item)),
            CheckedType::Array(element, _) => self.reach_part_equal_functions(element),
            // a type parameter compares by the `PartialEq` its bound gives, which the instance dispatches to the `impl` of its type: every
            // `impl` of `eq` may be the one an instance picks, as for `==` through a bound
            CheckedType::Param(_) => {
                let Some(equal) = self.state.design.language_items().declaration(LanguageItem::EqualFunction) else { return };
                let implementations = self.state.traits.implementations_of(equal);
                implementations.into_iter().for_each(|item| self.reach(item));
            }
            _ => {}
        }
    }

    /// A derive that does not hold: `E0187`, as a written `impl` of the trait for the type gives (§3.7.3, H.8 rule 6).
    fn derive_refused(&mut self, file: FileId, span: Span, message: String) {
        self.coded(file, "E0187", span, message, "a derive that does not hold");
    }

    /// `==` or `!=` on a value of `ty` needs `PartialEq`; an ordering operator needs `PartialOrd`
    /// (§1.3.10). Reports `E0180` naming the trait when `ty` lacks it.
    pub(in crate::types) fn require_trait(&mut self, file: FileId, span: Span, ty: &CheckedType, which: LanguageItem) {
        if BoundCheck::new(self).has(ty, which) {
            return;
        }
        let (found, wanted) = (ty.source_name(self.state.design), self.generics().library_trait_name(which));
        if let CheckedType::Param(_) = ty {
            let message = format!("mismatched types: `{found}` has no `{wanted}`: the bounds of `{found}` do not give it (§3 rule 9), add `{found}: {wanted}`");
            self.coded(file, "E0180", span, message, "an operation no bound gives");
        } else if which == LanguageItem::Default {
            // a derive that holds but for a part names the part, read at the instance (`G<u8>` of `Wrap<u8>`)
            let part = match ty {
                CheckedType::Struct(nominal) | CheckedType::Enum(nominal) if self.state.result.derives(nominal.declaration, which) => self.state.design.language_items().declaration(which).and_then(|declared| self.part_without(ty, declared)),
                _ => None,
            };
            let message = match part {
                Some((name, part)) => format!("`{found}` does not implement `Default`: its field `{name}` has the type `{}`, which does not implement `Default` (H.8 rule 4)", part.source_name(self.state.design)),
                None => format!("`{found}` does not implement `Default`: `{found}::default()` has no value (H.8 rule 4)"),
            };
            self.coded(file, "E0187", span, message, "a type without a default");
        } else {
            self.mismatch_text(file, span, &format!("a type that derives `{wanted}`"), &found);
        }
    }

    /// `T::default()` (H.8 rule 4): the call has no argument and `T` must implement `Default`; the
    /// call's type is `T`, recorded for the elaborator. Of a type parameter, it is a call of `Default::default` through the
    /// type, looked up as every trait function with no `self` is (`associated_items.rs`). `None` when `callee` is not such a path.
    pub(in crate::types) fn default_call(&mut self, expr: BodyExpressionId, callee: BodyExpressionId, args: &[crate::pom::BodyArgument]) -> Option<Option<CheckedType>> {
        let argument_count = args.len();
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return None };
        let segments = self.state.design.path_node(*path).segments.clone();
        let [owner, member] = segments.as_slice() else { return None };
        if !self.state.design.is_library_name(&member.name.text, crate::pom::LanguageItem::DefaultFunction) || !matches!(member.resolution, PomResolution::Deferred(_)) {
            return None;
        }
        let span = self.state.design.expression_node(expr).span;
        let file = self.file_of_expression(expr);
        let owner_type = self.default_owner_type(expr, owner, file, span);
        let Some(ty) = owner_type else { return Some(None) };
        // `T::default()` of a type parameter: a call through its bound, of the impl its type has in each instance (§3.8.6)
        if matches!(ty, CheckedType::Param(_))
            && let Some(function) = self.state.design.language_items().declaration(LanguageItem::DefaultFunction)
            && argument_count == 0
        {
            return Some(self.expressions().function_call(expr, callee, function, args));
        }
        if argument_count != 0 {
            self.report(file, crate::msl::Diagnostic::new("E0141", format!("`default` takes no argument, found {argument_count}"), span, "no argument expected"));
            return Some(None);
        }
        self.require_trait(file, span, &ty, LanguageItem::Default);
        self.expressions().record_default_read(callee, &ty);
        Some(Some(ty))
    }

    /// The type the owner `owner` of `S::default()` names: a generic struct or enum with the arguments written on it (`G::<Q>`), or, when it
    /// writes none, with those the position expects of the call (`let h: G<D2> = G::default()`); any other owner as `path_owner_type` reads it.
    fn default_owner_type(&mut self, call: BodyExpressionId, owner: &crate::pom::PathSegment, file: FileId, span: Span) -> Option<CheckedType> {
        let design = self.state.design;
        let PomResolution::Declaration(declared) = owner.resolution else { return self.carriers().path_owner_type(file, span, owner.resolution) };
        let generic = matches!(design.declaration_data(declared).kind, DeclarationKind::Struct(_) | DeclarationKind::Enum(_)) && design.declaration_data(declared).generics_span.is_some();
        if !generic {
            return self.carriers().path_owner_type(file, span, owner.resolution);
        }
        if owner.arguments.is_some() {
            return self.generics().owner_nominal(owner, declared, file, span);
        }
        let expected = self.state.values.take_expected_call_type(call);
        match expected {
            Some(found @ (CheckedType::Struct(_) | CheckedType::Enum(_))) if matches!(&found, CheckedType::Struct(n) | CheckedType::Enum(n) if n.declaration == declared) => {
                self.state.values.restore_expected_call_type(call, found.clone());
                Some(found)
            }
            other => {
                if let Some(other) = other {
                    self.state.values.restore_expected_call_type(call, other);
                }
                self.carriers().path_owner_type(file, span, owner.resolution)
            }
        }
    }
}

impl TraitTyping<'_, '_> {
    /// The number of levels of `ty`'s `Repr` (§2 table): the built-in layouts, a tuple and an array
    /// over parts that have one, a struct or an enum that derives `Repr`. `None` for a
    /// type without `Repr`.
    pub(in crate::types) fn repr_levels(&mut self, ty: &CheckedType) -> Option<u32> {
        // a float literal's width nothing fixed has its default (§1.4.2): the layout needs a width
        let ty = &self.state.literals.defaulted(ty);
        if let Some(structural) = self.structural_repr_levels(ty) {
            return structural;
        }
        match ty {
            CheckedType::Bool | CheckedType::F64 | CheckedType::F32 | CheckedType::F16 | CheckedType::F128 | CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) => ty.levels(),
            CheckedType::Struct(_) | CheckedType::Enum(_) if self.hand_written_levels(ty).is_some() => self.hand_written_levels(ty),
            CheckedType::Struct(nominal) if self.expressions().derives(nominal.declaration, LanguageItem::Repr) => {
                let substitution = self.generics().nominal_substitution(nominal);
                let fields: Vec<CheckedType> = self.expressions().fields_of(nominal.declaration)?.into_iter().map(|f| self.generics().substitute(&substitution, &f.value_type)).collect();
                self.repr_sum(&fields)
            }
            CheckedType::Enum(nominal) => self.enum_levels(nominal),
            _ => None,
        }
    }

    /// The levels of `parts` laid end to end (§2 rule 2); `None` when one has no `Repr`.
    pub(super) fn repr_sum(&mut self, parts: &[CheckedType]) -> Option<u32> {
        parts.iter().try_fold(0u32, |total, part| total.checked_add(self.repr_levels(part)?))
    }

    /// The levels of a derived enum: the tag, then the widest payload (§2 rules 2, 5 and 6).
    fn enum_levels(&mut self, nominal: &Nominal) -> Option<u32> {
        let decl = nominal.declaration;
        if !self.expressions().derives(decl, LanguageItem::Repr) {
            return None;
        }
        let substitution = self.generics().nominal_substitution(nominal);
        let variants = self.expressions().variants_of(decl);
        // the tag the enum's declaration settles (§2 rules 2 and 5): its discriminants, or `#[repr(uN)]`, size it
        let tag = self.expressions().settled_tag_levels(decl)?;
        let mut widest = 0u32;
        for variant in variants {
            let fields: Vec<CheckedType> = self.expressions().fields_of(variant)?.into_iter().map(|f| self.generics().substitute(&substitution, &f.value_type)).collect();
            widest = widest.max(self.repr_sum(&fields)?);
        }
        tag.checked_add(widest)
    }

    /// `#[derive(Repr)]` on `decl` whose fields are `fields` requires every field to have a `Repr`
    /// (§2 rule 3): a field without one is `E0110` naming it. `false` when one is refused.
    pub(in crate::types) fn judge_repr(&mut self, decl: DeclarationId, file: FileId, fields: &[FieldType]) -> bool {
        if !self.expressions().derives(decl, LanguageItem::Repr) {
            return true;
        }
        let mut clean = true;
        for (position, field) in fields.iter().enumerate() {
            // a field of a type parameter has a `Repr` where the instance has: each use checks its arguments
            if field.value_type.has_param() || self.repr_levels(&field.value_type).is_some() {
                continue;
            }
            let span = self.state.design.declaration_data(field.declaration).span;
            let name = field.name.clone().unwrap_or_else(|| position.to_string());
            let ty = field.value_type.name(self.state.design);
            self.coded(file, "E0110", span, format!("the field `{name}` has type `{ty}`, which has no `Repr`: `#[derive(Repr)]` needs a field that does (§2 rule 3)"), "a field without `Repr`");
            clean = false;
        }
        clean
    }
}
