//! Which contributions a branch receives and under which conditions, and the kind that decides
//! (Part IV §11 rules 2 and 3).
//!
//! A contribution stays where it was written: inside the arms of an `if` (a `match` lowers to a
//! chain of them) and in nested blocks. Its *selector* is the conjunction of the conditions of
//! the arms that enclose it. `AnalogScope::conditions` is the stack of those conditions while the
//! `analog` block is lowered and every `lower_contribution` records its stack in a
//! `ContributionRecord`; once the whole block is lowered `decide_branch_kinds` reads the records
//! and fixes each branch's kind:
//!
//! | Contributions to the branch | Kind |
//! | --- | --- |
//! | flow only | `Flow` |
//! | potential only, one of them under no condition | `Potential` |
//! | a potential and a flow contribution, both under no condition | `E0415` |
//! | any other mix, or potential only and all of it under a condition | `Switch` |
//!
//! `check_selector_rule` then applies §11 rule 3 to the lowered conditions: a branch that has a
//! potential contribution anywhere in the module has a kind that is constant during a solve, so no
//! condition enclosing a contribution to it, potential or flow, may read a probe (`E0414`).

use super::AnalogLowering;
use crate::elaboration::value::state::OuterCall;
use std::collections::HashSet;

use piperine_ir::{BranchKind, Condition, Expression, ExpressionId as LoweredExpr, QuantityRole, Terminal};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BodyArm, DeclarationKind, BodyExpressionId, FileId, PatternId};

/// One contribution as lowered: its branch, its quantity, the conditions of the arms that enclose
/// it (outermost first, empty when it is unconditional) and where it was written.
#[derive(Clone)]
pub(in crate::elaboration) struct ContributionRecord {
    pub(in crate::elaboration) branch: u32,
    pub(in crate::elaboration) quantity: QuantityRole,
    pub(in crate::elaboration) conditions: Vec<Condition>,
    pub(in crate::elaboration) file: FileId,
    pub(in crate::elaboration) span: Span,
    /// The user's call, when the contribution is written in a module or function it reaches in another file.
    pub(in crate::elaboration) called_from: Option<OuterCall>,
}

/// What the value of a condition depends on, read off its lowered expression.
#[derive(Default)]
pub(super) struct SelectorReads {
    /// The first probe, branch flow, derivative or `limit` value it reads, as the diagnostic
    /// names it: what no selector of a potential-capable branch may read.
    pub(in crate::elaboration) probe: Option<String>,
}

/// What selects an arm of a `match`: its pattern and its guard.
#[derive(Clone, Copy)]
pub(in crate::elaboration) struct ArmSelector {
    /// The pattern of the arm.
    pub(in crate::elaboration) pattern: PatternId,
    /// The guard of the arm, which reads the names the pattern binds.
    pub(in crate::elaboration) guard: Option<BodyExpressionId>,
}

impl ArmSelector {
    /// The selector of `arm` as written.
    pub(in crate::elaboration) fn of(arm: &BodyArm) -> ArmSelector {
        ArmSelector { pattern: arm.pattern, guard: arm.guard }
    }
}

