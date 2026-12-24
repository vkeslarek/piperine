//! Events (part IV §13): `CheckedType::Event`, the forms that make one (`changed`, `rise`,
//! `fall`, `cross`, `at`, `||`, `&&` with a guard), where one may stand (an event position: the
//! head of an `on`, a body `let`, the result of a module, the value of a function, an operand of
//! `||` or `&&` in one of these) and the heads of the reactions of a `digital` block.
//!
//! An `Event` has no `Repr`. Written where only a value may stand it is `E0441`; in a guard and in
//! a reaction body it reads as a `bool` that says whether it fired in the microstep (part IV §13
//! rules 2 and 9), recorded as an event read for the elaborator.

use crate::pom::{BodyArgument, BehaviorKind, BodyExpressionId, BodyExpressionKind, BodyStatementKind, BodyWalk, DeclarationId, DeclarationKind, LanguageItem};

use crate::types::check::TypeCheckContext;
use super::CarrierTyping;
use crate::types::{Builtin, Callee, CheckedType};

impl CarrierTyping<'_, '_> {
    /// `infer` of an expression written in an event position: an `Event` is allowed there.
    pub(in crate::types) fn infer_event_position(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        self.state.values.set_event_slot(expr);
        let found = self.expressions().infer(expr);
        if found == Some(CheckedType::Event) {
            self.note_event_element(expr);
        }
        found
    }

    /// Records the element of an array of carriers whose event the method call `event` is (`lines[k].rise()`) as chosen at elaboration
    /// (Appendix B.2.1, row 4), outside a reaction body, whose reads of an event name an element in the run.
    fn note_event_element(&mut self, event: BodyExpressionId) {
        let call = self.state.design.inside_parentheses(event);
        if let BodyExpressionKind::MethodCall { receiver, .. } = self.state.design.expression_node(call).kind
            && self.state.values.context() != TypeCheckContext::Reaction
        {
            self.note_chosen_elements(receiver, "the index of the element of an event");
        }
    }

    /// An `Event` typed where `expr` stands, outside an event position: where an event is read
    /// (a guard or a reaction body) it is a `bool` (§13 rules 2 and 9), anywhere else it is
    /// `E0441` (`E0354` when it is the Event result of a placement, §8.3.10). The type the
    /// expression then has is returned.
    pub(in crate::types) fn event_out_of_place(&mut self, expr: BodyExpressionId) -> CheckedType {
        if self.reads_events() {
            self.event_read_as_bool(expr)
        } else {
            if !self.modules().event_result_out_of_place(expr) {
                self.event_outside_a_position(expr);
            }
            CheckedType::Event
        }
    }

    /// Whether an `Event` stands for a `bool` here: inside a guard (§13 rule 9) and in a
    /// reaction body (§13 rule 2).
    pub(in crate::types) fn reads_events(&self) -> bool {
        self.state.values.in_guard() || self.state.values.context() == TypeCheckContext::Reaction
    }

    /// `expr`, an `Event`, read as a `bool`: whether it fired in this microstep (§13 rule 2). The
    /// read is recorded for the elaborator (`Types::event_read`).
    pub(in crate::types) fn event_read_as_bool(&mut self, expr: BodyExpressionId) -> CheckedType {
        self.state.result.event_reads.insert(expr);
        // what the read places is judged once every call has its callee (`E0350`, §13 rule 10, Appendix B.2.1, row 22)
        self.state.positions.note_reaction_event(expr);
        self.note_event_element(expr);
        CheckedType::Bool
    }

    /// `E0441` for an `Event` that stands where no event may and no read makes it a `bool`: it is
    /// never carried or stored (§13 rule 8).
    fn event_outside_a_position(&mut self, expr: BodyExpressionId) {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        let message = "an `Event` value outside an event position, a guard or a reaction body: an event is never carried or stored (§13 rule 8)".to_string();
        self.coded(file, "E0441", node.span, message, "an `Event` outside an event position");
    }

    /// `E0441` for an event read where a type other than `bool` is expected, a commit onto a
    /// carrier of another type (§13 rule 8; the read of §13 rule 2 is a `bool` only).
    pub(in crate::types) fn event_where_another_type_is_expected(&mut self, expr: BodyExpressionId, expected: &CheckedType) {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        let message = format!("an `Event` where a `{}` is expected: an event reads as a `bool` only, it is never carried or stored (§13 rules 2 and 8)", expected.name(self.state.design));
        self.coded(file, "E0441", node.span, message, "an `Event` where a value is expected");
    }

