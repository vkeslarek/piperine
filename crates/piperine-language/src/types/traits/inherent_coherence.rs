//! Whose inherent `impl` it may be (part I §3.1.9, §3.7.7): an inherent `impl T { .. }` is written in the crate
//! that declares `T`, a nature included, so a crate adds no method to a type of another crate. An inherent `impl` on a
//! primitive type or on a type form (an array, a tuple, an `Option`) belongs to `std` alone, which declares them. Anything
//! else is `E0187`; a crate that wants a function on a foreign type writes a trait of its own and implements it (§3.7.4).

use crate::pom::{Declaration, DeclarationId, DeclarationKind, PomResolution, Reflect};
use crate::types::ImplTarget;

use super::TraitTyping;

impl TraitTyping<'_, '_> {
    /// `E0187` at the inherent `impl` `decl` when it is written outside `std` for a type another crate declares, for a
    /// primitive type, or for a type form.
    pub(in crate::types) fn inherent_crate_rule(&mut self, decl: DeclarationId) {
        let design = self.state.design;
        if design.is_declared_in_std(decl) {
            return;
        }
        let Some(entry) = self.state.traits.impls().iter().find(|entry| entry.declaration == decl) else { return };
        let DeclarationKind::Impl(data) = &design.declaration_data(decl).kind else { return };
        let own_crate = Declaration::new(design, decl).owning_crate().id();
        let declared_here = |target: DeclarationId| Declaration::new(design, target).owning_crate().id() == own_crate;
        let written_for = match (&entry.target, design.type_resolution(data.self_value_type)) {
            (ImplTarget::Declared(target), _) if declared_here(*target) => return,
            // an alias is written in the crate that declares it; the chain to its type is a walk, never stored
            (_, PomResolution::Declaration(alias)) if matches!(design.declaration_data(alias).kind, DeclarationKind::Alias(_)) && declared_here(alias) => return,
            (ImplTarget::Declared(target), _) => format!("the type `{}` of another crate", design.declaration_data(*target).name.as_ref().map_or("", |name| name.text.as_str())),
            (ImplTarget::Primitive(_) | ImplTarget::Integer { .. } | ImplTarget::Float, _) => "a primitive type".to_string(),
            (ImplTarget::Array | ImplTarget::Tuple(_) | ImplTarget::Other | ImplTarget::Blanket(_), _) => "a type form".to_string(),
        };
        let item = design.declaration_data(decl);
        let (file, span) = (item.file, design.type_node(data.self_value_type).span);
        let message = format!("an inherent `impl` is written in the crate that declares its type, and this one is written for {written_for}: write a trait and implement it (§3.1.9, §3.7.7)");
        self.coded(file, "E0187", span, message, "an inherent impl outside the crate of its type");
    }
}
