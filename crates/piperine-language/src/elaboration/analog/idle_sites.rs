//! The histories an analysis reads nowhere (§14 rule 9, §15.2 rule 1).
//!
//! A `ddt` that is no whole addend, a `delay` and a `convolve` are sites of the body: the solver holds their history at every
//! accepted solution, whatever arm reads them, and the truncation error of a `ddt` limits the step. Under a condition that is
//! constant during an analysis (`AnalysisConstants`: it reads params, the kind of the analysis and what else §14.4.1 fixes), an
//! arm that is off is off for the whole of it: no code of that analysis reads the site, so what it holds would cost work and
//! shorten steps for no result. Where every read of a site stands under such conditions its input is 0 in an analysis that none of
//! them admits, a history a solver keeps in two points. A condition of any other kind (a probe, a carrier, the time) may change
//! while the analysis runs, and a past is that of its carrier: it leaves the site alone. So does one whose computation can fault,
//! since the input is computed where the source may not reach the condition.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, FaultFree, HistoryOperator, HistorySiteId, IrBuilder, IrOrigin, IrReal, StatementId as LoweredStmt, UnaryOp, ValueType};

use super::AnalogLowering;
use super::analysis_constants::AnalysisConstants;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::stack::Stack;

/// A condition that is constant during an analysis, and the arm of it code stands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct AnalysisGuard {
    /// The condition, no read of a local.
    condition: LoweredExpr,
    /// Whether the code runs where the condition holds, or where it does not.
    holds: bool,
}

/// The walk that finds under which guards the code of a body reads each site that has an input.
struct SiteWalk<'a> {
    /// The builder that holds the code.
    builder: &'a IrBuilder,
    /// What is constant during an analysis.
    constants: AnalysisConstants<'a>,
    /// What is known to raise no fault.
    free: FaultFree,
    /// The guards around the point the walk stands at.
    guards: Vec<AnalysisGuard>,
    /// What [`Self::guard`] answered for each condition asked about.
    judged: BTreeMap<LoweredExpr, Option<AnalysisGuard>>,
    /// The guards around each read of each site.
    reads: BTreeMap<(HistoryOperator, u32), BTreeSet<Vec<AnalysisGuard>>>,
}

