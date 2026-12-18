//! The structural types and the derivable traits (P1.12, H.8 rule 7): a tuple or an array implements a trait when every part
//! does, an `Option` when its payload does (`Default` is std's own impl, whatever the payload), and `()`, the tuple of no part, implements
//! every one of them with a `Repr` of width 0 (§2 table), so `() == ()` is `true`.

use super::TraitTyping;
use super::derives::DerivedTrait;
use crate::types::{CheckedType, Length};

impl TraitTyping<'_, '_> {
    /// Whether the structural type `ty` implements `which`, `None` for a type that is no structural one. `()` has the trait,
    /// a tuple and an array have it by their parts, and an `Option` by its payload, except `Default`, which no structural rule
    /// gives it: the impl of `std/option.msl` does (H.8 rule 4).
    pub(in crate::types) fn structural_implements(&mut self, ty: &CheckedType, which: DerivedTrait) -> Option<bool> {
        match ty {
            CheckedType::Unit => Some(true),
            // the `Default` of an `Option` is the impl `std/option.msl` declares, found by the ordinary lookup (H.8 rule 4)
            CheckedType::Option(_) if which == DerivedTrait::Default => None,
            CheckedType::Option(inner) | CheckedType::Array(inner, _) => Some(self.implements(inner, which)),
            CheckedType::Tuple(items) => Some(items.iter().all(|item| self.implements(item, which))),
            _ => None,
        }
    }

    /// The levels of the `Repr` of the structural type `ty`, `None` for a type that is no structural one and `Some(None)` for
    /// one with a part that has no `Repr`: `()` is of no level, a tuple the levels of its parts end to end, an array its
    /// element's times its length, an `Option` its payload's and one for the flag (§2 rule 2).
    pub(in crate::types) fn structural_repr_levels(&mut self, ty: &CheckedType) -> Option<Option<u32>> {
        match ty {
            CheckedType::Unit => Some(Some(0)),
            CheckedType::Tuple(items) => Some(self.repr_sum(items)),
            CheckedType::Array(element, Length::Fixed(length)) => Some(u32::try_from(*length).ok().and_then(|length| length.checked_mul(self.repr_levels(element)?))),
            CheckedType::Option(inner) => Some(self.repr_levels(inner).and_then(|levels| levels.checked_add(1))),
            _ => None,
        }
    }
}
