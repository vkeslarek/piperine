//! `return` and `?` (part I §1.8.13, §1.8.14) and the functions whose result is an `Option`.
//!
//! An `Option` is never an IR value (MD-67 item 2): its value is the pair `(is, val)`. A function
//! that returns one is two IR functions, `f.is` and `f.val` (`Half`), each running the whole body
//! and returning its half; a call reads the pair `(f.is(args), f.val(args))`, the arguments read
//! once for each half. Inside such a function `return Some(e)` returns `e`'s half, and `e?` is
//! `if e.is { e.val } else { return None }`, `None` being `(false, the zero of the payload)`.
//!
//! A function with a `return` or a `?` has the result type of its signature
//! (`FunctionResult`): every return and the tail are held to it.

use super::ValueLowering;
use piperine_ir::{LevelPart, Expression, ExpressionId as LoweredExpr, Local, IrOrigin, Place, Statement, StatementId, ValueType};

use super::control::ValueLoopFrame;

use super::compound::Pair;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::functions::instances::ConcreteValue;
use crate::elaboration::functions::variants::Half;
use crate::refusal::forms::ValueForm;
use crate::msl::Span;
use crate::pom::{BlockNode, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, FileId, BodyStatementKind};
use crate::types::Callee;

/// What a `return` of the function being lowered must give.
#[derive(Clone)]
pub(in crate::elaboration) struct FunctionResult {
    /// The IR type of the value returned: the half's type for an `Option` result.
    pub(in crate::elaboration) value_type: ValueType,
    /// Which half of an `Option` result this variant returns.
    pub(in crate::elaboration) half: Half,
    /// The payload of an `Option` result.
    pub(in crate::elaboration) payload: Option<ValueType>,
}

/// An inlined function that returns an `Option` and leaves early (§19 rule 10, §1.8.13): where its
/// `return` and `?` write the pair they give.
#[derive(Clone)]
pub(super) struct InlineExit {
    /// The temporaries holding the flag and the payload, and the flag that says a `return` ran inside a
    /// loop of the body.
    is: u32,
    value: u32,
    flag: u32,
    /// How many loops `scope.loops` holds at the body of the inlined function: a `return` above that
    /// depth is inside a loop of its own and sets `flag` before it breaks.
    depth: usize,
    /// How many `return`s set `flag` so far; a loop of the body that raised it is followed by the test.
    pub(super) flag_uses: usize,
    /// Whether a loop that raised `flag` ended in the statement being lowered.
    pub(super) loop_flagged: bool,
}

