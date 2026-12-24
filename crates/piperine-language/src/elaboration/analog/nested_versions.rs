//! Each value of a local in a place of its own inside the statements of a block too (§11 rule 1, `flow_order.rs`): in
//! `if c { x = 2.0 * n; n = i(a); }` the first statement reads the `n` from before the second, and only the local they share ties `x`
//! to the flow.
//!
//! A write takes a new local, which the code after it reads. The arms of an `if` meet in a local bound ahead of it, which each arm that
//! writes gives its last value. What a block or a condition runs before its value goes ahead of the statement that holds it, and a value
//! of type `()` that does something is a statement. The original locals take their last values back at the end of the block.
//!
//! A loop, a closure and the operands that may not run keep one place for each local they write, from its value before them: a turn reads
//! what the turns before it wrote. A block one of whose statements may leave the loop around it is left as it is, for the originals take
//! their values back at its end. A local the input of a site reads keeps its place everywhere, for the site stands outside the block.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, Statement, StatementId as LoweredStmt, ValueType};

use super::AnalogLowering;
use super::local_versions::{BlockWrites, LocalPlaces};
use super::record_order::PartNeeds;
use super::site_uses::SiteUses;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::stack::Stack;

/// Where the locals stand at one point of the block.
#[derive(Clone)]
struct ValuePlaces {
    /// The locals that keep their own place: the flow sums, and those the input of a site reads.
    fixed: BTreeSet<u32>,
    /// The place of each local written so far.
    current: BTreeMap<u32, u32>,
}

impl ValuePlaces {
    /// The place that holds `local` now.
    fn held(&self, local: u32) -> u32 {
        self.current.get(&local).copied().unwrap_or(local)
    }

