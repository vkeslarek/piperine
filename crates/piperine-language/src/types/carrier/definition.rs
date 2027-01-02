//! Definitions (part III §8.2): `place = expr [after d];` makes this module's drive of a
//! discrete carrier a function of what the expression reads. The target is one the module may
//! drive (`E0222`, `drives.rs`; an element or a field of one: `element_target.rs`), the expression has the carrier's value type (`E0337`) and is discrete
//! (`E0336`), a delay is an `f64` (`E0433`), a carrier is defined once (`E0335`), an undelayed
//! definition leaves an initial value no room (`E0338`) and a loop of undelayed definitions is
//! `E0339`. The same targets, under the same rules, are those of a commit (`reaction.rs`).

use std::collections::{BTreeMap, BTreeSet};

use crate::elaboration::ReadGraph;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BundlePlace, DeclarationId, DeclarationKind, DefinitionData, BodyExpressionId, BodyExpressionKind, PomResolution};

use crate::types::analog::nature_rules::NatureRules;
use super::CarrierTyping;
use super::drives::DrivenBothWays;
use super::element_target::{DriveKind, DriveTarget, Element};
use crate::types::CheckedType;

/// What one module drives, so far: by carrier, where.
#[derive(Debug, Default)]
pub(in crate::types) struct DriveBook {
    /// The carriers a definition drives.
    pub(super) defined: BTreeMap<DeclarationId, Span>,
    /// The carriers a commit drives.
    pub(super) committed: BTreeMap<DeclarationId, Span>,
    /// The carriers handed to an `out` port of an instance, in source order, with where and in
    /// which file.
    pub(super) handed: Vec<(DeclarationId, Element, Span, crate::pom::FileId)>,
    /// The list `handed` by carrier: what the coverage of one carrier reads.
    pub(super) handed_carriers: super::book::HandedCarriers,
    /// The carriers whose connection to an `out` port was refused: the instance was to hold their drive.
    pub(super) refused_hand_overs: BTreeSet<DeclarationId>,
    /// The undelayed definitions in source order: the target, where, and the carriers its value
    /// reads (directly or through a `let`).
    loops: Vec<(DeclarationId, Span, BTreeSet<DeclarationId>)>,
    /// The drives of elements of arrays of carriers, and of parts of values: by carrier, element, how and where.
    pub(super) elements: Vec<(DeclarationId, Element, DriveKind, Span)>,
    /// The list `elements` by carrier: what the rules of one carrier read.
    pub(super) element_drives: super::book::ElementDrives,
    /// The carriers an undelayed definition drives: the definition gives the carrier its value from `(0, 0)`.
    pub(super) undelayed: BTreeSet<DeclarationId>,
    /// The elements of arrays of carriers an undelayed definition drives, by carrier, with where in source order: those
    /// elements have a value from `(0, 0)` on (`coverage.rs`).
    pub(super) defined_elements: super::book::DefinedElements,
}

impl DriveBook {
    /// Record a drive of `kind` of `element` of `carrier` at `span`, in the list and in its table by carrier.
    pub(super) fn drive_element(&mut self, carrier: DeclarationId, element: Element, kind: DriveKind, span: Span) {
        self.elements.push((carrier, element, kind, span));
        self.element_drives.drive(carrier, element, kind);
    }
}

impl CarrierTyping<'_, '_> {
    /// The carrier `place` names and the value type it holds, when this module may drive it;
    /// else `E0222` naming `what` and `None`.
    pub(super) fn drive_target(&mut self, place: BodyExpressionId, what: &str) -> Option<DriveTarget> {
        let written = self.written_target(place, what)?;
        let element = self.judged_element(place, written.carrier, written.element);
        Some(DriveTarget { element, ..written })
    }

