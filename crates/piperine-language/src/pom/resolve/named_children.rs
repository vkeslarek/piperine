//! The children of a declaration that a binding by name may name, read once for a whole list of bindings: a placement that
//! writes every param of its module visits each child once, not once per name.

use std::collections::HashMap;

use super::super::declaration::DeclarationKind;
use super::super::ids::DeclarationId;
use super::super::Design;

/// The children of one declaration that are of the kind asked for, by name, those a `generate` holds among them.
pub(super) struct NamedChildren<'design> {
    /// The first declaration of each name, in the order the source writes them.
    found: HashMap<&'design str, DeclarationId>,
    /// How many declarations were visited to read them.
    visited: usize,
}

impl<'design> NamedChildren<'design> {
    /// The children of `owner` whose kind `want` takes.
    pub(super) fn of(design: &'design Design, owner: DeclarationId, want: fn(&DeclarationKind) -> bool) -> Self {
        let mut children = NamedChildren { found: HashMap::new(), visited: 0 };
        children.read(design, owner, want);
        children
    }

    /// Adds the children of `owner`, entering generation.
    fn read(&mut self, design: &'design Design, owner: DeclarationId, want: fn(&DeclarationKind) -> bool) {
        for child in &design.declaration_data(owner).children {
            self.visited += 1;
            let data = design.declaration_data(*child);
            if let Some(name) = data.name.as_ref().filter(|_| want(&data.kind)) {
                self.found.entry(name.text.as_str()).or_insert(*child);
            }
            if matches!(data.kind, DeclarationKind::Generation(_)) {
                self.read(design, *child, want);
            }
        }
    }

    /// The declaration named `name`.
    pub(super) fn get(&self, name: &str) -> Option<DeclarationId> {
        self.found.get(name).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pom::StandardLibrary;

    #[test]
    fn a_list_of_bindings_visits_each_child_once() {
        let params: String = (0..64).map(|k| format!("p{k}: f64 = 1.0; ")).collect();
        let core = StandardLibrary::file("std/core.msl").expect("the core");
        let floats: String = core.lines().filter(|line| line.contains("struct Float")).collect();
        let design = Design::builder()
            .std_source("lib.msl", "pub mod prelude;\npub mod core;\n")
            .std_source("core.msl", floats)
            .std_source("prelude.msl", "pub use crate::core::*;\n")
            .source("top.msl", format!("module M() {{ {params}}}"))
            .build();
        let module = (0..design.declaration_count()).map(|k| DeclarationId(k as u32)).find(|id| design.declaration_data(*id).name.as_ref().is_some_and(|name| name.text == "M")).expect("M");
        let children = NamedChildren::of(&design, module, |kind| matches!(kind, DeclarationKind::Param(_)));
        assert!((0..64).all(|k| children.get(&format!("p{k}")).is_some()) && children.get("p64").is_none());
        assert_eq!(children.visited, design.declaration_data(module).children.len(), "a lookup visits nothing");
    }
}
