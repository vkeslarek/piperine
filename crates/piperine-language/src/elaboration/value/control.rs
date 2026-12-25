//! Mutation and control flow (part I §1.5.12, §1.7.5, §1.8): `let mut`, assignment, the deferred
//! `let x;`, loops and the exits that leave them.
//!
//! A local the body assigns is a `mutable` IR local, whatever the source wrote on its `let`
//! (every local is a place, §1.5.12), and an assignment is `Statement::Assign`.

use super::state::{RuntimeExit, UnrolledExit};
use super::ValueLowering;
use crate::elaboration::analog::AnalogLowering;
use crate::elaboration::analog::expansion::Environment;
use piperine_ir::{Expression, ExpressionId as LoweredExpr, Local, IrOrigin, Place, Projection, Statement, StatementId as LoweredStmt, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BlockNode, DeclarationId, BodyExpressionId, BodyExpressionKind, FileId, PatternId, BodyPatternKind, PomResolution};
use crate::types::Callee;

/// One loop the code being lowered sits in; `ValueScope::loops` holds them, innermost last.
pub(in crate::elaboration) struct ValueLoopFrame {
    /// The type of what a `break` of the loop carries: `()` for a loop that gives no value.
    pub(in crate::elaboration) value: ValueType,
}

impl ValueLowering<'_, '_, '_> {
    /// `let x;` (§1.7.5): a local with no value yet. The checker proves it is assigned before it is
    /// read, so the IR local starts as the zero of its type and is assignable. `false` after a diagnostic.
    pub(super) fn lower_deferred_let(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, pat: PatternId, file: FileId, span: crate::msl::Span) -> bool {
        let BodyPatternKind::Identifier { binding, sub: None, .. } = self.state.design.pattern_node(pat).kind.clone() else {
            self.broken_invariant(file, span, "a deferred `let` whose pattern is not a name reached lowering");
            return false;
        };
        let Some(local) = self.bind_local(scope, binding) else { return false };
        let ty = scope.values.locals[local as usize].value_type.clone();
        let origin = self.state.locator.origin(file, span);
        let Some(init) = self.zero(&ty, origin) else {
            self.broken_invariant(file, span, "a deferred `let` of a type with no zero in the IR reached lowering");
            return false;
        };
        let slot = &mut scope.values.locals[local as usize];
        slot.value_type = ty;
        slot.mutable = true;
        self.bind_let(out, local, init);
        true
    }

    /// `place = value;` or `place op= value;` as a statement of `out`. `false` after a diagnostic.
    pub(super) fn lower_assignment(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, expr: BodyExpressionId) -> bool {
        let node = self.state.design.expression_node(expr).clone();
        let BodyExpressionKind::Assign { op, left: lhs, right: rhs } = node.kind else { return false };
        let Some(mut place) = self.place_of(scope, lhs) else { return false };
        if self.place_type(scope, &place).is_none() {
            self.broken_invariant(scope.values.file, node.span, "an assignment to a place whose type has no value in the IR reached lowering");
            return false;
        }
        // `place op= value` evaluates each index once, before the old value and `value` (§1.5.12): the target reads it twice and the
        // value may assign what it names, so where either has an effect the index is held first
        let method = matches!(self.state.types.callee(expr), Some(Callee::Method(_)));
        if op.is_some() && (method || crate::pom::BodyWalk::new(self.state.design).operands(expr).into_iter().any(|operand| self.has_effect(operand))) {
            self.hold_indexes(scope, out, &mut place, node.span);
        }
        // `a &= b` on a library type is `a = a & b`: the call of the operator's `impl` function (Appendix H.10 rule 4)
        if op.is_some()
            && let Some(Callee::Method(function)) = self.state.types.callee(expr)
        {
            let origin = self.expression_origin(expr);
            let Some(value) = self.lower_method_call(scope, expr, function, lhs, &[rhs], origin) else { return false };
            out.push(self.statement(Statement::Assign { place, operator: None, value }));
            return true;
        }
        let Some(value) = self.lower_expression(scope, rhs) else { return false };
        out.push(self.statement(Statement::Assign { place, operator: op.map(Self::binary_op), value }));
        true
    }

    /// Binds each index of `place` that is no literal to a local of `out`, which the place reads from here on.
    fn hold_indexes(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, place: &mut Place, span: crate::msl::Span) {
        for step in &mut place.path {
            let Projection::Index(index) = step else { continue };
            let Some(kind) = self.state.builder.expression_kind(*index) else { continue };
            if matches!(kind, Expression::Integer(_)) {
                continue;
            }
            let origin = self.state.locator.origin(scope.values.file, span);
            let held = self.hold(scope, out, "at", *index);
            *index = self.read(scope, held, &origin);
        }
    }

    /// An assignment where a value is read (`if c { x = 1.0 }` without braces, a match arm): a
    /// block of the one statement, of type `()`.
    pub(super) fn lower_assignment_expression(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let mut stmts = Vec::new();
        if !self.lower_assignment(scope, &mut stmts, expr) {
            return None;
        }
        Some(self.emit(Expression::Block { statements: stmts, value: None }, ValueType::Unit, origin))
    }

    /// The value `place op= value`, the expression `assignment`, gives its place, over the value the place reads (§1.5.12). `None` after
    /// a diagnostic.
    pub(in crate::elaboration) fn compound_value(&mut self, scope: &mut ElaboratorScope, assignment: BodyExpressionId) -> Option<LoweredExpr> {
        let BodyExpressionKind::Assign { op: Some(op), left: place, right } = self.state.design.expression_node(assignment).kind else {
            self.internal_error("an assignment with no operator read as one with an operator");
            return None;
        };
        let origin = self.expression_origin(assignment);
        if let Some(Callee::Method(function)) = self.state.types.callee(assignment) {
            return self.lower_method_call(scope, assignment, function, place, &[right], origin);
        }
        let left = self.lower_expression(scope, place)?;
        let right = self.lower_expression(scope, right)?;
        let value_type = self.type_of(left);
        Some(self.emit(Expression::Binary { operator: Self::binary_op(op), left, right }, value_type, origin))
    }

    /// What each name `statement` assigns holds once it ran, in code whose names are values (`analog/symbolic.rs`): a block that binds
    /// each name to a local holding its value, runs the statement over them and gives the local. `None` after a diagnostic.
    pub(in crate::elaboration) fn values_after(&mut self, scope: &mut ElaboratorScope, statement: BodyExpressionId) -> Option<Vec<(DeclarationId, LoweredExpr)>> {
        let origin = self.expression_origin(statement);
        let mut names = self.state.constants.written_in(statement);
        names.sort_unstable();
        names.dedup();
        names.retain(|name| scope.analog.values.contains_key(name));
        let before = Environment::of(scope);
        let (mut statements, mut locals) = (Vec::new(), Vec::with_capacity(names.len()));
        for name in names {
            let Some(value) = scope.analog.values.remove(&name) else { continue };
            let value = self.own_copy(value);
            let local = self.hold_mutable(scope, &mut statements, "name", value);
            scope.values.local_index.insert(name, local);
            scope.values.unrolled.unbind(name);
            locals.push((name, local));
        }
        let ran = self.lower_from_root(scope, |values, scope| values.lower_expression(scope, statement));
        before.restore(scope);
        let ran = ran?;
        statements.push(self.statement(Statement::Expression(ran)));
        let mut after = Vec::with_capacity(locals.len());
        for (name, local) in locals {
            // each name runs the code apart from the others, so each has a copy of its own
            let code = if after.is_empty() { statements.clone() } else { self.run_again(&statements) };
            let value = self.read(scope, local, &origin);
            after.push((name, self.after_statements(code, value)));
        }
        Some(after)
    }

    /// The IR local an assignment's target names: a `let mut` or deferred local.
    pub(super) fn assigned_local(&mut self, scope: &ElaboratorScope, target: BodyExpressionId) -> Option<u32> {
        let node = self.state.design.expression_node(self.state.design.inside_parentheses(target)).clone();
        let BodyExpressionKind::Path(path) = &node.kind else {
            self.broken_invariant(scope.values.file, node.span, "an assignment to a field or an element reached lowering");
            return None;
        };
        let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) else {
            self.broken_invariant(scope.values.file, node.span, "an assignment to a name that is not a local reached lowering");
            return None;
        };
        match scope.values.local_index.get(&decl) {
            Some(index) if scope.values.locals[*index as usize].mutable => Some(*index),
            _ => {
                self.broken_invariant(scope.values.file, node.span, "an assignment to a local that is not mutable here reached lowering");
                None
            }
        }
    }
}

