//! The keyed tables of the drive book: the elements of each carrier handed to a child and the elements of each
//! carrier an undelayed definition names, filled as the book's lists are, so the coverage of one carrier reads its own
//! entries and not every entry of the module.

use std::cell::Cell;
use std::collections::BTreeMap;

use crate::msl::Span;
use crate::pom::DeclarationId;

use super::element_target::{DriveKind, Element};

/// The elements of each carrier handed to an `out` port of a child, in source order: the book's list `handed` by
/// carrier.
#[derive(Debug, Default, Clone)]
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
#[derive(Debug, Default, Clone)]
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

/// The drives of elements of the carriers of one module, by definition and by commit, per carrier in source order:
/// the book's list `elements` by carrier.
#[derive(Debug, Default, Clone)]
pub(in crate::types) struct ElementDrives {
    /// The elements driven, and how, by carrier.
    drives: BTreeMap<DeclarationId, Vec<(Element, DriveKind)>>,
}

impl ElementDrives {
    /// Record that a drive of `kind` reaches `element` of `carrier`.
    pub(in crate::types) fn drive(&mut self, carrier: DeclarationId, element: Element, kind: DriveKind) {
        self.drives.entry(carrier).or_default().push((element, kind));
    }

    /// The drives of elements of `carrier`, in source order.
    pub(in crate::types) fn of(&self, carrier: DeclarationId) -> &[(Element, DriveKind)] {
        self.drives.get(&carrier).map_or(&[], Vec::as_slice)
    }

    /// Whether a drive of `kind` (any kind for `None`) reaches an element of `carrier` that overlaps `element` (any
    /// element for `None`).
    pub(in crate::types) fn reaches(&self, carrier: DeclarationId, element: Option<Element>, kind: Option<DriveKind>) -> bool {
        self.of(carrier).iter().any(|(driven, how)| kind.is_none_or(|kind| *how == kind) && element.is_none_or(|element| driven.overlaps(element)))
    }
}

/// The elements of each carrier a module has handed to an `out` port so far, for the rule that an element is handed
/// once (`E0220`): what `handed_drives` gave, by carrier.
#[derive(Debug, Default)]
pub(in crate::types) struct GivenElements {
    /// The elements given, by carrier.
    given: BTreeMap<DeclarationId, Vec<Element>>,
}

impl GivenElements {
    /// Give `element` of `carrier`; whether an element given before overlaps it.
    pub(in crate::types) fn give(&mut self, carrier: DeclarationId, element: Element) -> bool {
        let before = self.given.entry(carrier).or_default();
        let twice = before.iter().any(|given| given.overlaps(element));
        before.push(element);
        twice
    }
}

#[cfg(test)]
mod tests {
    use crate::pom::DeclarationId;

    use super::super::element_target::{DriveKind, Element};
    use super::{ElementDrives, GivenElements, HandedCarriers};

    /// The drives the tables are held to, as the book's lists held them: one list of the module, scanned per question.
    struct ModuleDrives;

    impl ModuleDrives {
        /// Elements of three carriers, whole and in runs, overlapping and apart, by definition and by commit.
        fn drives() -> Vec<(DeclarationId, Element, DriveKind)> {
            let mut drives = Vec::new();
            for at in 0..40u32 {
                let element = match at % 5 {
                    0 => Element::Whole,
                    1 => Element::Any,
                    2 => Element::Unfolded,
                    _ => Element::Run(u64::from(at % 7), u64::from(at % 7 + 1 + at % 3)),
                };
                drives.push((DeclarationId(at % 3), element, if at % 2 == 0 { DriveKind::Definition } else { DriveKind::Commit }));
            }
            drives
        }

        /// The questions: every carrier (and one with no drive), every element, every kind.
        fn questions() -> Vec<(DeclarationId, Option<Element>, Option<DriveKind>)> {
            let elements = [None, Some(Element::Whole), Some(Element::Any), Some(Element::Unfolded), Some(Element::Run(0, 1)), Some(Element::Run(3, 9)), Some(Element::Run(20, 21))];
            let kinds = [None, Some(DriveKind::Definition), Some(DriveKind::Commit)];
            let mut questions = Vec::new();
            for carrier in 0..4 {
                for element in elements {
                    for kind in kinds {
                        questions.push((DeclarationId(carrier), element, kind));
                    }
                }
            }
            questions
        }
    }

    #[test]
    fn the_element_drives_answer_what_the_scan_of_the_module_answers() {
        let drives = ModuleDrives::drives();
        let mut table = ElementDrives::default();
        let mut given = GivenElements::default();
        for (at, (carrier, element, kind)) in drives.iter().enumerate() {
            let twice = drives[..at].iter().any(|(held, earlier, _)| held == carrier && earlier.overlaps(*element));
            assert_eq!(given.give(*carrier, *element), twice, "the hand-over {at} given twice");
            table.drive(*carrier, *element, *kind);
        }
        for (carrier, element, kind) in ModuleDrives::questions() {
            let scan = drives.iter().any(|(held, driven, how)| *held == carrier && kind.is_none_or(|kind| *how == kind) && element.is_none_or(|element| driven.overlaps(element)));
            assert_eq!(table.reaches(carrier, element, kind), scan, "{carrier:?} {element:?} {kind:?}");
        }
    }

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