impl SiteWalk<'_> {
    /// The reads in the statement `id`.
    fn statement(&mut self, id: LoweredStmt) {
        for operand in self.builder.statement_kind(id).map(piperine_ir::Statement::operands).unwrap_or_default() {
            self.expression(operand);
        }
    }

    /// The reads in the expression `id`.
    fn expression(&mut self, id: LoweredExpr) {
        Stack::deep(|| {
            let Some(kind) = self.builder.expression_kind(id) else { return };
            match kind {
                // a `last_accepted` keeps one point: it has no history to rest
                Expression::History(HistorySiteId { operator: operator @ (HistoryOperator::Derivative | HistoryOperator::Delay | HistoryOperator::Convolution), index: site }) => {
                    self.reads.entry((*operator, *site)).or_default().insert(self.guards.clone());
                }
                Expression::If { condition, then, otherwise } => {
                    self.expression(*condition);
                    let guard = self.guard(*condition);
                    self.under(guard, *then);
                    self.under(guard.map(|guard| AnalysisGuard { holds: false, ..guard }), *otherwise);
                }
                _ => {
                    for operand in kind.operands() {
                        self.expression(operand);
                    }
                    for statement in kind.statements() {
                        self.statement(*statement);
                    }
                }
            }
        });
    }

    /// The guard code stands under where `condition` holds; `None` when its value may change during an analysis, or can fault.
    fn guard(&mut self, condition: LoweredExpr) -> Option<AnalysisGuard> {
        let condition = self.constants.bound(condition);
        if let Some(judged) = self.judged.get(&condition) {
            return *judged;
        }
        let constant = self.constants.expressions(condition);
        let judged = constant
            .filter(|read| !read.iter().any(|value| self.builder.expression_can_fault(&mut self.free, *value)))
            .map(|_| AnalysisGuard { condition, holds: true });
        self.judged.insert(condition, judged);
        judged
    }

    /// The reads in the expression `id`, an arm taken where `guard` holds.
    fn under(&mut self, guard: Option<AnalysisGuard>, id: LoweredExpr) {
        let depth = self.guards.len();
        self.guards.extend(guard);
        self.expression(id);
        self.guards.truncate(depth);
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// Gives the input of each site the code `statements` of the body reads the value 0 in the analyses that read the site
    /// nowhere. A site code outside the `analog` blocks reads (`CarrierHistories::sites_read_outside`) keeps its input.
    pub(in crate::elaboration) fn rest_idle_sites(&mut self, scope: &ElaboratorScope, statements: &[LoweredStmt]) {
        if self.state.digital.structure.history_sites.is_empty() {
            return;
        }
        let constants = AnalysisConstants::new(&self.state.builder, &self.state.functions.variants, &scope.values);
        let mut walk = SiteWalk { builder: &self.state.builder, constants, free: FaultFree::default(), guards: Vec::new(), judged: BTreeMap::new(), reads: BTreeMap::new() };
        for statement in statements {
            walk.statement(*statement);
        }
        let read_outside = &self.state.digital.structure.histories.sites_read_outside;
        let guarded: Vec<((HistoryOperator, u32), BTreeSet<Vec<AnalysisGuard>>)> = walk.reads.into_iter().filter(|(site, reads)| !read_outside.contains(site) && !reads.iter().any(Vec::is_empty)).collect();
        for ((operator, site), reads) in guarded {
            let Some((input, origin)) = self.state.digital.structure.history_sites.get(operator.site(site)).map(|site| (site.input, site.origin.clone())) else { continue };
            let arms: Vec<LoweredExpr> = reads.iter().filter_map(|guards| self.all_of(scope, guards, &origin)).collect();
            let Some(condition) = arms.into_iter().reduce(|left, right| self.guard(Expression::Binary { operator: BinaryOp::Or, left, right }, &origin)) else { continue };
            let otherwise = self.emit(Expression::Real(IrReal::new(0.0)), ValueType::F64, origin.clone());
            let resting = self.emit(Expression::If { condition, then: input, otherwise }, ValueType::F64, origin);
            if let Some(site) = self.state.digital.structure.history_sites.get_mut(operator.site(site)) {
                site.input = resting;
            }
        }
    }

    /// The condition that every guard of `guards` holds.
    fn all_of(&mut self, scope: &ElaboratorScope, guards: &[AnalysisGuard], origin: &IrOrigin) -> Option<LoweredExpr> {
        let held: Vec<LoweredExpr> = guards.iter().map(|guard| self.guard_value(scope, *guard, origin)).collect();
        held.into_iter().reduce(|left, right| self.guard(Expression::Binary { operator: BinaryOp::And, left, right }, origin))
    }

    /// Whether the code under `guard` runs, computed again.
    fn guard_value(&mut self, scope: &ElaboratorScope, guard: AnalysisGuard, origin: &IrOrigin) -> LoweredExpr {
        let condition = self.constant_again(scope, guard.condition);
        if guard.holds { condition } else { self.guard(Expression::Unary { operator: UnaryOp::Not, expression: condition }, origin) }
    }

    /// The value of `id`, constant during an analysis, computed again with no local of the block: each is what it was bound to.
    fn constant_again(&mut self, scope: &ElaboratorScope, id: LoweredExpr) -> LoweredExpr {
        Stack::deep(|| {
            let id = AnalysisConstants::new(&self.state.builder, &self.state.functions.variants, &scope.values).bound(id);
            let Some(form) = self.state.builder.expression_kind(id).cloned() else { return id };
            let operands: Vec<LoweredExpr> = form.operands().into_iter().map(|operand| self.constant_again(scope, operand)).collect();
            let (value_type, origin) = (self.type_of(id), self.state.values.expression_origins[id.index()].clone());
            self.emit(form.with_operands(&operands).unwrap_or(form), value_type, origin)
        })
    }

    /// The condition `kind` in the builder.
    fn guard(&mut self, kind: Expression, origin: &IrOrigin) -> LoweredExpr {
        self.emit(kind, ValueType::Bool, origin.clone())
    }
}
