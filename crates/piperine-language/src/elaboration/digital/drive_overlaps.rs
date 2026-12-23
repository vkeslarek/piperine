//! The overlaps of the drives of one carrier, judged per instance (§5.2, §5.2.6, §8.2.20): two definitions that share an
//! element (`E0335`), a definition and a commit that share one (`E0221`), and an element handed to an `out` port that a
//! second `out` port or this module drives too (`E0220`). The checker judges every drive whose elements it can fold; a
//! drive whose element reads a generic length or a generation index, or one written inside generation (which exists in
//! the iterations and arms elaboration takes only, §8.2.23, §8.2.24), is judged here, where every index is folded and
//! every generation unrolled (`Types::defers_drive_overlaps`).

use std::collections::{BTreeMap, BTreeSet};

use super::DigitalLowering;
use piperine_ir::{CarrierWindow, Projection};

use crate::msl::{Diagnostic, Span};
use crate::pom::{DeclarationId, FileId};

/// The elements of an array carrier (or the one value of a scalar carrier) a drive reaches, flat and row-major.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::elaboration) enum ElementReach {
    /// Every element: the whole carrier.
    Whole,
    /// The elements `[first, end)`.
    Run(u64, u64),
    /// An element decided at run time: the checker judged it against every other drive already.
    Decided,
}

impl ElementReach {
    /// The reach of a drive of the element `constant` of an array carrier, of the whole carrier when it names none, or of an
    /// element decided at run time when it names one that does not fold.
    pub(super) fn of_element(named: bool, constant: Option<u64>) -> ElementReach {
        match (named, constant) {
            (false, _) => ElementReach::Whole,
            (true, Some(at)) => ElementReach::Run(at, at + 1),
            (true, None) => ElementReach::Decided,
        }
    }

    /// The reach of the window an `out` port is given of a carrier (`None`: the whole carrier).
    pub(in crate::elaboration) fn of_window(window: Option<CarrierWindow>) -> ElementReach {
        match window {
            None => ElementReach::Whole,
            Some(CarrierWindow { first, length: None }) => ElementReach::Run(first, first + 1),
            Some(CarrierWindow { first, length: Some(length) }) => ElementReach::Run(first, first + length),
        }
    }

    /// Whether two reaches share an element; one decided at run time is the checker's to judge.
    fn shares(self, other: ElementReach) -> bool {
        match (self, other) {
            (ElementReach::Decided, _) | (_, ElementReach::Decided) => false,
            (ElementReach::Run(first, end), ElementReach::Run(other_first, other_end)) => first < other_end && other_first < end,
            _ => true,
        }
    }
}

/// How a drive reaches its carrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::elaboration) enum DriveWay {
    /// `place = value;` of this module.
    Definition,
    /// `place <- value;` of a reaction of this module.
    Commit,
    /// The carrier, or a window of it, handed to an `out` port of a child.
    Handed,
}

/// What two drives of one element are, the rule they break.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::elaboration) enum DriveConflict {
    /// Two definitions.
    TwoDefinitions,
    /// A definition and a commit.
    DefinitionAndCommit,
    /// A carrier handed to an `out` port and driven a second time.
    HandedAndDriven,
}

impl DriveConflict {
    /// The diagnostic code of the rule.
    fn code(self) -> &'static str {
        match self {
            DriveConflict::TwoDefinitions => "E0335",
            DriveConflict::DefinitionAndCommit => "E0221",
            DriveConflict::HandedAndDriven => "E0220",
        }
    }

    /// The message and the label of the rule for the carrier `name` of `instance`.
    fn text(self, name: &str, instance: &str) -> (String, &'static str) {
        match self {
            DriveConflict::TwoDefinitions => (format!("two definitions of `{name}` in `{instance}` share an element (§8.2.20)"), "defined twice"),
            DriveConflict::DefinitionAndCommit => (format!("`{name}` has a definition and a commit in `{instance}`: an element is driven by one or the other (§5.2, §8.2.20)"), "definition and commit"),
            DriveConflict::HandedAndDriven => (format!("`{name}` is handed to an `out` port and driven a second time in `{instance}`: a one-driver carrier has one drive (§5.2.1, §5.2.6)"), "a second drive"),
        }
    }
}

