//! A `bound_step` in a loop of the run (§14.10.2, §11 rule 12).
//!
//! A step bound keeps nothing between two solves, so a loop whose trip count is not known at elaboration may call it. The site has one
//! result per solve, and the cap is the smallest step the passes ask for, so the loop computes that step and the call stands after it:
//! `let mut smallest = 0.0; let mut asked = false; while c { .., asked and smallest updated, .. } if asked { bound_step(smallest); }`.
//! A step that is no bound (one that is not finite and positive, `E0509`) is kept as the smallest whatever the passes after it ask for.

use std::collections::BTreeSet;

use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, IrReal, Place, Statement, StatementId as LoweredStmt, UnaryOp, ValueMethod, ValueType};

use super::AnalogLowering;
use super::site_shadow::{MarkedSite, SiteCall};
use super::site_uses::SiteUses;
use crate::elaboration::elaborator::ElaboratorScope;

/// What the passes of a loop leave for one call of `bound_step`.
struct LoopedStep {
    /// The call.
    call: SiteCall,
    /// The local of the smallest step asked for.
    smallest: u32,
    /// The local that says a pass asked for one.
    asked: u32,
    /// Where the call is written.
    origin: IrOrigin,
}

impl AnalogLowering<'_, '_, '_> {
    /// `statement`, one of the statement list of an `analog` block, with each `bound_step` of a loop that runs its body more than once
    /// moved after the loop: the statements that stand in its place.
    pub(super) fn bound_after_loops(&mut self, scope: &mut ElaboratorScope, statement: LoweredStmt) -> Vec<LoweredStmt> {
        if !self.state.analog.marked_sites.values().any(|call| matches!(call.site, MarkedSite::BoundStep(_))) {
            return vec![statement];
        }
        let Some(kind) = self.state.builder.statement_kind(statement).cloned() else { return vec![statement] };
        // a loop that is the statement itself stays one: the calls after it read locals of the block
        if let Statement::Expression(looped) = kind
            && self.type_of(looped) == ValueType::Unit
            && let Some(steps) = self.steps_of_loop(scope, looped)
        {
            let mut statements = self.no_step_asked(scope, &steps);
            statements.push(statement);
            statements.extend(self.asked_after(&steps));
            return statements;
        }
        for operand in kind.operands() {
            self.bound_after_loops_under(scope, operand);
        }
        vec![statement]
    }

    /// Moves the calls of `bound_step` after each outermost loop under `id`: the loop becomes the block that holds both.
    fn bound_after_loops_under(&mut self, scope: &mut ElaboratorScope, id: LoweredExpr) {
        crate::stack::Stack::deep(|| {
            let Some(kind) = self.state.builder.expression_kind(id).cloned() else { return };
            // a closure runs where its value is called: the walk of the block refuses the site by name
            if matches!(kind, Expression::Closure { .. }) {
                return;
            }
            if let Some(steps) = self.steps_of_loop(scope, id) {
                let looped = self.like(id, kind);
                let block = self.block_of_loop(scope, looped, &steps);
                self.state.builder.replace_expression(id, block);
                return;
            }
            let statements = kind.statements().iter().filter_map(|statement| self.state.builder.statement_kind(*statement)).flat_map(Statement::operands);
            for operand in kind.operands().into_iter().chain(statements).collect::<Vec<_>>() {
                self.bound_after_loops_under(scope, operand);
            }
        });
    }

    /// The block that runs the loop `looped`, then the calls of `steps`, and gives the value of the loop.
    fn block_of_loop(&mut self, scope: &mut ElaboratorScope, looped: LoweredExpr, steps: &[LoopedStep]) -> Expression {
        let mut statements = self.no_step_asked(scope, steps);
        let value_type = self.type_of(looped);
        let value = if value_type == ValueType::Unit {
            statements.push(self.statement(Statement::Expression(looped)));
            None
        } else {
            let local = self.new_local(scope, format!("loop${}", scope.values.locals.len()), value_type, false);
            statements.push(self.statement(Statement::Let { local, initial_value: looped }));
            scope.values.local_initializers.insert(local, looped);
            Some(self.like(looped, Expression::Local(local)))
        };
        statements.extend(self.asked_after(steps));
        Expression::Block { statements, value }
    }

    /// The calls of `bound_step` a pass of `id` makes, each turned into the update of the smallest step. `None` when `id` is no loop
    /// that runs its body more than once, or makes none.
    fn steps_of_loop(&mut self, scope: &mut ElaboratorScope, id: LoweredExpr) -> Option<Vec<LoopedStep>> {
        let repeated = self.repeated_code(id)?;
        let mut steps = Vec::new();
        for at in repeated.into_iter().flat_map(|code| self.outside_closures(code)).collect::<BTreeSet<_>>() {
            if self.state.analog.marked_sites.get(&at).is_some_and(|call| matches!(call.site, MarkedSite::BoundStep(_)))
                && let Some(call) = self.state.analog.marked_sites.remove(&at)
            {
                steps.push(self.note_step(scope, at, call)?);
            }
        }
        (!steps.is_empty()).then_some(steps)
    }

    /// The code each pass of the loop `id` runs. `None` for an expression that is no loop, and for the one an inlined call that leaves
    /// early runs its body in, which runs it once.
    fn repeated_code(&self, id: LoweredExpr) -> Option<Vec<LoweredExpr>> {
        let operands = |body: &[LoweredStmt]| body.iter().filter_map(|statement| self.state.builder.statement_kind(*statement)).flat_map(Statement::operands).collect::<Vec<_>>();
        match self.state.builder.expression_kind(id)? {
            Expression::While { condition, body } => Some(operands(body).into_iter().chain([*condition]).collect()),
            Expression::ForRange { body, .. } => Some(operands(body)),
            Expression::Loop { body } => {
                let leaves = body.last().and_then(|last| self.state.builder.statement_kind(*last)).is_some_and(|last| matches!(last, Statement::Expression(exit) if matches!(self.state.builder.expression_kind(*exit), Some(Expression::Break(_)))));
                let code = operands(body);
                let goes_on = code.iter().any(|at| self.outside_closures(*at).into_iter().any(|inside| matches!(self.state.builder.expression_kind(inside), Some(Expression::Continue))));
                (!leaves || goes_on).then_some(code)
            }
            _ => None,
        }
    }

    /// `id` and the expressions under it, but those of a closure.
    fn outside_closures(&self, id: LoweredExpr) -> Vec<LoweredExpr> {
        let mut inside = Vec::new();
        let mut pending = vec![id];
        while let Some(at) = pending.pop() {
            let Some(kind) = self.state.builder.expression_kind(at) else { continue };
            if matches!(kind, Expression::Closure { .. }) {
                continue;
            }
            inside.push(at);
            pending.extend(SiteUses::directly_under(&self.state.builder, kind));
        }
        inside
    }

    /// Turns the marked call `at` into the update of the smallest step: `{ let step = dt; if !asked || .. { smallest = step }; asked = true }`.
    fn note_step(&mut self, scope: &mut ElaboratorScope, at: LoweredExpr, call: SiteCall) -> Option<LoopedStep> {
        let origin = self.state.values.expression_origins[at.index()].clone();
        let given = match self.state.builder.expression_kind(at) {
            Some(Expression::Block { statements, .. }) => statements.iter().filter_map(|statement| self.state.builder.statement_kind(*statement)).flat_map(Statement::operands).next(),
            _ => None,
        };
        let Some(given) = given else {
            self.internal_error("a `bound_step` in a loop is marked at an expression that holds no step");
            return None;
        };
        let place = scope.values.locals.len();
        let smallest = self.new_local(scope, format!("smallest${place}"), ValueType::F64, true);
        let asked = self.new_local(scope, format!("asked${place}"), ValueType::Bool, true);
        let step = self.new_local(scope, format!("step${place}"), ValueType::F64, false);
        scope.values.local_initializers.insert(step, given);
        let bound = self.statement(Statement::Let { local: step, initial_value: given });
        let condition = self.replaces_smallest((step, smallest, asked), &origin);
        let then = self.emit(Expression::Local(step), ValueType::F64, origin.clone());
        let otherwise = self.emit(Expression::Local(smallest), ValueType::F64, origin.clone());
        let value = self.emit(Expression::If { condition, then, otherwise }, ValueType::F64, origin.clone());
        let kept = self.statement(Statement::Assign { place: Place { local: smallest, path: Vec::new() }, operator: None, value });
        let value = self.emit(Expression::Bool(true), ValueType::Bool, origin.clone());
        let noted = self.statement(Statement::Assign { place: Place { local: asked, path: Vec::new() }, operator: None, value });
        self.state.builder.replace_expression(at, Expression::Block { statements: vec![bound, kept, noted], value: None });
        Some(LoopedStep { call, smallest, asked, origin })
    }

    /// Whether the step of a pass takes the place of the smallest one so far: it is the first, or the smallest is a bound and the step
    /// is below it or is none.
    fn replaces_smallest(&mut self, (step, smallest, asked): (u32, u32, u32), origin: &IrOrigin) -> LoweredExpr {
        let asked = self.emit(Expression::Local(asked), ValueType::Bool, origin.clone());
        let first = self.emit(Expression::Unary { operator: UnaryOp::Not, expression: asked }, ValueType::Bool, origin.clone());
        let is_bound = self.is_a_bound(step, origin);
        let is_none = self.emit(Expression::Unary { operator: UnaryOp::Not, expression: is_bound }, ValueType::Bool, origin.clone());
        let (left, right) = (self.emit(Expression::Local(step), ValueType::F64, origin.clone()), self.emit(Expression::Local(smallest), ValueType::F64, origin.clone()));
        let below = self.emit(Expression::Binary { operator: BinaryOp::LessThan, left, right }, ValueType::Bool, origin.clone());
        let taken = self.emit(Expression::Binary { operator: BinaryOp::Or, left: is_none, right: below }, ValueType::Bool, origin.clone());
        let holds = self.is_a_bound(smallest, origin);
        let right = self.emit(Expression::Binary { operator: BinaryOp::And, left: holds, right: taken }, ValueType::Bool, origin.clone());
        self.emit(Expression::Binary { operator: BinaryOp::Or, left: first, right }, ValueType::Bool, origin.clone())
    }

    /// Whether the step `local` holds is finite and positive.
    fn is_a_bound(&mut self, local: u32, origin: &IrOrigin) -> LoweredExpr {
        let receiver = self.emit(Expression::Local(local), ValueType::F64, origin.clone());
        let finite = self.emit(Expression::Method { method: ValueMethod::IsFinite, receiver, arguments: Vec::new() }, ValueType::Bool, origin.clone());
        let left = self.emit(Expression::Local(local), ValueType::F64, origin.clone());
        let right = self.emit(Expression::Real(IrReal::new(0.0)), ValueType::F64, origin.clone());
        let positive = self.emit(Expression::Binary { operator: BinaryOp::GreaterThan, left, right }, ValueType::Bool, origin.clone());
        self.emit(Expression::Binary { operator: BinaryOp::And, left: finite, right: positive }, ValueType::Bool, origin.clone())
    }

    /// The locals of `steps` as they are before the loop: no pass asked for a step.
    fn no_step_asked(&mut self, scope: &mut ElaboratorScope, steps: &[LoopedStep]) -> Vec<LoweredStmt> {
        let mut statements = Vec::with_capacity(2 * steps.len());
        for step in steps {
            let zero = self.emit(Expression::Real(IrReal::new(0.0)), ValueType::F64, step.origin.clone());
            let unset = self.emit(Expression::Bool(false), ValueType::Bool, step.origin.clone());
            for (local, initial_value) in [(step.smallest, zero), (step.asked, unset)] {
                scope.values.local_initializers.insert(local, initial_value);
                statements.push(self.statement(Statement::Let { local, initial_value }));
            }
        }
        statements
    }

    /// `if asked { bound_step(smallest); }` for each of `steps`, the call marked as the one it stands for was.
    fn asked_after(&mut self, steps: &[LoopedStep]) -> Vec<LoweredStmt> {
        let mut statements = Vec::with_capacity(steps.len());
        for LoopedStep { call, smallest, asked, origin } in steps {
            let smallest = self.emit(Expression::Local(*smallest), ValueType::F64, origin.clone());
            let marked = self.marked_call(*call, vec![smallest], None, origin.clone());
            let called = self.statement(Statement::Expression(marked));
            let then = self.emit(Expression::Block { statements: vec![called], value: None }, ValueType::Unit, origin.clone());
            let condition = self.emit(Expression::Local(*asked), ValueType::Bool, origin.clone());
            let otherwise = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
            let whole = self.emit(Expression::If { condition, then, otherwise }, ValueType::Unit, origin.clone());
            statements.push(self.statement(Statement::Expression(whole)));
        }
        statements
    }
}
