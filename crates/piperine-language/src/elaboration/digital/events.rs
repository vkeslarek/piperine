//! Events and the heads of reactions (part IV §12.1, §13).
//!
//! A head is put in disjunctive form, `d₁ || d₂ || …`, each `dₖ` an event source and its guard.
//! `c.changed()` is `Changed(c)`; `c.rise()` and `c.fall()` are `std` methods (`std/values.msl`, §22.1) whose bodies
//! `c.changed() && ..` are inlined like any method that returns an `Event`.
//!
//! `cross(a, b)` is `Cross(e)`, `e` the potential of the branch its carriers name, and `at(t)` is `At(t)`. A guard `ev && g₁ && g₂` is split at its
//! top-level `&&` into conjuncts, each lowered on its own: one that reads a probe, `now()` or
//! `is_static()` is **continuous** and becomes an `if` around the reaction's body (ABI
//! §7.2: only the discrete part of a guard is a discrete function), and so does one after it that may fail,
//! which is read only where it holds; the others stay on the event.
//!
//! | Head | Reactions |
//! | --- | --- |
//! | no disjunct has a continuous conjunct | one, on every disjunct's event |
//! | one disjunct, with continuous conjuncts | one, its body under `if` |
//! | several disjuncts, one with continuous conjuncts | one, on every disjunct's event, its body under `(fired(e₁) && c₁) \|\| (fired(e₂) && c₂) …` |
//!
//! A `ttol` or `etol` of `cross` is `None`, a constant or a param, lowered onto the event;
//! one of a later stage is `E0188` (§13 rule 21).
//!
//! Continuity is read off the lowered IR (an expression is continuous when it reads a probe, a
//! branch flow, `time()`, `static()`, `gmin()` or `source_scale()`, directly or through an operand
//! or a function), so a value input of a hoisted module is judged by what its caller gave.

use super::DigitalLowering;
use piperine_ir::{BinaryOp, Event, EventSource, Expression, ExpressionId as LoweredExpr, IrOrigin, DigitalReaction, Statement, ValueType};

use super::elements::ElementLookup;
use super::event_values::EventPart;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::operand_exits::HeldOperand;
use crate::elaboration::value::optional_inputs::OptionalInputRead;
use crate::pom::{BinaryOperator, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, LanguageItem, PomResolution, BodyStatementId, BodyWalk};
use crate::types::{Builtin, Callee};

/// One disjunct of a head: what fires it, and its guard.
pub(in crate::elaboration) struct Disjunct {
    /// What fires it.
    pub(in crate::elaboration) source: EventSource,
    /// The conjuncts of its guard. One that may fail is read only where the ones before it hold (§1.5.19), and the choices that lead
    /// to it are before it.
    conjuncts: Vec<Conjunct>,
    /// Where it is written.
    pub(in crate::elaboration) origin: IrOrigin,
}

impl Disjunct {
    /// The event of `source`, with no guard.
    fn of(source: EventSource, origin: IrOrigin) -> Disjunct {
        Disjunct { source, conjuncts: Vec::new(), origin }
    }
}

/// One conjunct of a guard.
pub(in crate::elaboration) struct Conjunct {
    /// The lowered `bool`.
    value: LoweredExpr,
    /// Whether it reads a probe, `now()` or `is_static()`, or binds or reads a local: it is then read in the body.
    in_body: bool,
}

/// The guard of a disjunct split in two.
pub(super) struct SplitGuard {
    /// The conjuncts the event holds.
    pub(super) discrete: Vec<LoweredExpr>,
    /// The conjuncts read in the body: the `if` around it.
    pub(super) continuous: Vec<LoweredExpr>,
}

