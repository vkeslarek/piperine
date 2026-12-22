//! The `let`s a loop that stays a loop assigns (§14.2.3, §11 rule 12): code that stands alone reads a block-local `let` as the
//! value it holds, and a `while`, a `loop` or a `for` over a run-time range has no value to name without its iterations.
//! Where the loop ends, it is *replayed*: lowered again in a scope whose locals are real, the `let`s it assigns bound there as
//! locals that start from the value they held before the loop, and every `let` outside it read as its value. A `let` the loop
//! assigned then holds a block, `{ let m = <before>; <the loop>; m }`, which runs as written wherever it is read, and a `ddx`
//! of it is the tangent of that block (the tangent statements of the loop, `Differentiation`). The loop is one statement that
//! assigns its `let`s, held as an assignment is: under the arms of an `if` or `match` the block where they hold and the value
//! before where they do not, so the `let` holds the chain of the statements that assign it, in their control structure.
//!
//! A `loop` that gives a value by `break` is replayed the same way, the block's value the loop itself: a read of the loop where
//! code stands alone (`m = loop { .. }` or a `let` bound to it, then `ddx(m, ..)`) is that block (`HeldLoopValue`).
//!
//! The block binds locals of its own, so it is read only where the code may bind them: the argument of a `ddx` the `analog`
//! block holds. Anywhere else (the input of a core module) the read is refused by the diagnostic the assignment would have
//! been refused with (`E0416`), and so is a loop whose replay cannot be lowered.

use super::state::HeldLoopValue;
use super::ValueLowering;
use piperine_ir::{Expression, ExpressionId as LoweredExpr, Statement};

use crate::elaboration::analog::AnalogLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DesignDiagnostic};
use crate::types::CheckedType;