// ---- loops and the exits that leave them (§1.8.7 to §1.8.12) ------------------------------

impl ValueLowering<'_, '_, '_> {
    /// `while cond { body }`, whose condition is read before every iteration: type `()`.
    pub(super) fn lower_while(&mut self, scope: &mut ElaboratorScope, cond: BodyExpressionId, body: &BlockNode, origin: IrOrigin) -> Option<LoweredExpr> {
        if let BodyExpressionKind::Let { pattern: pat, expression: expr } = self.state.design.expression_node(cond).kind.clone() {
            return self.lower_while_let(scope, pat, expr, body, origin);
        }
        let cond = self.lower_in_loop(scope, |values, scope| values.lower_expression(scope, cond))?;
        // the first test never gives the run back: the loop is the exit it is (`operand_exits.rs`)
        if scope.values.in_a_call && self.state.values.divergences.ends_code(cond) {
            return Some(self.fit_to(cond, &ValueType::Unit));
        }
        let body = self.lower_loop_body(scope, body, ValueType::Unit)?;
        Some(self.emit(Expression::While { condition: cond, body }, ValueType::Unit, origin))
    }

    /// The statements of a loop body, lowered with the frame of a loop whose value has type
    /// `value` pushed (`break` reads it).
    pub(super) fn lower_loop_body(&mut self, scope: &mut ElaboratorScope, body: &BlockNode, value: ValueType) -> Option<Vec<LoweredStmt>> {
        scope.values.loops.push(ValueLoopFrame { value });
        let lowered = self.lower_in_loop(scope, |values, scope| values.lower_statements(scope, &body.statements));
        scope.values.loops.pop();
        let (mut stmts, tail) = lowered?;
        if let Some(tail) = tail {
            stmts.push(self.statement(Statement::Expression(tail)));
        }
        Some(stmts)
    }

    /// `loop { body }`: its value is what its `break`s carry, of the type the checker gave (`ty`).
    pub(super) fn lower_loop(&mut self, scope: &mut ElaboratorScope, body: &BlockNode, ty: ValueType, broke_never: bool, origin: IrOrigin) -> Option<LoweredExpr> {
        let body = self.lower_loop_body(scope, body, ty.clone())?;
        let looped = self.emit(Expression::Loop { body: body.clone() }, ty, origin);
        // a `loop` with no `break` never gives a value: it fits any type its position needs
        if broke_never {
            self.note_exit(looped, Expression::Loop { body });
        }
        Some(looped)
    }

    /// `for k in low..high { body }` (or `..=`) over an integer range: a `ForRange`.
    pub(super) fn lower_for(&mut self, scope: &mut ElaboratorScope, pat: PatternId, iter: BodyExpressionId, body: &BlockNode, origin: IrOrigin) -> Option<LoweredExpr> {
        let node = self.state.design.expression_node(self.state.design.inside_parentheses(iter)).clone();
        // the variable the loop itself writes: a name or `_`
        let binding = match self.state.design.pattern_node(pat).kind {
            BodyPatternKind::Identifier { binding, sub: None, .. } => Some(Some(binding)),
            BodyPatternKind::Wild => Some(None),
            _ => None,
        };
        // an array, an iterator chain, a named range or a pattern that takes its element apart runs as the loop of `iterators.rs`
        let (BodyExpressionKind::Range { low: Some(lo), high: Some(hi), inclusive }, Some(binding)) = (node.kind, binding) else {
            return self.lower_sequence_for(scope, pat, iter, body, origin);
        };
        let (low, high) = (self.lower_expression(scope, lo)?, self.lower_expression(scope, hi)?);
        let variable = self.for_variable(scope, binding)?;
        scope.values.locals[variable as usize].value_type = self.type_of(low);
        let copy = self.assignable_copy(scope, binding, variable);
        let mut body = self.lower_loop_body(scope, body, ValueType::Unit)?;
        body.splice(0..0, copy.into_iter().flatten());
        Some(self.emit(Expression::ForRange { local: variable, low, high, inclusive, reverse: false, body }, ValueType::Unit, origin))
    }

    /// The local the loop of a `for` writes, never assignable: the one of the name it binds, or a fresh one for `_`.
    fn for_variable(&mut self, scope: &mut ElaboratorScope, binding: Option<DeclarationId>) -> Option<u32> {
        if let Some(binding) = binding {
            return self.bind_local_as(scope, binding, false);
        }
        scope.values.locals.push(Local { name: "_".to_string(), value_type: ValueType::Unit, mutable: false });
        Some(scope.values.locals.len() as u32 - 1)
    }

    /// The loop `lower` lowers. A `return` of the function inlined around it that ran inside it left this loop alone, so the test that
    /// leaves the next loop out follows it here, before the code that reads its value: `{ let v = loop { .. }; if left { break }; v }`.
    /// One that `never_ends` by itself is left by such a `return` only. `None` after a diagnostic.
    pub(super) fn lower_looped(&mut self, scope: &mut ElaboratorScope, never_ends: bool, origin: IrOrigin, lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> Option<LoweredExpr>) -> Option<LoweredExpr> {
        let before = Self::returns_of_loops(scope);
        let looped = lower(self, scope)?;
        if Self::returns_of_loops(scope) == before {
            return Some(looped);
        }
        if never_ends {
            let statements = vec![self.statement(Statement::Expression(looped))];
            let leave = self.leave_loop_around(scope, origin.clone());
            let block = self.emit(Expression::Block { statements: statements.clone(), value: Some(leave) }, ValueType::Unit, origin);
            self.note_block(block, &statements, Some(leave));
            return Some(block);
        }
        let mut statements = Vec::new();
        let value_type = self.type_of(looped);
        let value = if value_type == ValueType::Unit {
            statements.push(self.statement(Statement::Expression(looped)));
            None
        } else {
            let local = self.hold(scope, &mut statements, "loop", looped);
            Some(self.read(scope, local, &origin))
        };
        statements.push(self.leave_if_inlined_return_ran(scope, origin.clone()));
        Some(self.emit(Expression::Block { statements, value }, value_type, origin))
    }

    /// How many `return`s of the innermost inlined function ran inside a loop of it so far.
    fn returns_of_loops(scope: &ElaboratorScope) -> usize {
        scope.values.inline_exits.last().map_or(0, |frame| frame.flag_uses)
    }

    /// The `break` that leaves the innermost loop whatever its value is: it carries the zero of its type, which nothing reads.
    pub(super) fn leave_loop_around(&mut self, scope: &ElaboratorScope, origin: IrOrigin) -> LoweredExpr {
        let value_type = scope.values.loops.last().map_or(ValueType::Unit, |frame| frame.value.clone());
        let value = if value_type == ValueType::Unit { None } else { self.zero(&value_type, origin.clone()) };
        self.emit_exit(Expression::Break(value), origin)
    }

    /// `break` or `break value`: leaves the innermost loop.
    pub(super) fn lower_break(&mut self, scope: &mut ElaboratorScope, value: Option<BodyExpressionId>, span: crate::msl::Span, origin: IrOrigin) -> Option<LoweredExpr> {
        if self.innermost_loop_is_unrolled(scope) {
            return self.lower_unrolled_exit(scope, UnrolledExit::Break, origin);
        }
        if scope.values.loops.is_empty() {
            self.broken_invariant(scope.values.file, span, "a `break` outside a loop reached lowering");
            return None;
        }
        let value = match value {
            Some(value) => Some(self.lower_expression(scope, value)?),
            None => None,
        };
        Some(self.emit_exit(Expression::Break(value), origin))
    }

    /// `continue`: starts the innermost loop's next iteration.
    pub(super) fn lower_continue(&mut self, scope: &mut ElaboratorScope, origin: IrOrigin) -> Option<LoweredExpr> {
        if self.innermost_loop_is_unrolled(scope) {
            return self.lower_unrolled_exit(scope, UnrolledExit::Continue, origin);
        }
        Some(self.emit_exit(Expression::Continue, origin))
    }

    /// Whether the loop a `break` or `continue` leaves is an unrolled one: no compiled loop was opened inside it.
    fn innermost_loop_is_unrolled(&self, scope: &ElaboratorScope) -> bool {
        scope.values.unrolled_loops.last().is_some_and(|unrolled| unrolled.loops == scope.values.loops.len())
    }

    /// Whether an exit of the code being lowered may leave an unrolled loop.
    pub(super) fn may_leave_an_unrolled_loop(&self, scope: &ElaboratorScope) -> bool {
        self.innermost_loop_is_unrolled(scope) && scope.values.unrolled_loops.last().is_some_and(|unrolled| unrolled.may_leave)
    }

    /// An exit of an unrolled loop (`unroll.rs`). Under conditions that folded, the iteration ends here and a `break` ends the
    /// unrolling. Under one decided in the run it sets a flag, and the code after it is lowered in the arm where the flag is unset
    /// (`enter_after_exits`), for a `break` in every later iteration too. A `break` after a `continue` decided in the run is reached
    /// by the runs that did not continue alone, so it is one decided in the run too.
    fn lower_unrolled_exit(&mut self, scope: &mut ElaboratorScope, exit: UnrolledExit, origin: IrOrigin) -> Option<LoweredExpr> {
        let unrolled = scope.values.unrolled_loops.last()?;
        let left_by_some_runs = exit == UnrolledExit::Break && unrolled.skipped.is_some();
        if scope.values.decisions == unrolled.decisions && !left_by_some_runs {
            scope.values.unrolled_exit = Some(exit);
            return Some(self.emit_unrolled_exit(Vec::new(), origin));
        }
        let flag = self.exit_flag(scope, exit, &origin)?;
        scope.values.unrolled_loops.last_mut()?.exits.push(RuntimeExit { flag, exit, origin: origin.clone() });
        let set = self.emit(Expression::Bool(true), ValueType::Bool, origin.clone());
        let assignment = self.statement(Statement::Assign { place: Place { local: flag, path: Vec::new() }, operator: None, value: set });
        Some(self.emit_unrolled_exit(vec![assignment], origin))
    }

    /// The local the exits `exit` of the innermost unrolled loop set: one for every `break` of the loop, one for every `continue`
    /// of the iteration, declared unset where the first is met.
    fn exit_flag(&mut self, scope: &mut ElaboratorScope, exit: UnrolledExit, origin: &IrOrigin) -> Option<u32> {
        let unrolled = scope.values.unrolled_loops.last()?;
        let known = if exit == UnrolledExit::Break { unrolled.left } else { unrolled.skipped };
        if known.is_some() {
            return known;
        }
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: format!("exit${local}"), value_type: ValueType::Bool, mutable: true });
        let unset = self.emit(Expression::Bool(false), ValueType::Bool, origin.clone());
        let declaration = self.statement(Statement::Let { local, initial_value: unset });
        let unrolled = scope.values.unrolled_loops.last_mut()?;
        match exit {
            UnrolledExit::Break => {
                unrolled.left = Some(local);
                unrolled.opening.push(declaration);
            }
            UnrolledExit::Continue => {
                unrolled.skipped = Some(local);
                unrolled.flags.push(declaration);
            }
        }
        Some(local)
    }

    /// Enters, for the code that follows, the arms where the exits recorded from the `from`-th on did not happen (only the `break`s
    /// when `breaks_only`), one arm a flag: returns the exits whose arms were entered, which `leave_after_exits` leaves and
    /// `guard_after_exits` guards.
    pub(in crate::elaboration) fn enter_after_exits(&mut self, scope: &mut ElaboratorScope, from: usize, breaks_only: bool) -> Vec<RuntimeExit> {
        let Some(unrolled) = scope.values.unrolled_loops.last() else { return Vec::new() };
        let mut exits: Vec<RuntimeExit> = Vec::new();
        for exit in unrolled.exits.get(from..).unwrap_or_default() {
            if (!breaks_only || exit.exit == UnrolledExit::Break) && !exits.iter().any(|entered| entered.flag == exit.flag) {
                exits.push(exit.clone());
            }
        }
        for exit in &exits {
            let taken = self.emit(Expression::Local(exit.flag), ValueType::Bool, exit.origin.clone());
            AnalogLowering::enter_arm(scope, Some(taken), false);
        }
        exits
    }

    /// `statements` run only when none of `exits` happened: the statements after an exit decided in the run are one `if` over the
    /// test that no flag is set, so the code that reads what they assign sees the value the exit left.
    pub(in crate::elaboration) fn guard_after_exits(&mut self, statements: Vec<LoweredStmt>, exits: &[RuntimeExit]) -> LoweredStmt {
        let origin = exits[0].origin.clone();
        let condition = self.no_exit_taken(exits, &origin);
        let then = self.emit(Expression::Block { statements: statements.clone(), value: None }, ValueType::Unit, origin.clone());
        self.note_block(then, &statements, None);
        let otherwise = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
        let whole = self.emit(Expression::If { condition, then, otherwise }, ValueType::Unit, origin);
        self.note_branch(whole, condition, then, otherwise);
        self.statement(Statement::Expression(whole))
    }

    /// The test that no flag of `exits` is set.
    fn no_exit_taken(&mut self, exits: &[RuntimeExit], origin: &IrOrigin) -> LoweredExpr {
        let mut test = None;
        for exit in exits {
            let taken = self.emit(Expression::Local(exit.flag), ValueType::Bool, origin.clone());
            let unset = self.emit(Expression::Unary { operator: piperine_ir::UnaryOp::Not, expression: taken }, ValueType::Bool, origin.clone());
            test = Some(match test {
                Some(earlier) => self.both(earlier, unset, origin.clone()),
                None => unset,
            });
        }
        test.unwrap_or_else(|| self.emit(Expression::Bool(true), ValueType::Bool, origin.clone()))
    }

    /// Ends the arms `enter_after_exits` entered while a block was lowered: the innermost first, what follows each exit in `out`
    /// (from the index it is paired with) becomes one `if` over the test that it did not happen.
    pub(in crate::elaboration) fn guard_statements_after_exits(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, entered: Vec<(usize, Vec<RuntimeExit>)>) {
        for (from, exits) in entered.into_iter().rev() {
            Self::leave_after_exits(scope, exits.len());
            let rest = out.split_off(from);
            if !rest.is_empty() {
                let guarded = self.guard_after_exits(rest, &exits);
                out.push(guarded);
            }
        }
    }

    /// Leaves the `entered` arms `enter_after_exits` entered.
    pub(in crate::elaboration) fn leave_after_exits(scope: &mut ElaboratorScope, entered: usize) {
        for _ in 0..entered {
            scope.analog.conditions.pop();
        }
    }

    /// How many exits of the innermost unrolled loop have been recorded.
    pub(in crate::elaboration) fn recorded_exits(scope: &ElaboratorScope) -> usize {
        scope.values.unrolled_loops.last().map_or(0, |unrolled| unrolled.exits.len())
    }
}
