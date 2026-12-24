//! A statement of an `analog` block taken apart by what it writes (§11 rule 1, `flow_order.rs`): an `if`, a `match` or a loop that
//! reads the flow of a branch and writes a local a contribution to that branch reads is one statement and two values, of which only
//! one waits for the flow.
//!
//! A statement becomes, where it stands:
//!
//! 1. the condition of an `if`, in a local: it is evaluated once,
//! 2. a copy of each local it writes, and a zero for each flow sum it adds to, for every part that writes them,
//! 3. for each such local and sum, the statement with only what computes it, over its copies,
//! 4. the statement itself over copies of its own, for its contributions, records and step bounds, each made once,
//! 5. the local or the sum given what 3 left in its copy.
//!
//! Every part of a loop runs all its turns, so a turn reads in it what the turns before it wrote. The parts repeat only computations,
//! which are pure. A sum whose own part reads it depends on itself.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{BinaryOp, Expression, IrOrigin, IrReal, Place, Statement, StatementId as LoweredStmt, ValueType};

use super::AnalogLowering;
use super::flow_order::{FactsWalk, StatementFacts};
use super::local_versions::LocalPlaces;
use super::record_order::PartNeeds;
use super::site_shadow::{CopiedCode, CopiedRecords};
use super::site_uses::SiteUses;
use crate::elaboration::elaborator::ElaboratorScope;

/// The statement being taken apart.
struct PartedStatement<'a> {
    /// The statement, its condition held.
    id: LoweredStmt,
    /// The locals that are flow sums.
    flows: &'a [u32],
    /// The local the statement binds, for a `let`.
    own: Option<u32>,
    /// The locals it writes that code after it reads.
    locals: Vec<u32>,
    /// The flow sums it adds to.
    sums: Vec<u32>,
    /// The origin of what its parts add.
    origin: IrOrigin,
}

