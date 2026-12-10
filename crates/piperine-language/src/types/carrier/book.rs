//! The keyed tables of the drive book: the elements of each carrier handed to a child and the elements of each
//! carrier an undelayed definition names, filled as the book's lists are, so the coverage of one carrier reads its own
//! entries and not every entry of the module.

use std::cell::Cell;
use std::collections::BTreeMap;

use crate::msl::Span;
use crate::pom::DeclarationId;

use super::element_target::Element;

/// The elements of each carrier handed to an `out` port of a child, in source order: the book's list `handed` by
/// carrier.
#[derive(Debug, Default)]
pub(in crate::types) struct HandedCarriers {
    /// The elements handed, by carrier.
    elements: BTreeMap<DeclarationId, Vec<Element>>,
    /// The entries the questions read so far.
    visited: Cell<usize>,
}

impl HandedCarriers {
    /// Record that `element` of `carrier` is handed to a child.
    pub(in crate::types) fn hand(&mut self, carrier: DeclarationId, element: Element) {
        self.elements.entry(carrier).or_default().push(element);
    }

    /// The elements of `carrier` handed to children, in source order.
    pub(in crate::types) fn of(&self, carrier: DeclarationId) -> &[Element] {
        let elements = self.elements.get(&carrier).map_or(&[][..], Vec::as_slice);
        self.visited.set(self.visited.get() + elements.len());
        elements
    }

    /// The count of entries the questions of this table read: for the coverage of every carrier of a module, the count
    /// of hand-overs the module wrote, each read once.
    pub(in crate::types) fn entries_visited(&self) -> usize {
        self.visited.get()
    }
}

/// The elements of each carrier an undelayed definition names, with where, in source order.
#[derive(Debug, Default)]
pub(in crate::types) struct DefinedElements {
    /// The elements defined, by carrier.
    elements: BTreeMap<DeclarationId, Vec<(Element, Span)>>,
}

impl DefinedElements {
    /// Record that an undelayed definition at `span` names `element` of `carrier`.
    pub(in crate::types) fn define(&mut self, carrier: DeclarationId, element: Element, span: Span) {
        self.elements.entry(carrier).or_default().push((element, span));
    }

    /// The elements of `carrier` undelayed definitions name, with where, in source order.
    pub(in crate::types) fn of(&self, carrier: DeclarationId) -> &[(Element, Span)] {
        self.elements.get(&carrier).map_or(&[], Vec::as_slice)
    }

    /// Whether an undelayed definition names an element of `carrier`.
    pub(in crate::types) fn holds(&self, carrier: DeclarationId) -> bool {
        self.elements.contains_key(&carrier)
    }
}

#[cfg(test)]
mod tests {
    use crate::pom::DeclarationId;

    use super::super::element_target::Element;
    use super::HandedCarriers;

    #[test]
    fn the_handed_carriers_are_visited_once_for_a_module() {
        for count in [10, 1_000, 10_000] {
            // a module that hands each of its `count` carriers to one child, then asks the coverage of every carrier
            let mut handed = HandedCarriers::default();
            for at in 0..count {
                handed.hand(DeclarationId(at), Element::Whole);
            }
            for at in 0..count {
                assert_eq!(handed.of(DeclarationId(at)), &[Element::Whole], "carrier {at}");
            }
            assert!(handed.of(DeclarationId(count)).is_empty(), "a carrier no child holds");
            assert_eq!(handed.entries_visited(), count as usize, "{count} carriers: each hand-over is read once");
        }
    }
}
