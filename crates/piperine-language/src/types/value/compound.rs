//! Compound value types: unit enums (part I §2 rule 5) and tuple `let`s.
//!
//! An enum of the subset has unit variants only and derives `Repr`: its tag is its value. A
//! variant with a payload, an explicit discriminant or a `#[repr]` attribute is outside the
//! subset and refused by name. A tuple is the initializer of a tuple `let` and nothing else:
//! the elaborator gives each component its own local.

use crate::pom::{DeclarationId, LanguageItem};

use super::ExpressionTyping;

impl ExpressionTyping<'_, '_> {
    /// Whether `decl` carries `#[derive(.., Tr, ..)]` where `Tr` is the library trait `item`.
    pub(in crate::types) fn derives(&self, decl: DeclarationId, item: LanguageItem) -> bool {
        crate::types::traits::derives::DerivedTrait::is_listed(self.state.design, decl, item)
    }
}