    /// `a || b` and `a && b`. `a || b` is an `Event` when both operands are, and `ev && guard`
    /// is an `Event` when `ev` is and `guard` is a `bool`; such an `Event` is judged where it
    /// stands, like any other. Otherwise both operands are `bool`.
    pub(in crate::types) fn logical(&mut self, whole: BodyExpressionId, is_and: bool, lhs: BodyExpressionId, rhs: BodyExpressionId) -> Option<CheckedType> {
        let in_event_position = self.state.values.event_slot() == Some(whole);
        let left = self.infer_event_position(lhs);
        // the right operand is the closure `|| rhs` of `LogicalOr` or `LogicalAnd` (H.10): a name it captures is no place (§1.5.12)
        let closure = self.state.design.expression_node(rhs).span;
        self.state.values.places.enter_closure(closure);
        // and its `return` and `?` leave that closure, whose result is the `Rhs` of the impl: `bool` for a `bool` and in a guard,
        // `Event` for `Event || Event`, found from the operand for a model's own type (§1.5.15)
        let result = match (is_and, &left) {
            (_, Some(CheckedType::Bool)) | (true, Some(CheckedType::Event)) => Some(CheckedType::Bool),
            (false, Some(CheckedType::Event)) => Some(CheckedType::Event),
            _ => None,
        };
        let outer = self.state.values.enter_operand_closure(result);
        let typed = self.logical_right(whole, (is_and, in_event_position), (lhs, rhs), left);
        let frame = self.state.values.leave_operand_closure(outer);
        self.state.values.places.leave_closure();
        if let Some(body) = self.state.result.expressions[rhs.index()].clone() {
            let (file, span) = (self.file_of_expression(rhs), self.state.design.expression_node(rhs).span);
            self.expressions().settle_frame((rhs, file, span), body, frame);
        }
        typed
    }

    /// The type of `a || b` or `a && b` once `a` has the type `left` and `b` is read as the closure it is.
    fn logical_right(&mut self, whole: BodyExpressionId, (is_and, in_event_position): (bool, bool), (lhs, rhs): (BodyExpressionId, BodyExpressionId), left: Option<CheckedType>) -> Option<CheckedType> {
        let file = self.file_of_expression(whole);
        let span = self.state.design.expression_node(whole).span;
        match (is_and, left) {
            (true, Some(CheckedType::Event)) => {
                let outer = self.state.values.replace_in_guard(true);
                self.expressions().check(rhs, &CheckedType::Bool);
                self.state.values.replace_in_guard(outer);
                self.state.positions.note(rhs, 22, "the guard of a reaction");
                Some(CheckedType::Event)
            }
            (false, Some(CheckedType::Event)) => {
                match self.infer_event_position(rhs) {
                    Some(CheckedType::Event) | None => {}
                    Some(other) => self.checker.mismatch(file, self.checker.state.design.expression_node(rhs).span, &CheckedType::Event, &other),
                }
                Some(CheckedType::Event)
            }
            // `bool && Event` in an event position says where the event goes (§13 rule 1); an operand that always leaves is no
            // event: it is an exit where the closure gives a `bool`, below (§1.5.16)
            (_, Some(CheckedType::Bool)) if in_event_position && !BodyWalk::new(self.state.design).always_leaves(rhs) => match self.infer_event_position(rhs) {
                Some(CheckedType::Event) if is_and => {
                    let message = "mismatched types: `bool` has no `LogicalAnd<Event>`, so `&&` does not apply to a `bool` and an `Event`: the event goes on the left, `ev && guard` (§13 rule 1, Appendix H.10)".to_string();
                    self.coded(file, "E0180", span, message, "an operator no `impl` gives");
                    None
                }
                Some(CheckedType::Event) => {
                    self.checker.mismatch(file, self.checker.state.design.expression_node(lhs).span, &CheckedType::Event, &CheckedType::Bool);
                    None
                }
                Some(CheckedType::Bool) => Some(CheckedType::Bool),
                Some(other) => {
                    self.checker.mismatch(file, self.checker.state.design.expression_node(rhs).span, &CheckedType::Bool, &other);
                    Some(CheckedType::Bool)
                }
                None => None,
            },
            (_, None) => {
                self.infer_event_position(rhs);
                None
            }
            // a struct, an enum or a type parameter takes `||` and `&&` from its `impl` of `LogicalOr` or `LogicalAnd` (H.10)
            (_, Some(ty)) if matches!(ty, CheckedType::Struct(_) | CheckedType::Enum(_) | CheckedType::Param(_)) => self.expressions().logical_operator_call(whole, is_and, &ty, rhs),
            (_, left) => {
                if let Some(other) = left.filter(|t| *t != CheckedType::Bool) {
                    self.checker.mismatch(file, self.checker.state.design.expression_node(lhs).span, &CheckedType::Bool, &other);
                }
                self.expressions().check(rhs, &CheckedType::Bool);
                Some(CheckedType::Bool)
            }
        }
    }

