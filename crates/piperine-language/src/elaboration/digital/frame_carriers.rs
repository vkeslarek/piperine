//! The carriers of a frame: [`FrameCarriers`].

use std::collections::BTreeMap;
use std::collections::btree_map::Iter;

use crate::pom::DeclarationId;

/// The carrier of the body each discrete port or signal of a frame's module is, read from either side: two declarations may be one
/// carrier (an `out` port of a hoisted module is the caller's).
#[derive(Default)]
pub(in crate::elaboration) struct FrameCarriers {
    /// The carrier of each declaration.
    of_declaration: BTreeMap<DeclarationId, u32>,
    /// The declarations each carrier is of, in order.
    of_carrier: BTreeMap<u32, Vec<DeclarationId>>,
}

impl FrameCarriers {
    /// The carrier `declaration` is.
    pub(in crate::elaboration) fn get(&self, declaration: &DeclarationId) -> Option<&u32> {
        self.of_declaration.get(declaration)
    }

    /// Whether `declaration` is a carrier.
    pub(in crate::elaboration) fn contains_key(&self, declaration: &DeclarationId) -> bool {
        self.of_declaration.contains_key(declaration)
    }

    /// `declaration` is `carrier` from now on.
    pub(in crate::elaboration) fn insert(&mut self, declaration: DeclarationId, carrier: u32) {
        if let Some(before) = self.of_declaration.insert(declaration, carrier)
            && let Some(declarations) = self.of_carrier.get_mut(&before)
        {
            declarations.retain(|held| *held != declaration);
        }
        let declarations = self.of_carrier.entry(carrier).or_default();
        let place = declarations.partition_point(|held| *held < declaration);
        declarations.insert(place, declaration);
    }

    /// The declarations that are `carrier`, in order.
    pub(in crate::elaboration) fn declared_as(&self, carrier: u32) -> &[DeclarationId] {
        self.of_carrier.get(&carrier).map_or(&[], Vec::as_slice)
    }

    /// Each declaration with the carrier it is, in the order of the declarations.
    pub(in crate::elaboration) fn iter(&self) -> Iter<'_, DeclarationId, u32> {
        self.of_declaration.iter()
    }
}

impl<'carriers> IntoIterator for &'carriers FrameCarriers {
    type Item = (&'carriers DeclarationId, &'carriers u32);
    type IntoIter = Iter<'carriers, DeclarationId, u32>;

    /// As [`FrameCarriers::iter`].
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::FrameCarriers;
    use crate::pom::DeclarationId;

    /// Two declarations that are one carrier are both its, in the order of the declarations and not of the insertions, and one that
    /// becomes another carrier leaves the one it was.
    #[test]
    fn a_carrier_has_the_declarations_that_are_it_now() {
        let [first, second, third] = [1, 2, 3].map(DeclarationId);
        let mut carriers = FrameCarriers::default();
        for (declaration, carrier) in [(second, 7), (third, 8), (first, 7)] {
            carriers.insert(declaration, carrier);
        }
        assert_eq!((carriers.declared_as(7), carriers.declared_as(8), carriers.declared_as(9)), (&[first, second][..], &[third][..], &[][..]));
        carriers.insert(first, 8);
        carriers.insert(third, 8);
        assert_eq!((carriers.declared_as(7), carriers.declared_as(8)), (&[second][..], &[first, third][..]));
        assert_eq!(carriers.iter().map(|(declaration, carrier)| (*declaration, *carrier)).collect::<Vec<_>>(), [(first, 8), (second, 7), (third, 8)]);
    }
}