/// One drive of a carrier of the body, where it is written.
#[derive(Clone, Debug)]
pub(in crate::elaboration) struct DriveSite {
    /// The carrier of the body.
    pub(in crate::elaboration) carrier: u32,
    /// The elements it reaches.
    pub(in crate::elaboration) reach: ElementReach,
    /// The fields below the element it names, outermost first: two drives of different fields compose (§8.2.20).
    pub(in crate::elaboration) fields: Vec<u32>,
    /// How it drives.
    pub(in crate::elaboration) way: DriveWay,
    /// The file and the span of its place.
    pub(in crate::elaboration) file: FileId,
    pub(in crate::elaboration) span: Span,
}

impl DriveSite {
    /// The field indexes of a place's projections, or `None` when one is an index into the element's value (such a part
    /// is the checker's to judge).
    pub(super) fn fields_of(path: &[Projection]) -> Option<Vec<u32>> {
        path.iter()
            .map(|step| match step {
                Projection::Field(index) => Some(*index),
                Projection::Index(_) => None,
            })
            .collect()
    }

    /// Whether this drive and `other` reach a common level of their carrier.
    pub(in crate::elaboration) fn shares(&self, other: &DriveSite) -> bool {
        let prefix = self.fields.iter().zip(&other.fields).all(|(mine, theirs)| mine == theirs);
        self.carrier == other.carrier && prefix && self.reach.shares(other.reach)
    }
}

/// The drive sites of one carrier judged so far, by what they reach: a site sharing an element with a later one is found
/// among the runs that can overlap it, not by a scan of every site before it.
#[derive(Default)]
pub(in crate::elaboration) struct EarlierSites {
    /// The positions of the sites that reach the whole carrier.
    whole: Vec<usize>,
    /// The positions of the sites that reach a run of elements, by the run's first element.
    runs: BTreeMap<u64, Vec<usize>>,
    /// The length of the longest run so far: a run that overlaps `[first, end)` starts after `first - longest`.
    longest: u64,
}

impl EarlierSites {
    /// Add the site at `position`, which reaches `reach`; a reach decided at run time shares nothing here.
    pub(in crate::elaboration) fn add(&mut self, reach: ElementReach, position: usize) {
        match reach {
            ElementReach::Whole => self.whole.push(position),
            ElementReach::Run(first, end) => {
                self.runs.entry(first).or_default().push(position);
                self.longest = self.longest.max(end - first);
            }
            ElementReach::Decided => {}
        }
    }

    /// The positions of the sites before `position` that share a level with the site there, in the order lowered: what
    /// a scan of `sites[..position]` with [`DriveSite::shares`] finds.
    pub(in crate::elaboration) fn sharing(&self, sites: &[&DriveSite], position: usize) -> Vec<usize> {
        let site = sites[position];
        let mut candidates: Vec<usize> = match site.reach {
            ElementReach::Decided => Vec::new(),
            ElementReach::Whole => (0..position).collect(),
            ElementReach::Run(first, end) => {
                let from = (first + 1).saturating_sub(self.longest);
                let overlapping = self.runs.range(from..end).flat_map(|(_, at)| at.iter().copied());
                self.whole.iter().copied().chain(overlapping).collect()
            }
        };
        candidates.sort_unstable();
        candidates.retain(|at| sites[*at].shares(site));
        candidates
    }
}

