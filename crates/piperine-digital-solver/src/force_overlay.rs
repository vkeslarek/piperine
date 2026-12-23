//! The forces of the host over the nets of a store: while a net, or one element of an array net, is forced, what its
//! writers give it is kept here, under the force, and the store shows the forced bytes.
//!
//! An overlay with no force costs a store one test per write; it keeps its own undo log, so a rewind takes back a force,
//! a release and a write under a force alike.

use std::collections::BTreeMap;

use crate::journal::Journal;
use crate::net::DigitalNetId;

/// What a force lies over: a net, or one element of an array net.
type ForcedPlace = (DigitalNetId, Option<u64>);

/// What a change of the overlay replaced, kept to undo it.
#[derive(Debug)]
struct ForceUndo {
    /// The place changed.
    place: ForcedPlace,
    /// The bytes under its force before the change; `None` when it was not forced.
    before: Option<Vec<u8>>,
}

/// The places forced, each with the bytes its writers last gave it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ForceOverlay {
    /// The bytes under each force.
    under: BTreeMap<ForcedPlace, Vec<u8>>,
    /// What each change replaced, for `rewind`.
    undo: Journal<ForceUndo>,
}

impl ForceOverlay {
    /// Whether nothing is forced.
    pub(crate) fn is_empty(&self) -> bool {
        self.under.is_empty()
    }

    /// The bytes under the force on `place`; `None` when it is not forced.
    pub(crate) fn under(&self, place: ForcedPlace) -> Option<&[u8]> {
        self.under.get(&place).map(Vec::as_slice)
    }

    /// Lays a force over `place`, with `under` the bytes its writers last gave it.
    pub(crate) fn lay(&mut self, place: ForcedPlace, under: Vec<u8>) {
        let before = self.under.insert(place, under);
        self.undo.push(ForceUndo { place, before });
    }

    /// Lifts the force from `place`: the bytes under it, `None` when it was not forced.
    pub(crate) fn lift(&mut self, place: ForcedPlace) -> Option<Vec<u8>> {
        let under = self.under.remove(&place)?;
        if self.undo.is_open() {
            self.undo.push(ForceUndo { place, before: Some(under.clone()) });
        }
        Some(under)
    }

    /// Takes a write of `bytes` at `offset` of `place` under its force; whether there is one. Panics when the range
    /// leaves the place, as a write of the store does.
    pub(crate) fn write(&mut self, place: ForcedPlace, offset: u32, bytes: &[u8]) -> bool {
        let Some(under) = self.under.get_mut(&place) else { return false };
        let range = offset as usize..offset as usize + bytes.len();
        if under[range.clone()] != *bytes {
            if self.undo.is_open() {
                self.undo.push(ForceUndo { place, before: Some(under.clone()) });
            }
            under[range].copy_from_slice(bytes);
        }
        true
    }

    /// Opens a mark: the position `rewind` goes back to.
    pub(crate) fn mark(&mut self) -> usize {
        self.undo.open()
    }

    /// Undoes, newest first, what changed since `mark`. The mark stays open.
    pub(crate) fn rewind(&mut self, mark: usize) {
        while let Some(ForceUndo { place, before }) = self.undo.pop_above(mark) {
            match before {
                Some(under) => self.under.insert(place, under),
                None => self.under.remove(&place),
            };
        }
    }

    /// Ends the newest open mark.
    pub(crate) fn release(&mut self) {
        self.undo.close();
    }
}