    /// [`CarrierTyping::drive_target`] with the element as the place writes it, before generation is taken into account.
    fn written_target(&mut self, place: BodyExpressionId, what: &str) -> Option<DriveTarget> {
        let node = self.state.design.expression_node(place).clone();
        let file = self.file_of_expression(place);
        if self.names_a_range(place, what) {
            return None;
        }
        match &node.kind {
            BodyExpressionKind::Parenthesized(inner) => self.written_target(*inner, what),
            // a field of a bundle through the name it is bound to: read-only (§7 rule 13); one of a parameter is reported with the
            // other uses of its handle
            BodyExpressionKind::Index { .. } | BodyExpressionKind::Field { .. } if self.modules().is_field_of_a_bundle_reference(place) => {
                self.refuse_write_through_a_bound_bundle(place);
                None
            }
            BodyExpressionKind::Index { .. } | BodyExpressionKind::Field { resolution: PomResolution::Deferred(_) | PomResolution::Unresolved, .. } => {
                let target = self.projected_target(place, what)?;
                self.state.result.expressions[place.index()] = Some(target.held.clone());
                Some(target)
            }
            BodyExpressionKind::Field { .. } if let Some(found) = self.state.design.bundle_place(place).filter(|found| self.state.design.leaf_owner(found.declaration).is_some()) => {
                self.written_bundle_field(place, found, what)
            }
            BodyExpressionKind::Field { resolution: PomResolution::Declaration(item), .. } => self.written_member(place, *item, what),
            BodyExpressionKind::Path(path) => {
                let res = self.state.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution);
                let names_language_value = matches!(res, PomResolution::PreludeFamily { .. } | PomResolution::Ground) || self.state.design.language_items().primitive(res).is_some();
                if names_language_value {
                    self.coded(file, "E0222", node.span, format!("the target of a {what} is not a discrete carrier (§8.2.10)"), "not a carrier");
                    return None;
                }
                let PomResolution::Declaration(decl) = res else { return None };
                self.declared_target(place, decl, what)
            }
            _ => {
                self.coded(file, "E0222", node.span, format!("the target of a {what} is not a place (§8.2.10)"), "not a place");
                self.expressions().infer(place);
                None
            }
        }
    }

    /// The drive target of a field of a bundle port or signal, which is the carrier its leaf stands for (§7 rule 12);
    /// at an element of an array of bundles (`tx[k].a`) it is that element of the leaf, a place like `x[k]`.
    fn written_bundle_field(&mut self, place: BodyExpressionId, found: BundlePlace, what: &str) -> Option<DriveTarget> {
        if found.elements.is_empty() {
            return self.declared_target(place, found.declaration, what);
        }
        let target = self.projected_target(place, what)?;
        self.state.result.expressions[place.index()] = Some(target.held.clone());
        Some(target)
    }

    /// The drive target of a member `item` reached by the field `place`, which a parent never writes.
    fn written_member(&mut self, place: BodyExpressionId, item: DeclarationId, what: &str) -> Option<DriveTarget> {
        // a field of a bundle read through a handle: the handle is read-only (§7 rule 13), `generics` B's rule
        if matches!(&self.state.design.declaration_data(item).kind, DeclarationKind::Field(field) if field.direction.is_some()) {
            return None;
        }
        if let Some(reached) = self.modules().reached_drive_target(place, item) {
            return Some(reached);
        }
        let text = match self.state.design.declaration_data(item).kind {
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) => "a carrier of an instance",
            _ => "a member of an instance",
        };
        let message = format!("the target of a {what} is {text}: a parent never writes a child's drive (§8.2.10)");
        let (file, span) = (self.file_of_expression(place), self.state.design.expression_node(place).span);
        self.coded(file, "E0222", span, message, "a child's drive");
        None
    }

    /// Whether `place`, the target of a `what`, goes through a range of elements, which is their values and no place (§1.5.9):
    /// `E0222` then.
    pub(super) fn names_a_range(&mut self, place: BodyExpressionId, what: &str) -> bool {
        if !self.state.design.goes_through_a_range(place) {
            return false;
        }
        let (file, span) = (self.file_of_expression(place), self.state.design.expression_node(place).span);
        let message = format!("the target of a {what} is a range of elements, and a range index is not a place (§1.5.9): write each element it covers");
        self.coded(file, "E0222", span, message, "not a place");
        true
    }

    /// Refuses the write to `place`, a field of a bundle through the name it is bound to; one through a parameter is reported with
    /// the other uses of its handle.
    fn refuse_write_through_a_bound_bundle(&mut self, place: BodyExpressionId) {
        let parameter = self.modules().bound_bundle_root(place).is_some_and(|root| !self.modules().is_binding(root));
        if !parameter {
            self.modules().written_through_a_bundle(place);
        }
    }

    /// The target of a definition or a commit that names the port or signal `decl` (a path, or a field of a bundle:
    /// the leaf stands for it, §7 rule 12): the carrier and its value type, or `E0222`.
    fn declared_target(&mut self, place: BodyExpressionId, decl: DeclarationId, what: &str) -> Option<DriveTarget> {
        let node = self.state.design.expression_node(place).clone();
        let file = self.file_of_expression(place);
        let written = match &self.state.design.declaration_data(decl).kind {
            DeclarationKind::Port(p) => Some(p.value_type),
            DeclarationKind::Signal(s) => Some(s.value_type),
            _ => None,
        };
        // a carrier declared inside generation is the array of its elements to a place outside its loops (§8.2.23)
        let ty = match written {
            Some(written) => Some(self.port_type(written).map(|ty| self.modules().generated_read(place, decl, ty))?),
            None => None,
        };
        if let Some(why) = self.drive_owner(decl, ty.as_ref()).refusal() {
            return self.not_drivable(file, node.span, what, why);
        }
        match ty? {
            CheckedType::Carrier { value, .. } => {
                self.state.result.expressions[place.index()] = Some((*value).clone());
                Some(DriveTarget { carrier: decl, held: *value, element: Element::Whole, levels: Some(0), reached: false })
            }
            // an array of carriers written whole: the drive applies to each element (§5.1.8)
            array if array.is_carrier_element() && matches!(array.innermost(), CheckedType::Carrier { .. }) => {
                let held = array.read_value();
                self.state.result.expressions[place.index()] = Some(held.clone());
                Some(DriveTarget { carrier: decl, held, element: Element::Whole, levels: Some(array.array_levels()), reached: false })
            }
            _ => self.not_drivable(file, node.span, what, "no discrete carrier"),
        }
    }

    /// `place = value [after delay];`
    pub(in crate::types) fn definition(&mut self, data: &DefinitionData) {
        self.state.positions.note(data.value, 12, "a definition");
        if let Some(after) = data.after {
            self.state.positions.note(after, 12, "the delay of a definition's `after`");
        }
        self.definition_parts(data);
    }

    /// The parts of a definition, checked with the position recorded (`definition`).
    fn definition_parts(&mut self, data: &DefinitionData) {
        let place_span = self.state.design.expression_node(data.place).span;
        let file = self.file_of_expression(data.place);
        let target = self.drive_target(data.place, "definition");
        self.note_chosen_elements(data.place, "the index in the target of a definition");
        match &target {
            Some(target) => self.analog().check_drive_value(target, data.value, "E0337"),
            None => {
                self.expressions().infer(data.value);
            }
        }
        if let Some(after) = data.after {
            self.expressions().check_as(after, &CheckedType::F64, "E0433");
        }
        let Some(DriveTarget { carrier, element, levels, reached, .. }) = target else { return };
        if reached {
            return;
        }
        // a definition of a field drives some levels of its element: which ones two definitions share, and which keep the initial
        // value, the elaborator judges (§8.2.20, `field_definitions.rs`)
        let element = if levels.is_none() { Element::Unfolded } else { element };
        if element != Element::Whole || self.is_array_of_carriers(carrier) {
            return self.define_element(file, carrier, element, place_span, data.after.is_none());
        }
        if self.state.carriers.book.defined.insert(carrier, place_span).is_some() {
            let name = self.state.design.declaration_data(carrier).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
            self.coded(file, "E0335", place_span, format!("two definitions of `{name}` share a level (§8.2.20)"), "defined twice");
            return;
        }
        if data.after.is_none() {
            if self.has_initial(carrier) {
                let name = self.state.design.declaration_data(carrier).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
                self.coded(file, "E0338", place_span, format!("`{name}` has an initial value and an undelayed definition: the definition would replace it in the microstep that commits it (§8.2.21)"), "initial value under an undelayed definition");
            }
            let mut reads = BTreeSet::new();
            self.carrier_reads(data.value, &mut reads, &mut BTreeSet::new());
            self.state.carriers.book.loops.push((carrier, place_span, reads));
            self.state.carriers.book.undelayed.insert(carrier);
        }
    }

    /// A definition of one element of an array of carriers (`bits[0] = a`): `E0335` when another definition shares the
    /// element, `E0221` when a commit does (§5.2.4); a carrier with a definition of a part and an initial value
    /// is `E0338` once undelayed definitions cover every element (`coverage.rs`).
    fn define_element(&mut self, file: crate::pom::FileId, carrier: DeclarationId, element: Element, span: Span, undelayed: bool) {
        let name = self.state.design.declaration_data(carrier).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
        let shared = |kind: DriveKind, book: &DriveBook| book.element_drives.reaches(carrier, Some(element), Some(kind));
        if shared(DriveKind::Definition, &self.state.carriers.book) {
            self.coded(file, "E0335", span, format!("two definitions of `{name}` share an element (§8.2.20)"), "defined twice");
        } else if shared(DriveKind::Commit, &self.state.carriers.book) || (element != Element::Unfolded && self.state.carriers.book.committed.contains_key(&carrier)) {
            self.driven_both_ways(file, span, carrier, DrivenBothWays::Element);
        }
        // an initial value under a definition of some elements is the value of the others (§8.2.21, "on the levels defined"): `E0338` is raised once every element is defined (`coverage.rs`)
        if undelayed {
            self.state.carriers.book.defined_elements.define(carrier, element, span);
        }
        self.state.carriers.book.drive_element(carrier, element, DriveKind::Definition, span);
    }

    /// Whether `carrier` is declared an array of carriers: each element has a drive of its own, so a drive of the whole array
    /// is one of every element (§5.1.8, §8.2.20).
    pub(super) fn is_array_of_carriers(&mut self, carrier: DeclarationId) -> bool {
        let written = match &self.state.design.declaration_data(carrier).kind {
            DeclarationKind::Port(port) => port.value_type,
            DeclarationKind::Signal(signal) => signal.value_type,
            _ => return false,
        };
        matches!(self.port_type(written), Some(CheckedType::Array(..)))
    }

    /// Whether a port or a signal declares an initial value.
    pub(in crate::types) fn has_initial(&self, carrier: DeclarationId) -> bool {
        match &self.state.design.declaration_data(carrier).kind {
            DeclarationKind::Port(p) => p.default.is_some(),
            DeclarationKind::Signal(s) => s.initial_value.is_some(),
            _ => false,
        }
    }

    /// The discrete carriers `expr` reads, directly or through a `let`.
    pub(super) fn carrier_reads(&mut self, expr: BodyExpressionId, out: &mut BTreeSet<DeclarationId>, seen: &mut BTreeSet<BodyExpressionId>) {
        if !seen.insert(expr) {
            return;
        }
        let node = self.state.design.expression_node(expr);
        if let BodyExpressionKind::Path(path) = &node.kind
            && let Some(PomResolution::Declaration(d)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution)
        {
            if self.state.result.carriers.contains_key(&d) {
                out.insert(d);
            } else if let Some(init) = self.analog().binding_initial_value(d) {
                self.carrier_reads(init, out, seen);
            }
        }
        for child in crate::pom::BodyWalk::new(self.state.design).expression_children(&node.kind) {
            self.carrier_reads(child, out, seen);
        }
    }

    /// Whether `carrier` is a carrier of a nature with no `impl Resolve`: one drive, no combination (§5.2.1).
    fn is_one_driver_carrier(&self, carrier: DeclarationId) -> bool {
        matches!(self.state.result.carriers.get(&carrier).map(CheckedType::innermost), Some(CheckedType::Carrier { nature, value }) if NatureRules::of_carrier(&self.state.traits, *nature, value).one_driver)
    }

    /// `E0339` once per loop of undelayed definitions: a drive that depends on itself with no
    /// reaction and no `after` in between (§8.2.3).
    pub(in crate::types) fn definition_loops(&mut self) {
        let loops = std::mem::take(&mut self.state.carriers.book.loops);
        let targets: BTreeSet<DeclarationId> = loops.iter().map(|(target, _, _)| *target).collect();
        let edges: BTreeMap<DeclarationId, &BTreeSet<DeclarationId>> = loops.iter().map(|(target, _, reads)| (*target, reads)).collect();
        let mut graph = ReadGraph::default();
        for (target, reads) in edges {
            graph.add(target, reads.iter().copied().filter(|read| targets.contains(read)), "");
        }
        let loop_of: BTreeMap<DeclarationId, usize> = graph.loops().into_iter().enumerate().flat_map(|(index, held)| held.into_iter().map(move |target| (target, index))).collect();
        // the carriers of each loop, in the order their definitions are written
        let mut cycles: BTreeMap<usize, Vec<DeclarationId>> = BTreeMap::new();
        for (target, _, _) in &loops {
            if let Some(index) = loop_of.get(target) {
                cycles.entry(*index).or_default().push(*target);
            }
        }
        for (target, span, _) in &loops {
            // each loop is reported at the first of its definitions
            let Some(cycle) = loop_of.get(target).and_then(|index| cycles.remove(index)) else { continue };
            // a loop of resolved drives is left to relaxation (§8.2.3): only one through a one-driver carrier cannot settle
            if !cycle.iter().any(|carrier| self.is_one_driver_carrier(*carrier)) {
                continue;
            }
            let names: Vec<String> = cycle.iter().map(|d| format!("`{}`", self.state.design.declaration_data(*d).name.as_ref().map_or("", |n| n.text.as_str()))).collect();
            let file = self.state.design.declaration_data(*target).file;
            let message = format!("undelayed definitions of {} depend on each other: a loop through one-driver carriers (§8.2.3)", names.join(", "));
            self.state.diagnostics.report_distinct(file, Diagnostic::new("E0339", message, *span, "a loop of definitions"));
        }
    }
}