impl DigitalLowering<'_, '_, '_> {
    /// The `digital` blocks of `module`, read in `scope`: their reactions, in source order.
    pub(in crate::elaboration) fn lower_digital(&mut self, scope: &mut ElaboratorScope, module: DeclarationId) {
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return };
        for block in data.behaviors.clone() {
            let decl = self.state.design.declaration_data(block).clone();
            let DeclarationKind::Behavior(behavior) = &decl.kind else { continue };
            if behavior.kind != crate::pom::BehaviorKind::Digital {
                continue;
            }
            for (child, iteration) in self.structure().digital_sequence(&decl.children) {
                if !matches!(self.state.design.declaration_data(child).kind, DeclarationKind::Reaction(_)) {
                    continue;
                }
                // a reaction made by a generation `for` reads its loop variables as the constants of its iteration
                self.enter_iteration(scope, &iteration);
                // a site a reaction is the first to read keeps its inputs over the body's locals, not the reaction's
                let parked = self.park_body_locals(scope);
                let undifferentiated = std::mem::take(&mut self.state.analog.undifferentiated);
                self.lower_reaction(scope, child);
                self.state.analog.undifferentiated = undifferentiated;
                self.unpark_body_locals(scope, parked);
                crate::elaboration::elaborator::Elaboration::leave_iteration(scope, &iteration);
            }
        }
    }

    /// `on head { body }`: its events and one reaction, or one reaction per disjunct (see the
    /// table of this module).
    fn lower_reaction(&mut self, scope: &ElaboratorScope, reaction: DeclarationId) {
        let data = self.state.design.declaration_data(reaction).clone();
        let DeclarationKind::Reaction(r) = &data.kind else { return };
        let origin = self.state.locator.declaration(reaction);
        let mut head = ElaboratorScope::sub_scope(scope);
        let Some(disjuncts) = self.disjuncts(&mut head, r.event) else { return };
        let guarded: Vec<(Disjunct, SplitGuard)> = disjuncts.into_iter().map(|disjunct| {
            let guard = self.split_guard(&disjunct);
            (disjunct, guard)
        }).collect();
        // a reaction with nothing to do is declared only where its trigger is seen by itself (§17.2 rule 2): a `cross`, whose
        // located crossings are time points, a guard that probes, or a trigger that can fault
        // one written with nothing to do stays as written
        let droppable = !r.body.statements.is_empty() && guarded.iter().all(|(disjunct, _)| !self.is_seen_by_itself(disjunct));
        // every guard has taken its derivatives (`AnalogLowering::lower_guard_tests`): what is recorded from here on is of the body
        self.state.analog.undifferentiated.clear();
        let split = guarded.len() > 1 && guarded.iter().any(|(_, guard)| !guard.continuous.is_empty());
        if !split {
            let events = self.state.digital.structure.events.len();
            let mut on = Vec::new();
            let mut wrap = Vec::new();
            for (disjunct, guard) in guarded {
                wrap.extend(guard.continuous);
                on.push(self.add_event(disjunct.source, &guard.discrete, disjunct.origin));
            }
            if let Some(stmts) = self.reaction_body(&mut head, &r.body.statements, &wrap) {
                if droppable && self.does_nothing(&stmts) {
                    self.state.digital.structure.events.truncate(events);
                    return;
                }
                self.state.digital.structure.reactions.push(DigitalReaction { on, statements: stmts, locals: head.values.locals, origin });
            }
            return;
        }
        // One reaction on every disjunct's event, run once per microstep whichever fired (ABI
        // §8.5), its body under `(fired(e₁) && c₁) || (fired(e₂) && c₂) || …`: `cₖ` the disjunct's
        // continuous conjuncts.
        let mut on = Vec::new();
        let mut arms = Vec::new();
        for (disjunct, guard) in guarded {
            let event = self.add_event(disjunct.source, &guard.discrete, disjunct.origin.clone());
            on.push(event);
            if let Some(arm) = self.fired_arm(event, guard.continuous, disjunct.origin) {
                arms.push(arm);
            }
        }
        let guard = self.disjunction(&arms);
        let mut body = ElaboratorScope::sub_scope(scope);
        body.values.position = crate::types::PositionRow::numbered(22);
        // the guards run in the body, so what they bind is among its locals, first
        body.values.locals = std::mem::take(&mut head.values.locals);
        if let Some(stmts) = self.reaction_body_under(&mut body, &r.body.statements, |_| guard) {
            self.state.digital.structure.reactions.push(DigitalReaction { on, statements: stmts, locals: body.values.locals, origin });
        }
    }

    /// Whether the trigger `disjunct` is observed whatever the reaction does.
    fn is_seen_by_itself(&mut self, disjunct: &Disjunct) -> bool {
        let fired = match disjunct.source {
            EventSource::Cross { .. } => true,
            EventSource::At(instant) => self.can_fault(instant),
            EventSource::Changed(_) | EventSource::ParamChanged(_) | EventSource::Settle | EventSource::ElementChanged { .. } => false,
        };
        fired || disjunct.conjuncts.iter().any(|conjunct| self.continuous(conjunct.value) || self.can_fault(conjunct.value))
    }

    /// Whether running `statements` does nothing: none is left but values of no effect, as the arm a decided condition
    /// leaves behind (§11 rule 3).
    fn does_nothing(&self, statements: &[piperine_ir::StatementId]) -> bool {
        statements.iter().all(|statement| matches!(self.state.builder.statement_kind(*statement), Some(Statement::Expression(value)) if self.is_nothing(*value)))
    }

    /// Whether evaluating `value` does nothing: the unit value, or a block of statements that do nothing.
    fn is_nothing(&self, value: LoweredExpr) -> bool {
        match self.state.builder.expression_kind(value) {
            Some(Expression::Unit) => true,
            Some(Expression::Block { statements, value }) => crate::stack::Stack::deep(|| self.does_nothing(statements) && value.is_none_or(|value| self.is_nothing(value))),
            _ => false,
        }
    }

    /// The guard of `disjunct` split at the first conjunct that is read in the body. One after it stays on the event only when
    /// reading it cannot fail: the others are read only where the ones before them hold, so they follow into the body.
    pub(super) fn split_guard(&mut self, disjunct: &Disjunct) -> SplitGuard {
        let mut split = SplitGuard { discrete: Vec::new(), continuous: Vec::new() };
        for conjunct in &disjunct.conjuncts {
            let follows = !split.continuous.is_empty() && self.can_fault(conjunct.value);
            let part = if conjunct.in_body || follows { &mut split.continuous } else { &mut split.discrete };
            part.push(conjunct.value);
        }
        split
    }

    /// Add the event of `source` guarded by the conjunction of `discrete`: its index.
    pub(super) fn add_event(&mut self, source: EventSource, discrete: &[LoweredExpr], origin: IrOrigin) -> u32 {
        let guard = self.conjunction(discrete);
        self.state.digital.structure.events.push(Event { source, guard, origin });
        self.state.digital.structure.events.len() as u32 - 1
    }

    /// `a && b && …` over lowered `bool`s, left to right. `None` for no operand.
    pub(in crate::elaboration) fn conjunction(&mut self, operands: &[LoweredExpr]) -> Option<LoweredExpr> {
        let mut iter = operands.iter().copied();
        let first = iter.next()?;
        let first = self.own_copy(first);
        Some(iter.fold(first, |acc, next| {
            let next = self.own_copy(next);
            let origin = self.ir_origin(next);
            self.emit(Expression::Binary { operator: BinaryOp::And, left: acc, right: next }, ValueType::Bool, origin)
        }))
    }

    /// `a || b || …` over lowered `bool`s, left to right. `None` for no operand.
    pub(in crate::elaboration) fn disjunction(&mut self, operands: &[LoweredExpr]) -> Option<LoweredExpr> {
        let mut iter = operands.iter().copied();
        let first = iter.next()?;
        Some(iter.fold(first, |acc, next| {
            let origin = self.ir_origin(next);
            self.emit(Expression::Binary { operator: BinaryOp::Or, left: acc, right: next }, ValueType::Bool, origin)
        }))
    }

    /// The origin an expression already added was given.
    fn ir_origin(&self, expr: LoweredExpr) -> IrOrigin {
        self.state.values.expression_origins[expr.index()].clone()
    }

    /// The body of a reaction in `scope`, under `if c₁ && c₂ …` when `wrap` holds continuous
    /// conjuncts. `None` after a diagnostic.
    fn reaction_body(&mut self, scope: &mut ElaboratorScope, stmts: &[BodyStatementId], wrap: &[LoweredExpr]) -> Option<Vec<piperine_ir::StatementId>> {
        self.reaction_body_under(scope, stmts, |this| this.conjunction(wrap))
    }

    /// The body of a reaction in `scope`, under `if cond` when `condition`, run once the body is
    /// lowered, gives one. `None` after a diagnostic.
    fn reaction_body_under(&mut self, scope: &mut ElaboratorScope, stmts: &[BodyStatementId], condition: impl FnOnce(&mut Self) -> Option<LoweredExpr>) -> Option<Vec<piperine_ir::StatementId>> {
        scope.digital.in_reaction = true;
        scope.values.named.open_root(scope.values.locals.len());
        let lowered = self.values().lower_statements(scope, stmts);
        scope.values.named.close();
        let (mut lowered, value) = lowered?;
        if let Some(value) = value {
            lowered.push(self.statement(Statement::Expression(value)));
        }
        let lowered = self.analog().differentiate_statements(scope, lowered)?;
        let Some(cond) = condition(self) else { return Some(lowered) };
        let origin = self.ir_origin(cond);
        let then = self.emit(Expression::Block { statements: lowered, value: None }, ValueType::Unit, origin.clone());
        let otherwise = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
        let whole = self.emit(Expression::If { condition: cond, then, otherwise }, ValueType::Unit, origin);
        Some(vec![self.statement(Statement::Expression(whole))])
    }

    /// Judges the event `placed`, which no reaction watches, as a watched one is judged (§13 rule 10): the tolerances of a `cross`
    /// (`E0510`), and what a `fn` that places one computes. It leaves nothing in the IR; whether it stands.
    pub(in crate::elaboration) fn judge_unwatched_event(&mut self, scope: &mut ElaboratorScope, placed: BodyExpressionId) -> bool {
        let placed = self.state.design.inside_parentheses(placed);
        match self.state.types.core_item(placed) {
            Some(LanguageItem::Cross) => {
                let reported = self.state.diagnostics.len();
                let slots = self.state.types.binding(placed).map_or_else(Vec::new, <[_]>::to_vec);
                slots.into_iter().skip(2).all(|tolerance| self.tolerance(scope, tolerance).is_some()) && self.state.diagnostics.len() == reported
            }
            Some(_) => true,
            // the check lets a call the instance dispatches stand in `analog` when some instance gives a source: this one may give none
            None if scope.analog.in_analog_block && !self.functions().gives_event(placed) => {
                let span = self.state.design.expression_node(placed).span;
                let message = "an `Event` value outside an event position, a guard or a reaction body: an event is never carried or stored (§13 rule 8)".to_string();
                self.report(scope.values.file, crate::msl::Diagnostic::new("E0441", message, span, "an `Event` outside an event position"));
                false
            }
            None => self.disjuncts(scope, placed).is_some(),
        }
    }

    /// Judges the event sources the `let`s of `module` place, watched or not: the tolerances of each `cross` (`E0510`, §17.3).
    pub(in crate::elaboration) fn judge_placed_events(&mut self, scope: &mut ElaboratorScope, module: DeclarationId) {
        for child in self.state.design.declaration_data(module).children.clone() {
            let DeclarationKind::Let(declared) = &self.state.design.declaration_data(child).kind else { continue };
            let value = declared.value;
            if self.state.types.core_item(self.state.design.inside_parentheses(value)) == Some(LanguageItem::Cross) {
                self.judge_unwatched_event(scope, value);
            }
        }
    }

    /// The disjuncts of the head `expr`. `None` after a diagnostic.
    pub(in crate::elaboration) fn disjuncts(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> Option<Vec<Disjunct>> {
        let node = self.state.design.expression_node(expr).clone();
        let origin = self.expression_origin(expr);
        // an operand that ran already is the event it gave (`functions/event_runs.rs`)
        if let Some(HeldOperand::Event(binding)) = scope.values.held.get(&expr).cloned() {
            return self.bound_event_disjuncts(scope, &binding);
        }
        match &node.kind {
            BodyExpressionKind::Parenthesized(inner) => self.disjuncts(scope, *inner),
            BodyExpressionKind::Binary { op: BinaryOperator::Or, left: lhs, right: rhs } => {
                let left = self.disjuncts(scope, *lhs);
                // the right operand is the closure `|| rhs` (H.10), run as the body it is where a `return` in it leaves it
                let leaves = BodyWalk::new(self.state.design).leaves(*rhs);
                let right = if leaves { self.functions().chosen_event_disjuncts(scope, *rhs) } else { self.disjuncts(scope, *rhs) };
                let mut all = left?;
                all.extend(right?);
                Some(all)
            }
            BodyExpressionKind::Binary { op: BinaryOperator::And, left: lhs, right: rhs } => {
                let mut all = self.disjuncts(scope, *lhs)?;
                // Each disjunct gets its own lowering of the guard: an IR expression has one place.
                for d in &mut all {
                    self.guard(scope, *rhs, d)?;
                }
                Some(all)
            }
            BodyExpressionKind::MethodCall { receiver: recv, .. } => self.method_event_disjuncts(scope, expr, *recv, origin, node.span),
            BodyExpressionKind::Call { arguments: args, .. } => self.call_event_disjuncts(scope, expr, args, origin, node.span),
            BodyExpressionKind::Path(path) => self.named_event_disjuncts(scope, *path, node.span),
            // `child.c`, `child.analog.c`: the event a `let` of a placed child names (`reach/child_events.rs`)
            BodyExpressionKind::Field { expression, name, .. } if self.structure().names_child_event(expr, *expression, &name.text) => self.structure().child_event_disjuncts(scope, expr),
            BodyExpressionKind::Field { expression, name, .. } => self.part_event_disjuncts(scope, *expression, EventPart::Field(name.text.clone())),
            BodyExpressionKind::Index { expression, index } => self.element_event_disjuncts(scope, *expression, *index, node.span),
            BodyExpressionKind::Tuple(items) | BodyExpressionKind::Array(items) => self.positional_event_disjuncts(scope, items, node.span),
            BodyExpressionKind::ArrayRepeat { element, .. } => self.written_part_disjuncts(scope, Some(*element), node.span),
            BodyExpressionKind::Struct { fields, .. } => {
                let written = fields.iter().find(|field| scope.digital.event_parts.last().is_some_and(|part| part.is_field(&field.name.text))).map(|field| field.value);
                self.written_part_disjuncts(scope, written, node.span)
            }
            // a choice of an event guards the event of each arm by what selects the arm (§13 rule 8, `functions/events.rs`)
            BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Block(_) | BodyExpressionKind::Loop { .. } => self.functions().chosen_event_disjuncts(scope, expr),
            _ => {
                self.broken_invariant(scope.values.file, node.span, "a form that gives no event reached lowering as one");
                None
            }
        }
    }

    /// The disjuncts of the method call `expr` on `recv` as an event (`c.changed()`, a method returning
    /// `Event`). `None` after a diagnostic.
    fn method_event_disjuncts(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, recv: BodyExpressionId, origin: IrOrigin, span: crate::msl::Span) -> Option<Vec<Disjunct>> {
        match self.state.types.builtin(expr) {
            Some(Builtin::Changed) if let Some(param) = self.param_of(scope, recv) => Some(vec![Disjunct::of(EventSource::ParamChanged(param), origin)]),
            Some(Builtin::Changed) if let ElementLookup::Found(element) = self.element_lookup(scope, recv) => {
                // `on lines[k].changed()`: the event of that element only; `k` folds (QC4)
                let at = self.folded_element(scope, recv, element, "the element of an event head")?;
                let source = match element.separate {
                    Some(_) => EventSource::Changed(element.carrier + at as u32),
                    None => EventSource::ElementChanged { carrier: element.carrier, element: at },
                };
                Some(vec![Disjunct::of(source, origin)])
            }
            Some(Builtin::Changed) => {
                let carrier = self.carrier_of(scope, recv)?;
                Some(vec![Disjunct::of(EventSource::Changed(carrier), origin)])
            }
            _ if self.functions().is_event_method(expr) || self.functions().gives_event_parts(scope, expr) => self.functions().event_method_disjuncts(scope, expr),
            _ => {
                self.broken_invariant(scope.values.file, span, "this method as an event reached lowering");
                None
            }
        }
    }

    /// The disjuncts of the call `expr` with `args` as an event (a function returning `Event`, `cross`, `at`, a module with an
    /// `Event` result). `None` after a diagnostic.
    fn call_event_disjuncts(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, args: &[crate::pom::BodyArgument], origin: IrOrigin, span: crate::msl::Span) -> Option<Vec<Disjunct>> {
        // `Changes::changed(c)`: the carrier method called by its path is the event the method call is
        if let (Some(Builtin::Changed), Some(receiver)) = (self.state.types.builtin(expr), args.first()) {
            return self.method_event_disjuncts(scope, expr, receiver.value, origin, span);
        }
        match self.state.types.callee(expr) {
            // A function that returns `Event` (§13 rule 7): inlined, its body's event standing here (`event_functions.rs`).
            Some(Callee::Function(function)) if self.state.types.core_item(expr).is_none() && self.functions().has_body(function) => self.functions().event_function_disjuncts(scope, expr, function),
            // The same through a method: `Trait::fires(x)` and a call through a bound.
            Some(Callee::Method(_) | Callee::Bound { .. }) if self.functions().is_event_method(expr) || self.functions().gives_event_parts(scope, expr) => self.functions().event_method_disjuncts(scope, expr),
            // `settle()`, the event of the settle phase (§13 rules 10, 14, 17)
            _ if self.state.types.core_item(expr) == Some(LanguageItem::Settle) => Some(vec![Disjunct::of(EventSource::Settle, origin)]),
            _ if self.state.types.core_item(expr) == Some(LanguageItem::Cross) => {
                // `cross(a, b, ttol, etol)`: the arguments the checker bound to its parameters, by position or by name (§3.2)
                let slots = self.state.types.binding(expr)?.to_vec();
                let [_, _, ttol, etol] = slots[..] else {
                    self.internal_error("a `cross` was not bound parameter by parameter");
                    return None;
                };
                // what it watches is the potential of the branch, the defining expression of an explicit node (§13 rule 12)
                let watched = self.event_value(scope, expr, |values, scope| values.analog().called_branch_potential(scope, expr))?;
                let ttol = self.tolerance(scope, ttol)?;
                let etol = match self.tolerance(scope, etol)? {
                    Some(given) => Some(given),
                    None => self.analog().crossing_tolerance(expr),
                };
                Some(vec![Disjunct::of(EventSource::Cross { expression: watched, ttol, etol }, origin)])
            }
            _ if self.state.types.core_item(expr) == Some(LanguageItem::At) => {
                let time = self.event_argument(scope, args.first()?.value)?;
                Some(vec![Disjunct::of(EventSource::At(time), origin)])
            }
            // A module with an `Event` result (`above`, `init`): its result, in its frame.
            Some(Callee::Module(_)) | None if self.structure().result_callee(expr).is_some() => {
                let frame = self.structure().result_frame(scope, expr)?;
                let module = self.state.structure.frames[frame].module;
                let DeclarationKind::Module(m) = &self.state.design.declaration_data(module).kind else { return None };
                let result = m.result?;
                let entry = self.structure().enter_frame(scope, frame);
                let lowered = self.disjuncts(scope, result);
                self.structure().leave_frame(scope, entry);
                lowered
            }
            // `Pair(a, b)`: the part asked for of the aggregate a constructor builds
            None if !scope.digital.event_parts.is_empty() && self.values().is_constructor_call(expr) => {
                let parts: Vec<BodyExpressionId> = args.iter().map(|argument| argument.value).collect();
                self.positional_event_disjuncts(scope, &parts, span)
            }
            _ => {
                self.broken_invariant(scope.values.file, span, "this call as an event reached lowering");
                None
            }
        }
    }

    /// The guard `expr` of the disjunct `d`, split at its top-level `&&` into conjuncts, each
    /// added after the ones it has. `None` after a diagnostic.
    fn guard(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, d: &mut Disjunct) -> Option<()> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.guard(scope, *inner, d),
            // a `return` in it leaves the closure the right operand of `&&` is (H.10) with the value of the whole of it
            _ if BodyWalk::new(self.state.design).leaves(expr) => {
                let (before, origin) = (scope.values.locals.len(), self.expression_origin(expr));
                let lowered = self.analog().lower_guard_tests(scope, |values, scope| Some(vec![values.lower_operand_call(scope, expr, origin)?]))?.pop()?;
                let conjunct = self.conjunct(scope, lowered, before);
                d.conjuncts.push(conjunct);
                Some(())
            }
            BodyExpressionKind::Binary { op: BinaryOperator::And, left: lhs, right: rhs } => {
                let (lhs, rhs) = (*lhs, *rhs);
                self.guard(scope, lhs, d)?;
                self.guard(scope, rhs, d)
            }
            _ => {
                let before = scope.values.locals.len();
                let lowered = self.analog().lower_guard_tests(scope, |values, scope| Some(vec![values.lower_expression(scope, expr)?]))?.pop()?;
                let conjunct = self.conjunct(scope, lowered, before);
                d.conjuncts.push(conjunct);
                Some(())
            }
        }
    }

    /// The lowered `bool` `value` as a conjunct of a guard: read in the body when it reads a probe or binds or reads a local, which
    /// live there, held by the event otherwise. `locals` is how many locals the scope held before `value` was lowered.
    pub(in crate::elaboration) fn conjunct(&self, scope: &ElaboratorScope, value: LoweredExpr, locals: usize) -> Conjunct {
        Conjunct { value, in_body: self.continuous(value) || scope.values.locals.len() > locals || self.reads_local(value) }
    }

    /// `outer`, the tests of the choice that leads to `disjunct`, are read before its guard, in order: the choice inside is reached
    /// only where they hold (§1.8.3), so a fault of theirs is said whatever the tests inside are.
    pub(in crate::elaboration) fn guard_under(&self, outer: Vec<Conjunct>, disjunct: &mut Disjunct) {
        disjunct.conjuncts.splice(0..0, outer);
    }

    /// Whether evaluating the lowered `expression` may fail.
    pub(in crate::elaboration) fn can_fault(&mut self, expression: LoweredExpr) -> bool {
        let state = &mut self.elaboration.state;
        state.builder.expression_can_fault(&mut state.values.fault_free, expression)
    }

    /// Whether the lowered expression `expr` reads a local of the body being lowered: a conjunct that
    /// does is evaluated where the local lives, in the body, and never by the event's own guard.
    fn reads_local(&self, expr: LoweredExpr) -> bool {
        let mut pending = vec![expr];
        while let Some(next) = pending.pop() {
            let Some(kind) = self.state.builder.expression_kind(next) else { continue };
            if matches!(kind, Expression::Local(_)) {
                return true;
            }
            pending.extend(kind.operands());
        }
        false
    }

    /// The argument of `at` or a tolerance of `cross`, which belongs to the event.
    pub(in crate::elaboration) fn event_argument(&mut self, scope: &mut ElaboratorScope, arg: BodyExpressionId) -> Option<LoweredExpr> {
        self.event_value(scope, arg, |values, scope| values.lower_expression(scope, arg))
    }

    /// What `lower` gives of `at`, a value the event evaluates on its own: it reads no local of the code around it (§13 rule 4), and
    /// what it binds takes a local of the drives' table, as in the value of a drive (`drives.rs`). `None` after a diagnostic.
    fn event_value(&mut self, scope: &mut ElaboratorScope, at: BodyExpressionId, lower: impl Fn(&mut crate::elaboration::value::ValueLowering<'_, '_, '_>, &mut ElaboratorScope) -> Option<LoweredExpr>) -> Option<LoweredExpr> {
        loop {
            let first = self.state.digital.structure.drive_locals.len();
            let outer = std::mem::replace(&mut scope.values.locals, self.state.digital.structure.drive_locals.clone());
            // the indexes are those of the table: a name the value binds is no local of the code around it, nor the other way
            let (index, initializers) = (std::mem::take(&mut scope.values.local_index), std::mem::take(&mut scope.values.local_initializers));
            let lowered = self.analog().lower_differentiated(scope, &lower);
            (scope.values.local_index, scope.values.local_initializers) = (index, initializers);
            let own = std::mem::replace(&mut scope.values.locals, outer);
            let lowered = lowered?;
            // a placement in the value was hoisted while it was lowered, and its own drives took the indexes of these locals:
            // it stands now, so the value is lowered again after them
            if own.len() > first && self.state.digital.structure.drive_locals.len() > first {
                continue;
            }
            if !self.values().free_locals(lowered).is_empty() {
                let span = self.state.design.expression_node(at).span;
                self.broken_invariant(scope.values.file, span, "what an event watches or waits for reads a local of the code around it");
                return None;
            }
            if own.len() > first {
                self.state.digital.structure.drive_locals = own;
            }
            return Some(lowered);
        }
    }

    /// The `ttol` or `etol` argument `arg` of `cross`, lowered as an optional input (`optional_inputs.rs`): `Some(None)` for one
    /// left out or given `None` (the default tolerance of §17.3 rule 2), `Some(Some(value))` for the value the checker let stand
    /// (row 5), `None` after a diagnostic.
    fn tolerance(&mut self, scope: &mut ElaboratorScope, arg: Option<BodyExpressionId>) -> Option<Option<LoweredExpr>> {
        let lowered = self.values().optional_input(scope, arg, OptionalInputRead::EventArgument)?;
        if let (Some(value), Some(arg)) = (lowered, arg) {
            self.refuse_known_tolerance(scope, arg, value);
        }
        Some(lowered)
    }

    /// The number the lowered `value` is when it is a literal or the negation of one.
    fn known_number(&self, value: LoweredExpr) -> Option<f64> {
        match self.state.builder.expression_kind(value)? {
            Expression::Real(real) => Some(real.get()),
            Expression::Unary { operator: piperine_ir::UnaryOp::Neg, expression } => self.known_number(*expression).map(|number| -number),
            _ => None,
        }
    }

    /// `E0510` when the tolerance `value` of `cross`, written as `arg`, is a number known here that is not finite and positive
    /// (§17.3); one known only in the run is judged there.
    fn refuse_known_tolerance(&mut self, scope: &ElaboratorScope, arg: BodyExpressionId, value: LoweredExpr) {
        let Some(number) = self.known_number(value) else { return };
        if number.is_finite() && number > 0.0 {
            return;
        }
        let span = self.state.design.expression_node(arg).span;
        let message = format!("a `cross` tolerance must be finite and positive, and this one is {number} (§17.3)");
        self.report(scope.values.file, crate::msl::Diagnostic::new("E0510", message, span, "not finite and positive"));
    }

    /// The index among the params of the body of the param a receiver names, when it is one of the
    /// body's own (frame 0): `r.changed()` and `r.prev()` read its pin (§5.3.1).
    pub(super) fn param_of(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<u32> {
        // an element of an array of param names written in place is the name written there (§3.1.6)
        let named = self.written_element(scope, expr);
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(named).kind else { return None };
        let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) else { return None };
        // a reference parameter of an inlined function names the param the call gives it (§3.1.6)
        if let Some(bound) = scope.digital.handles.get(&decl).copied() {
            return self.param_of(scope, bound);
        }
        if scope.values.frame != 0 || !matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Param(_)) {
            return None;
        }
        scope.values.params.get(&decl).copied()
    }

    /// The carrier of the body a receiver names, in the frame of `scope`.
    pub(super) fn carrier_of(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<u32> {
        let written = self.state.design.inside_parentheses(expr);
        if self.state.types.is_part_history(written) {
            return self.history_carrier(scope, written);
        }
        let expr = self.written_element(scope, expr);
        let node = self.state.design.expression_node(expr).clone();
        // a call that returns the reference it was given is that carrier
        if let BodyExpressionKind::Call { .. } = &node.kind
            && let Some(argument) = self.returned_argument(expr)
        {
            return self.carrier_of(scope, argument);
        }
        if let BodyExpressionKind::Field { .. } = &node.kind {
            return self.elaboration.structure().reached_carrier(scope, expr);
        }
        if let BodyExpressionKind::Path(path) = &node.kind
            && let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution)
            && let Some(bound) = scope.digital.handles.get(&decl).copied()
        {
            return self.carrier_of(scope, bound);
        }
        if let BodyExpressionKind::Path(path) = &node.kind
            && let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution)
            && let Some(index) = self.structure().frame_carrier(scope.values.frame, decl)
        {
            return self.whole_array(scope.values.frame, decl, scope.values.file, node.span).map(|()| index);
        }
        self.structure().elaborated_name(scope, expr)?;
        self.broken_invariant(scope.values.file, node.span, "a receiver that is not a carrier of this module reached lowering");
        None
    }

    /// A read of carrier `c`: its value.
    pub(in crate::elaboration) fn carrier_read(&mut self, c: u32, origin: IrOrigin) -> LoweredExpr {
        let carrier = &self.state.digital.structure.carriers[c as usize];
        // an array of carriers read whole is the array of its elements' values (CV-24 AC 1)
        let ty = match carrier.count {
            Some(count) => ValueType::Array(Box::new(carrier.value_type.clone()), count),
            None => carrier.value_type.clone(),
        };
        self.emit(Expression::Carrier(c), ty, origin)
    }

    /// `c.prev()`: the value of carrier `c` before its most recent change.
    pub(in crate::elaboration) fn previous(&mut self, c: u32, origin: IrOrigin) -> LoweredExpr {
        let ty = self.state.digital.structure.carriers[c as usize].value_type.clone();
        self.emit(Expression::Previous(c), ty, origin)
    }

    /// The read a built-in method is as a value: `c.prev()` is the carrier's previous value and `p.inflow()`
    /// the flow entering at a port; an edge is an event (`events.rs`), never a value.
    pub(in crate::elaboration) fn lower_builtin_read(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, builtin: Builtin, recv: BodyExpressionId, base: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        match builtin {
            Builtin::Prev if let Some(param) = self.param_of(scope, recv) => Some(self.emit(Expression::ParamPrevious(param), base, origin)),
            Builtin::Prev if let Some(read) = self.read_through_reference(scope, recv, origin.clone(), Self::previous_of_reference) => read,
            Builtin::Prev if self.may_reach_no_element(scope, recv) => Some(self.fault_of_no_element(&base, &origin)),
            Builtin::Prev => match self.element_lookup(scope, recv) {
                ElementLookup::Found(element) => Some(self.element_previous(scope, element, origin)),
                ElementLookup::Failed => None,
                // `prev` of a sub-array is `E0211` (§5.1.7): the checker lets no such call through
                ElementLookup::Part(_) => {
                    self.internal_error("`prev` of a sub-array of carriers, which the checker refuses");
                    None
                }
                ElementLookup::No => {
                    let carrier = self.carrier_of(scope, recv)?;
                    Some(self.previous(carrier, origin))
                }
            },
            Builtin::Inflow => self.analog().lower_inflow(scope, recv, origin),
            // `s.others()`: the resolution of every drive but the body's own (§5.2.7)
            Builtin::Others => {
                let carrier = match self.element_lookup(scope, recv) {
                    ElementLookup::Found(element) => {
                        let at = self.folded_element(scope, recv, element, "the element whose `others()` is read")?;
                        element.carrier + at as u32
                    }
                    ElementLookup::Failed => return None,
                    ElementLookup::Part(_) | ElementLookup::No => self.carrier_of(scope, recv)?,
                };
                let value = self.state.digital.structure.carriers[carrier as usize].value_type.clone();
                self.state.digital.structure.others_read.insert(carrier);
                Some(self.emit(Expression::Others(carrier), value, origin))
            }
            // An event read is `fired(k)` (`event_reads.rs`, §13 rule 2) before it gets here; an
            // edge that reaches this arm stands where no event read does.
            Builtin::Changed => {
                self.broken_invariant(scope.values.file, span, "an event that is not an event read reached lowering");
                None
            }
        }
    }
}
