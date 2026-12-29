//! The order in which a declaration writes its children: [`DeclarationOrder`].

use std::collections::BTreeMap;

use super::Design;
use super::ids::DeclarationId;

/// The place of each child among those of its declaration, read once for each declaration asked of. A question for each param of a
/// module is answered in one reading of the module, not in one for each param.
#[derive(Default)]
pub(crate) struct DeclarationOrder {
    /// The place of each child, by the declaration that writes it.
    places: BTreeMap<DeclarationId, BTreeMap<DeclarationId, usize>>,
}

impl DeclarationOrder {
    /// The place of `child` among the children of `parent` in `design`; `None` when it is none of them.
    pub(crate) fn place(&mut self, design: &Design, parent: DeclarationId, child: DeclarationId) -> Option<usize> {
        let read = || design.declaration_data(parent).children.iter().enumerate().map(|(place, child)| (*child, place)).collect();
        self.places.entry(parent).or_insert_with(read).get(&child).copied()
    }

    /// Whether `earlier` is declared before `later` among the children of the same parent.
    pub(crate) fn declared_before(&mut self, design: &Design, earlier: DeclarationId, later: DeclarationId) -> bool {
        let Some(parent) = design.declaration_data(later).parent else { return false };
        match (self.place(design, parent, earlier), self.place(design, parent, later)) {
            (Some(first), Some(second)) => first < second,
            _ => false,
        }
    }
}
