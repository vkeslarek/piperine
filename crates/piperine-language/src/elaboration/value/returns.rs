//! `return` and `?` (part I §1.8.13, §1.8.14).
//!
//! A function with a `return` or a `?` has the result type of its signature (`FunctionResult`): every return and the tail are
//! held to it. `?` runs the `branch` of the operand's `Try` impl (`try_impls.rs`), an `Option`'s among them.
//!
//! A function inlined where it is called (§19 rule 10) whose body leaves early runs inside a `loop`: its tail, each `return`
//! and each `?` assign the result to a temporary and leave the loop (`InlineExit`).

use super::ValueLowering;
use piperine_ir::{Expression, ExpressionId as LoweredExpr, Local, IrOrigin, Place, Statement, StatementId, ValueType};

use super::control::ValueLoopFrame;

use crate::elaboration::digital::references::ReferenceSelection;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Span;
use crate::pom::{BlockNode, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, FileId, BodyStatementKind};
use crate::types::CheckedType;

/// What a `return` of the function being lowered must give.
#[derive(Clone)]
pub(in crate::elaboration) struct FunctionResult {
    /// The IR type of the value returned.
    pub(in crate::elaboration) value_type: ValueType,
}

/// An inlined function that leaves early (§19 rule 10, §1.8.13): where its `return` and `?` write the value they give.
#[derive(Clone)]
pub(in crate::elaboration) struct InlineExit {
    /// The temporary holding the result, and the flag that says a `return` ran inside a loop of the body.
    value: u32,
    flag: u32,
    /// How many loops `scope.loops` holds at the body of the inlined function: a `return` above that
    /// depth is inside a loop of its own and sets `flag` before it breaks.
    depth: usize,
    /// How many `return`s set `flag` so far; a loop of the body that raised it is followed by the test.
    pub(super) flag_uses: usize,
}

