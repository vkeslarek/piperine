//! Reactions (part IV §12.1): the head of an `on` is an `Event` (`E0430`), its body holds
//! value statements and commits `place <- value [after d];`. A commit has the targets of a
//! definition (`E0222`, `E0220`), the value type of its target (`E0432`) and an `f64` delay
//! (`E0433`); a carrier is driven by definitions or by commits of a module, never both (`E0221`).

use crate::pom::{BodyExpressionId, FileId, ReactionData};

use crate::types::check::TypeCheckContext;
use crate::types::stage::ReactionBody;
use super::CarrierTyping;
use super::drives::DrivenBothWays;
use super::element_target::{DriveKind, DriveTarget, Element};
use crate::types::CheckedType;

impl CarrierTyping<'_, '_> {
    /// `on head { body }`.
    pub(super) fn reaction(&mut self, reaction: &ReactionData, file: FileId) {
        let span = self.state.design.expression_node(reaction.event).span;
        self.state.positions.note(reaction.event, 20, "the event head of `on`");
        if !self.modules().refuse_chosen_event_head(reaction.event) {
            match self.infer_event_position(reaction.event) {
                Some(CheckedType::Event) | None => {}
                Some(other) => {
                    let message = format!("the head of `on` has type `{}`: it must be an `Event`; a `bool` alone is not an event (§12.1.10)", other.name(self.state.design));
                    self.coded(file, "E0430", span, message, "not an `Event`");
                }
            }
        }
        let design = self.state.design;
        ReactionBody::note(&mut self.state.positions, design, &reaction.body);
        let outer = self.state.values.replace_context(TypeCheckContext::Reaction);
        self.expressions().statements(&reaction.body.statements, Some(&CheckedType::Unit));
        self.state.values.set_context(outer);
    }

    /// `place <- value [after delay];`
    pub(in crate::types) fn commit(&mut self, file: FileId, span: crate::msl::Span, place: BodyExpressionId, value: BodyExpressionId, after: Option<BodyExpressionId>) {
        if self.state.values.context() != TypeCheckContext::Reaction {
            self.broken_invariant(file, span, "a commit outside a reaction body passed the placement check");
            return;
        }
        if self.names_a_range(place, "commit") {
            self.committed_value(file, None, value, after);
            return;
        }
        // a commit through a bound reference writes the carriers the reference may stand for (§3.1.6, P2.8), and one to an element
        // of a `let` of an array of carriers that element of the array it stands for, or the carrier written there
        if let Some(binding) = self.modules().reference_binding_named(place) {
            let places = self.modules().referenced_places(binding);
            self.commit_through_reference(file, place, places, value, after);
            return;
        }
        if self.names_through_a_let(place) {
            self.commit_through_reference(file, place, Some(vec![place]), value, after);
            return;
        }
        let place_span = self.state.design.expression_node(place).span;
        let target = self.drive_target(place, "commit");
        self.committed_value(file, target.as_ref(), value, after);
        if let Some(target) = target {
            self.record_commit(file, place_span, target);
        }
    }

    /// The value and the delay of a commit to `target`: a value the carrier holds, a delay in seconds.
    fn committed_value(&mut self, file: FileId, target: Option<&DriveTarget>, value: BodyExpressionId, after: Option<BodyExpressionId>) {
        match target {
            // §1 rule 9: a function value or a closure has no `Repr`, so no carrier holds one
            Some(_) if self.expressions().is_function_value(value) => {
                let found = self.expressions().infer(value).map_or_else(|| "a function value".to_string(), |t| t.name(self.state.design));
                let message = format!("`{found}` has no `Repr`: a carrier holds only a type that implements it (part I §2)");
                self.checker.coded(file, "E0112", self.checker.state.design.expression_node(value).span, message, "no `Repr`");
            }
            Some(target) => self.analog().check_drive_value(target, value, "E0432"),
            None => {
                self.expressions().infer(value);
            }
        }
        if let Some(after) = after {
            self.expressions().check_as(after, &CheckedType::F64, "E0433");
        }
    }