impl ValueLowering<'_, '_, '_> {
    /// The body of `function` as the variant `half` lowers it, at the result type its signature
    /// gives (`FunctionResult`) when the body returns early.
    pub(in crate::elaboration) fn lower_function_body(&mut self, scope: &mut ElaboratorScope, function: DeclarationId, half: Half, file: FileId, body: &BlockNode) -> Option<LoweredExpr> {
        let declared = match &self.state.design.declaration_data(function).kind {
            DeclarationKind::Fn(f) => f.return_type.and_then(|t| self.typed_written(t)).map(|declared| self.state.constants.substitution().apply(&declared)),
            _ => None,
        };
        let payload = declared.as_ref().and_then(|declared| declared.optional_payload(self.state.design)).and_then(|payload| self.stored_type(payload));
        if declared.as_ref().is_some_and(|declared| declared.is_optional(self.state.design)) && (payload.is_none() || half == Half::Whole) {
            self.refuse(file, body.span, ValueForm::FunctionReturningOptionWhosePayloadHasNo);
            return None;
        }
        let base = match (&payload, half) {
            (Some(_), Half::Presence) => ValueType::Bool,
            (Some(payload), _) => payload.clone(),
            (None, _) => declared.as_ref().and_then(|t| self.value_type(t)).unwrap_or(ValueType::Unit),
        };
        if self.returns_early(body) {
            scope.values.result = Some(FunctionResult { value_type: base, half, payload: payload.clone() });
        }
        let lowered = match &payload {
            Some(_) => self.lower_half_block(scope, file, body, half)?,
            None => self.lower_block(scope, file, &body.statements, body.span)?,
        };
        match scope.values.result.clone() {
            Some(result) => Some(self.fit_to(lowered, &result.value_type)),
            None => Some(lowered),
        }
    }

    /// Whether `body` holds a `return` or a `?`.
    pub(super) fn returns_early(&self, body: &BlockNode) -> bool {
        let mut inside = Vec::new();
        for expr in crate::pom::BodyWalk::new(self.state.design).block_expressions(body) {
            crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(expr, &mut inside);
        }
        inside.iter().any(|e| matches!(self.state.design.expression_node(*e).kind, BodyExpressionKind::Return(_) | BodyExpressionKind::Try(_)))
    }

    /// Whether the closure body `body` holds a `return` or a `?`, which leave the closure (§1.5.15).
    pub(super) fn leaves_early(&self, body: BodyExpressionId) -> bool {
        let mut inside = Vec::new();
        crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(body, &mut inside);
        inside.iter().any(|e| matches!(self.state.design.expression_node(*e).kind, BodyExpressionKind::Return(_) | BodyExpressionKind::Try(_)))
    }

    /// The block `body` of a function that returns an `Option`, as the half `half` of its tail's
    /// pair: the statements, then the half.
    fn lower_half_block(&mut self, scope: &mut ElaboratorScope, file: FileId, body: &BlockNode, half: Half) -> Option<LoweredExpr> {
        let origin = self.state.locator.origin(file, body.span);
        let tail = match body.statements.last().map(|s| self.state.design.statement_node(*s).kind.clone()) {
            Some(BodyStatementKind::Expression { expression: expr, semi: false }) => Some(expr),
            _ => None,
        };
        let statements = if tail.is_some() { &body.statements[..body.statements.len() - 1] } else { &body.statements[..] };
        let (mut stmts, last) = self.lower_statements(scope, statements)?;
        // a block-like statement just before the tail (`for k in .. { }`, `if c { .. }`) comes back as the value of the slice: it still runs
        if let Some(last) = last {
            stmts.push(self.statement(Statement::Expression(last)));
        }
        let value = match tail {
            Some(tail) => {
                let pair = self.lower_option(scope, tail)?;
                Some(Self::half_of(&pair, half))
            }
            None => None,
        };
        let ty = value.map_or(ValueType::Unit, |v| self.type_of(v));
        let block = self.emit(Expression::Block { statements: stmts.clone(), value }, ty, origin);
        self.note_block(block, &stmts, value);
        Some(block)
    }

    /// The expression of `pair` that `half` returns.
    fn half_of(pair: &Pair, half: Half) -> LoweredExpr {
        match half {
            Half::Presence => pair.is,
            _ => pair.value,
        }
    }

    /// `return` or `return value` in a function: leaves it with the value held to the function's
    /// result type.
    pub(super) fn lower_return(&mut self, scope: &mut ElaboratorScope, value: Option<BodyExpressionId>, span: Span, origin: IrOrigin) -> Option<LoweredExpr> {
        if !scope.values.inline_exits.is_empty() {
            let Some(value) = value else {
                self.refuse(scope.values.file, span, ValueForm::ReturnWithNoValueInInlinedFunction);
                return None;
            };
            let pair = self.lower_option(scope, value)?;
            return self.leave_inlined(scope, pair.is, pair.value, origin);
        }
        let Some(result) = scope.values.result.clone() else {
            self.refuse(scope.values.file, span, ValueForm::ReturnOutsideFunctionThatReturnsEarly);
            return None;
        };
        let lowered = match (value, &result.payload) {
            (Some(value), Some(_)) => {
                let pair = self.lower_option(scope, value)?;
                Some(Self::half_of(&pair, result.half))
            }
            // an `Option` a closure returns is the pair packed (`closures.rs`)
            (Some(value), None) => Some(self.lower_stored(scope, value, &result.value_type)?),
            (None, _) => None,
        };
        Some(self.emit_exit(Expression::Return(lowered), origin))
    }

    /// `inner?` (§1.8.14), where `inner` is an `Option`: its payload, or the function returns the
    /// empty `Option`.
    pub(super) fn lower_try(&mut self, scope: &mut ElaboratorScope, inner: BodyExpressionId, span: Span, origin: IrOrigin) -> Option<LoweredExpr> {
        if !scope.values.inline_exits.is_empty() {
            return self.lower_inlined_try(scope, inner, span, origin);
        }
        // the `None` the exit returns: the half of a function's pair, or the packed `None` of a closure that returns an `Option`
        let none = match scope.values.result.clone() {
            Some(FunctionResult { half: Half::Presence, payload: Some(_), .. }) => Some(ValueType::Bool),
            Some(FunctionResult { payload: Some(payload), .. }) => Some(payload),
            Some(FunctionResult { value_type: packed @ ValueType::Option(_), payload: None, .. }) => Some(packed),
            _ => None,
        };
        let Some(none) = none else {
            self.refuse(scope.values.file, span, ValueForm::OutsideFunctionThatReturnsOption);
            return None;
        };
        let pair = self.lower_option(scope, inner)?;
        // the flag of `None` is `false`, the zero of `bool`
        let Some(empty) = self.zero(&none, origin.clone()) else {
            self.refuse(scope.values.file, span, ValueForm::WherePayloadHasNoZeroInIr);
            return None;
        };
        let exit = self.emit_exit(Expression::Return(Some(empty)), origin.clone());
        let base = self.type_of(pair.value);
        let exit = self.fit_to(exit, &base);
        Some(self.emit(Expression::If { condition: pair.is, then: pair.value, otherwise: exit }, base, origin))
    }

    /// The pair `(f.is(args), f.val(args))` of a call of a function that returns an `Option`: the
    /// arguments are lowered once for each half.
    ///
    /// A function that reaches `emit` or takes a `str` is inlined where it stands (§19 rule 10), and
    /// its body must run once: see `lower_inlined_option_call`.
    pub(super) fn lower_option_call(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, function: DeclarationId) -> Option<Pair> {
        // `W::f(..)`, `Self::f(..)`, `S::f(..)`: the function the instance dispatches to, both halves for its instance
        if let Some(dispatched) = self.associated_function(scope, expr) {
            let (function, instance) = dispatched?;
            return self.lower_option_halves(scope, expr, function, instance);
        }
        // one that reaches an analog intrinsic is expanded where it stands, its `Option` packed (`intrinsic_reach.rs`)
        if let Some(expanded) = self.expand_option_call(scope, expr, function) {
            return expanded;
        }
        // a generic function runs for the arguments the checker recorded at the call, one instance of each half (§3.8.10)
        let instance = if self.runs_for_arguments(function) { Some(self.functions().concrete_instance(expr)?) } else { None };
        let arguments = instance.as_ref().map(|instance| instance.arguments.clone()).unwrap_or_default();
        if self.digital().is_inlined(function) {
            let Some(instance) = instance else { return self.lower_inlined_option_call(scope, expr, function) };
            let outer = self.elaboration.state.constants.set_substitution(self.instance_substitution(instance.item, &instance.arguments));
            let inlined = self.lower_inlined_option_call(scope, expr, function);
            self.state.constants.set_substitution(outer);
            return inlined;
        }
        self.lower_option_halves(scope, expr, function, arguments)
    }

    /// The call `expr` of `function`, which returns an `Option`, expanded where it stands and split into its halves. `None`
    /// for a call that is not expanded, or whose body the expansion has no reading of; `Some(None)` after a diagnostic.
    fn expand_option_call(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, function: DeclarationId) -> Option<Option<Pair>> {
        if !self.analog().expands_call(scope, expr, function) {
            return None;
        }
        let before = self.state.diagnostics.len();
        let Some(packed) = self.analog().expand_function_call_symbolically(scope, expr)? else {
            if !self.analog().only_refusals_since(before) {
                return Some(None);
            }
            self.state.diagnostics.truncate(before);
            return None;
        };
        let ValueType::Option(payload) = self.type_of(packed) else {
            self.internal_error("an expanded call that returns an `Option` lowered to another type");
            return Some(None);
        };
        let origin = self.expression_origin(expr);
        let is = self.emit(Expression::OptionPart { option: packed, part: LevelPart::Is }, ValueType::Bool, origin.clone());
        let value = self.emit(Expression::OptionPart { option: packed, part: LevelPart::Value }, *payload, origin);
        Some(Some(Pair { is, value, literal: None }))
    }

    /// The call `expr` of `function` for the instance `arguments` that returns an `Option`: a call of each half, the arguments
    /// lowered once for each. `None` after a diagnostic.
    pub(super) fn lower_option_halves(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, function: DeclarationId, arguments: Vec<ConcreteValue>) -> Option<Pair> {
        let origin = self.expression_origin(expr);
        let first = self.lower_arguments(scope, expr, function, &arguments)?;
        let (presence, is_ty) = self.functions().request_instance(function, arguments.clone(), Half::Presence)?;
        let (payload, val_ty) = self.functions().request_instance(function, arguments.clone(), Half::Payload)?;
        let second = self.lower_arguments(scope, expr, function, &arguments)?;
        let is = self.emit(Expression::Call { function: presence, arguments: first }, is_ty, origin.clone());
        let val = self.emit(Expression::Call { function: payload, arguments: second }, val_ty, origin);
        Some(Pair { is, value: val, literal: None })
    }

    /// A call of an inlined function that returns an `Option` (§19 rule 10): the body runs once. Its
    /// statements, then the tail's pair, assign two temporaries; `is` is the block that runs them and
    /// reads the flag, `val` reads the payload, which every reader of the pair does after `is`. The
    /// temporaries are declared before the statement being lowered (`ValueScope::pending`), where every read
    /// sees them bound, so the `emit` of the body runs exactly once per call. A body that leaves early
    /// runs inside a `loop` that ends with a `break`: its `return` and `?` assign the temporaries and
    /// break out (`leave_inlined`). `None` after a diagnostic.
    fn lower_inlined_option_call(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, function: DeclarationId) -> Option<Pair> {
        let origin = self.expression_origin(expr);
        let span = self.state.design.expression_node(expr).span;
        let slots = self.call_slots(expr);
        let (mut stmts, body) = if self.state.types.record_arguments(expr).is_some() {
            self.digital().bind_variadic_arguments(scope, expr, function)?
        } else {
            self.digital().bind_inlined_arguments(scope, (expr, &slots), function)?
        };
        let tail = match body.statements.last().map(|s| self.state.design.statement_node(*s).kind.clone()) {
            Some(BodyStatementKind::Expression { expression: expr, semi: false }) => expr,
            _ => {
                self.refuse(scope.values.file, span, ValueForm::FunctionReturningOptionWithNoTailValue);
                return None;
            }
        };
        let early = self.returns_early(&body);
        let slots = if early { Some(self.declare_exit_slots(function, scope, span, &origin)?) } else { None };
        if let Some(frame) = &slots {
            scope.values.inline_exits.push(frame.clone());
            scope.values.loops.push(ValueLoopFrame);
        }
        let lowered = self.lower_statements(scope, &body.statements[..body.statements.len() - 1]).and_then(|(mut inner, last)| {
            // a block-like statement just before the tail (`if c { .. }`) comes back as the value of the slice
            if let Some(last) = last {
                inner.push(self.statement(Statement::Expression(last)));
                if scope.values.inline_exits.last_mut().is_some_and(|frame| std::mem::take(&mut frame.loop_flagged)) {
                    let origin = self.expression_origin(tail);
                    inner.push(self.leave_if_inlined_return_ran(scope, origin));
                }
            }
            Some((inner, self.lower_option(scope, tail)?))
        });
        let frame = slots.as_ref().and_then(|_| {
            scope.values.loops.pop();
            scope.values.inline_exits.pop()
        });
        let (inner, pair) = lowered?;
        // where the code holds no locals (a `noise` density) a body that is its tail alone is that tail's pair: it reads the
        // same wherever it is read, so it needs no temporary
        if frame.is_none() && stmts.is_empty() && inner.is_empty() && scope.digital.no_locals {
            return Some(pair);
        }
        let (is_local, val_local) = match &frame {
            Some(frame) => {
                let mut body = inner;
                body.push(self.assign_local(frame.is, pair.is));
                body.push(self.assign_local(frame.value, pair.value));
                let leave = self.emit_exit(Expression::Break(None), origin.clone());
                body.push(self.statement(Statement::Expression(leave)));
                let looped = self.emit(Expression::Loop { body }, ValueType::Unit, origin.clone());
                stmts.push(self.assign_flag(frame.flag, false, &origin));
                stmts.push(self.statement(Statement::Expression(looped)));
                (frame.is, frame.value)
            }
            None => {
                stmts.extend(inner);
                let is_local = self.declare_temporary(scope, "option.is", pair.is, &origin)?;
                let val_local = self.declare_temporary(scope, "option.val", pair.value, &origin)?;
                for (local, value) in [(is_local, pair.is), (val_local, pair.value)] {
                    stmts.push(self.assign_local(local, value));
                }
                (is_local, val_local)
            }
        };
        let is_ty = scope.values.locals[is_local as usize].value_type.clone();
        let val_ty = scope.values.locals[val_local as usize].value_type.clone();
        let read_is = self.emit(Expression::Local(is_local), is_ty.clone(), origin.clone());
        let is = self.emit(Expression::Block { statements: stmts, value: Some(read_is) }, is_ty, origin.clone());
        let val = self.emit(Expression::Local(val_local), val_ty, origin);
        Some(Pair { is, value: val, literal: None })
    }

    /// The temporaries of an inlined `Option` function that leaves early: its flag and payload, of the
    /// types its signature gives, and the loop flag.
    fn declare_exit_slots(&mut self, function: DeclarationId, scope: &mut ElaboratorScope, span: Span, origin: &IrOrigin) -> Option<InlineExit> {
        let declared = match &self.state.design.declaration_data(function).kind {
            DeclarationKind::Fn(f) => f.return_type.and_then(|t| self.typed_written(t)).map(|declared| self.state.constants.substitution().apply(&declared)),
            _ => None,
        };
        let payload = declared.as_ref().and_then(|declared| declared.optional_payload(self.state.design)).and_then(|payload| self.stored_type(payload));
        let Some(payload) = payload else {
            self.refuse(scope.values.file, span, ValueForm::FunctionReturningOptionWhosePayloadHasNo);
            return None;
        };
        let is = self.declare_typed(scope, "option.is", ValueType::Bool, origin)?;
        let val = self.declare_typed(scope, "option.val", payload, origin)?;
        let flag = self.declare_typed(scope, "option.left", ValueType::Bool, origin)?;
        Some(InlineExit { is, value: val, flag, depth: scope.values.loops.len() + 1, flag_uses: 0, loop_flagged: false })
    }

    /// `return pair` or the `None` of a `?` inside an inlined `Option` function: the pair is assigned to
    /// its temporaries and the body's `loop` is left (from inside a loop of the body, through the flag
    /// its statements test). Diverges. `None` after a diagnostic.
    fn leave_inlined(&mut self, scope: &mut ElaboratorScope, is: LoweredExpr, val: LoweredExpr, origin: IrOrigin) -> Option<LoweredExpr> {
        let frame = scope.values.inline_exits.last()?.clone();
        let mut stmts = vec![self.assign_local(frame.is, is), self.assign_local(frame.value, val)];
        if scope.values.loops.len() > frame.depth {
            stmts.push(self.assign_flag(frame.flag, true, &origin));
            if let Some(top) = scope.values.inline_exits.last_mut() {
                top.flag_uses += 1;
            }
        }
        let leave = self.emit_exit(Expression::Break(None), origin.clone());
        let block = self.emit(Expression::Block { statements: stmts.clone(), value: Some(leave) }, ValueType::Unit, origin);
        self.note_block(block, &stmts, Some(leave));
        Some(block)
    }

    /// `inner?` inside an inlined `Option` function: its payload, or the function leaves with `None`.
    fn lower_inlined_try(&mut self, scope: &mut ElaboratorScope, inner: BodyExpressionId, span: Span, origin: IrOrigin) -> Option<LoweredExpr> {
        let pair = self.lower_option(scope, inner)?;
        let frame = scope.values.inline_exits.last()?.clone();
        let payload = scope.values.locals[frame.value as usize].value_type.clone();
        let none = self.emit(Expression::Bool(false), ValueType::Bool, origin.clone());
        let Some(zero) = self.zero(&payload, origin.clone()) else {
            self.refuse(scope.values.file, span, ValueForm::WherePayloadHasNoZeroInIr);
            return None;
        };
        let exit = self.leave_inlined(scope, none, zero, origin.clone())?;
        let base = self.type_of(pair.value);
        let exit = self.fit_to(exit, &base);
        Some(self.emit(Expression::If { condition: pair.is, then: pair.value, otherwise: exit }, base, origin))
    }

    /// After a loop of an inlined body in which a `return` ran: `if left { break }`, which leaves the next
    /// loop out, up to the one the body runs in.
    pub(super) fn leave_if_inlined_return_ran(&mut self, scope: &ElaboratorScope, origin: IrOrigin) -> StatementId {
        let flag = scope.values.inline_exits.last().map_or(0, |frame| frame.flag);
        let flag_ty = scope.values.locals[flag as usize].value_type.clone();
        let read = self.emit(Expression::Local(flag), flag_ty.clone(), origin.clone());
        let leave = self.emit_exit(Expression::Break(None), origin.clone());
        let nothing = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
        let test = self.emit(Expression::If { condition: read, then: leave, otherwise: nothing }, ValueType::Unit, origin);
        self.statement(Statement::Expression(test))
    }

    /// The statement `flag = raised;`.
    fn assign_flag(&mut self, flag: u32, raised: bool, origin: &IrOrigin) -> StatementId {
        let value = self.emit(Expression::Bool(raised), ValueType::Bool, origin.clone());
        self.assign_local(flag, value)
    }

    /// The statement `local = value;`.
    fn assign_local(&mut self, local: u32, value: LoweredExpr) -> StatementId {
        self.statement(Statement::Assign { place: Place { local, path: Vec::new() }, operator: None, value })
    }

    /// A new mutable local `name` of the type of `value`, declared with the zero of it in
    /// `ValueScope::pending`. `None` after a diagnostic.
    fn declare_temporary(&mut self, scope: &mut ElaboratorScope, name: &str, value: LoweredExpr, origin: &IrOrigin) -> Option<u32> {
        let ty = self.type_of(value);
        self.declare_typed(scope, name, ty, origin)
    }

    /// A new mutable local `name` of type `ty`, declared with the zero of it in `ValueScope::pending`.
    /// `None` after a diagnostic.
    fn declare_typed(&mut self, scope: &mut ElaboratorScope, name: &str, ty: ValueType, origin: &IrOrigin) -> Option<u32> {
        let init = self.zero(&ty, origin.clone())?;
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: name.to_string(), value_type: ty, mutable: true });
        let declaration = self.statement(Statement::Let { local, initial_value: init });
        scope.values.pending.push(declaration);
        Some(local)
    }

    /// The function `expr` calls when its result is an `Option`.
    pub(in crate::elaboration) fn calls_option_function(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let Some(Callee::Function(function)) = self.state.types.callee(expr) else { return None };
        self.call_returns_option(expr, function).then_some(function)
    }

    /// Whether the call `expr` of `function` returns an `Option`: its written result is one, or the result the instance
    /// it calls gives its type parameter is (`fn idt<T>(x: T) -> T` called with `Some(..)`).
    fn call_returns_option(&self, expr: BodyExpressionId, function: DeclarationId) -> bool {
        let DeclarationKind::Fn(f) = &self.state.design.declaration_data(function).kind else { return false };
        let written = f.return_type.and_then(|t| self.typed_written(t)).is_some_and(|t| t.is_optional(self.state.design));
        written || (self.runs_for_arguments(function) && self.typed(expr).is_some_and(|t| t.is_optional(self.state.design)))
    }

    /// The method `expr` calls when its result is an `Option`.
    pub(super) fn calls_option_method(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let Some(Callee::Method(function)) = self.state.types.callee(expr) else { return None };
        self.call_returns_option(expr, function).then_some(function)
    }

    /// A call `receiver.f(arguments)` of a method that returns an `Option`: the pair of its two halves, each a call of
    /// the method's instance for the arguments its `impl` takes from the receiver (`Logic<4>` gives `N = 4`). The
    /// receiver and the arguments are lowered once for each half. `None` after a diagnostic.
    pub(super) fn lower_option_instance_method(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, function: DeclarationId, receiver: BodyExpressionId, arguments: &[BodyExpressionId]) -> Option<Pair> {
        let span = self.state.design.expression_node(expr).span;
        if self.digital().is_inlined(function) {
            self.refuse(scope.values.file, span, ValueForm::MethodOnNatureThatReturnsOption);
            return None;
        }
        let origin = self.expression_origin(expr);
        let receiver_type = self.typed(receiver)?;
        let instance = if self.is_generic_impl_item(function) {
            let Some(values) = self.call_impl_arguments(expr, function, &receiver_type) else {
                self.internal_error("the checker recorded no arguments of the generic impl of this method");
                return None;
            };
            values.iter().map(|value| self.functions().concrete_argument(value, scope.values.file, span)).collect::<Option<Vec<_>>>()?
        } else if self.is_trait_function(function) {
            self.trait_function_instance(scope, expr, function, receiver)?
        } else {
            Vec::new()
        };
        let lower_all = |this: &mut Self, scope: &mut ElaboratorScope| -> Option<Vec<LoweredExpr>> {
            let mut lowered = vec![this.lower_expression(scope, receiver)?];
            for argument in arguments {
                lowered.push(this.lower_expression(scope, *argument)?);
            }
            Some(lowered)
        };
        let first = lower_all(self, scope)?;
        let (presence, is_ty) = self.functions().request_instance(function, instance.clone(), Half::Presence)?;
        let (payload, val_ty) = self.functions().request_instance(function, instance, Half::Payload)?;
        let second = lower_all(self, scope)?;
        let is = self.emit(Expression::Call { function: presence, arguments: first }, is_ty, origin.clone());
        let val = self.emit(Expression::Call { function: payload, arguments: second }, val_ty, origin);
        Some(Pair { is, value: val, literal: None })
    }
}