impl ValueLowering<'_, '_, '_> {
    /// The body of `function`, at the result type its signature gives (`FunctionResult`) when the body returns early.
    pub(in crate::elaboration) fn lower_function_body(&mut self, scope: &mut ElaboratorScope, function: DeclarationId, file: FileId, body: &BlockNode) -> Option<LoweredExpr> {
        if self.returns_early(body) {
            let value_type = self.declared_result(function).unwrap_or(ValueType::Unit);
            scope.values.result = Some(FunctionResult { value_type });
        }
        let lowered = self.lower_block(scope, file, &body.statements, body.span)?;
        match scope.values.result.clone() {
            Some(result) => Some(self.fit_to(lowered, &result.value_type)),
            // a body that only diverges (`{ panic("..") }`) has the type the function declares
            None if self.state.values.divergences.diverges(lowered) => {
                let declared = self.declared_result(function).unwrap_or(ValueType::Unit);
                Some(self.fit_to(lowered, &declared))
            }
            None => Some(lowered),
        }
    }

    /// The IR type of the result `function` declares, in the instance being lowered; `None` for a function that declares none.
    pub(in crate::elaboration) fn declared_result(&self, function: DeclarationId) -> Option<ValueType> {
        let declared = match &self.state.design.declaration_data(function).kind {
            DeclarationKind::Fn(f) => f.return_type.and_then(|t| self.typed_written(t)).map(|declared| self.state.constants.substitution().apply(&declared)),
            _ => None,
        };
        self.computed_value_type(&declared?)
    }

    /// Whether `body` holds a `return` or a `?`.
    pub(in crate::elaboration) fn returns_early(&self, body: &BlockNode) -> bool {
        let mut inside = Vec::new();
        for expr in crate::pom::BodyWalk::new(self.state.design).block_expressions(body) {
            crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(expr, &mut inside);
        }
        inside.iter().any(|e| matches!(self.state.design.expression_node(*e).kind, BodyExpressionKind::Return(_) | BodyExpressionKind::Try(_)))
    }

    /// Whether the closure body `body` holds a `return` or a `?`, which leave the closure (§1.5.15).
    pub(in crate::elaboration) fn leaves_early(&self, body: BodyExpressionId) -> bool {
        let mut inside = Vec::new();
        crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(body, &mut inside);
        inside.iter().any(|e| matches!(self.state.design.expression_node(*e).kind, BodyExpressionKind::Return(_) | BodyExpressionKind::Try(_)))
    }

    /// `return` or `return value` in a function: leaves it with the value held to the function's
    /// result type; in an inlined function, leaves its loop with the value in its temporary.
    pub(super) fn lower_return(&mut self, scope: &mut ElaboratorScope, value: Option<BodyExpressionId>, span: Span, origin: IrOrigin) -> Option<LoweredExpr> {
        let lowered = match value {
            Some(value) => Some(self.lower_expression(scope, value)?),
            None => None,
        };
        if !scope.values.inline_exits.is_empty() {
            let lowered = lowered.unwrap_or_else(|| self.emit(Expression::Unit, ValueType::Unit, origin.clone()));
            return self.leave_inlined(scope, lowered, origin);
        }
        if scope.values.result.is_none() {
            self.broken_invariant(scope.values.file, span, "a `return` outside a function that returns early reached lowering");
            return None;
        }
        Some(self.emit_exit(Expression::Return(lowered), origin))
    }

    /// The exit a `?` takes with `broken`, the value its `branch` gave to leave with: the `return` of the function or closure, or
    /// the leaving of an inlined function's loop.
    pub(super) fn try_exit(&mut self, scope: &mut ElaboratorScope, broken: LoweredExpr, origin: IrOrigin) -> Option<LoweredExpr> {
        if scope.values.inline_exits.is_empty() {
            return Some(self.emit_exit(Expression::Return(Some(broken)), origin));
        }
        self.leave_inlined(scope, broken, origin)
    }

    /// The value of `body`, the body of the inlined function `function` (§19 rule 10), its arguments bound: its statements and
    /// its tail, or, when it leaves early (§1.8.13), the body inside a `loop` that ends with a `break`, whose tail, each `return`
    /// and each `?` assign the result temporary and break out (`leave_inlined`). The temporaries are declared before the
    /// statement being lowered (`ValueScope::pending`), where every read sees them bound, so the body runs exactly once per call.
    /// `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_inlined_body_value(&mut self, scope: &mut ElaboratorScope, body: &BlockNode, function: DeclarationId, origin: IrOrigin) -> Option<(Vec<StatementId>, Option<LoweredExpr>)> {
        // the operands held around the call are the caller's: a recursion runs the same expressions again
        let held = std::mem::take(&mut scope.values.held);
        let outer = std::mem::replace(&mut scope.values.in_a_call, true);
        let result = self.inlined_result(function, scope).unwrap_or(ValueType::Unit);
        let lowered = if self.returns_early(body) {
            self.lower_leaving_body(scope, result, origin, |values, scope| values.lower_inlined_body(scope, body))
        } else {
            self.lower_statements(scope, &body.statements).map(|(statements, value)| self.value_of_ended(statements, value, &result))
        };
        scope.values.in_a_call = outer;
        scope.values.held = held;
        lowered
    }

    /// The body `body` of the closure `closure` run where its call stands, its parameters bound: its statements and its value, a `return`
    /// and a `?` in it leaving it alone (§1.5.15). `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_inlined_closure(&mut self, scope: &mut ElaboratorScope, closure: BodyExpressionId, body: BodyExpressionId, origin: IrOrigin) -> Option<(Vec<StatementId>, Option<LoweredExpr>)> {
        let held = std::mem::take(&mut scope.values.held);
        let outer = std::mem::replace(&mut scope.values.in_a_call, true);
        let lowered = if self.leaves_early(body) {
            let result = self.closure_result(closure, body).unwrap_or(ValueType::Unit);
            self.lower_leaving_body(scope, result.clone(), origin, |values, scope| {
                let (statements, value) = values.lower_inlined_closure_body(scope, body)?;
                Some((statements, value.map(|value| values.fit_to(value, &result))))
            })
        } else {
            self.lower_inlined_closure_body(scope, body)
        };
        scope.values.in_a_call = outer;
        scope.values.held = held;
        lowered
    }

    /// The statements and the value of the closure body `body`: a call that writes a record and gives nothing is a statement.
    fn lower_inlined_closure_body(&mut self, scope: &mut ElaboratorScope, body: BodyExpressionId) -> Option<(Vec<StatementId>, Option<LoweredExpr>)> {
        let mut statements = Vec::new();
        if matches!(self.typed(body), Some(CheckedType::Unit))
            && let Some(lowered) = self.digital().lower_record_statement(scope, &mut statements, body)
        {
            return lowered.then_some((statements, None));
        }
        let value = self.lower_expression(scope, body)?;
        Some((statements, Some(value)))
    }

    /// The body `lower` gives, whose exits leave it with a value of the type `result`, run inside a `loop` it leaves by a `break`:
    /// its statements and the read of its value. `None` after a diagnostic.
    fn lower_leaving_body(&mut self, scope: &mut ElaboratorScope, result: ValueType, origin: IrOrigin, lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> Option<(Vec<StatementId>, Option<LoweredExpr>)>) -> Option<(Vec<StatementId>, Option<LoweredExpr>)> {
        let mut stmts = Vec::new();
        let frame = self.declare_exit_slots(result, scope, &origin)?;
        scope.values.inline_exits.push(frame.clone());
        scope.values.loops.push(ValueLoopFrame { value: ValueType::Unit });
        let lowered = lower(self, scope);
        scope.values.loops.pop();
        scope.values.inline_exits.pop();
        let (mut inner, tail) = lowered?;
        if let Some(tail) = tail {
            inner.push(self.assign_local(frame.value, tail));
        }
        let leave = self.emit_exit(Expression::Break(None), origin.clone());
        inner.push(self.statement(Statement::Expression(leave)));
        let looped = self.emit(Expression::Loop { body: inner }, ValueType::Unit, origin.clone());
        stmts.push(self.assign_flag(frame.flag, false, &origin));
        stmts.push(self.statement(Statement::Expression(looped)));
        let value_type = scope.values.locals[frame.value as usize].value_type.clone();
        Some((stmts, Some(self.emit(Expression::Local(frame.value), value_type, origin))))
    }

    /// The statements of the inlined `body` and its tail value, a block-like statement just before the tail followed by the
    /// test of a `return` that ran in one of its loops.
    fn lower_inlined_body(&mut self, scope: &mut ElaboratorScope, body: &BlockNode) -> Option<(Vec<StatementId>, Option<LoweredExpr>)> {
        let tail = match body.statements.last().map(|s| self.state.design.statement_node(*s).kind.clone()) {
            Some(BodyStatementKind::Expression { expression, semi: false }) => Some(expression),
            _ => None,
        };
        let statements = if tail.is_some() { &body.statements[..body.statements.len() - 1] } else { &body.statements[..] };
        let (mut inner, last) = self.lower_statements(scope, statements)?;
        // the statement before the tail is the value of the statements lowered here when it is written without a `;`
        let start = inner.len().saturating_sub(1);
        if let Some(last) = last {
            inner.push(self.statement(Statement::Expression(last)));
        }
        // the tail after a statement that leaves is code no run reaches, and so is the one after a `let` of an exit
        if self.end_code_of_a_call(scope, &mut inner, start) || statements.iter().any(|statement| self.binds_an_exit(self.state.design.statement_node(*statement))) {
            return Some((inner, None));
        }
        let tail = match tail {
            Some(tail) => Some(self.lower_expression(scope, tail)?),
            None => None,
        };
        Some((inner, tail))
    }

    /// Ends `statements`, code of a body run where its call stands, at the first from `start` on that never gives the run back (§1.5.16),
    /// and says whether there is one: what follows it is not lowered. So a recursion ends where its decisions fold to a `return`, and a
    /// function that leaves for a node left out reads that node nowhere after (§3.2.8). A `let` or an assignment of a value that never
    /// is becomes the exit alone.
    pub(super) fn end_code_of_a_call(&mut self, scope: &ElaboratorScope, statements: &mut Vec<StatementId>, start: usize) -> bool {
        if !scope.values.in_a_call && scope.analog.expanding.is_empty() {
            return false;
        }
        let ends = |statement: &StatementId| match self.state.builder.statement_kind(*statement) {
            Some(Statement::Expression(value) | Statement::Let { initial_value: value, .. } | Statement::Assign { value, .. }) => Some(*value).filter(|value| self.state.values.divergences.ends_code(*value)),
            _ => None,
        };
        let Some((position, exit)) = statements.iter().enumerate().skip(start).find_map(|(position, statement)| Some((position, ends(statement)?))) else { return false };
        statements.truncate(position);
        statements.push(self.statement(Statement::Expression(exit)));
        true
    }

    /// The statements and the value of a body with no `return` whose `statements` end in a statement that never gives the run back (a
    /// `panic`) and no `value`: that statement is the value, of the type `result` its call has.
    fn value_of_ended(&mut self, mut statements: Vec<StatementId>, value: Option<LoweredExpr>, result: &ValueType) -> (Vec<StatementId>, Option<LoweredExpr>) {
        let last = statements.last().and_then(|last| self.state.builder.statement_kind(*last));
        match last {
            Some(Statement::Expression(ended)) if value.is_none() && *result != ValueType::Unit && self.state.values.divergences.ends_code(*ended) => {
                let ended = *ended;
                statements.pop();
                (statements, Some(self.fit_to(ended, result)))
            }
            _ => (statements, value),
        }
    }

    /// The temporaries of an inlined function that leaves early: its result, of the type `result`, and the loop flag.
    fn declare_exit_slots(&mut self, result: ValueType, scope: &mut ElaboratorScope, origin: &IrOrigin) -> Option<InlineExit> {
        let value = self.declare_typed(scope, "inlined.result", result, origin)?;
        let flag = self.declare_typed(scope, "inlined.left", ValueType::Bool, origin)?;
        Some(InlineExit { value, flag, depth: scope.values.loops.len() + 1, flag_uses: 0 })
    }

    /// The IR type of the result of the inlined `function`: that of a reference is the pair of its place where one is being bound
    /// (`digital/references.rs`), else the value a read of it gives; that of a node is the probe of it (`analog/node_choice.rs`).
    fn inlined_result(&self, function: DeclarationId, scope: &ElaboratorScope) -> Option<ValueType> {
        let returned = match &self.state.design.declaration_data(function).kind {
            DeclarationKind::Fn(written) => written.return_type.and_then(|written| self.typed_written(written)),
            _ => None,
        };
        let gives_a_bundle = matches!(&self.state.design.declaration_data(function).kind, DeclarationKind::Fn(written) if written.return_type.is_some_and(|written| self.state.design.bundle_struct_of_type(written).is_some()));
        match returned {
            _ if gives_a_bundle && scope.values.reference_selection.is_some() => Some(ReferenceSelection::value_type()),
            Some(CheckedType::Node(_) | CheckedType::AnyNode) if let Some(chosen) = &scope.values.chosen_operand => Some(chosen.value_type()),
            Some(CheckedType::Carrier { .. }) if scope.values.reference_selection.is_some() => Some(ReferenceSelection::value_type()),
            Some(CheckedType::Carrier { value, .. }) => self.computed_value_type(&self.state.constants.substitution().apply(&value)),
            _ => self.declared_result(function),
        }
    }

    /// The result type of the innermost inlined function that leaves early, its temporary's.
    pub(super) fn inlined_result_type(&self, scope: &ElaboratorScope) -> Option<ValueType> {
        let frame = scope.values.inline_exits.last()?;
        Some(scope.values.locals[frame.value as usize].value_type.clone())
    }

    /// `return value` or the exit of a `?` inside an inlined function: the value is assigned to its temporary and the body's
    /// `loop` is left (from inside a loop of the body, through the flag its statements test). Diverges. `None` after a diagnostic.
    fn leave_inlined(&mut self, scope: &mut ElaboratorScope, value: LoweredExpr, origin: IrOrigin) -> Option<LoweredExpr> {
        let frame = scope.values.inline_exits.last()?.clone();
        let mut stmts = vec![self.assign_local(frame.value, value)];
        if scope.values.loops.len() > frame.depth {
            stmts.push(self.assign_flag(frame.flag, true, &origin));
            if let Some(top) = scope.values.inline_exits.last_mut() {
                top.flag_uses += 1;
            }
        }
        let leave = self.leave_loop_around(scope, origin.clone());
        let block = self.emit(Expression::Block { statements: stmts.clone(), value: Some(leave) }, ValueType::Unit, origin);
        self.note_block(block, &stmts, Some(leave));
        Some(block)
    }

    /// After a loop of an inlined body in which a `return` ran: `if left { break }`, which leaves the next
    /// loop out, up to the one the body runs in.
    pub(super) fn leave_if_inlined_return_ran(&mut self, scope: &ElaboratorScope, origin: IrOrigin) -> StatementId {
        let flag = scope.values.inline_exits.last().map_or(0, |frame| frame.flag);
        let flag_ty = scope.values.locals[flag as usize].value_type.clone();
        let read = self.emit(Expression::Local(flag), flag_ty.clone(), origin.clone());
        let leave = self.leave_loop_around(scope, origin.clone());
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
    pub(super) fn assign_local(&mut self, local: u32, value: LoweredExpr) -> StatementId {
        self.statement(Statement::Assign { place: Place { local, path: Vec::new() }, operator: None, value })
    }

    /// A new mutable local `name` of type `ty`, declared with the zero of it in `ValueScope::pending`.
    /// `None` after a diagnostic.
    fn declare_typed(&mut self, scope: &mut ElaboratorScope, name: &str, ty: ValueType, origin: &IrOrigin) -> Option<u32> {
        let Some(init) = self.zero(&ty, origin.clone()) else {
            self.internal_error(&format!("the temporary `{name}` has a type with no zero"));
            return None;
        };
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: name.to_string(), value_type: ty, mutable: true });
        let declaration = self.statement(Statement::Let { local, initial_value: init });
        scope.values.pending.push(declaration);
        Some(local)
    }
}
