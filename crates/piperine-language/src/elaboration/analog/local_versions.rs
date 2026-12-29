//! The locals of a block a flow sum reorders, each value in a place of its own (§11 rule 1, `flow_order.rs`).
//!
//! A local assigned twice holds two values, and a statement that reads the first must run before the second is written. That is no
//! dependence of one value on the other: `i(o) +> i(a) * x; x = 3.0; i(a) +> x;` reads the first `x` beside a flow the second gives.
//! Where such an order closes a cycle, every write of the local but the last takes a new local, which the statements up to the next
//! write read. The last keeps the local itself, so what follows the block reads what it read.
//!
//! An assignment of the whole local starts from its value; any other statement that writes the local, an `if` with an assignment in
//! it, starts from a copy of what the local held before.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrBuilder, Place, Statement, StatementId as LoweredStmt};

use super::AnalogLowering;
use super::flow_order::{FactsWalk, StatementFacts};
use super::record_order::PartNeeds;
use super::site_uses::SiteUses;
use crate::elaboration::digital::carriers::Structure;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::stack::Stack;

/// Where one local of the block stands while its writes are taken apart.
struct LocalVersions {
    /// The local that holds its value now.
    current: u32,
    /// The statement that writes it last.
    last: usize,
    /// Whether the block binds the local, rather than a block around it.
    bound: bool,
}

/// Where the locals of a statement stand once it is written over.
#[derive(Default)]
pub(super) struct LocalPlaces {
    /// The place of each local read or written.
    pub(super) locals: BTreeMap<u32, u32>,
    /// The place of each flow sum added to; a read of one reads the sum itself.
    pub(super) sums: BTreeMap<u32, u32>,
}

/// What a block writes, as its versions need it.
pub(super) struct BlockWrites<'a> {
    /// The builder that holds the lowered code.
    builder: &'a IrBuilder,
    /// The sites of the body.
    sites: &'a Structure,
    /// The statements of the block.
    statements: &'a [LoweredStmt],
}