    /// `!` on an `Event`, `operand` the event: inside a guard or a reaction body the event reads
    /// as a `bool` and `!` is the ordinary one (§13 rules 2 and 9); anywhere else `E0180` naming the missing `Not` (§13
    /// rule 1).
    pub(in crate::types) fn negated_event(&mut self, whole: BodyExpressionId, operand: BodyExpressionId) -> Option<CheckedType> {
        if self.reads_events() {
            self.event_read_as_bool(operand);
            self.state.result.expressions[operand.index()] = Some(CheckedType::Bool);
            return Some(CheckedType::Bool);
        }
        let file = self.file_of_expression(whole);
        let span = self.state.design.expression_node(whole).span;
        let message = "mismatched types: `Event` has no `Not`, so `!` does not apply to it outside a guard or a reaction body (§13 rule 1, Appendix H.10)".to_string();
        self.coded(file, "E0180", span, message, "an operator no `impl` gives");
        None
    }

    /// `c.changed()` on a discrete carrier: an `Event`. On a node it is `E0230`.
    pub(in crate::types) fn changed_read(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, args: &[BodyArgument]) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        match self.modules().carrier_named(recv) {
            Some(CheckedType::Carrier { .. }) => {
                self.expressions().apply(expr, &[], args)?;
                self.expressions().receiver_once(recv);
                self.state.result.builtins.insert(expr, Builtin::Changed);
                Some(CheckedType::Event)
            }
            Some(CheckedType::Node(_)) => {
                self.coded(file, "E0230", span, "`changed()` applies to a discrete carrier: a node has no change (§5.3.2)".to_string(), "`changed()` on a node");
                None
            }
            other => self.no_carrier_impl((file, span), "changed", "Changes<V>", "E0230", other),
        }
    }

    /// The argument of `at`: a position of row 14 of T1, so one later than `discrete` is `E0442` (§13 rule 11), which the judge
    /// reports.
    pub(in crate::types) fn scheduled_time(&mut self, args: &[BodyArgument]) {
        if let Some(arg) = args.first() {
            self.state.positions.note(arg.value, 14, "the argument of `at`");
        }
    }

    /// Whether `expr`, through parentheses, is an `at` placed in an `analog` block, or a call of a `fn` that gives a `cross` or
    /// an `at`, which stands there as they do (§13 rule 10), or a `cross` a statement of one holds or a `let` of one names (§13 rule 8): its
    /// `Event` is no value out of place. A `cross` in any other expression of the block is judged as an edge is (§13 rule 22). A call
    /// the instance dispatches is one when some instance gives one: the elaborator judges the instance (`judge_unwatched_event`).
    pub(in crate::types) fn is_analog_event_placement(&self, expr: BodyExpressionId) -> bool {
        if self.state.values.context() != TypeCheckContext::Analog {
            return false;
        }
        let placed = self.state.design.inside_parentheses(expr);
        match self.state.result.callees.get(&placed) {
            Some(Callee::Core(LanguageItem::Cross)) => self.stands_whole_in_a_statement(placed),
            _ => self.state.result.event_sources().may_give(placed),
        }
    }

    /// Whether nothing but parentheses is written around `expr` in the statement that holds it, one of the block or of a loop or a
    /// branch in it, where it is not the value the inner block gives.
    fn stands_whole_in_a_statement(&self, expr: BodyExpressionId) -> bool {
        let design = self.state.design;
        let mut at = expr;
        while let Some(outer) = design.parent_expression(at) {
            if let Some(statement) = design.enclosing_statement(at) {
                return !matches!(design.statement_node(statement).kind, BodyStatementKind::Expression { semi: false, .. });
            }
            if !matches!(design.expression_node(outer).kind, BodyExpressionKind::Parenthesized(_)) {
                return false;
            }
            at = outer;
        }
        true
    }

    /// The `digital` block `behavior`: the head of each reaction is an `Event` (`E0430`), and a generation `for`/`if` around
    /// reactions is typed per iteration; a reaction body is typed by `reaction.rs`.
    pub(in crate::types) fn digital_block(&mut self, behavior: DeclarationId) {
        let block = self.state.design.declaration_data(behavior).clone();
        debug_assert!(matches!(&block.kind, DeclarationKind::Behavior(b) if b.kind == BehaviorKind::Digital));
        for child in block.children.iter().copied() {
            self.digital_item(child);
        }
    }

    /// One item of a `digital` block, or of a generation in it: a reaction, or a generation whose items are these.
    fn digital_item(&mut self, child: DeclarationId) {
        let item = self.state.design.declaration_data(child).clone();
        match &item.kind {
            DeclarationKind::Reaction(r) => self.reaction(&r.clone(), item.file),
            DeclarationKind::Generation(_) => self.modules().generation(child, true, |this, inner| this.carriers().digital_item(inner)),
            _ => {}
        }
    }
}
