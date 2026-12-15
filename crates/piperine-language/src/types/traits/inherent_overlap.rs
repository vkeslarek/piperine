//! Inherent `impl`s whose headers overlap (part I §3.7.6): two of them that declare one function name are `E0162` at the
//! second, because a call `x.f(..)` of a type both are written for would have two candidates in rank 1 of the lookup of
//! §3.7.8. `impl Bit { fn rise }` beside `impl Bit<Logic> { fn rise }` is legal (one nature, two carried types), and
//! `impl<T> W<T> { fn f }` beside `impl W<u8> { fn f }` is not.

use crate::pom::{Declaration, DeclarationId, DeclarationKind};
use crate::types::{CheckedType, GenericValue, ImplEntry, ImplTarget};

use super::TraitTyping;

/// Whether two headers (the self types of two `impl`s) have a type in common.
#[derive(Debug, Clone, Copy)]
pub struct HeaderOverlap;

impl HeaderOverlap {
    /// Whether some type fits both `first` and `second`, a generic parameter of either standing for any type. A parameter
    /// used twice in one header is read as if it were used once, which can only report an overlap that is not one.
    pub fn between(first: &CheckedType, second: &CheckedType) -> bool {
        match (first, second) {
            (CheckedType::Param(_), _) | (_, CheckedType::Param(_)) => true,
            (CheckedType::Struct(first), CheckedType::Struct(second)) | (CheckedType::Enum(first), CheckedType::Enum(second)) | (CheckedType::Module(first), CheckedType::Module(second)) => {
                first.declaration == second.declaration && first.arguments.iter().zip(&second.arguments).all(|(first, second)| Self::values(first, second))
            }
            (CheckedType::Option(first), CheckedType::Option(second)) => Self::between(first, second),
            (CheckedType::Tuple(first), CheckedType::Tuple(second)) => first.len() == second.len() && first.iter().zip(second).all(|(first, second)| Self::between(first, second)),
            (CheckedType::Array(first, first_length), CheckedType::Array(second, second_length)) => Self::between(first, second) && first_length.overlaps(second_length),
            (CheckedType::GenericInteger { signed: first, .. }, CheckedType::GenericInteger { signed: second, .. }) => first == second,
            (CheckedType::GenericInteger { signed, .. }, CheckedType::Integer(_)) | (CheckedType::Integer(_), CheckedType::GenericInteger { signed, .. }) => *signed,
            (CheckedType::GenericInteger { signed, .. }, CheckedType::UnsignedInteger(_)) | (CheckedType::UnsignedInteger(_), CheckedType::GenericInteger { signed, .. }) => !*signed,
            (CheckedType::GenericFloat { .. }, CheckedType::F16 | CheckedType::F32 | CheckedType::F64 | CheckedType::F128 | CheckedType::GenericFloat { .. })
            | (CheckedType::F16 | CheckedType::F32 | CheckedType::F64 | CheckedType::F128, CheckedType::GenericFloat { .. }) => true,
            _ => first == second,
        }
    }

    /// Whether two generic arguments of one position have a value in common.
    fn values(first: &GenericValue, second: &GenericValue) -> bool {
        match (first, second) {
            (GenericValue::Type(first), GenericValue::Type(second)) => Self::between(first, second),
            (GenericValue::Const(first), GenericValue::Const(second)) => first.overlaps(second),
            _ => first == second,
        }
    }
}

impl TraitTyping<'_, '_> {
    /// `E0162` at each function of the inherent `impl` `decl` that an earlier inherent `impl` with an overlapping header
    /// already declares (§3.7.6).
    pub(in crate::types) fn inherent_overlap_rule(&mut self, decl: DeclarationId) {
        let table = std::rc::Rc::clone(&self.state.traits);
        let Some(position) = table.impls().iter().position(|entry| entry.declaration == decl) else { return };
        let current = table.impls()[position].clone();
        for earlier in table.impls()[..position].iter().filter(|entry| entry.trait_declaration.is_none()) {
            if self.headers_overlap(earlier, &current) {
                self.repeated_functions(earlier.declaration, decl);
            }
        }
    }