impl<'a> BlockWrites<'a> {
    /// The writes of `statements`, a block of a body whose sites are `sites`.
    pub(super) fn of(builder: &'a IrBuilder, sites: &'a Structure, statements: &'a [LoweredStmt]) -> BlockWrites<'a> {
        BlockWrites { builder, sites, statements }
    }

    /// The locals the inputs of the sites the block reads depend on: a site stands outside the block, where a local has one place.
    pub(super) fn site_locals(&self) -> BTreeSet<u32> {
        let mut locals = BTreeSet::new();
        self.statements.iter().for_each(|id| self.keep_site_inputs(*id, &mut locals));
        locals
    }

    /// The locals with more than one value in the block, whose facts are `facts`: written twice, or written once and held from before
    /// it. A local the input of a site reads is none, for the site stands outside the block, nor is one a statement binds inside it.
    fn versioned(&self, facts: &[StatementFacts]) -> BTreeMap<u32, LocalVersions> {
        let mut writers: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (at, fact) in facts.iter().enumerate() {
            for local in &fact.writes {
                writers.entry(*local).or_default().push(at);
            }
        }
        let kept = self.kept();
        writers
            .into_iter()
            .filter(|(local, _)| !kept.contains(local))
            .filter_map(|(local, writers)| {
                let bound = matches!(self.builder.statement_kind(self.statements[*writers.first()?]), Some(Statement::Let { local: named, .. }) if *named == local);
                (writers.len() > 1 || !bound).then_some((local, LocalVersions { current: local, last: *writers.last()?, bound }))
            })
            .collect()
    }

    /// The locals that keep their one place.
    fn kept(&self) -> BTreeSet<u32> {
        let mut kept = BTreeSet::new();
        for id in self.statements {
            let mut inside = PartNeeds::bound_in(self.builder, *id);
            if let Some(Statement::Let { local, .. }) = self.builder.statement_kind(*id) {
                inside.remove(local);
            }
            kept.append(&mut inside);
            self.keep_site_inputs(*id, &mut kept);
        }
        kept
    }

    /// Adds to `kept` the locals the inputs of the sites `id` reads depend on.
    fn keep_site_inputs(&self, id: LoweredStmt, kept: &mut BTreeSet<u32>) {
        let mut pending: Vec<LoweredExpr> = self.builder.statement_kind(id).map(Statement::operands).unwrap_or_default();
        pending = self.site_inputs(&pending);
        let mut seen = BTreeSet::new();
        while let Some(input) = pending.pop() {
            if !seen.insert(input) {
                continue;
            }
            kept.extend(SiteUses::expressions_in(self.builder, input).into_iter().filter_map(|at| match self.builder.expression_kind(at) {
                Some(Expression::Local(local)) => Some(*local),
                _ => None,
            }));
            pending.extend(self.site_inputs(&[input]));
        }
    }

    /// The inputs of the sites read in `expressions`.
    fn site_inputs(&self, expressions: &[LoweredExpr]) -> Vec<LoweredExpr> {
        let inside = expressions.iter().flat_map(|id| SiteUses::expressions_in(self.builder, *id));
        inside.filter_map(|at| self.builder.expression_kind(at)).flat_map(|kind| FactsWalk::inputs_read_by(self.sites, kind)).collect()
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// `statements`, one block, whose facts are `facts`, with every value of a local but the last in a local of its own.
    pub(super) fn version_locals(&mut self, scope: &mut ElaboratorScope, statements: &[LoweredStmt], facts: &[StatementFacts]) -> Vec<LoweredStmt> {
        let mut versions = BlockWrites::of(&self.state.builder, &self.state.digital.structure, statements).versioned(facts);
        let mut out = Vec::with_capacity(statements.len());
        for (local, version) in versions.iter_mut().filter(|(_, version)| !version.bound) {
            let Some(held) = self.held_by(scope, *local, statements) else { continue };
            version.current = self.like_local(scope, *local, true);
            out.push(self.statement(Statement::Let { local: version.current, initial_value: held }));
        }
        for (at, id) in statements.iter().enumerate() {
            self.version_statement(scope, &mut versions, (at, *id), &facts[at].writes, &mut out);
        }
        out
    }

    /// Adds to `out` the statement `id`, the one at `at`, over the present versions of the locals; each of `writes` takes its next one.
    fn version_statement(&mut self, scope: &mut ElaboratorScope, versions: &mut BTreeMap<u32, LocalVersions>, (at, id): (usize, LoweredStmt), writes: &BTreeSet<u32>, out: &mut Vec<LoweredStmt>) {
        let whole = match self.state.builder.statement_kind(id) {
            Some(Statement::Let { local, .. }) => Some(*local),
            Some(Statement::Assign { place, operator: None, .. }) if place.path.is_empty() => Some(place.local),
            _ => None,
        };
        let mut places = LocalPlaces { locals: versions.iter().map(|(local, version)| (*local, version.current)).collect(), sums: BTreeMap::new() };
        let mut next = None;
        for local in writes {
            let Some(version) = versions.get_mut(local) else { continue };
            let place = if at == version.last { *local } else { self.like_local(scope, *local, true) };
            // the last value goes back to a local bound around the block; any other binds its own
            let binds = at != version.last || version.bound;
            if whole == Some(*local) {
                next = Some((place, binds));
            } else {
                if let Some(held) = self.held_by(scope, version.current, &[id]) {
                    out.push(self.written(place, binds, held));
                }
                places.locals.insert(*local, place);
            }
            version.current = place;
        }
        out.push(match (next, self.state.builder.statement_kind(id).cloned()) {
            (Some((place, binds)), Some(Statement::Let { initial_value: value, .. } | Statement::Assign { value, .. })) => {
                let value = self.placed_expression(&places, value);
                self.written(place, binds, value)
            }
            _ => self.placed_statement(&places, id),
        });
    }

    /// The statement that gives `local` the value `value`: its binding, or an assignment.
    pub(super) fn written(&mut self, local: u32, binds: bool, value: LoweredExpr) -> LoweredStmt {
        self.statement(if binds { Statement::Let { local, initial_value: value } } else { Statement::Assign { place: Place { local, path: Vec::new() }, operator: None, value } })
    }

    /// A read of `local`, at the origin of the first of `statements` that evaluates something.
    pub(super) fn held_by(&mut self, scope: &ElaboratorScope, local: u32, statements: &[LoweredStmt]) -> Option<LoweredExpr> {
        let first = statements.iter().find_map(|id| self.state.builder.statement_kind(*id)?.operands().first().copied())?;
        let origin = self.state.values.expression_origins[first.index()].clone();
        let value_type = scope.values.locals[local as usize].value_type.clone();
        Some(self.emit(Expression::Local(local), value_type, origin))
    }

    /// The statement `id` with each local of `places` in its place there; itself when it touches none.
    pub(super) fn placed_statement(&mut self, places: &LocalPlaces, id: LoweredStmt) -> LoweredStmt {
        let Some(before) = self.state.builder.statement_kind(id).cloned() else { return id };
        let mut placed = before.clone();
        for operand in placed.operands_mut() {
            *operand = self.placed_expression(places, *operand);
        }
        if let Statement::Assign { place: Place { local, .. }, .. } | Statement::Let { local, .. } = &mut placed {
            *local = places.sums.get(local).or_else(|| places.locals.get(local)).copied().unwrap_or(*local);
        }
        if placed == before { id } else { self.statement(placed) }
    }

    /// The expression `id` with each local of `places` in its place there; itself when it touches none.
    pub(super) fn placed_expression(&mut self, places: &LocalPlaces, id: LoweredExpr) -> LoweredExpr {
        Stack::deep(|| {
            let Some(kind) = self.state.builder.expression_kind(id).cloned() else { return id };
            if let Expression::Local(local) = kind {
                return match places.locals.get(&local) {
                    Some(place) if *place != local => self.like(id, Expression::Local(*place)),
                    _ => id,
                };
            }
            let (operands, statements) = (kind.operands(), kind.statements().to_vec());
            let placed: Vec<LoweredExpr> = operands.iter().map(|operand| self.placed_expression(places, *operand)).collect();
            let inside: Vec<LoweredStmt> = statements.iter().map(|statement| self.placed_statement(places, *statement)).collect();
            if placed == operands && inside == statements {
                return id;
            }
            let form = kind.with_operands(&placed).unwrap_or(kind).with_statements(inside);
            self.like(id, form)
        })
    }
}
