//! The layout of the structural types (§2 table): a tuple, an array and `()`, the tuple of no part, whose `Repr` has width 0.

use super::TraitTyping;
use crate::types::{CheckedType, Length};

impl TraitTyping<'_, '_> {
    /// The levels of the `Repr` of the structural type `ty`, `None` for a type that is no structural one and `Some(None)` for
    /// one with a part that has no `Repr`: `()` is of no level, a tuple the levels of its parts end to end, an array its
    /// element's times its length (§2 rule 2).
    pub(in crate::types) fn structural_repr_levels(&mut self, ty: &CheckedType) -> Option<Option<u32>> {
        match ty {
            CheckedType::Unit => Some(Some(0)),
            CheckedType::Tuple(items) => Some(self.repr_sum(items)),
            CheckedType::Array(element, Length::Fixed(length)) => Some(u32::try_from(*length).ok().and_then(|length| length.checked_mul(self.repr_levels(element)?))),
            _ => None,
        }
    }
}
