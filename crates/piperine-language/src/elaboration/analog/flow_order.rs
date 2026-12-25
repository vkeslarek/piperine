//! The order of the statements of an `analog` block whose code adds to the local of a flow sum (`branch_flows.rs`): the
//! contributions commute (§11 rule 1), so a read of the flow sees every contribution to the branch wherever it stands.
//! Each block of statements, the block of the analog code and the arms of an `if` or a `match` inside it, is put in the
//! order its dependences ask for: a statement that adds to a flow runs before every statement that reads it, and each
//! statement is kept once. Where the order of the records closes a cycle with it, each statement that writes records is taken apart from
//! them (`record_order.rs`), and where the values of a local assigned twice do, each takes a local of its own (`local_versions.rs`).
//! A statement that still closes one is taken apart by what it writes, the condition of an `if` evaluated once (`statement_parts.rs`),
//! and where that is not enough the locals written inside the statements take places of their own first (`nested_versions.rs`).
//! Only a true cycle of dependences is `E0353`. The blocks of the modules a body holds are ordered each on its own, then together
//! (`order_across_modules`), so the block of a placer reads what the block of a placed module adds.

use std::collections::BTreeSet;

use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrBuilder, Statement, StatementId as LoweredStmt};

use super::AnalogLowering;
use crate::elaboration::digital::carriers::Structure;
use crate::elaboration::elaborator::{ElaborationState, ElaboratorScope};
use crate::msl::{Diagnostic, Span};

/// What one statement of the block reads, writes and adds to, as the flow sums see it.
#[derive(Default)]
pub(super) struct StatementFacts {
    /// The locals the statement reads, flow sums apart.
    pub(super) reads: BTreeSet<u32>,
    /// The locals the statement writes, flow sums apart.
    pub(super) writes: BTreeSet<u32>,
    /// The flow sums the statement reads.
    pub(super) flow_reads: BTreeSet<u32>,
    /// The flow sums the statement adds to.
    pub(super) adds: BTreeSet<u32>,
    /// Whether the statement has an effect whose order is observable (a `trace`, an `emit`, a commit).
    pub(super) effects: bool,
    /// Whether the statement reads a flow sum before all of what it adds to it: it adds afterwards on one path of its own, or both
    /// stand in one loop.
    cycle: bool,
}

impl StatementFacts {
    /// Whether this statement, which stands before `later`, has to stay before it for the locals both touch, flow sums apart: one of
    /// the two writes a local the other reads or writes.
    pub(super) fn gives_a_value_order(&self, later: &StatementFacts) -> bool {
        !self.writes.is_disjoint(&later.reads) || !self.writes.is_disjoint(&later.writes) || !self.reads.is_disjoint(&later.writes)
    }
}

/// The walk of one statement over the locals it touches, in evaluation order; the two arms of an `if` are two paths.
pub(super) struct FactsWalk<'a> {
    /// The builder that holds the lowered code.
    builder: &'a IrBuilder,
    /// The sites of the body: a read of what one computes depends on its inputs.
    sites: &'a Structure,
    /// The locals that are flow sums.
    flows: &'a [u32],
    /// What the walk found so far.
    facts: StatementFacts,
    /// The flow sums read on the path being walked.
    path_reads: BTreeSet<u32>,
}