    /// A commit written through a reference, the place `place`: each carrier the reference may stand for, one of `places`, is a
    /// target of the commit.
    fn commit_through_reference(&mut self, file: FileId, place: BodyExpressionId, places: Option<Vec<BodyExpressionId>>, value: BodyExpressionId, after: Option<BodyExpressionId>) {
        let Some(targets) = places.and_then(|places| self.referenced_targets(place, &places)) else {
            let span = self.state.design.expression_node(place).span;
            // a name bound to what is no carrier was refused where it is bound
            if self.state.diagnostics.count() == 0 {
                let message = "a commit through a reference whose carrier is computed: a carrier is named, or chosen by an `if`, a `match`, a `loop` or a function that gives it with no recursion (§1.4.7, §3.1.5)".to_string();
                self.coded(file, "E0133", span, message, "no carrier named");
            }
            self.committed_value(file, None, value, after);
            return;
        };
        self.committed_value(file, targets.first().map(|(_, target)| target), value, after);
        self.drives_with_the_same_impl(&targets, value);
        if let Some((_, target)) = targets.first() {
            self.state.result.expressions[place.index()] = Some(target.held.clone());
        }
        for (arm, target) in targets {
            let arm_span = self.state.design.expression_node(arm).span;
            self.record_commit(file, arm_span, target);
        }
    }

    /// Every resolved carrier of `targets` is driven with the `impl Resolve` the value `value` picked for the first: the reference has
    /// one type, so they are carriers of one nature (§5.2.15).
    fn drives_with_the_same_impl(&mut self, targets: &[(BodyExpressionId, DriveTarget)], value: BodyExpressionId) {
        let Some(picked) = self.state.result.drive_impl(value) else { return };
        for (_, target) in targets.iter().skip(1) {
            self.state.result.carrier_drive_impls.entry(target.carrier).or_default().push(picked);
        }
    }

    /// The target each of `places` is for a commit written at `written`, with the place; one that may not be driven is reported and
    /// left out. `None` when a place names an element of an array of carriers that is not known where it is written.
    fn referenced_targets(&mut self, written: BodyExpressionId, places: &[BodyExpressionId]) -> Option<Vec<(BodyExpressionId, DriveTarget)>> {
        let mut targets = Vec::new();
        for place in places.iter().copied() {
            let found = if self.is_written_array(place) {
                self.targets_through_a_let(written, place, "commit")?
            } else if self.names_through_a_let(place) {
                self.targets_through_a_let(place, place, "commit")?
            } else {
                self.drive_target(place, "commit").into_iter().collect()
            };
            targets.extend(found.into_iter().map(|target| (place, target)));
        }
        Some(targets)
    }

    /// Records the commit of `target`, written at `place_span`, and refuses it where the carrier has a definition (§5.2,
    /// §8.2.20).
    fn record_commit(&mut self, file: FileId, place_span: crate::msl::Span, target: DriveTarget) {
        let DriveTarget { carrier, element, reached, .. } = target;
        if reached {
            return;
        }
        let by_element = element != Element::Whole || self.is_array_of_carriers(carrier);
        let element_defined = self.state.carriers.book.element_drives.reaches(carrier, Some(element), Some(DriveKind::Definition));
        if by_element || self.state.carriers.book.element_drives.reaches(carrier, None, Some(DriveKind::Definition)) {
            if element_defined || (self.state.carriers.book.defined.contains_key(&carrier) && element == Element::Whole) {
                self.driven_both_ways(file, place_span, carrier, DrivenBothWays::Element);
            }
            if by_element {
                self.state.carriers.book.drive_element(carrier, element, DriveKind::Commit, place_span);
                return;
            }
        }
        if self.state.carriers.book.defined.contains_key(&carrier) {
            self.driven_both_ways(file, place_span, carrier, DrivenBothWays::Carrier);
        }
        self.state.carriers.book.committed.entry(carrier).or_insert(place_span);
    }
}
