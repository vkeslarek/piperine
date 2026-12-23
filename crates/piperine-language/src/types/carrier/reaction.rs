//! Reactions (part IV §12.1): the head of an `on` is an `Event` (`E0430`), its body holds
//! value statements and commits `place <- value [after d];`. A commit has the targets of a
//! definition (`E0222`, `E0220`), the value type of its target (`E0432`) and an `f64` delay
//! (`E0433`); a carrier is driven by definitions or by commits of a module, never both (`E0221`).

use crate::refusal::forms::{AnalogForm, ValueForm};
use crate::pom::{BodyExpressionId, DeclarationId, FileId, ReactionData};

use crate::types::check::TypeCheckContext;
use crate::types::stage::ReactionBody;
use super::CarrierTyping;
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
            self.refuse(file, span, AnalogForm::CommitOutsideReactionBody);
            return;
        }
        // a commit through a bound reference writes the carriers the reference may stand for (§3.1.6, P2.8), and one to an element
        // of a `let` of an array of carriers that element of the array it stands for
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
        let Some(targets) = places.and_then(|places| self.referenced_targets(&places)) else {
            let span = self.state.design.expression_node(place).span;
            self.refuse(file, span, ValueForm::ReferenceOfUnknownCarriers);
            self.committed_value(file, None, value, after);
            return;
        };
        self.committed_value(file, targets.first().map(|(_, target)| target), value, after);
        if let Some((_, target)) = targets.first() {
            self.state.result.expressions[place.index()] = Some(target.held.clone());
        }
        for (arm, target) in targets {
            let arm_span = self.state.design.expression_node(arm).span;
            self.record_commit(file, arm_span, target);
        }
    }

    /// The target each of `places` is for a commit, with the place; one that may not be driven is reported and left out. `None` when
    /// a place names an element of an array of carriers that is not known where it is written.
    fn referenced_targets(&mut self, places: &[BodyExpressionId]) -> Option<Vec<(BodyExpressionId, DriveTarget)>> {
        let mut targets = Vec::new();
        for place in places.iter().copied() {
            let found = if self.names_through_a_let(place) { self.targets_through_a_let(place, "commit")? } else { self.drive_target(place, "commit").into_iter().collect() };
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
        let element_defined = self.state.carriers.book.element_drives.reaches(carrier, Some(element), Some(DriveKind::Definition));
        if element != Element::Whole || self.state.carriers.book.element_drives.reaches(carrier, None, Some(DriveKind::Definition)) {
            if element_defined || (self.state.carriers.book.defined.contains_key(&carrier) && element == Element::Whole) {
                let name = self.state.design.declaration_data(carrier).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
                self.coded(file, "E0221", place_span, format!("`{name}` has a definition and a commit of one element in one module: an element is driven by one or the other (§5.2, §8.2.20)"), "definition and commit");
            }
            if element != Element::Whole {
                self.state.carriers.book.drive_element(carrier, element, DriveKind::Commit, place_span);
                return;
            }
        }
        if self.state.carriers.book.defined.contains_key(&carrier) {
            let name = self.state.design.declaration_data(carrier).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
            self.coded(file, "E0221", place_span, format!("`{name}` has a definition and a commit in one module: a carrier is driven by one or the other (§5.2, §8.2.20)"), "definition and commit");
        }
        self.state.carriers.book.committed.entry(carrier).or_insert(place_span);
    }
}