    /// The places as the code written over them needs them.
    fn places(&self) -> LocalPlaces {
        LocalPlaces { locals: self.current.clone(), sums: BTreeMap::new() }
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// `statements`, one block over the flow sums `flows`, with every value of a local, those written inside a statement too, in a place
    /// of its own; `None` when one of them may leave the loop around the block.
    pub(super) fn version_nested(&mut self, scope: &mut ElaboratorScope, flows: &[u32], statements: &[LoweredStmt]) -> Option<Vec<LoweredStmt>> {
        if statements.iter().any(|id| PartNeeds::exits(&self.state.builder, *id)) {
            return None;
        }
        let mut fixed = BlockWrites::of(&self.state.builder, &self.state.digital.structure, statements).site_locals();
        fixed.extend(flows);
        let mut values = ValuePlaces { fixed, current: BTreeMap::new() };
        let mut out = Vec::with_capacity(statements.len());
        for id in statements {
            self.version_whole(scope, &mut values, *id, &mut out);
        }
        for (local, place) in values.current.into_iter().filter(|(local, place)| local != place) {
            if let Some(held) = self.held_by(scope, place, statements) {
                out.push(self.written(local, false, held));
            }
        }
        Some(out)
    }

    /// Adds to `out` the statement `id` over `values`, which takes the values it writes.
    fn version_whole(&mut self, scope: &mut ElaboratorScope, values: &mut ValuePlaces, id: LoweredStmt, out: &mut Vec<LoweredStmt>) {
        let Some(before) = self.state.builder.statement_kind(id).cloned() else { return out.push(id) };
        let mut statement = before.clone();
        for operand in statement.operands_mut() {
            *operand = self.version_value(scope, values, *operand, out);
        }
        match &mut statement {
            // what it did stands in `out` already
            Statement::Expression(value) if self.does_nothing(*value) => return,
            Statement::Let { local, .. } if !values.fixed.contains(local) => {
                values.current.insert(*local, *local);
            }
            Statement::Assign { place, operator, value } if !values.fixed.contains(&place.local) => {
                let (local, next) = (place.local, self.like_local(scope, place.local, true));
                if operator.is_none() && place.path.is_empty() {
                    let value = *value;
                    values.current.insert(local, next);
                    return out.push(self.written(next, true, value));
                }
                let held = self.like_read(scope, *value, values.held(local));
                out.push(self.written(next, true, held));
                values.current.insert(local, next);
                place.local = next;
            }
            _ => {}
        }
        out.push(if statement == before { id } else { self.statement(statement) });
    }

    /// The expression `id`, evaluated whenever what holds it is, over `values`: a value that runs no statement, for those it runs are
    /// added to `out`.
    fn version_value(&mut self, scope: &mut ElaboratorScope, values: &mut ValuePlaces, id: LoweredExpr, out: &mut Vec<LoweredStmt>) -> LoweredExpr {
        Stack::deep(|| {
            let Some(kind) = self.state.builder.expression_kind(id).cloned() else { return id };
            if !self.runs_statements(id) {
                return self.placed_expression(&values.places(), id);
            }
            match kind {
                Expression::Block { statements, value } => {
                    for statement in statements {
                        self.version_whole(scope, values, statement, out);
                    }
                    match value {
                        Some(value) => self.version_value(scope, values, value, out),
                        None => self.like(id, Expression::Unit),
                    }
                }
                Expression::If { condition, then, otherwise } => {
                    let condition = self.version_value(scope, values, condition, out);
                    let met = self.meeting_places(scope, values, &[then, otherwise], out);
                    let then = self.version_arm(scope, values.clone(), &met, then);
                    let otherwise = self.version_arm(scope, values.clone(), &met, otherwise);
                    values.current.extend(met);
                    let chosen = self.like(id, Expression::If { condition, then, otherwise });
                    self.run_ahead(scope, chosen, out)
                }
                Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::Closure { .. } | Expression::Dispatch { .. } | Expression::Binary { operator: BinaryOp::And | BinaryOp::Or, .. } => {
                    let met = self.meeting_places(scope, values, &[id], out);
                    values.current.extend(met);
                    let placed = self.placed_expression(&values.places(), id);
                    let placed = self.with_unit_values_run(placed);
                    self.run_ahead(scope, placed, out)
                }
                kind => {
                    let operands: Vec<LoweredExpr> = kind.operands().into_iter().map(|operand| self.version_value(scope, values, operand, out)).collect();
                    let form = kind.with_operands(&operands).unwrap_or(kind);
                    self.like(id, form)
                }
            }
        })
    }

    /// The arm `id` of an `if` over `values`: at its end each local of `met` it wrote gives its value to the place there.
    fn version_arm(&mut self, scope: &mut ElaboratorScope, mut values: ValuePlaces, met: &BTreeMap<u32, u32>, id: LoweredExpr) -> LoweredExpr {
        let before = values.current.clone();
        let mut statements = Vec::new();
        let value = self.version_value(scope, &mut values, id, &mut statements);
        for (local, place) in met {
            let last = values.held(*local);
            if last != before.get(local).copied().unwrap_or(*local) {
                let held = self.like_read(scope, id, last);
                statements.push(self.written(*place, false, held));
            }
        }
        if statements.is_empty() {
            return value;
        }
        let value = (!self.does_nothing(value)).then_some(value);
        self.like(id, Expression::Block { statements, value })
    }

    /// A place, bound in `out` to what the local holds now, for each local around `parts` that they write.
    fn meeting_places(&mut self, scope: &mut ElaboratorScope, values: &ValuePlaces, parts: &[LoweredExpr], out: &mut Vec<LoweredStmt>) -> BTreeMap<u32, u32> {
        let written: BTreeSet<u32> = parts.iter().flat_map(|part| SiteUses::writes_in(&self.state.builder, *part)).collect();
        let mut met = BTreeMap::new();
        for local in written.into_iter().filter(|local| !values.fixed.contains(local)) {
            let place = self.like_local(scope, local, true);
            let held = self.like_read(scope, parts[0], values.held(local));
            out.push(self.written(place, true, held));
            met.insert(local, place);
        }
        met
    }

    /// The value of `id`, which runs statements and is run in `out`: nothing for one of type `()`, else the local that holds it.
    fn run_ahead(&mut self, scope: &mut ElaboratorScope, id: LoweredExpr, out: &mut Vec<LoweredStmt>) -> LoweredExpr {
        if !self.runs_statements(id) {
            return id;
        }
        let value_type = self.type_of(id);
        if value_type == ValueType::Unit {
            out.push(self.statement(Statement::Expression(id)));
            return self.like(id, Expression::Unit);
        }
        let name = format!("value${}", scope.values.locals.len());
        let local = self.new_local(scope, name, value_type, false);
        out.push(self.statement(Statement::Let { local, initial_value: id }));
        self.like(id, Expression::Local(local))
    }

    /// The expression `id` with the value of each block in it that is of type `()` run as its last statement; itself when it holds none.
    fn with_unit_values_run(&mut self, id: LoweredExpr) -> LoweredExpr {
        Stack::deep(|| {
            let Some(kind) = self.state.builder.expression_kind(id).cloned() else { return id };
            let (operands, statements) = (kind.operands(), kind.statements().to_vec());
            let run: Vec<LoweredExpr> = operands.iter().map(|operand| self.with_unit_values_run(*operand)).collect();
            let mut inside: Vec<LoweredStmt> = statements.iter().map(|statement| self.with_unit_values_run_in(*statement)).collect();
            if let (Expression::Block { .. }, Some(value)) = (&kind, run.first().copied())
                && self.type_of(value) == ValueType::Unit
                && !self.does_nothing(value)
            {
                inside.push(self.statement(Statement::Expression(value)));
                return self.like(id, Expression::Block { statements: inside, value: None });
            }
            if run == operands && inside == statements {
                return id;
            }
            let form = kind.with_operands(&run).unwrap_or(kind).with_statements(inside);
            self.like(id, form)
        })
    }

    /// The statement `id` with each of its operands as [`with_unit_values_run`](Self::with_unit_values_run) gives it.
    fn with_unit_values_run_in(&mut self, id: LoweredStmt) -> LoweredStmt {
        let Some(before) = self.state.builder.statement_kind(id).cloned() else { return id };
        let mut statement = before.clone();
        for operand in statement.operands_mut() {
            *operand = self.with_unit_values_run(*operand);
        }
        if statement == before { id } else { self.statement(statement) }
    }

    /// A read of `local` at the origin of `at`.
    fn like_read(&mut self, scope: &ElaboratorScope, at: LoweredExpr, local: u32) -> LoweredExpr {
        let value_type = scope.values.locals[local as usize].value_type.clone();
        let origin = self.state.values.expression_origins[at.index()].clone();
        self.emit(Expression::Local(local), value_type, origin)
    }

    /// Whether the expression `id` holds a statement.
    fn runs_statements(&self, id: LoweredExpr) -> bool {
        let inside = SiteUses::expressions_in(&self.state.builder, id);
        inside.into_iter().filter_map(|at| self.state.builder.expression_kind(at)).any(|kind| !kind.statements().is_empty())
    }

    /// Whether the expression `id` is the `()` written out.
    fn does_nothing(&self, id: LoweredExpr) -> bool {
        matches!(self.state.builder.expression_kind(id), Some(Expression::Unit))
    }
}
