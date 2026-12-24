//! What one top-level statement of an `analog` block holds of its sites (`site_shadow.rs`): where the marked calls are, and
//! which locals their inputs depend on.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrBuilder, Statement, StatementId as LoweredStmt};

use super::site_shadow::SiteCall;
use crate::stack::Stack;

/// The sites of one statement and the locals their inputs depend on.
#[derive(Default)]
pub(in crate::elaboration) struct SiteUses {
    /// The first marked call met.
    first: Option<LoweredExpr>,
    /// The expressions a marked call is, or stands under.
    reaching: HashSet<LoweredExpr>,
    /// The expressions that hold a `break` or a `continue` of a loop outside them.
    leaving: HashSet<LoweredExpr>,
    /// The locals an input, or a condition an input is reached through, depends on.
    needed: BTreeSet<u32>,
    /// The locals the value of each local depends on.
    sources: BTreeMap<u32, BTreeSet<u32>>,
}

impl SiteUses {
    /// The uses of the marked calls `marks` under `statement`. The locals `sums` hold the flow of a branch once every
    /// contribution to it has run (`branch_flows.rs`): what one holds is the same wherever it is read, so none has a shadow.
    pub(super) fn of(builder: &IrBuilder, marks: &BTreeMap<LoweredExpr, SiteCall>, sums: &[u32], statement: LoweredStmt) -> SiteUses {
        let mut uses = SiteUses::default();
        uses.note_statement(builder, marks, statement);
        if uses.first.is_some() {
            uses.trace_statement(builder, marks, statement, false);
            for sum in sums {
                uses.sources.remove(sum);
            }
            uses.close();
            uses.needed.retain(|local| !sums.contains(local));
        }
        uses
    }

    /// The first marked call of the statement; `None` when it holds none.
    pub(super) fn first_site(&self) -> Option<LoweredExpr> {
        self.first
    }

    /// Whether an input depends on `local`.
    pub(super) fn needs(&self, local: u32) -> bool {
        self.needed.contains(&local)
    }

    /// Every local an input depends on.
    pub(super) fn needed(&self) -> &BTreeSet<u32> {
        &self.needed
    }

    /// Whether `id` is a marked call or holds one.
    pub(super) fn reaches_site(&self, id: LoweredExpr) -> bool {
        self.reaching.contains(&id)
    }

    /// Whether the statement `id` holds a marked call.
    pub(super) fn statement_reaches_site(&self, builder: &IrBuilder, id: LoweredStmt) -> bool {
        builder.statement_kind(id).is_some_and(|statement| statement.operands().into_iter().any(|operand| self.reaches_site(operand)))
    }

    /// Whether `id` holds a `break` or a `continue` of a loop outside it.
    pub(super) fn leaves(&self, id: LoweredExpr) -> bool {
        self.leaving.contains(&id)
    }

    /// The locals an input depends on that `id` assigns and does not bind itself.
    pub(super) fn needed_writes_in(&self, builder: &IrBuilder, id: LoweredExpr) -> BTreeSet<u32> {
        Self::writes_in(builder, id).into_iter().filter(|local| self.needs(*local)).collect()
    }

    /// The locals `id` assigns and does not bind itself.
    pub(super) fn writes_in(builder: &IrBuilder, id: LoweredExpr) -> BTreeSet<u32> {
        let (mut assigned, mut bound) = (BTreeSet::new(), BTreeSet::new());
        for statement in Self::expressions_in(builder, id).into_iter().filter_map(|at| builder.expression_kind(at)).flat_map(Expression::statements) {
            match builder.statement_kind(*statement) {
                Some(Statement::Let { local, .. }) => {
                    bound.insert(*local);
                }
                Some(Statement::Assign { place, .. }) => {
                    assigned.insert(place.local);
                }
                _ => {}
            }
        }
        assigned.difference(&bound).copied().collect()
    }

    /// `id` and every expression under it, the statements of its blocks included.
    pub(in crate::elaboration) fn expressions_in(builder: &IrBuilder, id: LoweredExpr) -> Vec<LoweredExpr> {
        let mut inside = Vec::new();
        let mut pending = vec![id];
        while let Some(at) = pending.pop() {
            inside.push(at);
            pending.extend(builder.expression_kind(at).map(|kind| Self::directly_under(builder, kind)).unwrap_or_default());
        }
        inside
    }

