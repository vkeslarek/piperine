//! Events and the heads of reactions (part IV §12.1, §13).
//!
//! A head is put in disjunctive form, `d₁ || d₂ || …`, each `dₖ` an event source and its guard.
//! `c.changed()` is `Changed(c)`; `c.rise()` and `c.fall()` are `std` methods (`std/values.msl`, §22.1) whose bodies
//! `c.changed() && ..` are inlined like any method that returns an `Event`.
//!
//! `cross(e)` is `Cross(e)` and `at(t)` is `At(t)`. A guard `ev && g₁ && g₂` is split at its
//! top-level `&&` into conjuncts, each lowered on its own: one that reads a probe, `now()` or
//! `is_static()` is **continuous** and becomes an `if` around the reaction's body (ABI
//! §7.2: only the discrete part of a guard is a discrete function); the others stay on the event.
//!
//! | Head | Reactions |
//! | --- | --- |
//! | no disjunct has a continuous conjunct | one, on every disjunct's event |
//! | one disjunct, with continuous conjuncts | one, its body under `if` |
//! | several disjuncts, one with continuous conjuncts | one, on every disjunct's event, its body under `(fired(e₁) && c₁) \|\| (fired(e₂) && c₂) …` |
//!
//! A `ttol` or `etol` of `cross` (positional or by name) is `None`, a constant or a param, lowered
//! onto the event; one that reads a carrier, a probe or a local is `P0001`.
//!
//! Continuity is read off the lowered IR (an expression is continuous when it reads a probe, a
//! branch flow, `time()`, `static()`, `gmin()` or `source_scale()`, directly or through an operand
//! or a function), so a value input of a hoisted module is judged by what its caller gave.

use super::DigitalLowering;
use piperine_ir::{BinaryOp, Event, EventSource, Expression, ExpressionId as LoweredExpr, IrOrigin, DigitalReaction, Statement, ValueType};

use super::elements::ElementLookup;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::AnalogForm;
use crate::pom::{BinaryOperator, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, LanguageItem, PomResolution, BodyStatementId};
use crate::types::{Builtin, Callee};

/// One disjunct of a head: what fires it, and its guard split in two.
pub(in crate::elaboration) struct Disjunct {
    pub(in crate::elaboration) source: EventSource,
    /// The conjuncts the event holds.
    pub(in crate::elaboration) discrete: Vec<LoweredExpr>,
    /// The conjuncts that read a probe, `now()` or `is_static()`: the `if` around the body.
    pub(in crate::elaboration) continuous: Vec<LoweredExpr>,
    pub(in crate::elaboration) origin: IrOrigin,
}

