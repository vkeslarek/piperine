//! The rates an analysis reads nowhere (§14 rule 9, §15.2 rule 1).
//!
//! A `ddt` that is no whole addend is a site of the body: the solver holds its state at every accepted solution and its truncation error
//! limits the step, whatever arm reads the rate. Under a condition that is constant during an analysis (`analysis(kind)`, §14.4.1), an arm
//! that is off is off for the whole of it: no code of that analysis reads the rate, so the error of a state nothing reads would
//! shorten its steps for no result. Where every read of a site stands under such conditions its state is 0 in an analysis that none of
//! them admits. A condition of any other kind (a probe, a carrier, a param, the time) may change while the analysis runs, and a past is
//! that of its carrier: it leaves the state alone.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrBuilder, IrOrigin, IrReal, StatementId as LoweredStmt, UnaryOp, ValueAnalysisKind, ValueEnvironment, ValueType};

use super::AnalogLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::stack::Stack;

/// A condition that is constant during an analysis.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum AnalysisGuard {
    /// The analysis is of this kind.
    Kind(ValueAnalysisKind),
    /// The condition does not hold.
    Not(Box<AnalysisGuard>),
    /// Both hold.
    Both(Box<AnalysisGuard>, Box<AnalysisGuard>),
    /// One of them holds.
    Either(Box<AnalysisGuard>, Box<AnalysisGuard>),
}

impl AnalysisGuard {
    /// The guard the condition `condition` is, read through the `let`s of `initializers`; `None` when it reads anything but the kind of
    /// the analysis.
    fn of(builder: &IrBuilder, initializers: &BTreeMap<u32, LoweredExpr>, condition: LoweredExpr) -> Option<AnalysisGuard> {
        let guard = |of: LoweredExpr| Self::of(builder, initializers, of).map(Box::new);
        match builder.expression_kind(condition)? {
            Expression::Environment(ValueEnvironment::Analysis(kind)) => Some(AnalysisGuard::Kind(*kind)),
            Expression::Unary { operator: UnaryOp::Not, expression } => Some(AnalysisGuard::Not(guard(*expression)?)),
            Expression::Binary { operator: BinaryOp::And, left, right } => Some(AnalysisGuard::Both(guard(*left)?, guard(*right)?)),
            Expression::Binary { operator: BinaryOp::Or, left, right } => Some(AnalysisGuard::Either(guard(*left)?, guard(*right)?)),
            Expression::Local(local) => Self::of(builder, initializers, *initializers.get(local)?),
            _ => None,
        }
    }
}

/// The walk that finds under which guards the code of a body reads each rate.
struct RateWalk<'a> {
    /// The builder that holds the code.
    builder: &'a IrBuilder,
    /// The value of each local a `let` binds and nothing assigns.
    initializers: &'a BTreeMap<u32, LoweredExpr>,
    /// The guards around the point the walk stands at.
    guards: Vec<AnalysisGuard>,
    /// The guards around each read of each site.
    reads: BTreeMap<u32, BTreeSet<Vec<AnalysisGuard>>>,
}

impl RateWalk<'_> {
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
                Expression::Derivative(site) => {
                    self.reads.entry(*site).or_default().insert(self.guards.clone());
                }
                Expression::If { condition, then, otherwise } => {
                    self.expression(*condition);
                    let guard = AnalysisGuard::of(self.builder, self.initializers, *condition);
                    self.under(guard.clone(), *then);
                    self.under(guard.map(|guard| AnalysisGuard::Not(Box::new(guard))), *otherwise);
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

    /// The reads in the expression `id`, an arm taken where `guard` holds.
    fn under(&mut self, guard: Option<AnalysisGuard>, id: LoweredExpr) {
        let depth = self.guards.len();
        self.guards.extend(guard);
        self.expression(id);
        self.guards.truncate(depth);
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// Gives the state of each derivative site the code `statements` of the body reads the value 0 in the analyses that read its rate
    /// nowhere. A site code outside the `analog` blocks reads (`CarrierHistories::rates_read_outside`) keeps its state.
    pub(in crate::elaboration) fn rest_idle_rates(&mut self, scope: &ElaboratorScope, statements: &[LoweredStmt]) {
        if self.state.digital.structure.derivatives.is_empty() {
            return;
        }
        let mutable = |local: &u32| scope.values.locals.get(*local as usize).is_none_or(|held| held.mutable);
        let initializers = scope.values.local_initializers.iter().filter(|(local, _)| !mutable(local)).map(|(local, value)| (*local, *value)).collect();
        let mut walk = RateWalk { builder: &self.state.builder, initializers: &initializers, guards: Vec::new(), reads: BTreeMap::new() };
        for statement in statements {
            walk.statement(*statement);
        }
        let read_outside = &self.state.digital.structure.histories.rates_read_outside;
        let guarded: Vec<(u32, BTreeSet<Vec<AnalysisGuard>>)> = walk.reads.into_iter().filter(|(site, reads)| !read_outside.contains(site) && !reads.iter().any(Vec::is_empty)).collect();
        for (site, reads) in guarded {
            let Some((state, origin)) = self.state.digital.structure.derivatives.get(site as usize).map(|site| (site.state, site.origin.clone())) else { continue };
            let arms: Vec<LoweredExpr> = reads.iter().filter_map(|guards| self.all_of(guards, &origin)).collect();
            let Some(condition) = arms.into_iter().reduce(|left, right| self.guard(Expression::Binary { operator: BinaryOp::Or, left, right }, &origin)) else { continue };
            let otherwise = self.emit(Expression::Real(IrReal::new(0.0)), ValueType::F64, origin.clone());
            let resting = self.emit(Expression::If { condition, then: state, otherwise }, ValueType::F64, origin);
            if let Some(site) = self.state.digital.structure.derivatives.get_mut(site as usize) {
                site.state = resting;
            }
        }
    }

    /// The condition that every guard of `guards` holds.
    fn all_of(&mut self, guards: &[AnalysisGuard], origin: &IrOrigin) -> Option<LoweredExpr> {
        let held: Vec<LoweredExpr> = guards.iter().map(|guard| self.guard_value(guard, origin)).collect();
        held.into_iter().reduce(|left, right| self.guard(Expression::Binary { operator: BinaryOp::And, left, right }, origin))
    }

    /// The value of `guard`.
    fn guard_value(&mut self, guard: &AnalysisGuard, origin: &IrOrigin) -> LoweredExpr {
        let kind = match guard {
            AnalysisGuard::Kind(kind) => Expression::Environment(ValueEnvironment::Analysis(*kind)),
            AnalysisGuard::Not(inner) => Expression::Unary { operator: UnaryOp::Not, expression: self.guard_value(inner, origin) },
            AnalysisGuard::Both(left, right) => Expression::Binary { operator: BinaryOp::And, left: self.guard_value(left, origin), right: self.guard_value(right, origin) },
            AnalysisGuard::Either(left, right) => Expression::Binary { operator: BinaryOp::Or, left: self.guard_value(left, origin), right: self.guard_value(right, origin) },
        };
        self.guard(kind, origin)
    }

    /// The condition `kind` in the builder.
    fn guard(&mut self, kind: Expression, origin: &IrOrigin) -> LoweredExpr {
        self.emit(kind, ValueType::Bool, origin.clone())
    }
}
