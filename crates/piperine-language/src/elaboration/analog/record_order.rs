//! The statements of an `analog` block that write records, taken apart where a flow sum asks for it (§11 rule 1, `flow_order.rs`):
//! a record that reads the flow of a branch must follow every contribution to it, one that stands in a statement with a later
//! record included, and no record may move across another.
//!
//! A statement that writes records becomes, where it stands:
//!
//! 1. a copy of each local its records read that it or a later statement writes: `let x' = x;`,
//! 2. the statement without its records: every value, contribution and write of it, each evaluated once,
//! 3. its records, each under the control flow it stood in, over the copies of 1: no contribution and no write of a local another
//!    statement reads. What a record or a condition around it depends on is computed again there.
//!
//! The third part gives nothing to the block, so only the order of the records holds it: it runs after every contribution its records
//! read. A record writes nothing a value reads, so what the second part computes is what the whole statement did.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrBuilder, Statement, StatementId as LoweredStmt, ValueType};

use super::AnalogLowering;
use super::flow_order::{FactsWalk, StatementFacts};
use super::site_shadow::{CopiedCode, CopiedRecords};
use super::site_uses::SiteUses;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::stack::Stack;

/// What the code of a statement holds that its records need.
#[derive(Clone, Copy, Default)]
struct RecordHolding {
    /// A record, or a write of a local a record depends on.
    needed: bool,
    /// A `break` or a `continue` of a loop outside the code.
    exit: bool,
}

impl RecordHolding {
    /// What either holds.
    fn or(self, other: RecordHolding) -> RecordHolding {
        RecordHolding { needed: self.needed || other.needed, exit: self.exit || other.exit }
    }

    /// Whether the records need the code run.
    fn any(self) -> bool {
        self.needed || self.exit
    }
}

/// The statements one part of a statement needs run again for it, and the locals those read. The part is the records of the statement,
/// or what it writes to one local (`statement_parts.rs`).
pub(super) struct PartNeeds<'a> {
    /// The builder that holds the lowered code.
    builder: &'a IrBuilder,
    /// The locals that are flow sums: the records read them, and never add to them.
    flows: &'a [u32],
    /// Whether the part is the records.
    records: bool,
    /// The statements kept.
    pub(super) kept: BTreeSet<LoweredStmt>,
    /// The locals they read, flow sums apart, and the one the part writes.
    pub(super) locals: BTreeSet<u32>,
    /// The flow sums they read.
    pub(super) flow_reads: BTreeSet<u32>,
}

