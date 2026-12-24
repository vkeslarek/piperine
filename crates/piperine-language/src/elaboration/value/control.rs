//! Mutation and control flow (part I §1.5.12, §1.7.5, §1.8): `let mut`, assignment, the deferred
//! `let x;`, loops and the exits that leave them.
//!
//! A local the body assigns is a `mutable` IR local, whatever the source wrote on its `let`
//! (every local is a place, §1.5.12), and an assignment is `Statement::Assign`.

use super::assignments::AssignmentNote;
use super::state::{RuntimeExit, UnrolledExit};
use super::ValueLowering;
use crate::elaboration::analog::selectors::ArmCondition;
use crate::elaboration::analog::AnalogLowering;
use piperine_ir::{Expression, ExpressionId as LoweredExpr, Local, IrOrigin, Place, Projection, Statement, StatementId as LoweredStmt, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::ValueForm;
use crate::pom::{BlockNode, DeclarationId, BodyExpressionId, BodyExpressionKind, FileId, PatternId, BodyPatternKind, PomResolution};
use crate::types::Callee;

/// One loop the code being lowered sits in; `ValueScope::loops` counts them, innermost last.
pub(in crate::elaboration) struct ValueLoopFrame;

impl ValueLowering<'_, '_, '_> {
    /// `let x;` (§1.7.5): a local with no value yet. The checker proves it is assigned before it is
    /// read, so the IR local starts as the zero of its type and is assignable. `false` after a diagnostic.
    pub(super) fn lower_deferred_let(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, pat: PatternId, file: FileId, span: crate::msl::Span) -> bool {
        let BodyPatternKind::Identifier { binding, sub: None, .. } = self.state.design.pattern_node(pat).kind.clone() else {
            self.refuse(file, span, ValueForm::DeferredLetWhosePatternIsNotName);
            return false;
        };
        let Some(local) = self.bind_local(scope, binding) else { return false };
        let ty = scope.values.locals[local as usize].value_type.clone();
        let origin = self.state.locator.origin(file, span);
        let Some(init) = self.zero(&ty, origin) else {
            self.refuse(file, span, ValueForm::DeferredLetOfTypeWithNoZero);
            return false;
        };
        let slot = &mut scope.values.locals[local as usize];
        slot.value_type = ty;
        slot.mutable = true;
        self.bind_let(scope, out, local, init, span);
        true
    }

    /// `place = value;` or `place op= value;` as a statement of `out`. `false` after a diagnostic.
    pub(super) fn lower_assignment(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, expr: BodyExpressionId) -> bool {
        let node = self.state.design.expression_node(expr).clone();
        let BodyExpressionKind::Assign { op, left: lhs, right: rhs } = node.kind else { return false };
        let Some(mut place) = self.place_of(scope, lhs) else { return false };
        if self.place_type(scope, &place).is_none() {
            self.refuse(scope.values.file, node.span, ValueForm::AssignmentToPlaceWhoseTypeHasNo);
            return false;
        }
        // the local no longer holds the value it was bound to
        scope.values.bound_values.remove(&place.local);
        // `a &= b` on a library type is `a = a & b`: the call of the operator's `impl` function (Appendix H.10 rule 4)
        if op.is_some()
            && let Some(Callee::Method(function)) = self.state.types.callee(expr)
        {
            // the element written is the one the call's receiver was read from, whatever the call's argument writes (§1.5.12)
            self.hold_indexes(scope, out, &mut place, node.span);
            let origin = self.expression_origin(expr);
            let Some(value) = self.lower_method_call(scope, expr, function, lhs, &[rhs], origin) else { return false };
            self.analog().assign_twins(scope, out, &place, None, value, node.span);
            out.push(self.statement(Statement::Assign { place, operator: None, value }));
            self.note_assignment(scope, &AssignmentNote { assignment: expr, target: lhs, operator: op, value: rhs, method: Some(function) });
            return true;
        }
        let Some(value) = self.lower_expression(scope, rhs) else { return false };
        self.analog().assign_twins(scope, out, &place, op.map(Self::binary_op), value, node.span);
        out.push(self.statement(Statement::Assign { place, operator: op.map(Self::binary_op), value }));
        self.note_assignment(scope, &AssignmentNote { assignment: expr, target: lhs, operator: op, value: rhs, method: None });
        true
    }

    /// Binds each index of `place` that is no literal to a local of `out`, which the place reads from here on.
    fn hold_indexes(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, place: &mut Place, span: crate::msl::Span) {
        for step in &mut place.path {
            let Projection::Index(index) = step else { continue };
            let index_type = self.type_of(*index);
            let Some(kind) = self.state.builder.expression_kind(*index) else { continue };
            if matches!(kind, Expression::Integer(_)) {
                continue;
            }
            let origin = self.state.locator.origin(scope.values.file, span);
            let held = self.hold(scope, out, "at", *index, span);
            *index = self.emit(Expression::Local(held), index_type, origin);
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

    /// The IR local an assignment's target names: a `let mut` or deferred local.
    pub(super) fn assigned_local(&mut self, scope: &ElaboratorScope, target: BodyExpressionId) -> Option<u32> {
        let node = self.state.design.expression_node(self.peel_parentheses(target)).clone();
        let BodyExpressionKind::Path(path) = &node.kind else {
            self.refuse(scope.values.file, node.span, ValueForm::AssignmentToFieldOrElement);
            return None;
        };
        let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) else {
            self.refuse(scope.values.file, node.span, ValueForm::AssignmentToNameThatIsNotLocal);
            return None;
        };
        match scope.values.local_index.get(&decl) {
            Some(index) if scope.values.locals[*index as usize].mutable => Some(*index),
            _ => {
                self.refuse(scope.values.file, node.span, ValueForm::AssignmentToLocalThatIsNotMutable);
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
        // an exit in the condition leaves the loop around this one, which the printed Rust cannot name
        if let Some(exit) = crate::pom::BodyWalk::new(self.state.design).exits_in(cond).first() {
            return self.refuse_exit_in_operand(scope, *exit);
        }
        let cond = self.lower_expression(scope, cond)?;
        let body = self.lower_loop_body(scope, body)?;
        Some(self.emit(Expression::While { condition: cond, body }, ValueType::Unit, origin))
    }

    /// The statements of a loop body, lowered with the frame of a loop whose value has type
    /// `value` pushed (`break` reads it).
    pub(super) fn lower_loop_body(&mut self, scope: &mut ElaboratorScope, body: &BlockNode) -> Option<Vec<LoweredStmt>> {
        let outermost = scope.values.loops.is_empty();
        self.analog().open_loop_tangents(scope, body);
        self.refuse_loop_carried_reads(scope, body);
        scope.values.loops.push(ValueLoopFrame);
        let raised = scope.values.inline_exits.last().map(|frame| frame.flag_uses);
        let lowered = self.lower_statements(scope, &body.statements);
        scope.values.loops.pop();
        if outermost {
            self.analog().close_loop_tangents(scope);
        }
        if let (Some(before), Some(frame)) = (raised, scope.values.inline_exits.last_mut()) {
            frame.loop_flagged |= frame.flag_uses > before;
        }
        let (mut stmts, tail) = lowered?;
        if let Some(tail) = tail {
            stmts.push(self.statement(Statement::Expression(tail)));
        }
        Some(stmts)
    }

    /// `loop { body }`: its value is what its `break`s carry, of the type the checker gave (`ty`).
    pub(super) fn lower_loop(&mut self, scope: &mut ElaboratorScope, body: &BlockNode, ty: ValueType, broke_never: bool, origin: IrOrigin) -> Option<LoweredExpr> {
        let body = self.lower_loop_body(scope, body)?;
        let looped = self.emit(Expression::Loop { body: body.clone() }, ty, origin);
        // a `loop` with no `break` never gives a value: it fits any type its position needs
        if broke_never {
            self.note_exit(looped, Expression::Loop { body });
        }
        Some(looped)
    }

    /// `for k in low..high { body }` (or `..=`) over an integer range: a `ForRange`.
    pub(super) fn lower_for(&mut self, scope: &mut ElaboratorScope, pat: PatternId, iter: BodyExpressionId, body: &BlockNode, origin: IrOrigin) -> Option<LoweredExpr> {
        let node = self.state.design.expression_node(self.peel_parentheses(iter)).clone();
        // an array, an iterator chain or a named range runs as the loop of `iterators.rs`
        let BodyExpressionKind::Range { low: Some(lo), high: Some(hi), inclusive } = node.kind else {
            return self.lower_sequence_for(scope, pat, iter, body, origin);
        };
        let (low, high) = (self.lower_expression(scope, lo)?, self.lower_expression(scope, hi)?);
        let (variable, binding) = self.for_variable(scope, pat)?;
        scope.values.locals[variable as usize].value_type = self.type_of(low);
        let copy = self.assignable_copy(scope, binding, variable);
        let mut body = self.lower_loop_body(scope, body)?;
        body.splice(0..0, copy.into_iter().flatten());
        Some(self.emit(Expression::ForRange { local: variable, low, high, inclusive, reverse: false, body }, ValueType::Unit, origin))
    }

    /// The local the pattern of a `for` binds, never assignable (the loop writes it), and the name
    /// it binds: a name, or a fresh local for `_`.
    fn for_variable(&mut self, scope: &mut ElaboratorScope, pat: PatternId) -> Option<(u32, Option<DeclarationId>)> {
        let node = self.state.design.pattern_node(pat).clone();
        match node.kind {
            BodyPatternKind::Identifier { binding, sub: None, .. } => Some((self.bind_local_as(scope, binding, false)?, Some(binding))),
            BodyPatternKind::Wild => {
                scope.values.locals.push(Local { name: "_".to_string(), value_type: ValueType::Unit, mutable: false });
                Some((scope.values.locals.len() as u32 - 1, None))
            }
            _ => {
                self.refuse(scope.values.file, node.span, ValueForm::ForPatternThatIsNotName);
                None
            }
        }
    }

    /// `break` or `break value`: leaves the innermost loop.
    pub(super) fn lower_break(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, value: Option<BodyExpressionId>, origin: IrOrigin) -> Option<LoweredExpr> {
        if self.innermost_loop_is_unrolled(scope) {
            return self.lower_unrolled_exit(scope, UnrolledExit::Break, expr, origin);
        }
        if scope.values.loops.is_empty() {
            let span = self.state.design.expression_node(expr).span;
            self.refuse(scope.values.file, span, ValueForm::BreakOutsideLoop);
            return None;
        }
        let value = match value {
            Some(value) => Some(self.lower_expression(scope, value)?),
            None => None,
        };
        Some(self.emit_exit(Expression::Break(value), origin))
    }

    /// `continue`: starts the innermost loop's next iteration.
    pub(super) fn lower_continue(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        if self.innermost_loop_is_unrolled(scope) {
            return self.lower_unrolled_exit(scope, UnrolledExit::Continue, expr, origin);
        }
        Some(self.emit_exit(Expression::Continue, origin))
    }

    /// Whether the loop a `break` or `continue` leaves is an unrolled one: no compiled loop was opened inside it.
    fn innermost_loop_is_unrolled(&self, scope: &ElaboratorScope) -> bool {
        scope.values.unrolled_loops.last().is_some_and(|unrolled| unrolled.loops == scope.values.loops.len())
    }

    /// An exit of an unrolled loop (`unroll.rs`). Under conditions that folded, the iteration ends here and a `break` ends the
    /// unrolling. Under one decided in the run it is recorded with the condition under which it taken: the code after it is lowered
    /// in the arm where it did not (`enter_after_exits`), for a `break` in every later iteration too.
    fn lower_unrolled_exit(&mut self, scope: &mut ElaboratorScope, exit: UnrolledExit, expr: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let unrolled = scope.values.unrolled_loops.last()?.clone();
        if unrolled.in_operands.contains(&expr) {
            return self.refuse_exit_in_operand(scope, expr);
        }
        let span = self.state.design.expression_node(expr).span;
        // a `break` after a `continue` decided in the run is decided in the run too: the iterations that continued go on
        let continued = exit == UnrolledExit::Break && unrolled.exits.iter().any(|earlier| earlier.exit == UnrolledExit::Continue);
        if scope.values.decisions == unrolled.decisions && !continued {
            scope.values.unrolled_exit = Some(exit);
            return Some(self.emit(Expression::Unit, ValueType::Unit, origin));
        }
        let what = if exit == UnrolledExit::Break { "a `break`" } else { "a `continue`" };
        if scope.analog.guards[unrolled.guards..].iter().any(|guard| matches!(guard, ArmCondition::Guarded)) {
            return self.refuse_under(scope, span, ValueForm::UnderMatchArmWithGuard, what);
        }
        // the conditions are read again after the arm: where one reads a local that has changed or is out of reach by then, the
        // exit holds that it was taken in a flag of its own
        let (taken, standalone, lowered) = if self.reads_changing_local(scope, &scope.analog.conditions[unrolled.conditions..], unrolled.locals) {
            let standalone = self.analog().standalone_exit_test(scope, &scope.analog.guards[unrolled.guards..], span);
            let (taken, lowered) = self.flag_exit(scope, origin.clone())?;
            (taken, standalone, lowered)
        } else {
            let taken = self.exit_taken_when(&scope.analog.conditions[unrolled.conditions..].to_vec(), origin.clone())?;
            (taken, Some(taken), self.emit(Expression::Unit, ValueType::Unit, origin.clone()))
        };
        scope.values.unrolled_loops.last_mut()?.exits.push(RuntimeExit { taken, standalone, exit, origin });
        Some(lowered)
    }

    /// Whether one of `conditions` reads a local that may hold another value, or none, where the test of an exit is read again: one
    /// the body assigns, or one declared since the loop began (from the `declared`-th on), which an arm may enclose.
    fn reads_changing_local(&self, scope: &ElaboratorScope, conditions: &[piperine_ir::Condition], declared: usize) -> bool {
        let mut pending: Vec<LoweredExpr> = conditions.iter().map(|condition| condition.expression).collect();
        while let Some(next) = pending.pop() {
            let Some(kind) = self.state.builder.expression_kind(next) else { continue };
            if let Expression::Local(local) = kind
                && (*local as usize >= declared || scope.values.locals[*local as usize].mutable)
            {
                return true;
            }
            pending.extend(kind.operands());
            pending.extend(kind.statements().iter().filter_map(|statement| self.state.builder.statement_kind(*statement)).flat_map(Statement::operands));
        }
        false
    }

    /// The flag of an exit: a `bool` local declared unset before the iteration and set where the exit stands. Gives the read
    /// of the flag and the expression that sets it.
    fn flag_exit(&mut self, scope: &mut ElaboratorScope, origin: IrOrigin) -> Option<(LoweredExpr, LoweredExpr)> {
        scope.values.locals.push(Local { name: format!("exit${}", scope.values.locals.len()), value_type: ValueType::Bool, mutable: true });
        let local = scope.values.locals.len() as u32 - 1;
        let unset = self.emit(Expression::Bool(false), ValueType::Bool, origin.clone());
        let declaration = self.statement(Statement::Let { local, initial_value: unset });
        scope.values.unrolled_loops.last_mut()?.flags.push(declaration);
        let set = self.emit(Expression::Bool(true), ValueType::Bool, origin.clone());
        let assignment = self.statement(Statement::Assign { place: Place { local, path: Vec::new() }, operator: None, value: set });
        let lowered = self.emit(Expression::Block { statements: vec![assignment], value: None }, ValueType::Unit, origin.clone());
        let taken = self.emit(Expression::Local(local), ValueType::Bool, origin);
        Some((taken, lowered))
    }

    /// The refusal of the `break` or `continue` `expr` that stands in an operand, `None`.
    fn refuse_exit_in_operand(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<LoweredExpr> {
        let node = self.state.design.expression_node(expr);
        let what = if matches!(node.kind, BodyExpressionKind::Continue) { "a `continue` in an expression" } else { "a `break` in an expression" };
        self.refuse_with(scope.values.file, node.span, ValueForm::UsedAsValue, [what.to_string()]);
        None
    }

    /// The refusal of `form` for `what`, `None`.
    fn refuse_under(&mut self, scope: &ElaboratorScope, span: crate::msl::Span, form: ValueForm, what: &str) -> Option<LoweredExpr> {
        self.refuse_with(scope.values.file, span, form, [what.to_string()]);
        None
    }

    /// The test that every one of `conditions` holds in its arm: the exit under them taken exactly then.
    fn exit_taken_when(&mut self, conditions: &[piperine_ir::Condition], origin: IrOrigin) -> Option<LoweredExpr> {
        let tests: Vec<LoweredExpr> = conditions.iter().map(|condition| if condition.holds { condition.expression } else { self.emit(Expression::Unary { operator: piperine_ir::UnaryOp::Not, expression: condition.expression }, ValueType::Bool, origin.clone()) }).collect();
        let mut tests = tests.into_iter();
        let first = tests.next()?;
        Some(tests.fold(first, |left, right| self.emit(Expression::Binary { operator: piperine_ir::BinaryOp::And, left, right }, ValueType::Bool, origin.clone())))
    }

    /// Enters, for the code that follows, the arms where the exits recorded from the `from`-th on did not happen (only the `break`s
    /// when `breaks_only`): returns the exits whose arms were entered, which `leave_after_exits` leaves and `guard_after_exits` guards.
    pub(in crate::elaboration) fn enter_after_exits(&mut self, scope: &mut ElaboratorScope, from: usize, breaks_only: bool) -> Vec<RuntimeExit> {
        let Some(unrolled) = scope.values.unrolled_loops.last() else { return Vec::new() };
        let exits: Vec<RuntimeExit> = unrolled.exits.get(from..).unwrap_or_default().iter().filter(|exit| !breaks_only || exit.exit == UnrolledExit::Break).cloned().collect();
        for exit in &exits {
            AnalogLowering::enter_arm(scope, Some(exit.taken), false);
            scope.analog.guards.push(ArmCondition::Lowered { condition: exit.standalone, holds: false, origin: exit.origin.clone() });
        }
        exits
    }

    /// `statements` run only when none of `exits` happened: the statements after an exit decided in the run are one `if` over the
    /// test that it did not happen, so the code that reads what they assign sees the value the exit left.
    pub(in crate::elaboration) fn guard_after_exits(&mut self, statements: Vec<LoweredStmt>, exits: &[RuntimeExit]) -> LoweredStmt {
        let origin = exits[0].origin.clone();
        let tests: Vec<LoweredExpr> = exits.iter().map(|exit| self.emit(Expression::Unary { operator: piperine_ir::UnaryOp::Not, expression: exit.taken }, ValueType::Bool, origin.clone())).collect();
        let mut tests = tests.into_iter();
        let first = tests.next().expect("an exit guards the statements after it");
        let condition = tests.fold(first, |left, right| self.emit(Expression::Binary { operator: piperine_ir::BinaryOp::And, left, right }, ValueType::Bool, origin.clone()));
        let then = self.emit(Expression::Block { statements: statements.clone(), value: None }, ValueType::Unit, origin.clone());
        self.note_block(then, &statements, None);
        let otherwise = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
        let whole = self.emit(Expression::If { condition, then, otherwise }, ValueType::Unit, origin);
        self.note_branch(whole, condition, then, otherwise);
        self.statement(Statement::Expression(whole))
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
            scope.analog.guards.pop();
        }
    }

    /// How many exits of the innermost unrolled loop have been recorded.
    pub(in crate::elaboration) fn recorded_exits(scope: &ElaboratorScope) -> usize {
        scope.values.unrolled_loops.last().map_or(0, |unrolled| unrolled.exits.len())
    }
}