impl AnalogLowering<'_, '_, '_> {
    /// `statements`, one block, with each that holds statements of its own taken apart by what it writes; `None` when a flow sum
    /// depends on itself.
    pub(super) fn take_writes_apart(&mut self, scope: &mut ElaboratorScope, flows: &[u32], statements: &[LoweredStmt]) -> Option<Vec<LoweredStmt>> {
        let mut apart = Vec::with_capacity(statements.len());
        for statement in statements {
            let id = self.hold_condition(scope, *statement, &mut apart);
            match self.parted(flows, id) {
                Some(parted) => self.push_parts(scope, &parted, &mut apart)?,
                None => apart.push(id),
            }
        }
        Some(apart)
    }

    /// The statement `id` with the condition it opens with, when it is an `if`, read from a local bound in `apart`.
    fn hold_condition(&mut self, scope: &mut ElaboratorScope, id: LoweredStmt, apart: &mut Vec<LoweredStmt>) -> LoweredStmt {
        let Some(Statement::Expression(whole)) = self.state.builder.statement_kind(id).cloned() else { return id };
        let Some(Expression::If { condition, then, otherwise }) = self.state.builder.expression_kind(whole).cloned() else { return id };
        let name = format!("on${}", scope.values.locals.len());
        let held = self.new_local(scope, name, ValueType::Bool, false);
        apart.push(self.statement(Statement::Let { local: held, initial_value: condition }));
        let read = self.like(condition, Expression::Local(held));
        let form = self.like(whole, Expression::If { condition: read, then, otherwise });
        self.statement(Statement::Expression(form))
    }

    /// What there is to take apart in the statement `id`; `None` for one that holds no statement or writes nothing.
    fn parted<'a>(&self, flows: &'a [u32], id: LoweredStmt) -> Option<PartedStatement<'a>> {
        let builder = &self.state.builder;
        let statement = builder.statement_kind(id)?;
        let operands = statement.operands();
        let holds_statements = operands.iter().flat_map(|operand| SiteUses::expressions_in(builder, *operand)).filter_map(|at| builder.expression_kind(at)).any(|kind| !kind.statements().is_empty());
        if !holds_statements {
            return None;
        }
        let own = if let Statement::Let { local, .. } = statement { Some(*local) } else { None };
        let bound = PartNeeds::bound_in(builder, id);
        let StatementFacts { writes, adds, .. } = FactsWalk::of(&self.state, flows, id);
        let locals: Vec<u32> = writes.into_iter().filter(|local| !bound.contains(local) || own == Some(*local)).collect();
        if locals.is_empty() && adds.is_empty() {
            return None;
        }
        let origin = self.state.values.expression_origins[operands.first()?.index()].clone();
        Some(PartedStatement { id, flows, own, locals, sums: adds.into_iter().collect(), origin })
    }

    /// Adds the parts of `parted` to `apart`; `None` when a flow sum depends on itself.
    fn push_parts(&mut self, scope: &mut ElaboratorScope, parted: &PartedStatement<'_>, apart: &mut Vec<LoweredStmt>) -> Option<()> {
        // every copy is made before the first local takes its new value
        let (mut parts, mut given) = (Vec::new(), Vec::new());
        for output in parted.locals.iter().chain(&parted.sums) {
            let PartNeeds { kept, locals, flow_reads, .. } = PartNeeds::of_local(&self.state.builder, parted.flows, parted.id, *output);
            if flow_reads.contains(output) {
                return None;
            }
            let mut shadows = self.copies_of(scope, parted, &locals, apart);
            if parted.sums.contains(output) {
                shadows.insert(*output, self.empty_sum(scope, parted, apart));
            }
            let others: Vec<u32> = parted.flows.iter().copied().filter(|flow| flow != output).collect();
            let mut code = CopiedCode::of_records(&shadows, CopiedRecords { kept: &kept, flows: &others, records: false });
            parts.extend(self.copy_statements(scope, &mut code, &[parted.id]));
            let value_type = scope.values.locals[*output as usize].value_type.clone();
            let value = self.emit(Expression::Local(code.place(*output)), value_type, parted.origin.clone());
            given.push(if parted.sums.contains(output) {
                self.statement(Statement::Assign { place: Place { local: *output, path: Vec::new() }, operator: Some(BinaryOp::Add), value })
            } else {
                self.written(*output, parted.own == Some(*output), value)
            });
        }
        let mut places = LocalPlaces { locals: self.copies_of(scope, parted, &parted.locals.iter().copied().collect(), apart), sums: BTreeMap::new() };
        if let Some(own) = parted.own {
            places.locals.insert(own, self.like_local(scope, own, true));
        }
        for sum in &parted.sums {
            places.sums.insert(*sum, self.empty_sum(scope, parted, apart));
        }
        parts.push(self.placed_statement(&places, parted.id));
        apart.extend(parts);
        apart.extend(given);
        Some(())
    }

    /// A copy, bound in `apart`, of what each local of `needed` holds before `parted`, for those it writes.
    fn copies_of(&mut self, scope: &mut ElaboratorScope, parted: &PartedStatement<'_>, needed: &BTreeSet<u32>, apart: &mut Vec<LoweredStmt>) -> BTreeMap<u32, u32> {
        let mut copies = BTreeMap::new();
        for local in parted.locals.iter().filter(|local| needed.contains(local) && parted.own != Some(**local)) {
            let value_type = scope.values.locals[*local as usize].value_type.clone();
            let initial_value = self.emit(Expression::Local(*local), value_type, parted.origin.clone());
            let copy = self.like_local(scope, *local, true);
            apart.push(self.statement(Statement::Let { local: copy, initial_value }));
            copies.insert(*local, copy);
        }
        copies
    }

    /// A local bound in `apart` that a part of `parted` adds to in place of a flow sum.
    fn empty_sum(&mut self, scope: &mut ElaboratorScope, parted: &PartedStatement<'_>, apart: &mut Vec<LoweredStmt>) -> u32 {
        let zero = self.emit(Expression::Real(IrReal::new(0.0)), ValueType::F64, parted.origin.clone());
        let name = format!("part${}", scope.values.locals.len());
        let sum = self.new_local(scope, name, ValueType::F64, true);
        apart.push(self.statement(Statement::Let { local: sum, initial_value: zero }));
        sum
    }
}
