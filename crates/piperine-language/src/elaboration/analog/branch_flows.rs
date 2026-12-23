//! The flow of a branch the module gives no potential contribution (§11 rule 1, §14.2.3): a local of the `analog` block
//! that every flow contribution to the branch adds to where it stands, in a loop, in a `match` arm or holding a site. A
//! read of the flow reads the local, and the statements that add to it run ahead of the statements that read it
//! (`flow_order.rs`), so the read sees the sum of every contribution wherever it stands. A reaction or a guard, which runs on a
//! solution, reads the flow of any branch from the unknown of the branch (`solved_flow`).

use super::AnalogLowering;
use super::loop_passes::LoopPass;
use super::state::FlowSum;
use piperine_ir::{Addend, BinaryOp, BranchKind, Expression, ExpressionId as LoweredExpr, IrOrigin, Local, Place, Statement, StatementId as LoweredStmt, Terminal, UnaryOp, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementKind, DeclarationId, DeclarationKind, ProbeRole};

impl AnalogLowering<'_, '_, '_> {
    /// The flow of the branch between `plus` and `minus` as a read of its local, negated when the read names the branch
    /// the other way round than the sum does; `None` after a diagnostic: the
    /// module reads the flow where the `analog` block holds no local for it.
    pub(super) fn flow_sum(&mut self, scope: &mut ElaboratorScope, plus: Terminal, minus: Terminal, span: Span, origin: &IrOrigin) -> Option<LoweredExpr> {
        let Some(at) = scope.analog.flow_sums.iter().position(|sum| Self::same_branch((sum.plus, sum.minus), (plus, minus))) else {
            let message = "the flow of a branch without a potential contribution is read where the analog block holds no sum of it".to_string();
            self.report(scope.values.file, Diagnostic::new("E0353", message, span, "no unknown holds the flow here"));
            return None;
        };
        let local = scope.analog.flow_sums[at].local;
        let value = self.emit(Expression::Local(local), ValueType::F64, origin.clone());
        if scope.analog.flow_sums[at].plus == plus {
            return Some(value);
        }
        Some(self.emit(Expression::Unary { operator: UnaryOp::Neg, expression: value }, ValueType::F64, origin.clone()))
    }

    /// The flow between `plus` and `minus` in a reaction or a guard (§14.1.5): the unknown of the branch in the solution of the
    /// instant. A branch of flow contributions alone has none, so a read here makes it a branch that keeps one, with the equation of a
    /// switch branch in a solve where it is a flow branch: the unknown is the sum (§11 rule 16). A branch no contribution reaches has
    /// no flow (§11 rule 4).
    pub(super) fn solved_flow(&mut self, plus: Terminal, minus: Terminal, origin: IrOrigin) -> LoweredExpr {
        let branches = self.state.digital.structure.solved_branches.as_deref_mut().unwrap_or_default();
        let Some((index, branch)) = branches.iter_mut().enumerate().find(|(_, branch)| Self::same_branch((branch.plus, branch.minus), (plus, minus))) else {
            return self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), ValueType::F64, origin);
        };
        if branch.kind == BranchKind::Flow {
            branch.kind = BranchKind::Switch;
        }
        let reversed = branch.plus != plus;
        let flow = self.emit(Expression::Flow { branch: index as u32 }, ValueType::F64, origin.clone());
        if reversed { self.emit(Expression::Unary { operator: UnaryOp::Neg, expression: flow }, ValueType::F64, origin) } else { flow }
    }

    /// Whether the two pairs of terminals are one branch, named either way round.
    fn same_branch(left: (Terminal, Terminal), right: (Terminal, Terminal)) -> bool {
        left == right || left == (right.1, right.0)
    }

    /// The locals that sum the flows `module` reads of branches it gives no potential contribution, each as the `let` that
    /// starts it at 0.0; they stand first in the `analog` code, before any contribution.
    pub(super) fn open_flow_sums(&mut self, scope: &mut ElaboratorScope, module: DeclarationId) -> Vec<LoweredStmt> {
        let mut statements = Vec::new();
        for (plus, minus) in self.flow_read_branches(scope, module) {
            if scope.analog.flow_sums.iter().any(|sum| Self::same_branch((sum.plus, sum.minus), (plus, minus))) || self.written_potential(scope, plus, minus).is_some() {
                continue;
            }
            let local = scope.values.locals.len() as u32;
            scope.values.locals.push(Local { name: format!("flow${local}"), value_type: ValueType::F64, mutable: true });
            scope.analog.flow_sums.push(FlowSum { plus, minus, local });
            let origin = self.state.locator.origin(scope.values.file, self.state.design.declaration_data(module).span);
            let zero = self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), ValueType::F64, origin);
            statements.push(self.statement(Statement::Let { local, initial_value: zero }));
        }
        statements
    }

    /// The branch a `ddx` reads the flow of the sum `sum` as, a number past every branch of the body: the sum is a quantity of the
    /// solve to a derivative (§14.2.3), 1 against itself and constant against any other probe, though no unknown holds it.
    fn leaf_branch(sum: usize) -> u32 {
        u32::MAX - sum as u32
    }

    /// The leaf a `ddx` against the flow between `plus` and `minus` names, a branch with no potential contribution, and whether the
    /// probe names it the other way round than its sum. A flow nothing sums is a leaf no value reads.
    pub(super) fn leaf_flow(scope: &ElaboratorScope, plus: Terminal, minus: Terminal) -> (u32, bool) {
        match scope.analog.flow_sums.iter().position(|sum| Self::same_branch((sum.plus, sum.minus), (plus, minus))) {
            Some(sum) => (Self::leaf_branch(sum), scope.analog.flow_sums[sum].plus != plus),
            None => (Self::leaf_branch(scope.analog.flow_sums.len()), false),
        }
    }

    /// Makes every read of a flow sum among `expressions` the leaf a `ddx` reads it as (`leaf_branch`), before the pass that
    /// differentiates (`partial.rs`). `read_leaves_as_flow_sums` gives what is left of them the sum again.
    pub(super) fn read_flow_sums_as_leaves(&mut self, scope: &ElaboratorScope, expressions: &[LoweredExpr]) {
        for at in expressions {
            let Some(Expression::Local(local)) = self.state.builder.expression_kind(*at) else { continue };
            if let Some(sum) = scope.analog.flow_sums.iter().position(|sum| sum.local == *local) {
                self.state.builder.replace_expression(*at, Expression::Flow { branch: Self::leaf_branch(sum) });
            }
        }
    }

    /// Makes every leaf of `read_flow_sums_as_leaves` among `expressions`, those the pass that differentiates wrote included, a
    /// read of its sum.
    pub(super) fn read_leaves_as_flow_sums(&mut self, scope: &ElaboratorScope, expressions: &[LoweredExpr]) {
        for at in expressions {
            let Some(Expression::Flow { branch }) = self.state.builder.expression_kind(*at) else { continue };
            if let Some(sum) = (0..scope.analog.flow_sums.len()).find(|sum| Self::leaf_branch(*sum) == *branch) {
                self.state.builder.replace_expression(*at, Expression::Local(scope.analog.flow_sums[sum].local));
            }
        }
    }

    /// The branches whose flow an expression of `module` reads: a call of a flow quantity that is no left side of a
    /// contribution.
    fn flow_read_branches(&mut self, scope: &ElaboratorScope, module: DeclarationId) -> Vec<(Terminal, Terminal)> {
        let mut written = std::collections::BTreeSet::new();
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return Vec::new() };
        for block in data.behaviors.clone() {
            let DeclarationKind::Behavior(behavior) = &self.state.design.declaration_data(block).kind.clone() else { continue };
            for statement in crate::pom::BodyWalk::new(self.state.design).nested_statements(&behavior.body) {
                if let BodyStatementKind::Contribution { left, .. } = self.state.design.statement_node(statement).kind {
                    written.insert(left);
                }
            }
        }
        let mut found = Vec::new();
        for expression in self.module_expressions(module) {
            let BodyExpressionKind::Call { callee, .. } = self.state.design.expression_node(expression).kind.clone() else { continue };
            if !written.contains(&expression) && self.quantity_role(callee) == Some(ProbeRole::Flow) {
                found.extend(self.branches_named(scope, expression));
            }
        }
        found
    }

    /// The branches the probe `probe` names: one, or, where an argument reads a variable of a loop around the probe that `scope` does
    /// not stand in, one for each iteration (§11 rule 12). A node an iteration names and does not have is left to the lowering of the
    /// probe there, which reports it unless the code of that iteration is dropped.
    pub(super) fn branches_named(&mut self, scope: &ElaboratorScope, probe: BodyExpressionId) -> Vec<(Terminal, Terminal)> {
        let arguments = self.call_arguments(probe);
        let mut inside = Vec::new();
        for argument in &arguments {
            crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(*argument, &mut inside);
        }
        let named: Vec<DeclarationId> = inside.into_iter().filter_map(|expression| self.declaration_of_path(expression)).collect();
        let over_a_loop = self.ranges_around(probe).iter().any(|around| around.variable.is_some_and(|variable| named.contains(&variable)));
        let outer = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        let passes = if over_a_loop { self.passes_around(probe, &LoopPass::default(), &outer) } else { None };
        let Some(passes) = passes else { return self.branch_named(scope, &arguments).into_iter().collect() };
        let mut within = ElaboratorScope::sub_scope(scope);
        let reported = self.state.diagnostics.len();
        let mut found = Vec::new();
        for pass in passes {
            within.values.unrolled = pass.over(&scope.values.unrolled);
            found.extend(self.branch_named(&within, &arguments));
        }
        self.state.diagnostics.truncate(reported);
        found
    }

    /// The branch between the nodes the arguments `arguments` of a probe name in `scope`; `None` after a diagnostic.
    fn branch_named(&mut self, scope: &ElaboratorScope, arguments: &[BodyExpressionId]) -> Option<(Terminal, Terminal)> {
        let terminals: Option<Vec<Terminal>> = arguments.iter().map(|argument| self.lower_terminal(scope, *argument)).collect();
        match terminals?[..] {
            [plus] => Some((plus, Terminal::Ground)),
            [plus, minus] => Some((plus, minus)),
            _ => None,
        }
    }

    /// The statement that adds the `addends` of a flow contribution to the branch `(plus, minus)` to the local of its
    /// sum, appended to `out`.
    pub(super) fn accumulate_flow(&mut self, scope: &ElaboratorScope, out: &mut Vec<LoweredStmt>, branch: u32, addends: &[Addend], span: Span) {
        let Some(made) = scope.analog.branches.get(branch as usize).map(|b| (b.plus, b.minus)) else { return };
        let ends = made;
        let Some(sum) = scope.analog.flow_sums.iter().find(|sum| Self::same_branch((sum.plus, sum.minus), ends)).copied() else { return };
        let origin = self.state.locator.origin(scope.values.file, span);
        let mut total: Option<LoweredExpr> = None;
        let flipped = sum.plus != made.0;
        for addend in addends {
            let value = if addend.negated != flipped { self.emit(Expression::Unary { operator: UnaryOp::Neg, expression: addend.value }, ValueType::F64, origin.clone()) } else { addend.value };
            total = Some(match total {
                Some(so_far) => self.emit(Expression::Binary { operator: BinaryOp::Add, left: so_far, right: value }, ValueType::F64, origin.clone()),
                None => value,
            });
        }
        let Some(value) = total else { return };
        out.push(self.statement(Statement::Assign { place: Place { local: sum.local, path: Vec::new() }, operator: Some(BinaryOp::Add), value }));
    }

    /// Whether the flow of the branch `(plus, minus)` has a local that sums it.
    pub(super) fn sums_flow(&self, scope: &ElaboratorScope, ends: (Terminal, Terminal)) -> bool {
        scope.analog.flow_sums.iter().any(|sum| Self::same_branch((sum.plus, sum.minus), ends))
    }
}
