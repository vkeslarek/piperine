//! Who may implement an intrinsic trait (part I §3.7.7): an `impl` of one is written in `std` alone, so an
//! `impl` of it anywhere else is `E0187`. The intrinsic traits are the ones `std` writes `extern "intrinsic"` (`Nature`,
//! `Fn`, `Probe`, `RecordFields`, `As`, `Changes`, `Shared`, `Conserved`) and the three library traits whose impls `std`
//! alone gives (`Integer`, `RecordValue`, `TableRow`).

use crate::pom::{DeclarationId, LanguageItem};

use super::TraitTyping;

/// The library traits that are no `extern "intrinsic"` declaration but take impls in `std` alone (§3.7.7).
const STD_ONLY_TRAITS: [LanguageItem; 3] = [LanguageItem::Integer, LanguageItem::RecordValue, LanguageItem::TableRow];

impl TraitTyping<'_, '_> {
    /// Whether the trait `trait_decl` takes impls in `std` alone.
    fn is_intrinsic_trait(&self, trait_decl: DeclarationId) -> bool {
        let design = self.state.design;
        design.declaration_data(trait_decl).kind.is_intrinsic() || design.language_items().item(trait_decl).is_some_and(|item| STD_ONLY_TRAITS.contains(&item))
    }

    /// `E0187` for the trait `impl` `decl` when it names an intrinsic trait and is written outside `std` (§3.7.7).
    pub(in crate::types) fn intrinsic_impl_rule(&mut self, decl: DeclarationId) {
        let Some(trait_decl) = self.state.traits.impls().iter().find(|entry| entry.declaration == decl).and_then(|entry| entry.trait_declaration) else { return };
        if self.state.design.is_declared_in_std(decl) || !self.is_intrinsic_trait(trait_decl) {
            return;
        }
        let data = self.state.design.declaration_data(decl);
        let (file, span) = (data.file, data.span);
        let name = self.state.design.declaration_data(trait_decl).name.as_ref().map_or_else(String::new, |written| written.text.clone());
        self.coded(file, "E0187", span, format!("`{name}` is an intrinsic trait and takes impls in `std` alone (§3.7.7)"), "an impl of an intrinsic trait outside `std`");
    }
}
