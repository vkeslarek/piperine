//! An exit inside an operand (§1.5.16, §1.5.18): `a + (if c { break } else { b })`, `f(return x)`. The operands before the exit run
//! first, in order, and what reads them runs only where the exit did not.
//!
//! The code of a function, a reaction and a compiled loop leaves where the exit stands, so only its type is settled there: the exit
//! takes the type its position wants (`exits.rs`), and a form whose own operand always leaves is that exit after the operands before it.
//! So is one whose operand leaves by a decision made where the code is lowered, in a body run where its call stands (`returns.rs`).
//!
//! A `break` or a `continue` of an unrolled loop is a flag the code after it tests (`control.rs`). Each operand up to the last that may
//! leave is held in a local, in order, and the code that reads them is lowered in the arms where no flag is set. The body of a
//! function that returns an `Event` holds its operands the same way (`functions/event_runs.rs`), each as what a name of it holds.

use super::ValueLowering;
use super::state::RuntimeExit;
use crate::elaboration::digital::event_values::EventSourceBinding;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementKind, BodyWalk, StatementNode};
use crate::types::CheckedType;
use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrOrigin, Statement, StatementId as LoweredStmt, ValueType};

/// What an operand that ran before the expression that reads it holds.
#[derive(Clone)]
pub(in crate::elaboration) enum HeldOperand {
    /// Its value, before any lift the checker recorded on it.
    Value(LoweredExpr),
    /// Its text.
    Text(String),
    /// Its event, or its aggregate that holds one.
    Event(EventSourceBinding),
    /// The expression that names the node, the carrier or the function it is: itself, or the one a choice in it led to.
    Place(BodyExpressionId),
    /// `()`: it ran.
    Nothing,
}

/// The arms entered after the exits of an unrolled loop met while a list of statements is lowered.
pub(in crate::elaboration) struct ExitArms {
    /// The exits whose arms were entered, and the statement of the list the arm begins at.
    entered: Vec<(usize, Vec<RuntimeExit>)>,
    /// How many exits of the loop were recorded when an arm was last entered.
    seen: usize,
}

impl ExitArms {
    /// The arms of a list of statements that begins where `scope` stands: none.
    pub(in crate::elaboration) fn opened_in(scope: &ElaboratorScope) -> ExitArms {
        ExitArms { entered: Vec::new(), seen: ValueLowering::recorded_exits(scope) }
    }
}