/// How an optional argument that must be a constant or a param is known to be one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConstantRead {
    /// By the form written: a literal, a constant, a param and the operators over them; anything else is refused.
    ByForm,
    /// By its stage, which the checker judged against its position (row 17 of T1): any value it let through is lowered.
    ByStage,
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
                for (variable, value) in &iteration.values {
                    scope.values.unrolled.bind(*variable, piperine_ir::TypeConstant::Integer(*value));
                }
                scope.digital.ordinals = iteration.ordinals.clone();
                self.lower_reaction(scope, child);
                scope.digital.ordinals.clear();
                for (variable, _) in &iteration.values {
                    scope.values.unrolled.unbind(*variable);
                }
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
        let split = disjuncts.len() > 1 && disjuncts.iter().any(|d| !d.continuous.is_empty());
        if !split {
            let mut on = Vec::new();
            let mut wrap = Vec::new();
            for d in disjuncts {
                wrap.extend(d.continuous.iter().copied());
                on.push(self.add_event(d.source, &d.discrete, d.origin));
            }
            if let Some(stmts) = self.reaction_body(&mut head, &r.body.statements, &wrap) {
                self.state.digital.structure.reactions.push(DigitalReaction { on, statements: stmts, locals: head.values.locals, origin });
            }
            return;
        }
        let span = self.state.design.expression_node(r.event).span;
        if !head.values.locals.is_empty() {
            self.refuse(scope.values.file, span, AnalogForm::LetInGuardOfHeadSplitPer);
            return;
        }
        // One reaction on every disjunct's event, run once per microstep whichever fired (ABI
        // §8.5), its body under `(fired(e₁) && c₁) || (fired(e₂) && c₂) || …`: `cₖ` the disjunct's
        // continuous conjuncts.
        let mut on = Vec::new();
        let mut arms = Vec::new();
        for d in disjuncts {
            let event = self.add_event(d.source, &d.discrete, d.origin.clone());
            on.push(event);
            if let Some(arm) = self.fired_arm(event, d.continuous, d.origin) {
                arms.push(arm);
            }
        }
        let guard = self.disjunction(&arms);
        let mut body = ElaboratorScope::sub_scope(scope);
        if let Some(stmts) = self.reaction_body_under(&mut body, &r.body.statements, |_| guard) {
            self.state.digital.structure.reactions.push(DigitalReaction { on, statements: stmts, locals: body.values.locals, origin });
        }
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
        Some(iter.fold(first, |acc, next| {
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
        let (mut lowered, value) = self.values().lower_statements(scope, stmts)?;
        if let Some(value) = value {
            lowered.push(self.statement(Statement::Expression(value)));
        }
        let Some(cond) = condition(self) else { return Some(lowered) };
        let origin = self.ir_origin(cond);
        let then = self.emit(Expression::Block { statements: lowered, value: None }, ValueType::Unit, origin.clone());
        let otherwise = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
        let whole = self.emit(Expression::If { condition: cond, then, otherwise }, ValueType::Unit, origin);
        Some(vec![self.statement(Statement::Expression(whole))])
    }

    /// The disjuncts of the head `expr`. `None` after a diagnostic.
    pub(in crate::elaboration) fn disjuncts(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> Option<Vec<Disjunct>> {
        let node = self.state.design.expression_node(expr).clone();
        let origin = self.expression_origin(expr);
        match &node.kind {
            BodyExpressionKind::Parenthesized(inner) => self.disjuncts(scope, *inner),
            BodyExpressionKind::Binary { op: BinaryOperator::Or, left: lhs, right: rhs } => {
                let left = self.disjuncts(scope, *lhs);
                let right = self.disjuncts(scope, *rhs);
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
            // A module-body `let` of an event (`let tick = at(..); tick`): its value, in place.
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) if self.body_let_value(decl).is_some() => {
                    let value = self.body_let_value(decl)?;
                    self.disjuncts(scope, value)
                }
                _ => {
                    self.refuse(scope.values.file, node.span, AnalogForm::NameAsEvent);
                    None
                }
            },
            _ => {
                self.refuse(scope.values.file, node.span, AnalogForm::FormOfEvent);
                None
            }
        }
    }

    /// The disjuncts of the method call `expr` on `recv` as an event (`c.changed()`, a method returning
    /// `Event`). `None` after a diagnostic.
    fn method_event_disjuncts(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, recv: BodyExpressionId, origin: IrOrigin, span: crate::msl::Span) -> Option<Vec<Disjunct>> {
        match self.state.types.builtin(expr) {
            Some(Builtin::Changed) if let Some(param) = self.param_of(scope, recv) => Some(vec![Disjunct { source: EventSource::ParamChanged(param), discrete: Vec::new(), continuous: Vec::new(), origin }]),
            Some(Builtin::Changed) if let ElementLookup::Found(element) = self.element_lookup(scope, recv) => {
                // `on lines[k].changed()`: the event of that element only; `k` folds (QC4)
                let at = self.folded_element(scope, recv, element)?;
                Some(vec![Disjunct { source: EventSource::ElementChanged { carrier: element.carrier, element: at }, discrete: Vec::new(), continuous: Vec::new(), origin }])
            }
            Some(Builtin::Changed) => {
                let carrier = self.carrier_of(scope, recv)?;
                Some(vec![Disjunct { source: EventSource::Changed(carrier), discrete: Vec::new(), continuous: Vec::new(), origin }])
            }
            _ if self.functions().is_event_method(expr) => self.functions().event_method_disjuncts(scope, expr),
            _ => {
                self.refuse(scope.values.file, span, AnalogForm::MethodAsEvent);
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
            Some(Callee::Function(function)) if self.functions().is_event_function(function) => self.functions().event_function_disjuncts(scope, expr, function),
            // The same through a method: `Trait::fires(x)` and a call through a bound.
            Some(Callee::Method(_) | Callee::Bound { .. }) if self.functions().is_event_method(expr) => self.functions().event_method_disjuncts(scope, expr),
            // `settle()`, the event of the settle phase (§13 rules 10, 14, 17)
            Some(Callee::CoreFunction(LanguageItem::Settle)) => Some(vec![Disjunct { source: EventSource::Settle, discrete: Vec::new(), continuous: Vec::new(), origin }]),
            Some(Callee::CoreModule(LanguageItem::Cross)) => {
                // `cross(e, ttol, etol)`: the arguments the checker bound to its ports, positionally or by name (§3.2)
                let slots = self.state.types.binding(expr)?.to_vec();
                let slot = |port: usize| slots.get(port).copied().flatten();
                let (watched, ttol, etol) = (slot(0), slot(1), slot(2));
                let watched = self.event_argument(scope, watched?)?;
                let ttol = self.tolerance(scope, ttol)?;
                let etol = self.tolerance(scope, etol)?;
                Some(vec![Disjunct { source: EventSource::Cross { expression: watched, ttol, etol }, discrete: Vec::new(), continuous: Vec::new(), origin }])
            }
            Some(Callee::CoreModule(LanguageItem::At)) => {
                let time = self.event_argument(scope, args.first()?.value)?;
                Some(vec![Disjunct { source: EventSource::At(time), discrete: Vec::new(), continuous: Vec::new(), origin }])
            }
            // A module with an `Event` result (`above`, `init`): its result, in its frame.
            Some(Callee::Module(_)) | None if self.structure().result_callee(expr).is_some() => {
                let frame = self.structure().frame_of(scope, expr)?;
                let module = self.state.structure.frames[frame].module;
                let DeclarationKind::Module(m) = &self.state.design.declaration_data(module).kind else { return None };
                let result = m.result?;
                let entry = self.structure().enter_frame(scope, frame);
                let lowered = self.disjuncts(scope, result);
                self.structure().leave_frame(scope, entry);
                lowered
            }
            _ => {
                self.refuse(scope.values.file, span, AnalogForm::CallAsEvent);
                None
            }
        }
    }

    /// The guard `expr` of the disjunct `d`, split at its top-level `&&` into conjuncts, each
    /// added to the discrete or the continuous part. `None` after a diagnostic.
    fn guard(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, d: &mut Disjunct) -> Option<()> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.guard(scope, *inner, d),
            BodyExpressionKind::Binary { op: BinaryOperator::And, left: lhs, right: rhs } => {
                let (lhs, rhs) = (*lhs, *rhs);
                self.guard(scope, lhs, d)?;
                self.guard(scope, rhs, d)
            }
            _ => {
                let before = scope.values.locals.len();
                let lowered = self.values().lower_expression(scope, expr)?;
                let span = self.state.design.expression_node(expr).span;
                self.add_conjunct(scope, lowered, before, span, d)
            }
        }
    }

    /// The lowered `bool` `conjunct` joins the guard of `d`: the continuous part when it reads a probe or a local, the
    /// discrete part otherwise. `locals` is how many locals the scope held before `conjunct` was lowered, and a `let`
    /// it added to the discrete part is refused. `None` after a diagnostic.
    pub(in crate::elaboration) fn add_conjunct(&mut self, scope: &mut ElaboratorScope, conjunct: LoweredExpr, locals: usize, span: crate::msl::Span, d: &mut Disjunct) -> Option<()> {
        if self.continuous(conjunct) || self.reads_local(conjunct) {
            d.continuous.push(conjunct);
        } else if scope.values.locals.len() > locals {
            self.refuse(scope.values.file, span, AnalogForm::LetInDiscretePartOfGuard);
            return None;
        } else {
            d.discrete.push(conjunct);
        }
        Some(())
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

    /// The argument of `cross` or `at`, which belongs to the event: it may bind no local.
    fn event_argument(&mut self, scope: &mut ElaboratorScope, arg: BodyExpressionId) -> Option<LoweredExpr> {
        let before = scope.values.locals.len();
        // a `let` of the argument is its source expression at each read; a `match` reads its scrutinee at each test (§13 rule 4)
        let outer = (std::mem::replace(&mut scope.values.inline_lets, true), std::mem::replace(&mut scope.digital.no_locals, true));
        let lowered = self.values().lower_expression(scope, arg);
        (scope.values.inline_lets, scope.digital.no_locals) = outer;
        let lowered = lowered?;
        if scope.values.locals.len() > before {
            let span = self.state.design.expression_node(arg).span;
            self.refuse(scope.values.file, span, AnalogForm::LetInArgumentOfEvent);
            return None;
        }
        Some(lowered)
    }

    /// The `ttol` or `etol` argument `arg` of `cross`, lowered: `Some(None)` for one left out or
    /// given `None` (the watch keeps the solver's default), `Some(Some(value))` for a constant or
    /// a param, `None` after a diagnostic. A value reaching a hoisted module's input (`above`'s
    /// `cross(e, ttol, etol)`) is read in the caller's frame.
    fn tolerance(&mut self, scope: &mut ElaboratorScope, arg: Option<BodyExpressionId>) -> Option<Option<LoweredExpr>> {
        let lowered = self.optional_argument(scope, arg, "a `cross` tolerance", ConstantRead::ByStage)?;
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

    /// The optional argument `arg`, lowered as [`tolerance`](Self::tolerance) reads one: `Some(None)`
    /// for one left out or given `None`, `Some(Some(value))` for a constant or a param, `None` after a
    /// diagnostic naming `what` (`delay`'s `max` is read the same way, §14.6).
    pub(in crate::elaboration) fn optional_constant(&mut self, scope: &mut ElaboratorScope, arg: Option<BodyExpressionId>, what: &str) -> Option<Option<LoweredExpr>> {
        self.optional_argument(scope, arg, what, ConstantRead::ByForm)
    }

    /// The optional argument `arg`, lowered as [`tolerance`](Self::tolerance) reads one, whose being a constant or a param
    /// `read` says how to know: by its form here, or already known by its stage (the checker refused a later value, `E0444`).
    fn optional_argument(&mut self, scope: &mut ElaboratorScope, arg: Option<BodyExpressionId>, what: &str, read: ConstantRead) -> Option<Option<LoweredExpr>> {
        let Some(arg) = arg else { return Some(None) };
        let node = self.state.design.expression_node(arg).clone();
        match &node.kind {
            BodyExpressionKind::Parenthesized(inner) => return self.optional_argument(scope, Some(*inner), what, read),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(resolution) if self.state.design.language_items().names(resolution, LanguageItem::OptionNone) => return Some(None),
                Some(PomResolution::Declaration(decl)) => match self.structure().input_of(scope, decl) {
                    Some(None) => return Some(None),
                    Some(Some(given)) => return self.structure().in_caller(scope, |this, scope| this.digital().optional_argument(scope, Some(given), what, read)),
                    None => {}
                },
                _ => {}
            },
            BodyExpressionKind::Call { arguments: args, .. } if self.values().is_some_call(arg) => {
                let payload = args.first().map(|a| a.value);
                return self.optional_argument(scope, payload, what, read);
            }
            _ => {}
        }
        if read == ConstantRead::ByForm && !self.constant_or_param(scope, arg) {
            self.refuse_with(scope.values.file, node.span, AnalogForm::ThatIsNotConstantOrParam, [what.to_string()]);
            return None;
        }
        Some(Some(self.event_argument(scope, arg)?))
    }

    /// Whether the source expression `expr` reads only literals, constants and params (so no
    /// carrier, probe or local), through operators; an input of a hoisted module is judged by
    /// what its caller gave.
    fn constant_or_param(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> bool {
        let node = self.state.design.expression_node(expr).clone();
        match &node.kind {
            BodyExpressionKind::Literal(_) => true,
            BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Unary { expression: inner, .. } | BodyExpressionKind::Cast { expression: inner, .. } => self.constant_or_param(scope, *inner),
            BodyExpressionKind::Binary { left: lhs, right: rhs, .. } => self.constant_or_param(scope, *lhs) && self.constant_or_param(scope, *rhs),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::PreludeFamily { .. } | PomResolution::Ground) => true,
                Some(PomResolution::Declaration(decl)) => match self.structure().input_of(scope, decl) {
                    Some(None) => false,
                    Some(Some(given)) => self.structure().in_caller(scope, |this, scope| Some(this.digital().constant_or_param(scope, given))).unwrap_or(false),
                    // a value input of an instance that keeps its own body is a param of it (`hoist.rs`)
                    None => matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Param(_) | DeclarationKind::Const(_)) || (scope.values.frame == 0 && scope.values.params.contains_key(&decl)),
                },
                _ => false,
            },
            _ => false,
        }
    }

    /// The index among the params of the body of the param a receiver names, when it is one of the
    /// body's own (frame 0): `r.changed()` and `r.prev()` read its pin (§5.3.1).
    pub(super) fn param_of(&self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<u32> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(self.peel_parentheses(expr)).kind else { return None };
        let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) else { return None };
        if scope.values.frame != 0 || !matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Param(_)) {
            return None;
        }
        scope.values.params.get(&decl).copied()
    }

    /// The carrier of the body a receiver names, in the frame of `scope`.
    pub(super) fn carrier_of(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<u32> {
        let node = self.state.design.expression_node(self.peel_parentheses(expr)).clone();
        if let BodyExpressionKind::Field { .. } = &node.kind {
            let peeled = self.peel_parentheses(expr);
            return self.elaboration.structure().reached_carrier(scope, peeled);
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
            return Some(index);
        }
        self.refuse(scope.values.file, node.span, AnalogForm::ReceiverThatIsNotCarrierOfThis);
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
            Builtin::Prev => match self.element_lookup(scope, recv) {
                ElementLookup::Found(element) => Some(self.element_previous(scope, element, origin)),
                ElementLookup::Failed => None,
                ElementLookup::No => {
                    let carrier = self.carrier_of(scope, recv)?;
                    Some(self.previous(carrier, origin))
                }
            },
            Builtin::Inflow => self.analog().lower_inflow(scope, recv, origin),
            // `s.others()`: the resolution of every drive but the body's own (§5.2.7)
            Builtin::Others => {
                let carrier = self.carrier_of(scope, recv)?;
                let value = self.state.digital.structure.carriers[carrier as usize].value_type.clone();
                self.state.digital.structure.others_read.insert(carrier);
                Some(self.emit(Expression::Others(carrier), value, origin))
            }
            // An event read is `fired(k)` (`event_reads.rs`, §13 rule 2) before it gets here; an
            // edge that reaches this arm stands where no event read does.
            Builtin::Changed => {
                self.refuse(scope.values.file, span, AnalogForm::EventThatIsNotEventRead);
                None
            }
        }
    }
}
