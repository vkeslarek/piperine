//! Who may implement an intrinsic trait (part I §3.7.7): an `impl` of one is written in `std` alone, so an
//! `impl` of it anywhere else is `E0187`. The intrinsic traits are the ones `std` writes `extern "intrinsic"`.

use crate::pom::DeclarationId;

use super::TraitTyping;

impl TraitTyping<'_, '_> {
    /// `E0187` for the trait `impl` `decl` when it names an intrinsic trait and is written outside `std` (§3.7.7).
    pub(in crate::types) fn intrinsic_impl_rule(&mut self, decl: DeclarationId) {
        let Some(trait_decl) = self.state.traits.impls().iter().find(|entry| entry.declaration == decl).and_then(|entry| entry.trait_declaration) else { return };
        if self.state.design.is_declared_in_std(decl) || !self.state.design.declaration_data(trait_decl).kind.is_intrinsic() {
            return;
        }
        let data = self.state.design.declaration_data(decl);
        let (file, span) = (data.file, data.span);
        let name = self.state.design.declaration_data(trait_decl).name.as_ref().map_or_else(String::new, |written| written.text.clone());
        self.coded(file, "E0187", span, format!("`{name}` is an intrinsic trait and takes impls in `std` alone (§3.7.7)"), "an impl of an intrinsic trait outside `std`");
    }
}