    /// Whether the headers of two inherent `impl`s have a type in common.
    fn headers_overlap(&mut self, first: &ImplEntry, second: &ImplEntry) -> bool {
        match (&first.target, &second.target) {
            (ImplTarget::Declared(first_decl), ImplTarget::Declared(second_decl)) if first_decl == second_decl && matches!(self.state.design.declaration_data(*first_decl).kind, DeclarationKind::Nature(_)) => {
                Self::carried_values_overlap(first, second)
            }
            // a bundle is no type to lower (§7 rule 9), and takes no generic argument: one declaration is one header
            (ImplTarget::Declared(first_decl), ImplTarget::Declared(second_decl)) if self.is_bundle(*first_decl) || self.is_bundle(*second_decl) => first_decl == second_decl,
            (ImplTarget::Declared(_), ImplTarget::Declared(_)) => {
                let (first, second) = (self.self_type_of(first.declaration), self.self_type_of(second.declaration));
                matches!((first, second), (Some(first), Some(second)) if HeaderOverlap::between(&first, &second))
            }
            _ => {
                let table = std::rc::Rc::clone(&self.state.traits);
                table.overlap(first, second, &mut |ty, bound| crate::types::generics::bounds::BoundCheck::new(self).satisfies(ty, bound))
            }
        }
    }

    /// Whether `decl` is a struct with a carrier field, a bundle.
    fn is_bundle(&self, decl: DeclarationId) -> bool {
        Declaration::new(self.state.design, decl).as_struct().is_some_and(|declared| declared.is_bundle())
    }

    /// Whether the carriers two `impl`s of one nature are written for have a value type in common: the same primitive or the
    /// same struct, or an `impl` that names none and so is written for every carrier of the nature.
    fn carried_values_overlap(first: &ImplEntry, second: &ImplEntry) -> bool {
        let names_none = |entry: &ImplEntry| entry.carried.is_none() && entry.carried_nominal.is_none() && entry.carried_shape.is_none();
        names_none(first) || names_none(second) || (first.carried.is_some() && first.carried == second.carried) || (first.carried_nominal.is_some() && first.carried_nominal == second.carried_nominal) || (first.carried_shape.is_some() && first.carried_shape == second.carried_shape)
    }

    /// The type the `impl` `decl` is written for.
    fn self_type_of(&mut self, decl: DeclarationId) -> Option<CheckedType> {
        let DeclarationKind::Impl(data) = &self.state.design.declaration_data(decl).kind else { return None };
        let self_ty = data.self_value_type;
        self.expressions().lower_type(self_ty)
    }

    /// `E0162` at each function of `later` whose name `earlier` declares too.
    fn repeated_functions(&mut self, earlier: DeclarationId, later: DeclarationId) {
        let table = std::rc::Rc::clone(&self.state.traits);
        for child in self.state.design.declaration_data(later).children.clone() {
            let item = self.state.design.declaration_data(child);
            let (DeclarationKind::Fn(_), Some(name)) = (&item.kind, item.name.clone()) else { continue };
            let Some(first) = table.item(earlier, &name.text).filter(|first| matches!(self.state.design.declaration_data(*first).kind, DeclarationKind::Fn(_))) else { continue };
            let (file, first_span) = (item.file, self.state.design.declaration_data(first).name.as_ref().map_or(self.state.design.declaration_data(first).span, |first| first.span));
            let message = format!("the function `{}` is declared by two inherent `impl`s whose headers overlap (§3.7.6)", name.text);
            let diagnostic = crate::msl::Diagnostic::new("E0162", message, name.span, "declared again here").with_label(first_span, "first declared here");
            self.report(file, diagnostic);
        }
    }
}