    /// The expressions `kind` holds directly: its operands and those of its statements.
    pub(super) fn directly_under(builder: &IrBuilder, kind: &Expression) -> Vec<LoweredExpr> {
        let mut held = kind.operands();
        held.extend(kind.statements().iter().filter_map(|statement| builder.statement_kind(*statement)).flat_map(Statement::operands));
        held
    }

    /// Whether `id` can stand outside the block: it reads no local, one it binds itself included, and holds nothing that is
    /// found in a statement of the block (a `limit`, an `ac_stim`, a `ddx`).
    pub(super) fn is_closed(builder: &IrBuilder, id: LoweredExpr) -> bool {
        let stands_in_the_block = |kind: &Expression| matches!(kind, Expression::Local(_) | Expression::Limit { .. } | Expression::Stimulus { .. } | Expression::Ddx { .. });
        !Self::expressions_in(builder, id).into_iter().filter_map(|at| builder.expression_kind(at)).any(stands_in_the_block)
    }

    /// Whether `id` holds a `limit` or an `ac_stim`, whose site reads the statement it is in.
    pub(super) fn holds_a_solver_input(builder: &IrBuilder, id: LoweredExpr) -> bool {
        Self::expressions_in(builder, id).into_iter().filter_map(|at| builder.expression_kind(at)).any(|kind| matches!(kind, Expression::Limit { .. } | Expression::Stimulus { .. }))
    }

    // ---- where the marks are ------------------------------------------------------------------

    /// Notes what `id` holds; whether it holds a mark and whether it leaves a loop outside it.
    fn note_statement(&mut self, builder: &IrBuilder, marks: &BTreeMap<LoweredExpr, SiteCall>, id: LoweredStmt) -> (bool, bool) {
        let operands = builder.statement_kind(id).map(Statement::operands).unwrap_or_default();
        self.note_all(builder, marks, &operands)
    }

    /// Notes each of `ids`, in order.
    fn note_all(&mut self, builder: &IrBuilder, marks: &BTreeMap<LoweredExpr, SiteCall>, ids: &[LoweredExpr]) -> (bool, bool) {
        ids.iter().fold((false, false), |(reaches, leaves), id| {
            let (reaches_here, leaves_here) = self.note(builder, marks, *id);
            (reaches || reaches_here, leaves || leaves_here)
        })
    }