impl FactsWalk<'_> {
    /// The facts of the statement `id`.
    pub(super) fn of(state: &ElaborationState<'_, '_>, flows: &[u32], id: LoweredStmt) -> StatementFacts {
        let mut walk = FactsWalk { builder: &state.builder, sites: &state.digital.structure, flows, facts: StatementFacts::default(), path_reads: BTreeSet::new() };
        walk.statement(id);
        walk.facts
    }

    /// A read of `local`.
    fn read(&mut self, local: u32) {
        if self.flows.contains(&local) {
            self.facts.flow_reads.insert(local);
            self.path_reads.insert(local);
        } else {
            self.facts.reads.insert(local);
        }
    }

    /// A write of `local`.
    fn write(&mut self, local: u32) {
        if !self.flows.contains(&local) {
            self.facts.writes.insert(local);
        }
    }

    /// The reads, writes and adds of the expression `id`.
    fn expression(&mut self, id: LoweredExpr) {
        let Some(kind) = self.builder.expression_kind(id).cloned() else { return };
        match &kind {
            Expression::Local(local) => self.read(*local),
            Expression::If { condition, then, otherwise } => {
                self.expression(*condition);
                let before = self.path_reads.clone();
                self.expression(*then);
                let after_then = std::mem::replace(&mut self.path_reads, before);
                self.expression(*otherwise);
                self.path_reads.extend(after_then);
            }
            Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } => {
                let outside = (std::mem::take(&mut self.facts.adds), std::mem::take(&mut self.facts.flow_reads));
                self.contents(&kind);
                // a turn reads what the turns after it add to
                self.facts.cycle |= !self.facts.adds.is_disjoint(&self.facts.flow_reads);
                self.facts.adds.extend(outside.0);
                self.facts.flow_reads.extend(outside.1);
            }
            _ => self.contents(&kind),
        }
    }

    /// The reads, writes and adds of what `kind` holds.
    fn contents(&mut self, kind: &Expression) {
        if let Expression::ForRange { local, .. } = kind {
            self.write(*local);
        }
        for operand in kind.operands() {
            self.expression(operand);
        }
        for input in Self::inputs_read_by(self.sites, kind) {
            self.expression(input);
        }
        for statement in kind.statements() {
            self.statement(*statement);
        }
    }

    /// The inputs of the site of `sites` whose result `kind` reads. The result of `last_accepted` depends on no value of the solve (§14.15.3).
    pub(super) fn inputs_read_by(sites: &Structure, kind: &Expression) -> Vec<LoweredExpr> {
        match kind {
            Expression::Derivative(site) => sites.derivatives.get(*site as usize).map(|site| vec![site.state]).unwrap_or_default(),
            Expression::Delay(site) => sites.delays.get(*site as usize).map(|site| vec![site.input, site.time]).unwrap_or_default(),
            Expression::Convolution(site) => sites.convolutions.get(*site as usize).map(|site| vec![site.input]).unwrap_or_default(),
            Expression::Noise(site) => sites.noise_sources.get(*site as usize).map(|site| vec![site.density]).unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// The reads, writes and adds of the statement `id`.
    fn statement(&mut self, id: LoweredStmt) {
        let Some(statement) = self.builder.statement_kind(id).cloned() else { return };
        for operand in statement.operands() {
            self.expression(operand);
        }
        match &statement {
            Statement::Let { local, .. } => self.write(*local),
            Statement::Assign { place, operator, .. } if self.flows.contains(&place.local) && *operator == Some(BinaryOp::Add) => {
                self.facts.cycle |= self.path_reads.contains(&place.local);
                self.facts.adds.insert(place.local);
            }
            Statement::Assign { place, .. } => self.write(place.local),
            Statement::Emit { .. } | Statement::Trace { .. } | Statement::Commit { .. } => self.facts.effects = true,
            _ => {}
        }
    }
}

/// The dependences between the statements of one block: `edges[i][j]` when statement `i` must run before statement `j`.
struct BlockEdges {
    /// The edges of the data and the flow dependences.
    values: Vec<Vec<bool>>,
    /// The edges that keep the effects in their order.
    effects: Vec<Vec<bool>>,
}

impl BlockEdges {
    /// An order of the statements whose facts are `facts` in which every read of a flow follows all of its contributions, `None`
    /// when there is none.
    fn settled(facts: &[StatementFacts]) -> Option<Vec<usize>> {
        if facts.iter().any(|fact| fact.cycle) { None } else { Self::of(facts).order() }
    }

    /// The edges between `facts`, in the order the statements stand.
    fn of(facts: &[StatementFacts]) -> BlockEdges {
        let n = facts.len();
        let mut values = vec![vec![false; n]; n];
        let mut effects = vec![vec![false; n]; n];
        for later in 0..n {
            for earlier in 0..later {
                values[earlier][later] |= facts[earlier].gives_a_value_order(&facts[later]);
                effects[earlier][later] = facts[earlier].effects && facts[later].effects;
            }
        }
        for adder in 0..n {
            for reader in 0..n {
                if adder != reader && !facts[adder].adds.is_disjoint(&facts[reader].flow_reads) {
                    values[adder][reader] = true;
                }
            }
        }
        BlockEdges { values, effects }
    }

    /// The statements in an order that keeps the edges, the smallest index first, `None` when the edges close a cycle.
    fn order(&self) -> Option<Vec<usize>> {
        let n = self.values.len();
        let mut placed = vec![false; n];
        let mut order = Vec::with_capacity(n);
        while order.len() < n {
            let next = (0..n).find(|k| !placed[*k] && (0..n).all(|before| placed[before] || before == *k || !(self.values[before][*k] || self.effects[before][*k])))?;
            placed[next] = true;
            order.push(next);
        }
        Some(order)
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// `statements` in the order of their dependences, the openings of the sums (`fixed`) first; `None` after a
    /// diagnostic.
    pub(super) fn order_flow_sums(&mut self, scope: &mut ElaboratorScope, statements: Vec<LoweredStmt>, fixed: usize, span: Span) -> Option<Vec<LoweredStmt>> {
        if scope.analog.flow_sums.is_empty() {
            return Some(statements);
        }
        let flows: Vec<u32> = scope.analog.flow_sums.iter().map(|sum| sum.local).collect();
        let (head, body) = statements.split_at(fixed);
        let ordered = self.order_block(scope, &flows, body, span)?;
        Some(head.iter().copied().chain(ordered).collect())
    }

    /// `statements`, those of every `analog` block of the body, each in its own order, with a statement of one module that reads a flow
    /// after those of another that add to it (§11 rule 1). `None` after a diagnostic.
    pub(in crate::elaboration) fn order_across_modules(&mut self, scope: &mut ElaboratorScope, statements: Vec<LoweredStmt>, span: Span) -> Option<Vec<LoweredStmt>> {
        let flows: Vec<u32> = scope.analog.flow_sums.iter().map(|sum| sum.local).collect();
        if flows.is_empty() || !Self::reads_a_later_add(&self.facts_of(&flows, &statements)) {
            return Some(statements);
        }
        let (mut ordered, rest): (Vec<LoweredStmt>, Vec<LoweredStmt>) = statements.into_iter().partition(|statement| matches!(self.state.builder.statement_kind(*statement), Some(Statement::Let { local, .. }) if flows.contains(local)));
        let opened = ordered.len();
        ordered.extend(rest);
        self.order_flow_sums(scope, ordered, opened, span)
    }

    /// Whether a statement of `facts` reads a flow that a later one adds to.
    fn reads_a_later_add(facts: &[StatementFacts]) -> bool {
        let mut added = BTreeSet::new();
        facts.iter().rev().any(|fact| {
            let early = !fact.flow_reads.is_disjoint(&added);
            added.extend(fact.adds.iter().copied());
            early
        })
    }

    /// The statements of one block in the order of their dependences, each nested block ordered first.
    fn order_block(&mut self, scope: &mut ElaboratorScope, flows: &[u32], statements: &[LoweredStmt], span: Span) -> Option<Vec<LoweredStmt>> {
        let mut inside = Vec::with_capacity(statements.len());
        for statement in statements {
            inside.push(self.order_inside(scope, flows, *statement, span)?);
        }
        if self.facts_of(flows, &inside).iter().all(|fact| fact.adds.is_empty()) {
            return Some(inside);
        }
        if let Some(ordered) = self.settle_block(scope, flows, inside.clone()) {
            return Some(ordered);
        }
        let ordered = {
            let versions = self.version_nested(scope, flows, &inside);
            self.settle_block(scope, flows, versions)
        };
        if ordered.is_none() {
            self.report_flow_cycle(scope, span);
        }
        ordered
    }

    /// The statements `inside` of one block in the order of their dependences, taken apart only where that closes a cycle; `None` when it
    /// closes one still.
    fn settle_block(&mut self, scope: &mut ElaboratorScope, flows: &[u32], inside: Vec<LoweredStmt>) -> Option<Vec<LoweredStmt>> {
        let facts = self.facts_of(flows, &inside);
        if let Some(order) = BlockEdges::settled(&facts) {
            return Some(order.into_iter().map(|k| inside[k]).collect());
        }
        // a record that follows an add of a statement with a later record: the records leave their statements
        let (mut apart, mut facts) = (inside, facts);
        if facts.iter().any(|fact| fact.effects) {
            apart = self.take_records_apart(scope, flows, &apart, &facts);
            facts = self.facts_of(flows, &apart);
            if let Some(order) = BlockEdges::settled(&facts) {
                return Some(order.into_iter().map(|k| apart[k]).collect());
            }
        }
        // a statement that reads a local assigned again before a contribution to the flow it reads: each value takes its own local
        let versions = self.version_locals(scope, &apart, &facts);
        if let Some(order) = BlockEdges::settled(&self.facts_of(flows, &versions)) {
            return Some(order.into_iter().map(|k| versions[k]).collect());
        }
        // a statement that reads a flow and writes what a contribution to it reads: each value it writes becomes a part of its own
        let parts = self.take_writes_apart(scope, flows, &apart)?;
        let facts = self.facts_of(flows, &parts);
        let versions = self.version_locals(scope, &parts, &facts);
        let order = BlockEdges::settled(&self.facts_of(flows, &versions))?;
        Some(order.into_iter().map(|k| versions[k]).collect())
    }

    /// `statement` with the blocks nested in it ordered; itself when it adds to no flow.
    fn order_inside(&mut self, scope: &mut ElaboratorScope, flows: &[u32], statement: LoweredStmt, span: Span) -> Option<LoweredStmt> {
        if FactsWalk::of(&self.state, flows, statement).adds.is_empty() {
            return Some(statement);
        }
        let Some(Statement::Expression(expression)) = self.state.builder.statement_kind(statement).cloned() else { return Some(statement) };
        let ordered = self.order_expression(scope, flows, expression, span)?;
        if ordered == expression {
            return Some(statement);
        }
        Some(self.statement(Statement::Expression(ordered)))
    }

    /// `expression` with the blocks of its arms ordered; itself when none changes.
    fn order_expression(&mut self, scope: &mut ElaboratorScope, flows: &[u32], expression: LoweredExpr, span: Span) -> Option<LoweredExpr> {
        let kind = self.state.builder.expression_kind(expression).cloned()?;
        let rebuilt = match kind {
            Expression::Block { statements, value } => {
                let ordered = self.order_block(scope, flows, &statements, span)?;
                if ordered == statements {
                    return Some(expression);
                }
                Expression::Block { statements: ordered, value }
            }
            Expression::If { condition, then, otherwise } => {
                let (then_ordered, otherwise_ordered) = (self.order_expression(scope, flows, then, span)?, self.order_expression(scope, flows, otherwise, span)?);
                if (then_ordered, otherwise_ordered) == (then, otherwise) {
                    return Some(expression);
                }
                Expression::If { condition, then: then_ordered, otherwise: otherwise_ordered }
            }
            _ => return Some(expression),
        };
        let value_type = self.state.builder.expression_type(expression).cloned()?;
        let origin = self.state.builder.expression_origin(expression).cloned()?;
        Some(self.emit(rebuilt, value_type, origin))
    }

    /// `E0353` for a contribution that depends on the flow of its own branch.
    fn report_flow_cycle(&mut self, scope: &ElaboratorScope, span: Span) {
        let message = "a contribution to a branch depends on the flow of that branch, which has no potential contribution: the flow is the sum of every contribution to it (§11 rule 1)".to_string();
        self.report(scope.values.file, Diagnostic::new("E0353", message, span, "a cycle with no unknown in it"));
    }
}
