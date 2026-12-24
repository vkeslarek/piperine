//! The names that stand for a reference in the bodies of the check (§3.1.5, §3.2.8): [`ReferenceHandles`].

use std::collections::BTreeSet;

use crate::pom::DeclarationId;

/// The function parameters and the `let`s that stand for a reference.
#[derive(Debug, Clone, Default)]
pub(super) struct ReferenceHandles {
    /// The names that are the reference itself.
    handles: BTreeSet<DeclarationId>,
    /// The parameters of a discrete reference that may be left out (`a: Bit<u8>?`), which their bodies read as an optional value.
    optional: BTreeSet<DeclarationId>,
}

impl ReferenceHandles {
    /// Records `name` as the reference it is given.
    pub(super) fn insert(&mut self, name: DeclarationId) {
        self.handles.insert(name);
    }

    /// Whether `name` is the reference it is given.
    pub(super) fn contains(&self, name: &DeclarationId) -> bool {
        self.handles.contains(name)
    }

    /// Whether no name is the reference it is given.
    pub(super) fn is_empty(&self) -> bool {
        self.handles.is_empty()
    }

    /// Records `parameter` as one of a discrete reference that may be left out.
    pub(super) fn insert_optional(&mut self, parameter: DeclarationId) {
        self.optional.insert(parameter);
    }

    /// Whether `parameter` takes a discrete reference that may be left out.
    pub(super) fn contains_optional(&self, parameter: &DeclarationId) -> bool {
        self.optional.contains(parameter)
    }
}