impl<'a> PartNeeds<'a> {
    /// The needs of the records of the statement `id`.
    fn of(builder: &'a IrBuilder, flows: &'a [u32], id: LoweredStmt) -> PartNeeds<'a> {
        PartNeeds { builder, flows, records: true, kept: BTreeSet::new(), locals: BTreeSet::new(), flow_reads: BTreeSet::new() }.closed(id)
    }

    /// The needs of what the statement `id` writes to `local`, a flow sum or another.
    pub(super) fn of_local(builder: &'a IrBuilder, flows: &'a [u32], id: LoweredStmt, local: u32) -> PartNeeds<'a> {
        PartNeeds { builder, flows, records: false, kept: BTreeSet::new(), locals: BTreeSet::from([local]), flow_reads: BTreeSet::new() }.closed(id)
    }

    /// Whether the statement `id` may leave the loop whose body it stands in.
    pub(super) fn exits(builder: &IrBuilder, id: LoweredStmt) -> bool {
        let needs = PartNeeds { builder, flows: &[], records: false, kept: BTreeSet::new(), locals: BTreeSet::new(), flow_reads: BTreeSet::new() };
        needs.held_by_statement(id).exit
    }

    /// These needs with all of the statement `id` they ask for: a local read asks for its writes, which read more.
    fn closed(mut self, id: LoweredStmt) -> PartNeeds<'a> {
        loop {
            let before = (self.kept.len(), self.locals.len());
            self.keep_statement(id);
            if (self.kept.len(), self.locals.len()) == before {
                return self;
            }
        }
    }

    /// Keeps the statement `id` when the records need it, with what it reads.
    fn keep_statement(&mut self, id: LoweredStmt) {
        if !self.held_by_statement(id).any() {
            return;
        }
        self.kept.insert(id);
        for operand in self.builder.statement_kind(id).map(Statement::operands).unwrap_or_default() {
            self.keep_expression(operand);
        }
    }

    /// Keeps what the expression `id` reads and the statements in it the records need.
    fn keep_expression(&mut self, id: LoweredExpr) {
        Stack::deep(|| {
            let builder = self.builder;
            let Some(kind) = builder.expression_kind(id) else { return };
            if let Expression::Local(local) = kind {
                if self.flows.contains(local) {
                    self.flow_reads.insert(*local);
                } else {
                    self.locals.insert(*local);
                }
            }
            for operand in kind.operands() {
                self.keep_expression(operand);
            }
            for statement in kind.statements() {
                self.keep_statement(*statement);
            }
        });
    }

    /// What the statement `id` holds.
    fn held_by_statement(&self, id: LoweredStmt) -> RecordHolding {
        let Some(statement) = self.builder.statement_kind(id) else { return RecordHolding::default() };
        let needed = match statement {
            Statement::Trace { .. } => self.records,
            Statement::Let { local, .. } => self.locals.contains(local),
            Statement::Assign { place, .. } => self.locals.contains(&place.local),
            _ => false,
        };
        statement.operands().into_iter().fold(RecordHolding { needed, exit: false }, |held, operand| held.or(self.held_by_expression(operand)))
    }

    /// What the expression `id` holds.
    fn held_by_expression(&self, id: LoweredExpr) -> RecordHolding {
        Stack::deep(|| {
            let Some(kind) = self.builder.expression_kind(id) else { return RecordHolding::default() };
            let own = RecordHolding { needed: false, exit: matches!(kind, Expression::Break(_) | Expression::Continue) };
            let operands = kind.operands().into_iter().fold(own, |held, operand| held.or(self.held_by_expression(operand)));
            let held = kind.statements().iter().fold(operands, |held, statement| held.or(self.held_by_statement(*statement)));
            match kind {
                // an exit in the body of a loop leaves that loop
                Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } => RecordHolding { exit: false, ..held },
                _ => held,
            }
        })
    }

    /// Whether the expression `id` writes a record.
    fn records_in(builder: &IrBuilder, id: LoweredExpr) -> bool {
        SiteUses::expressions_in(builder, id)
            .into_iter()
            .filter_map(|at| builder.expression_kind(at))
            .flat_map(Expression::statements)
            .any(|statement| matches!(builder.statement_kind(*statement), Some(Statement::Trace { .. })))
    }

    /// The locals the statement `id` binds, itself or inside it.
    pub(super) fn bound_in(builder: &IrBuilder, id: LoweredStmt) -> BTreeSet<u32> {
        let mut bound = BTreeSet::new();
        let Some(statement) = builder.statement_kind(id) else { return bound };
        let inside: Vec<&Expression> = statement.operands().into_iter().flat_map(|operand| SiteUses::expressions_in(builder, operand)).filter_map(|at| builder.expression_kind(at)).collect();
        for kind in &inside {
            match kind {
                Expression::ForRange { local, .. } => {
                    bound.insert(*local);
                }
                Expression::Closure { params, .. } => bound.extend(params),
                _ => {}
            }
        }
        let nested = inside.iter().flat_map(|kind| kind.statements()).filter_map(|nested| builder.statement_kind(*nested));
        bound.extend(std::iter::once(statement).chain(nested).filter_map(|statement| match statement {
            Statement::Let { local, .. } => Some(*local),
            _ => None,
        }));
        bound
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// `statements`, one block, whose facts are `facts`, with each that writes records taken apart from them.
    pub(super) fn take_records_apart(&mut self, scope: &mut ElaboratorScope, flows: &[u32], statements: &[LoweredStmt], facts: &[StatementFacts]) -> Vec<LoweredStmt> {
        let mut apart = Vec::with_capacity(statements.len());
        for (at, (id, fact)) in statements.iter().zip(facts).enumerate() {
            if !fact.effects {
                apart.push(*id);
                continue;
            }
            let written = facts[at..].iter().flat_map(|later| later.writes.iter().copied()).collect();
            let records = self.records_alone(scope, flows, &mut apart, *id, &written);
            // the copy of the records is made of the statement before it is rebuilt without them
            let values = self.statement_without_records(scope, *id);
            apart.extend(values);
            apart.extend(records);
        }
        apart
    }

    /// The records of the statement `id` alone, over copies, made in `apart`, of the locals they read that are among `written`.
    fn records_alone(&mut self, scope: &mut ElaboratorScope, flows: &[u32], apart: &mut Vec<LoweredStmt>, id: LoweredStmt, written: &BTreeSet<u32>) -> Vec<LoweredStmt> {
        let PartNeeds { kept, locals, .. } = PartNeeds::of(&self.state.builder, flows, id);
        let bound = PartNeeds::bound_in(&self.state.builder, id);
        let origin = self.state.builder.statement_kind(id).and_then(|statement| statement.operands().first().copied()).map(|operand| self.state.values.expression_origins[operand.index()].clone());
        let mut shadows = BTreeMap::new();
        if let Some(origin) = origin {
            for local in locals.into_iter().filter(|local| written.contains(local) && !bound.contains(local)) {
                let value_type = scope.values.locals[local as usize].value_type.clone();
                let initial_value = self.emit(Expression::Local(local), value_type, origin.clone());
                let copy = self.like_local(scope, local, true);
                apart.push(self.statement(Statement::Let { local: copy, initial_value }));
                shadows.insert(local, copy);
            }
        }
        let mut code = CopiedCode::of_records(&shadows, CopiedRecords { kept: &kept, flows, records: true });
        self.copy_statements(scope, &mut code, &[id])
    }

    /// The statement `id` without the records in it: itself when it holds none, and of a record what its fields write.
    fn statement_without_records(&mut self, scope: &mut ElaboratorScope, id: LoweredStmt) -> Vec<LoweredStmt> {
        let Some(mut statement) = self.state.builder.statement_kind(id).cloned() else { return vec![id] };
        if matches!(statement, Statement::Trace { .. }) {
            let writing: Vec<LoweredExpr> = statement.operands().into_iter().filter(|field| !SiteUses::writes_in(&self.state.builder, *field).is_empty()).collect();
            return writing
                .into_iter()
                .map(|field| {
                    let value = self.expression_without_records(scope, field);
                    self.evaluated(scope, value)
                })
                .collect();
        }
        if !statement.operands().into_iter().any(|operand| PartNeeds::records_in(&self.state.builder, operand)) {
            return vec![id];
        }
        for operand in statement.operands_mut() {
            *operand = self.expression_without_records(scope, *operand);
        }
        vec![self.statement(statement)]
    }

    /// The expression `id` without the records in it, itself when it holds none.
    fn expression_without_records(&mut self, scope: &mut ElaboratorScope, id: LoweredExpr) -> LoweredExpr {
        Stack::deep(|| {
            let Some(kind) = self.state.builder.expression_kind(id).cloned() else { return id };
            if !PartNeeds::records_in(&self.state.builder, id) {
                return id;
            }
            let operands: Vec<LoweredExpr> = kind.operands().into_iter().map(|operand| self.expression_without_records(scope, operand)).collect();
            let statements: Vec<LoweredStmt> = kind.statements().to_vec().into_iter().flat_map(|statement| self.statement_without_records(scope, statement)).collect();
            let form = kind.with_operands(&operands).unwrap_or(kind).with_statements(statements);
            self.like(id, form)
        })
    }

    /// The statement that evaluates `value` for what it does: a value nothing reads.
    pub(super) fn evaluated(&mut self, scope: &mut ElaboratorScope, value: LoweredExpr) -> LoweredStmt {
        let value_type = self.type_of(value);
        if value_type == ValueType::Unit {
            return self.statement(Statement::Expression(value));
        }
        let name = format!("unread${}", scope.values.locals.len());
        let local = self.new_local(scope, name, value_type, false);
        self.statement(Statement::Let { local, initial_value: value })
    }

    /// The facts of each of `statements`, as the flow sums `flows` see them.
    pub(super) fn facts_of(&self, flows: &[u32], statements: &[LoweredStmt]) -> Vec<StatementFacts> {
        statements.iter().map(|id| FactsWalk::of(&self.state, flows, *id)).collect()
    }
}