impl DigitalLowering<'_, '_, '_> {
    /// `E0335`, `E0221` and `E0220` for the carriers of the body whose drives the checker left to each instance, as the
    /// instance `instance` elaborates them: each drive is judged against the drives before it, in the order lowered.
    pub(in crate::elaboration) fn judge_drive_overlaps(&mut self, instance: &str) {
        let mut deferred: Vec<(u32, DeclarationId)> = Vec::new();
        let mut seen: BTreeSet<u32> = BTreeSet::new();
        for frame in &self.state.structure.frames {
            // each element of an array of resolved carriers is judged as the carrier it is
            let elements = frame.resolved_arrays.iter().flat_map(|(decl, (first, shape))| (*first..*first + shape.count() as u32).map(move |carrier| (*decl, carrier)));
            for (decl, carrier) in frame.carriers.iter().map(|(decl, carrier)| (*decl, *carrier)).chain(elements) {
                if self.state.types.defers_drive_overlaps(decl) && seen.insert(carrier) {
                    deferred.push((carrier, decl));
                }
            }
        }
        let sites = self.state.digital.structure.drive_sites.clone();
        let mut by_carrier: BTreeMap<u32, Vec<&DriveSite>> = BTreeMap::new();
        for site in &sites {
            by_carrier.entry(site.carrier).or_default().push(site);
        }
        for (carrier, decl) in deferred {
            let of_carrier = by_carrier.remove(&carrier).unwrap_or_default();
            let mut earlier = EarlierSites::default();
            for (position, site) in of_carrier.iter().enumerate() {
                let conflict = earlier.sharing(&of_carrier, position).into_iter().find_map(|at| Self::conflict(of_carrier[at].way, site.way));
                if let Some(conflict) = conflict {
                    self.report_overlap(decl, site, conflict, instance);
                }
                earlier.add(site.reach, position);
            }
        }
    }

    /// The code two drives of one element are, in the order written: none for two commits (a carrier is committed by any
    /// number of reactions, §12.1.2).
    fn conflict(earlier: DriveWay, later: DriveWay) -> Option<DriveConflict> {
        match (earlier, later) {
            (DriveWay::Commit, DriveWay::Commit) => None,
            (DriveWay::Definition, DriveWay::Definition) => Some(DriveConflict::TwoDefinitions),
            (DriveWay::Handed, _) | (_, DriveWay::Handed) => Some(DriveConflict::HandedAndDriven),
            _ => Some(DriveConflict::DefinitionAndCommit),
        }
    }

    /// The diagnostic of `conflict` at `site`, a drive of the carrier `decl` that shares an element with an earlier one.
    fn report_overlap(&mut self, decl: DeclarationId, site: &DriveSite, conflict: DriveConflict, instance: &str) {
        let name = self.shared_element_name(decl, site.reach);
        let (message, label) = conflict.text(&name, instance);
        self.report(site.file, Diagnostic::new(conflict.code(), message, site.span, label));
    }

    /// The carrier `decl` as the element `reach` names when it is one element of an array (`g[1][1]`), else its name.
    pub(super) fn shared_element_name(&mut self, decl: DeclarationId, reach: ElementReach) -> String {
        // a field of an array of bundles names its element before the field (`lanes[1].a`, `pom/bundles.rs`)
        let naming = self.state.design.element_naming(decl);
        let ElementReach::Run(first, end) = reach else { return naming.name("") };
        let shape = self.state.constants.typed_carrier_array(decl).and_then(|array| self.shape_in(&array, 0));
        match shape {
            Some(shape) if end == first + 1 => naming.name(&shape.subscripts(first)),
            _ => naming.name(""),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DriveSite, DriveWay, EarlierSites, ElementReach};
    use crate::msl::Span;
    use crate::pom::FileId;

    /// Drive sites of one carrier: runs of every length, overlapping and apart, whole drives, drives decided at run time,
    /// and fields.
    struct Sites;

    impl Sites {
        /// The site of `reach` and `fields`, written at `at`.
        fn site(reach: ElementReach, fields: Vec<u32>, at: usize) -> DriveSite {
            DriveSite { carrier: 0, reach, fields, way: DriveWay::Handed, file: FileId(0), span: Span { start: at, end: at + 1 } }
        }

        /// A mix of 300 sites.
        fn mixed() -> Vec<DriveSite> {
            (0..300u64)
                .map(|k| {
                    let reach = match k % 11 {
                        0 => ElementReach::Whole,
                        1 => ElementReach::Decided,
                        2 => ElementReach::Run(k % 50, k % 50 + 5),
                        _ => ElementReach::Run(k % 97, k % 97 + 1),
                    };
                    let fields = if k % 13 == 0 { vec![(k % 2) as u32] } else { Vec::new() };
                    Sites::site(reach, fields, k as usize)
                })
                .collect()
        }
    }

    #[test]
    fn the_earlier_sites_sharing_an_element_are_what_the_scan_finds() {
        let elementwise: Vec<DriveSite> = (0..2_000u64).map(|k| Sites::site(ElementReach::Run(k, k + 1), Vec::new(), k as usize)).chain([Sites::site(ElementReach::Run(10, 20), Vec::new(), 0)]).collect();
        for sites in [Sites::mixed(), elementwise] {
            let sites: Vec<&DriveSite> = sites.iter().collect();
            let mut earlier = EarlierSites::default();
            for position in 0..sites.len() {
                let scan: Vec<usize> = (0..position).filter(|at| sites[*at].shares(sites[position])).collect();
                assert_eq!(earlier.sharing(&sites, position), scan, "the site at {position}");
                earlier.add(sites[position].reach, position);
            }
        }
    }
}