impl ValueLowering<'_, '_, '_> {
    /// Holds what the loop `looped` left in each `let` it assigned, when it is the outermost loop being lowered and has ended.
    /// A loop that cannot be replayed leaves them refused when read, by the diagnostic of the assignment.
    pub(super) fn hold_loop_assignments(&mut self, scope: &mut ElaboratorScope, looped: BodyExpressionId, lowered: bool) {
        if !scope.values.loops.is_empty() || scope.values.in_replay {
            return;
        }
        let assigned: Vec<DeclarationId> = std::mem::take(&mut scope.values.loop_assigned).into_iter().filter(|(_, refused)| !refused).map(|(binding, _)| binding).collect();
        if !lowered || scope.digital.no_locals || (assigned.is_empty() && !self.replays_break_value(looped)) {
            return;
        }
        let reported = self.state.diagnostics.len();
        if self.replay_loop(scope, looped, &assigned).is_none() {
            self.state.diagnostics.truncate(reported);
        }
    }

    /// Whether `looped` is a `loop` that assigns and gives a value by `break`: a read of it where code stands alone is its
    /// replay, not the loop lowered there, which would read the `let`s it assigns as they were bound.
    pub(super) fn replays_break_value(&self, looped: BodyExpressionId) -> bool {
        let BodyExpressionKind::Loop { body } = &self.state.design.expression_node(looped).kind else { return false };
        !matches!(self.typed(looped), Some(CheckedType::Never | CheckedType::Unit)) && self.assigns_in(body)
    }

    /// The value the `loop` `looped` gives by `break`, read where code stands alone: its replay, where locals may be bound.
    /// `None` after `E0416` where none may be, or for a loop whose replay could not be built.
    pub(super) fn read_loop_value(&mut self, scope: &ElaboratorScope, looped: BodyExpressionId) -> Option<LoweredExpr> {
        match scope.values.loop_values.get(&looped) {
            Some(held) if scope.values.may_bind_locals => Some(held.value),
            _ => {
                let refusal = self.loop_value_refusal(scope, looped);
                for found in refusal {
                    if !self.state.diagnostics.contains(&found) {
                        self.state.diagnostics.push(found);
                    }
                }
                None
            }
        }
    }

    /// The diagnostics a read of the value of the `loop` `looped` is refused by where it cannot be named (`E0416`).
    fn loop_value_refusal(&mut self, scope: &ElaboratorScope, looped: BodyExpressionId) -> Vec<DesignDiagnostic> {
        let reported = self.state.diagnostics.len();
        let span = self.state.design.expression_node(looped).span;
        let message = "the value this `loop` gives by `break` cannot be named for code that stands alone, which has no local to run the loop in (§11 rule 12, §14.2.3)".to_string();
        self.report(scope.values.file, Diagnostic::new("E0416", message, span, "the value of a loop that is not unrolled"));
        self.state.diagnostics.split_off(reported)
    }

    /// Whether the `let` `binding` holds a value a replay can bind to a local: no sequence, text, node or `Option`. A function
    /// value is bound like an `f64`: the tangent of what it captured is carried through the loop as the tangent of any local.
    fn can_replay(&self, binding: DeclarationId) -> bool {
        !self.is_sequence_binding(binding) && !self.typed_local(binding).is_some_and(|ty| matches!(ty, CheckedType::Str | CheckedType::Node(_) | CheckedType::AnyNode) || ty.is_optional(self.state.design))
    }

    /// The replay of the loop `looped` over the `let`s `assigned`; `None` after a diagnostic or a form it cannot hold.
    fn replay_loop(&mut self, scope: &mut ElaboratorScope, looped: BodyExpressionId, assigned: &[DeclarationId]) -> Option<()> {
        if !assigned.iter().all(|binding| self.can_replay(*binding)) {
            return None;
        }
        let mut initial = Self::alone(scope);
        // the params of a closure a start holds take the ids after the table's own, which the start declares
        let own = scope.values.locals.len();
        initial.values.locals = scope.values.locals.clone();
        let mut starts = Vec::new();
        for binding in assigned {
            starts.push((*binding, self.value_before(&mut initial, *binding)?));
        }
        let added = own..initial.values.locals.len();
        if !added.clone().all(|local| starts.iter().any(|(_, start)| self.binds_only_closure_params(*start, local..local + 1))) {
            return None;
        }
        let mut replay = Self::alone(scope);
        replay.digital.no_locals = false;
        replay.values.in_replay = true;
        replay.values.inline_lets = false;
        replay.values.may_bind_locals = true;
        replay.values.locals = initial.values.locals.clone();
        let mut statements = Vec::new();
        let mut bound = Vec::new();
        let mut befores = Vec::new();
        for (binding, initial_value) in starts {
            let local = self.bind_local(&mut replay, binding)?;
            let span = self.state.design.declaration_data(binding).span;
            self.bind_let(&mut replay, &mut statements, local, initial_value, span);
            bound.push((binding, local));
            befores.push(initial_value);
        }
        let origin = self.expression_origin(looped);
        let ran = self.lower_expression(&mut replay, looped)?;
        statements.extend(std::mem::take(&mut replay.values.pending));
        let before_loop = self.replays_break_value(looped).then(|| statements.clone());
        statements.push(self.statement(Statement::Expression(ran)));
        // the loop runs only where the arms it sits in hold, as an assignment there does (`assignments.rs`, `under_arms`)
        let span = self.state.design.expression_node(looped).span;
        let guard = self.analog().standalone_guard(scope, span, "an assignment")?;
        scope.adopt_standalone(&mut initial);
        scope.adopt_standalone(&mut replay);
        for ((binding, local), before) in bound.into_iter().zip(befores) {
            let value_type = replay.values.locals[local as usize].value_type.clone();
            let read = self.emit(Expression::Local(local), value_type.clone(), origin.clone());
            let ran = self.emit(Expression::Block { statements: statements.clone(), value: Some(read) }, value_type.clone(), origin.clone());
            let held = match guard {
                Some(condition) => self.emit(Expression::If { condition, then: ran, otherwise: before }, value_type, origin.clone()),
                None => ran,
            };
            let refusals = scope.values.unreadable.remove(&binding).unwrap_or_default();
            scope.values.assigned_values.insert(binding, held);
            scope.values.replay_held.insert(binding, refusals);
        }
        scope.values.locals = replay.values.locals;
        if let Some(before_loop) = before_loop {
            let value_type = self.type_of(ran);
            let value = self.emit(Expression::Block { statements: before_loop, value: Some(ran) }, value_type, origin);
            let refusals = self.loop_value_refusal(scope, looped);
            scope.values.loop_values.insert(looped, HeldLoopValue { value, refusals });
        }
        Some(())
    }

    /// A scope that reads what `scope` names where code stands alone, as a value the loop's assignments are read in.
    fn alone(scope: &ElaboratorScope) -> ElaboratorScope {
        let mut standalone = AnalogLowering::standalone_scope(scope);
        standalone.analog.differentiated = true;
        standalone.analog.value_input = true;
        standalone.analog.read_limit_sites = true;
        standalone
    }

    /// Refuses the read of a `let` whose held value binds locals, where none may be bound, by the diagnostics of the
    /// assignment that made it (`E0416`).
    pub(super) fn refuse_replay(&mut self, scope: &ElaboratorScope, binding: DeclarationId) -> Option<LoweredExpr> {
        for refusal in scope.values.replay_held.get(&binding).cloned().unwrap_or_default() {
            if !self.state.diagnostics.contains(&refusal) {
                self.state.diagnostics.push(refusal);
            }
        }
        None
    }
}