    /// Notes the expression `id`.
    fn note(&mut self, builder: &IrBuilder, marks: &BTreeMap<LoweredExpr, SiteCall>, id: LoweredExpr) -> (bool, bool) {
        Stack::deep(|| {
            let Some(kind) = builder.expression_kind(id) else { return (false, false) };
            let marked = marks.contains_key(&id);
            if marked && self.first.is_none() {
                self.first = Some(id);
            }
            let (mut reaches, mut leaves) = self.note_all(builder, marks, &kind.operands());
            for statement in kind.statements() {
                let (reaches_here, leaves_here) = self.note_statement(builder, marks, *statement);
                (reaches, leaves) = (reaches || reaches_here, leaves || leaves_here);
            }
            reaches |= marked;
            leaves = match kind {
                Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } => false,
                Expression::Break(_) | Expression::Continue => true,
                _ => leaves,
            };
            if reaches {
                self.reaching.insert(id);
            }
            if leaves {
                self.leaving.insert(id);
            }
            (reaches, leaves)
        })
    }

    // ---- what the inputs depend on ------------------------------------------------------------

    /// Traces the statement `id`, reached `in_loop` when a loop the walk follows holds it.
    fn trace_statement(&mut self, builder: &IrBuilder, marks: &BTreeMap<LoweredExpr, SiteCall>, id: LoweredStmt, in_loop: bool) {
        let Some(statement) = builder.statement_kind(id) else { return };
        if let Some(written) = Self::written_by(statement) {
            let read = self.reads_of_all(builder, &statement.operands());
            self.sources.entry(written).or_default().extend(read);
        }
        for operand in statement.operands() {
            self.trace(builder, marks, operand, in_loop);
        }
    }

    /// Traces the expression `id`: the inputs under it, the conditions they are reached through, and the source of each write.
    fn trace(&mut self, builder: &IrBuilder, marks: &BTreeMap<LoweredExpr, SiteCall>, id: LoweredExpr, in_loop: bool) {
        Stack::deep(|| {
            let Some(kind) = builder.expression_kind(id) else { return };
            if !self.reaches_site(id) && !(in_loop && self.leaves(id)) {
                return self.trace_plain(builder, id);
            }
            if marks.contains_key(&id) {
                // an input moves whole, with what it binds: every local it reads is needed
                let read = Self::expressions_in(builder, id).into_iter().filter_map(|at| Self::local_read(builder, at));
                self.needed.extend(read);
            }
            match kind {
                Expression::If { condition, .. } => {
                    let read = self.reads_of_all(builder, &[*condition]);
                    self.needed.extend(read);
                }
                Expression::Binary { operator: BinaryOp::And | BinaryOp::Or, left, right } if self.reaches_site(*right) => {
                    let read = self.reads_of_all(builder, &[*left]);
                    self.needed.extend(read);
                }
                _ => {}
            }
            let in_loop = in_loop || matches!(kind, Expression::Loop { .. });
            for statement in kind.statements() {
                self.trace_statement(builder, marks, *statement, in_loop);
            }
            for operand in kind.operands() {
                self.trace(builder, marks, operand, in_loop);
            }
        })
    }

    /// Traces `id`, which holds no site: it is copied whole where a local it writes is needed, so each depends on all it reads.
    fn trace_plain(&mut self, builder: &IrBuilder, id: LoweredExpr) {
        let written = Self::writes_in(builder, id);
        if !written.is_empty() {
            let read = self.reads_of_all(builder, &[id]);
            for local in written {
                self.sources.entry(local).or_default().extend(read.iter().copied());
            }
        }
        for statement in Self::expressions_in(builder, id).into_iter().filter_map(|at| builder.expression_kind(at)).flat_map(Expression::statements) {
            let Some(statement) = builder.statement_kind(*statement) else { continue };
            if let Some(local) = Self::written_by(statement) {
                let read = self.reads_of_all(builder, &statement.operands());
                self.sources.entry(local).or_default().extend(read);
            }
        }
    }

    /// The locals a copy of `ids` reads whatever is needed: what a `let` or an assignment under them reads is a source of the
    /// local it writes, and a statement that writes no local is not copied.
    fn reads_of_all(&self, builder: &IrBuilder, ids: &[LoweredExpr]) -> BTreeSet<u32> {
        let mut read = BTreeSet::new();
        let mut pending = ids.to_vec();
        while let Some(at) = pending.pop() {
            let Some(kind) = builder.expression_kind(at) else { continue };
            read.extend(Self::local_read(builder, at));
            pending.extend(kind.operands());
            pending.extend(kind.statements().iter().filter_map(|statement| match builder.statement_kind(*statement) {
                Some(Statement::Expression(expression)) => Some(*expression),
                _ => None,
            }));
        }
        read
    }

    /// The local the expression `id` is a read of.
    fn local_read(builder: &IrBuilder, id: LoweredExpr) -> Option<u32> {
        match builder.expression_kind(id) {
            Some(Expression::Local(local)) => Some(*local),
            _ => None,
        }
    }

    /// The local `statement` binds or assigns.
    fn written_by(statement: &Statement) -> Option<u32> {
        match statement {
            Statement::Let { local, .. } => Some(*local),
            Statement::Assign { place, .. } => Some(place.local),
            _ => None,
        }
    }

    /// Adds to the needed locals the sources of each, to the end.
    fn close(&mut self) {
        let mut pending: Vec<u32> = self.needed.iter().copied().collect();
        while let Some(local) = pending.pop() {
            for source in self.sources.remove(&local).unwrap_or_default() {
                if self.needed.insert(source) {
                    pending.push(source);
                }
            }
        }
    }
}
