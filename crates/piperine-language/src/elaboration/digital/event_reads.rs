//! An event read as a `bool` (part IV §13 rules 2 and 9, design D7): in a reaction body and in a
//! guard an `Event` says whether it fired in this microstep, and lowers to `fired(k)` of an event
//! `k` of the body (`Expr::Fired`). `k` is an event the body already holds with the same source and
//! no guard (the head's own, first) or a new one appended to the body's events and to no reaction's
//! `on`: its pin and its function run every microstep like any other, so `fired(k)` is always
//! current.
//!
//! A read whose event has a guard (`ev && g`, an edge's own `rise`/`fall` condition) appends its
//! event: two equal guards are two pins that fire together, never two different values.

use super::DigitalLowering;
use piperine_ir::{Event, EventSource, Expression, ExpressionId as LoweredExpr, IrOrigin, ValueType};

use super::elements::ElementLookup;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, BodyExpressionKind};
use crate::types::Builtin;

impl DigitalLowering<'_, '_, '_> {
    /// `expr`, an `Event` that the checker typed as a `bool` read (§13 rules 2 and 9): the
    /// disjunction, over the disjuncts of its event form, of `fired(k) && c` for each disjunct's
    /// event `k` and the continuous conjuncts `c` of its guard. `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_event_read(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> Option<LoweredExpr> {
        // `r.changed()` of a reference the run chose reads the change of the carrier it stands for (`references.rs`)
        if let BodyExpressionKind::MethodCall { receiver, .. } = self.state.design.expression_node(self.state.design.inside_parentheses(expr)).kind
            && self.state.types.builtin(self.state.design.inside_parentheses(expr)) == Some(Builtin::Changed)
            && let Some(read) = self.read_through_reference(scope, receiver, self.expression_origin(expr), Self::change_of_reference)
        {
            return read;
        }
        // `x[i].changed()` at an index only run time knows is not an event: it reads the element's change (CV-24)
        if let BodyExpressionKind::MethodCall { receiver: recv, .. } = &self.state.design.expression_node(self.state.design.inside_parentheses(expr)).kind.clone()
            && self.state.types.builtin(self.state.design.inside_parentheses(expr)) == Some(Builtin::Changed)
            && let ElementLookup::Found(element) = self.element_lookup(scope, *recv)
            && element.constant.is_none()
        {
            let origin = self.expression_origin(expr);
            return Some(self.element_changed(scope, element, origin));
        }
        // an `analog` block reads no event: one written there is a placement, held by a name or alone (§13 rules 8 and 10)
        if scope.analog.in_analog_block {
            let span = self.state.design.expression_node(expr).span;
            let message = "an `Event` read in an `analog` block: a block reads no event, and a `cross` or an `at` in it is a placement, held by a name or alone (§13 rules 8 and 10)".to_string();
            self.report(scope.values.file, Diagnostic::new("E0441", message, span, "read where no reaction waits"));
            return None;
        }
        if scope.digital.in_reaction && !self.judge_reaction_placement(expr) {
            return None;
        }
        // the event is read whole: the parts still to be taken are of the aggregate this read stands in the guard of
        let parts = std::mem::take(&mut scope.digital.event_parts);
        // an event is no code of the root that reads it: a body `let` in its guard or its argument is bound by none
        let root = std::mem::take(&mut scope.values.named);
        let disjuncts = self.disjuncts(scope, expr);
        scope.values.named = root;
        scope.digital.event_parts = parts;
        let disjuncts = disjuncts?;
        let mut arms = Vec::with_capacity(disjuncts.len());
        for disjunct in disjuncts {
            let guard = self.split_guard(&disjunct);
            let event = self.read_event(&disjunct.source, &guard.discrete, &disjunct.origin);
            arms.push(self.fired_arm(event, guard.continuous, disjunct.origin)?);
        }
        self.disjunction(&arms)
    }

    /// Judges the event `expr`, read or bound in a reaction body: a call of it that places an `at` in this instance is
    /// `E0350` (§13 rule 10, Appendix B.2.1, row 22). The check judges the calls that name their function; one the instance dispatches
    /// is judged here. Whether it stands.
    pub(super) fn judge_reaction_placement(&mut self, expr: BodyExpressionId) -> bool {
        let mut inside = vec![expr];
        crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(expr, &mut inside);
        let Some(placed) = inside.into_iter().find(|call| self.functions().places_at(*call)) else { return true };
        let node = self.state.design.expression_node(placed);
        let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
        let message = "this call places an `at` in a reaction body, which admits no instance (§13 rule 10, Appendix B.2.1, row 22)".to_string();
        self.report(file, Diagnostic::new("E0350", message, span, "an instance where none may be placed"));
        false
    }

    /// `fired(event) && c₁ && c₂ …`: the event fired and the continuous conjuncts of its guard
    /// hold (§13 rule 1). `None` only for an arm with no operand, which cannot happen.
    pub(super) fn fired_arm(&mut self, event: u32, continuous: Vec<LoweredExpr>, origin: IrOrigin) -> Option<LoweredExpr> {
        let fired = self.emit(Expression::Fired(event), ValueType::Bool, origin);
        let operands: Vec<LoweredExpr> = std::iter::once(fired).chain(continuous).collect();
        self.conjunction(&operands)
    }

    /// The event of the body that a read of `source` under the conjuncts `discrete` is: an unguarded one equal to it (§13 rule 2, the
    /// head's first), else one appended.
    pub(super) fn read_event(&mut self, source: &EventSource, discrete: &[LoweredExpr], origin: &IrOrigin) -> u32 {
        if discrete.is_empty()
            && let Some(held) = self.state.digital.structure.events.iter().position(|e: &Event| e.guard.is_none() && e.source == *source)
        {
            return held as u32;
        }
        self.add_event(source.clone(), discrete, origin.clone())
    }
}