impl ContributionRecord {
    /// Whether no condition encloses the contribution: it is enabled in every solve.
    fn unselected(&self) -> bool {
        self.conditions.is_empty()
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// Enters the arm of an `if` (or one arm of a `match`) whose condition is `condition`,
    /// taken when it `holds` or when it does not; `true` when a condition was pushed (a test
    /// that matches everything, or that failed to lower, has none). Pair every call with
    /// `leave_arm`.
    pub(in crate::elaboration) fn enter_arm(scope: &mut ElaboratorScope, condition: Option<LoweredExpr>, holds: bool) -> bool {
        match condition {
            Some(expr) => {
                scope.analog.conditions.push(Condition { expression: expr, holds });
                true
            }
            None => false,
        }
    }

    /// Leaves the arm `enter_arm` entered, when it pushed a condition.
    pub(in crate::elaboration) fn leave_arm(scope: &mut ElaboratorScope, entered: bool) {
        if entered {
            scope.analog.conditions.pop();
        }
    }

    /// Fixes the kind of every branch of the body from the contributions it received (the table
    /// of this file): `E0415` for a potential and a flow contribution that nothing separates. A
    /// branch no contribution reached (a flow read numbered it) keeps the kind it was given.
    pub(in crate::elaboration) fn decide_branch_kinds(&mut self, scope: &mut ElaboratorScope) {
        for branch in 0..scope.analog.branches.count() {
            let own: Vec<ContributionRecord> = scope.analog.contributions.iter().filter(|r| r.branch == branch).cloned().collect();
            let of = |quantity: QuantityRole| own.iter().filter(move |r| r.quantity == quantity);
            let (potential, flow) = (of(QuantityRole::Potential).next().is_some(), of(QuantityRole::Flow).next().is_some());
            let kind = match (potential, flow) {
                (false, false) => continue,
                (false, true) => BranchKind::Flow,
                (true, false) if of(QuantityRole::Potential).any(ContributionRecord::unselected) => BranchKind::Potential,
                (true, true) if of(QuantityRole::Potential).any(ContributionRecord::unselected) && of(QuantityRole::Flow).any(ContributionRecord::unselected) => {
                    self.report_unseparated(scope, branch, &own);
                    continue;
                }
                _ => BranchKind::Switch,
            };
            scope.analog.branches.set_kind(branch, kind);
        }
    }

    /// `E0415` for the branch `branch`, at the later of its two unconditional contributions of
    /// different quantities.
    fn report_unseparated(&mut self, scope: &ElaboratorScope, branch: u32, own: &[ContributionRecord]) {
        let unselected = |quantity: QuantityRole| own.iter().find(|r| r.quantity == quantity && r.unselected());
        let (Some(potential), Some(flow)) = (unselected(QuantityRole::Potential), unselected(QuantityRole::Flow)) else { return };
        let later = if potential.span.start > flow.span.start { potential } else { flow };
        let name = self.branch_name(scope, branch);
        let message = format!("the branch {name} receives a potential and a flow contribution that no condition separates");
        let before = self.state.diagnostics.len();
        self.report(later.file, Diagnostic::new("E0415", message, later.span, "a contribution of the other kind is enabled with this one"));
        self.label_call(before, later.file, later.called_from);
    }

    /// `(a, b)`: the nodes of a branch as the module names them, `gnd` for ground.
    pub(super) fn branch_name(&self, scope: &ElaboratorScope, branch: u32) -> String {
        match scope.analog.branches.get(branch) {
            Some(ends) => format!("({}, {})", self.terminal_name(ends.plus), self.terminal_name(ends.minus)),
            None => format!("b{branch}"),
        }
    }

    /// The name of the node `terminal` of the body being lowered.
    pub(super) fn terminal_name(&self, terminal: Terminal) -> String {
        let Terminal::Node(index) = terminal else { return "gnd".to_string() };
        let decl = self.state.structure.frames[0].nodes.iter().find(|(_, t)| **t == Terminal::Node(index)).map(|(d, _)| *d);
        match decl.map(|d| self.state.design.declaration_data(d)) {
            Some(data) if matches!(data.kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_)) => data.name.as_ref().map_or_else(|| format!("#{index}"), |n| n.text.clone()),
            _ => format!("#{index}"),
        }
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// `E0414` for every contribution, to a branch that has a potential contribution, whose
    /// enclosing conditions read a probe (§11 rule 3). Run after `decide_branch_kinds`; a branch
    /// of kind `Flow` has no potential contribution, so a probe may select between its flows.
    pub(in crate::elaboration) fn check_selector_rule(&mut self, scope: &ElaboratorScope) {
        for record in &scope.analog.contributions {
            if scope.analog.branches.get(record.branch).is_some_and(|branch| branch.kind == BranchKind::Flow) {
                continue;
            }
            let read = record.conditions.iter().find_map(|c| self.selector_reads(scope, c.expression).probe);
            let Some(probe) = read else { continue };
            let name = self.branch_name(scope, record.branch);
            let message = format!("a condition enclosing a contribution to the branch {name} reads {probe}: the kind of a branch with a potential contribution is constant during a solve (§11 rule 3)");
            let before = self.state.diagnostics.len();
            self.report(record.file, Diagnostic::new("E0414", message, record.span, "this contribution is selected by a probe"));
            self.label_call(before, record.file, record.called_from);
        }
    }

    /// What the lowered condition `condition` reads: a probe, a branch flow, a derivative or a
    /// `limit` value through any operator, through the initializer of a local it names, and
    /// through the arguments of a call.
    fn selector_reads(&self, scope: &ElaboratorScope, condition: LoweredExpr) -> SelectorReads {
        let mut reads = SelectorReads::default();
        let mut seen: HashSet<LoweredExpr> = HashSet::new();
        let mut open = vec![condition];
        while let Some(id) = open.pop() {
            if !seen.insert(id) {
                continue;
            }
            let Some(kind) = self.state.builder.expression_kind(id) else { continue };
            let found = match kind {
                Expression::Probe { plus, minus } => Some(format!("the probe of ({}, {})", self.terminal_name(*plus), self.terminal_name(*minus))),
                Expression::Flow { branch } => Some(format!("the flow of the branch {}", self.branch_name(scope, *branch))),
                Expression::Derivative(_) => Some("a `ddt` result".to_string()),
                Expression::Delay(_) => Some("a `delay` result".to_string()),
                Expression::Noise(_) => Some("a `noise` value".to_string()),
                Expression::Limit { .. } => Some("a `limit` value".to_string()),
                _ => None,
            };
            if found.is_some() {
                reads.probe = found;
                return reads;
            }
            open.extend(Self::operands_of(kind));
            open.extend(kind.statements().iter().filter_map(|statement| self.state.builder.statement_kind(*statement)).flat_map(piperine_ir::Statement::operands));
            if let Expression::Local(local) = kind {
                open.extend(scope.values.local_initializers.get(local).copied());
                // the flag of an exit of an unrolled loop is set under the conditions the exit stands in (`control.rs`)
                open.extend(scope.values.exit_conditions.get(local).into_iter().flatten().copied());
            }
        }
        reads
    }

    /// The operand expressions of the condition forms `selector_reads` follows.
    fn operands_of(kind: &Expression) -> Vec<LoweredExpr> {
        match kind {
            Expression::Unary { expression: expr, .. } | Expression::Cast { expression: expr, .. } | Expression::Unwrap { expression: expr, .. } => vec![*expr],
            Expression::Binary { left: lhs, right: rhs, .. } => vec![*lhs, *rhs],
            Expression::If { condition: cond, then, otherwise } => vec![*cond, *then, *otherwise],
            Expression::Call { arguments: args, .. } | Expression::Math { arguments: args, .. } => args.clone(),
            Expression::Method { receiver, arguments: args, .. } => [*receiver].into_iter().chain(args.iter().copied()).collect(),
            Expression::Block { value, .. } => value.iter().copied().collect(),
            _ => Vec::new(),
        }
    }
}