impl ValueLowering<'_, '_, '_> {
    // ---- a form one of whose operands always leaves --------------------------------------------

    /// `expr`, one of whose operands always leaves: the operands before that one, in order, then the exit. `None` after a diagnostic.
    pub(super) fn lower_left_by_an_operand(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        self.lower_in_block(scope, |values, scope| {
            let (mut statements, mut arms) = (Vec::new(), ExitArms::opened_in(scope));
            let mut exit = None;
            for operand in BodyWalk::new(values.state.design).run_first(expr) {
                let leaves = BodyWalk::new(values.state.design).always_leaves(operand);
                if !leaves && !values.computes_a_value(operand) {
                    continue;
                }
                let start = statements.len();
                let lowered = values.lower_expression(scope, operand);
                values.place_declared(scope, &mut statements, start);
                let lowered = lowered?;
                if leaves {
                    exit = Some(lowered);
                    break;
                }
                statements.push(values.statement(Statement::Expression(lowered)));
                // nothing runs after an exit decided at elaboration
                if scope.values.unrolled_exit.is_some() {
                    break;
                }
                values.enter_exit_arms(scope, &mut arms, statements.len());
            }
            if arms.entered.is_empty() && let Some(exit) = exit {
                return Some(values.after_statements(statements, exit));
            }
            // an operand before the exit may have left the unrolled loop already: the exit runs only where it did not
            if let Some(exit) = exit {
                statements.push(values.statement(Statement::Expression(exit)));
            }
            values.close_exit_arms(scope, &mut statements, arms, None);
            Some(values.emit_unrolled_exit(statements, origin))
        })
    }

    /// The operands of `expr`, code of a body run where its call stands, that hold an exit and are not held yet: where the code is lowered
    /// may decide the exit (`1.0 + { if b.is_none() { return 7.0; } v(a, b.unwrap()) }`), so each is lowered before what reads it. Those
    /// of an assignment are its statement's (`end_code_of_a_call`); a text known here, an event and a choice that gives a node or a
    /// reference are read by name, never as a value.
    pub(super) fn operands_that_may_end_a_call(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Vec<BodyExpressionId> {
        let of_a_choice = scope.values.chosen_operand.is_some() || scope.values.reference_selection.is_some();
        if !scope.values.in_a_call || of_a_choice || matches!(self.state.design.expression_node(expr).kind, BodyExpressionKind::Assign { .. }) {
            return Vec::new();
        }
        let walk = BodyWalk::new(self.state.design);
        let leaving: Vec<BodyExpressionId> = walk.operands(expr).into_iter().filter(|operand| !scope.values.held.contains_key(operand) && walk.leaves(*operand)).collect();
        leaving.into_iter().filter(|operand| self.computes_a_value(*operand) && !self.is_read_by_name(scope, *operand)).collect()
    }

    /// Whether `operand` is a text known here or a value that holds an event.
    fn is_read_by_name(&mut self, scope: &ElaboratorScope, operand: BodyExpressionId) -> bool {
        match self.typed(operand) {
            Some(CheckedType::Str) => self.digital().is_text_known(scope, operand),
            Some(typed) => self.digital().holds_event(&typed),
            None => false,
        }
    }

    /// `expr`, whose operands `leaving` hold an exit: the operands before the first that never gives the run back, in order, and then
    /// that one, for nothing after it runs (§1.5.16); else `expr`, each of `leaving` read where it stands. `None` after a diagnostic.
    pub(super) fn lower_unless_an_operand_ends(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, leaving: &[BodyExpressionId]) -> Option<LoweredExpr> {
        let mut ended = None;
        for operand in leaving {
            let Some(lowered) = self.lower_before_its_lift(scope, *operand) else {
                ended = Some(None);
                break;
            };
            if self.state.values.divergences.ends_code(lowered) {
                ended = Some(self.lower_ended_by(scope, expr, *operand, lowered));
                break;
            }
            scope.values.held.insert(*operand, HeldOperand::Value(lowered));
        }
        let lowered = match ended {
            Some(exit) => exit,
            None => self.lower_expression_unchecked(scope, expr),
        };
        scope.values.held.retain(|operand, _| !leaving.contains(operand));
        lowered
    }

    /// The operands of `expr` before `last`, in order, and then `exit`, what `last` is. `None` after a diagnostic.
    fn lower_ended_by(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, last: BodyExpressionId, exit: LoweredExpr) -> Option<LoweredExpr> {
        let before: Vec<BodyExpressionId> = BodyWalk::new(self.state.design).operands(expr).into_iter().take_while(|operand| *operand != last).collect();
        self.lower_in_block(scope, |values, scope| {
            let mut statements = Vec::new();
            for operand in before {
                if !values.computes_a_value(operand) || values.is_read_by_name(scope, operand) {
                    continue;
                }
                let start = statements.len();
                let lowered = values.lower_expression(scope, operand);
                values.place_declared(scope, &mut statements, start);
                statements.push(values.statement(Statement::Expression(lowered?)));
            }
            Some(values.after_statements(statements, exit))
        })
    }

    /// Whether `operand` has a value the IR holds and is no literal: a node, a carrier, a function and a range have none.
    fn computes_a_value(&self, operand: BodyExpressionId) -> bool {
        if matches!(self.state.design.expression_node(operand).kind, BodyExpressionKind::Literal(_) | BodyExpressionKind::Closure { .. }) {
            return false;
        }
        self.typed(operand).is_some_and(|held| !matches!(held, CheckedType::Fn(..)) && self.computed_value_type(&held).is_some())
    }

    /// Whether the statement `statement` binds the names of a `let` to a value that never is: it is the exit its initializer is, and
    /// nothing after it in its block runs.
    pub(super) fn binds_an_exit(&self, statement: &StatementNode) -> bool {
        match statement.kind {
            BodyStatementKind::Let { initial_value: Some(source), .. } => self.typed(source) == Some(CheckedType::Never) || BodyWalk::new(self.state.design).always_leaves(source),
            _ => false,
        }
    }

    // ---- the exits of an unrolled loop ---------------------------------------------------------

    /// Whether an operand of `expr` not held yet may leave the unrolled loop the code stands in.
    pub(super) fn reads_an_unsettled_operand(&self, scope: &ElaboratorScope, expr: BodyExpressionId) -> bool {
        let walk = BodyWalk::new(self.state.design);
        self.may_leave_an_unrolled_loop(scope) && walk.operands(expr).into_iter().any(|operand| !scope.values.held.contains_key(&operand) && walk.leaves_a_loop(operand))
    }

    /// `expr`, an operand of which may leave the unrolled loop, where no list of statements holds it: a block that holds its operands
    /// and computes it where none left. `None` after a diagnostic.
    pub(super) fn lower_after_operands(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> Option<LoweredExpr> {
        self.lower_once_held(scope, expr, |values, scope, statements, arms| values.settle_operands(scope, statements, arms, expr))
    }

    /// `expr` in a block that first runs `hold`, which holds operands of it in locals. `hold` gives `Some(false)` when it met an exit
    /// decided at elaboration, so `expr` is not computed, and `None` after a diagnostic, as this does.
    pub(super) fn lower_once_held(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, hold: impl FnOnce(&mut Self, &mut ElaboratorScope, &mut Vec<LoweredStmt>, &mut ExitArms) -> Option<bool>) -> Option<LoweredExpr> {
        let held = scope.values.held.clone();
        let lowered = self.lower_in_block(scope, |values, scope| {
            let (mut statements, mut arms) = (Vec::new(), ExitArms::opened_in(scope));
            let value = match hold(values, scope, &mut statements, &mut arms) {
                Some(true) => values.lower_expression_unchecked(scope, expr).map(Some),
                Some(false) => Some(None),
                None => None,
            };
            let failed = value.is_none();
            let value = values.close_exit_arms(scope, &mut statements, arms, value.flatten());
            if failed {
                return None;
            }
            match value {
                Some(value) => Some(values.after_statements(statements, value)),
                None => {
                    let origin = values.expression_origin(expr);
                    let block = values.emit(Expression::Block { statements: statements.clone(), value: None }, ValueType::Unit, origin);
                    values.note_block(block, &statements, None);
                    Some(block)
                }
            }
        });
        // the locals that hold them live in the block
        scope.values.held = held;
        lowered
    }

    /// Holds the operands of the values `statement` reads up to the last that may leave the unrolled loop, so the statement has its
    /// effect only where none did. `Some(false)` when an exit decided at elaboration was met, `None` after a diagnostic.
    pub(super) fn settle_statement(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, arms: &mut ExitArms, statement: &StatementNode) -> Option<bool> {
        if !self.may_leave_an_unrolled_loop(scope) {
            return Some(true);
        }
        let (read, has_effect) = match &statement.kind {
            BodyStatementKind::Let { initial_value: Some(source), .. } => (vec![self.state.design.inside_parentheses(*source)], true),
            BodyStatementKind::Contribution { right, .. } => (vec![self.state.design.inside_parentheses(*right)], true),
            BodyStatementKind::Commit { value, after, .. } => (std::iter::once(*value).chain(*after).map(|read| self.state.design.inside_parentheses(read)).collect(), true),
            BodyStatementKind::Expression { expression, .. } => (vec![self.state.design.inside_parentheses(*expression)], false),
            _ => return Some(true),
        };
        for value in read {
            if !self.settle_operands(scope, out, arms, value)? || (has_effect && self.leaves_in_place(scope, value) && !self.hold_operand(scope, out, arms, value)?) {
                return Some(false);
            }
        }
        Some(true)
    }

    /// Whether `value`, whose operands are held, may still leave the loop: in an arm of a choice, a statement of a block, by itself, or
    /// where it names a node.
    fn leaves_in_place(&self, scope: &ElaboratorScope, value: BodyExpressionId) -> bool {
        let walk = BodyWalk::new(self.state.design);
        walk.leaves_a_loop(value) && (walk.always_leaves(value) || !walk.operands(value).into_iter().filter(|operand| walk.leaves_a_loop(*operand)).all(|operand| matches!(scope.values.held.get(&operand), Some(HeldOperand::Value(_) | HeldOperand::Nothing))) || self.runs_code_of_its_own(value))
    }

    /// Whether `value` runs code that is no operand of it and may leave the loop: the arms of a choice, the statements of a block.
    fn runs_code_of_its_own(&self, value: BodyExpressionId) -> bool {
        matches!(self.state.design.expression_node(value).kind, BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Block(_))
    }

    /// Holds the operands of `expr`, in order, up to the last that may leave the unrolled loop, each in the arms where none before it
    /// left. `Some(false)` when an exit decided at elaboration was met, `None` after a diagnostic.
    pub(super) fn settle_operands(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, arms: &mut ExitArms, expr: BodyExpressionId) -> Option<bool> {
        let walk = BodyWalk::new(self.state.design);
        // it is lowered as its exit, which holds nothing
        if walk.an_operand_leaves(expr) {
            return Some(true);
        }
        let operands = walk.operands(expr);
        let Some(last) = operands.iter().rposition(|operand| !scope.values.held.contains_key(operand) && walk.leaves_a_loop(*operand)) else { return Some(true) };
        for operand in operands.into_iter().take(last + 1) {
            if scope.values.held.contains_key(&operand) {
                continue;
            }
            if !self.settle_operands(scope, out, arms, operand)? || !self.hold_operand(scope, out, arms, operand)? {
                return Some(false);
            }
        }
        Some(true)
    }

    /// Runs `operand` and holds its value in a local, then enters the arms where it did not leave. `Some(false)` when it met an exit
    /// decided at elaboration, `None` after a diagnostic.
    pub(super) fn hold_operand(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, arms: &mut ExitArms, operand: BodyExpressionId) -> Option<bool> {
        let known_text = self.typed(operand) == Some(CheckedType::Str) && self.digital().is_text_known(scope, operand);
        if known_text || (!self.computes_a_value(operand) && !BodyWalk::new(self.state.design).always_leaves(operand)) {
            // what finds the place is read now: a later operand may assign it
            for inside in BodyWalk::new(self.state.design).operands(operand) {
                if !scope.values.held.contains_key(&inside) && !self.hold_operand(scope, out, arms, inside)? {
                    return Some(false);
                }
            }
            scope.values.held.insert(operand, HeldOperand::Place(operand));
            return Some(true);
        }
        let start = out.len();
        let lowered = self.lower_before_its_lift(scope, operand);
        self.place_declared(scope, out, start);
        let lowered = lowered?;
        if scope.values.unrolled_exit.is_some() {
            out.push(self.statement(Statement::Expression(lowered)));
            return Some(false);
        }
        let held = if self.type_of(lowered) == ValueType::Unit {
            out.push(self.statement(Statement::Expression(lowered)));
            HeldOperand::Nothing
        } else {
            let origin = self.expression_origin(operand);
            let local = self.hold(scope, out, "operand", lowered);
            scope.values.local_initializers.insert(local, lowered);
            let read = self.read(scope, local, &origin);
            self.state.values.expression_continuous[read.index()] = self.continuous(lowered);
            HeldOperand::Value(read)
        };
        scope.values.held.insert(operand, held);
        self.enter_exit_arms(scope, arms, out.len());
        Some(true)
    }

    /// Places the temporaries and the body `let`s the code just lowered into `out` from `start` on declared before it.
    pub(super) fn place_declared(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, start: usize) {
        let mut declared = std::mem::take(&mut scope.values.pending);
        // the body `let`s bound in this block go first (`bound_lets.rs`)
        declared.splice(0..0, scope.values.named.take_statements());
        out.splice(start..start, declared);
    }

    /// Enters the arms where the exits recorded since the last time did not happen, for the statements from `at` on.
    pub(super) fn enter_exit_arms(&mut self, scope: &mut ElaboratorScope, arms: &mut ExitArms, at: usize) {
        let entered = self.enter_after_exits(scope, arms.seen, false);
        arms.seen = Self::recorded_exits(scope);
        if !entered.is_empty() {
            arms.entered.push((at, entered));
        }
    }

    /// Leaves the arms of `arms`, the statements of `out` in each guarded by it, and gives `value`, what `out` computed for its block:
    /// the zero of its type where an exit was taken, which nothing reads.
    pub(super) fn close_exit_arms(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, mut arms: ExitArms, value: Option<LoweredExpr>) -> Option<LoweredExpr> {
        if arms.entered.is_empty() {
            return value;
        }
        let held = value.and_then(|value| self.hold_where_none_left(scope, out, &mut arms, value));
        self.guard_statements_after_exits(scope, out, arms.entered);
        held.map(|(local, origin)| self.read(scope, local, &origin))
    }

    /// `value` assigned, at the end of `out`, to a local declared before the first arm of `arms`; `None` for a value of type `()`, which
    /// is its statement.
    fn hold_where_none_left(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, arms: &mut ExitArms, value: LoweredExpr) -> Option<(u32, IrOrigin)> {
        let (value_type, origin) = (self.type_of(value), self.state.values.expression_origins[value.index()].clone());
        if value_type == ValueType::Unit {
            out.push(self.statement(Statement::Expression(value)));
            return None;
        }
        let Some(zero) = self.zero(&value_type, origin.clone()) else {
            self.internal_error("the value of a block an exit leaves has a type with no zero");
            return None;
        };
        let mut declaration = Vec::new();
        let local = self.hold_mutable(scope, &mut declaration, "value", zero);
        let first = arms.entered.first().map_or(out.len(), |(at, _)| *at);
        out.splice(first..first, declaration);
        for (at, _) in &mut arms.entered {
            *at += 1;
        }
        out.push(self.assign_local(local, value));
        Some((local, origin))
    }

    // ---- reads ---------------------------------------------------------------------------------

    /// What the operand `operand`, which `held` holds, is where it is read. `None` after a diagnostic.
    pub(super) fn read_held_operand(&mut self, scope: &mut ElaboratorScope, operand: BodyExpressionId, held: HeldOperand) -> Option<LoweredExpr> {
        match held {
            HeldOperand::Value(value) => {
                let continuous = self.continuous(value);
                let own = self.own_copy(value);
                self.state.values.expression_continuous[own.index()] = continuous;
                Some(own)
            }
            HeldOperand::Text(text) => {
                let index = self.state.builder.text(&text);
                let origin = self.expression_origin(operand);
                Some(self.emit(Expression::Integer(i128::from(index)), ValueType::Text, origin))
            }
            HeldOperand::Event(binding) => self.digital().bound_event_value(scope, &binding),
            // read as it is written
            HeldOperand::Place(place) if place == operand => {
                scope.values.held.remove(&operand);
                let lowered = self.lower_expression_unchecked(scope, operand);
                scope.values.held.insert(operand, HeldOperand::Place(place));
                lowered
            }
            HeldOperand::Place(place) => self.lower_expression(scope, place),
            HeldOperand::Nothing => {
                let origin = self.expression_origin(operand);
                Some(self.emit(Expression::Unit, ValueType::Unit, origin))
            }
        }
    }
}
