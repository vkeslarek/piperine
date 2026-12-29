//! The flow of a branch the module gives no potential contribution (§11 rule 1, §14.2.3): a local of the `analog` block
//! that every flow contribution to the branch adds to where it stands, in a loop, in a `match` arm or holding a site. A
//! read of the flow reads the local, and the statements that add to it run ahead of the statements that read it
//! (`flow_order.rs`), so the read sees the sum of every contribution wherever it stands. A reaction or a guard, which runs on a
//! solution, reads the flow of any branch from the unknown of the branch (`solved_flow`).
//!
//! The module that contributes and the one that reads need not be one: the result of a placed module reads its flow in the block of the
//! placer, lowered first. The read opens the sum (`open_sum_ahead`), the placed module's own block adds to it, and the statements of the
//! whole body are put in order (`order_across_modules`).

use super::AnalogLowering;
use super::loop_passes::LoopPass;
use super::state::FlowSum;
use piperine_ir::{Addend, BinaryOp, BranchKind, Expression, ExpressionId as LoweredExpr, IrOrigin, Local, Place, Statement, StatementId as LoweredStmt, Terminal, UnaryOp, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BehaviorKind, BindingOrigin, BodyExpressionId, BodyExpressionKind, BodyStatementKind, DeclarationId, DeclarationKind, PomResolution, ProbeRole};

impl AnalogLowering<'_, '_, '_> {
    /// The flow of the branch between `plus` and `minus` of the instance of `owner` as a read of its local, negated when the read names the branch
    /// the other way round than the sum does; 0.0 for a branch the module contributes nothing to (§11 rule 4). `None` after a diagnostic:
    /// the module reads a flow it contributes to where the `analog` block holds no local for it.
    pub(super) fn flow_sum(&mut self, scope: &mut ElaboratorScope, owner: usize, (plus, minus): (Terminal, Terminal), span: Span, origin: &IrOrigin) -> Option<LoweredExpr> {
        let held = Self::sum_of(scope, owner, (plus, minus)).or_else(|| self.open_sum_ahead(scope, (plus, minus), origin));
        let Some(at) = held else {
            if !self.contributes_to(scope, (plus, minus)) {
                return Some(self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), ValueType::F64, origin.clone()));
            }
            self.refuse_unheld_flow(scope, span);
            return None;
        };
        let local = scope.analog.flow_sums[at].local;
        let value = self.emit(Expression::Local(local), ValueType::F64, origin.clone());
        if scope.analog.flow_sums[at].plus == plus {
            return Some(value);
        }
        Some(self.emit(Expression::Unary { operator: UnaryOp::Neg, expression: value }, ValueType::F64, origin.clone()))
    }

    /// `E0353` at `span`, the read of a flow the code being lowered has neither a sum nor an unknown of.
    pub(super) fn refuse_unheld_flow(&mut self, scope: &ElaboratorScope, span: Span) {
        let message = "the flow of a branch is read where no sum and no unknown of the code holds it".to_string();
        self.report(scope.values.file, Diagnostic::new("E0353", message, span, "no unknown holds the flow here"));
    }

    /// The flow between `plus` and `minus`, read by the module `scope` stands in, in a reaction or a guard (§14.1.5): the unknown of
    /// the branch in the solution of the
    /// instant. A branch of flow contributions alone has none, so a read here makes it a branch that keeps one, with the equation of a
    /// switch branch in a solve where it is a flow branch: the unknown is the sum (§11 rule 16). A branch no contribution reaches has
    /// no flow (§11 rule 4).
    pub(super) fn solved_flow(&mut self, scope: &mut ElaboratorScope, plus: Terminal, minus: Terminal, origin: IrOrigin) -> Option<LoweredExpr> {
        let frame = scope.values.frame;
        let found = self.state.digital.structure.solved_branches.as_mut().and_then(|branches| {
            let found = branches.between(frame, plus, minus)?;
            if branches.get(found.index).is_some_and(|branch| branch.kind == BranchKind::Flow) {
                branches.set_kind(found.index, BranchKind::Switch);
            }
            Some(found)
        });
        let Some(found) = found else {
            return Some(self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), ValueType::F64, origin));
        };
        let flow = self.read_branch_flow(scope, frame, found.index, origin.clone())?;
        Some(if found.reversed { self.emit(Expression::Unary { operator: UnaryOp::Neg, expression: flow }, ValueType::F64, origin) } else { flow })
    }

    /// The sum of the branch between `ends` of the module `scope` stands in, read in an `analog` block before that module's own code opens
    /// its sums (a module with a result, read by the one that places it): a local that starts at 0.0 at the head of the block, which the
    /// contributions of the module add to once its own block is lowered. A branch it contributes nothing to has one too, so a `ddx`
    /// against the flow finds it (§14.2.3). `None` outside every `analog` block, whose locals no other code reads, and for a branch whose
    /// contributions add to no local opened now: those lowered already, and those of a placed child, whose body is its own.
    fn open_sum_ahead(&mut self, scope: &mut ElaboratorScope, ends: (Terminal, Terminal), origin: &IrOrigin) -> Option<usize> {
        if !scope.analog.in_analog_block {
            return None;
        }
        let frame = &self.state.structure.frames[scope.values.frame];
        if (frame.analog_begun || frame.is_reached()) && self.contributes_to(scope, ends) {
            return None;
        }
        let start = self.open_sum(scope, ends, origin.clone());
        scope.analog.prelude.push(start);
        Some(scope.analog.flow_sums.len() - 1)
    }

    /// Whether the module `scope` stands in contributes to the branch between `ends`. A contribution whose branch no name gives here may be
    /// one to it.
    pub(super) fn contributes_to(&mut self, scope: &ElaboratorScope, ends: (Terminal, Terminal)) -> bool {
        let module = self.state.structure.frames[scope.values.frame].module;
        let reported = self.state.diagnostics.len();
        let mut contributes = false;
        for target in self.contribution_targets(module) {
            contributes |= self.call_arguments(target).is_empty() || self.branches_named(scope, target).into_iter().any(|named| Self::same_branch(named, ends));
        }
        // what the lowering of the contribution itself reports is not reported by the search for it
        contributes |= self.state.diagnostics.len() > reported;
        self.state.diagnostics.truncate(reported);
        contributes
    }

    /// The left side of each contribution the `analog` blocks of `module` write, in source order.
    pub(super) fn contribution_targets(&self, module: DeclarationId) -> Vec<BodyExpressionId> {
        let design = self.state.design;
        let DeclarationKind::Module(data) = &design.declaration_data(module).kind else { return Vec::new() };
        let behaviors = data.behaviors.iter().filter_map(|block| match &design.declaration_data(*block).kind {
            DeclarationKind::Behavior(behavior) if behavior.kind == BehaviorKind::Analog => Some(behavior),
            _ => None,
        });
        let statements = behaviors.flat_map(|behavior| crate::pom::BodyWalk::new(design).nested_statements(&behavior.body));
        statements
            .filter_map(|statement| match design.statement_node(statement).kind {
                BodyStatementKind::Contribution { left, .. } => Some(left),
                _ => None,
            })
            .collect()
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
            if Self::sum_of(scope, scope.values.frame, (plus, minus)).is_some() || self.written_potential(scope, plus, minus).is_some() {
                continue;
            }
            let origin = self.state.locator.origin(scope.values.file, self.state.design.declaration_data(module).span);
            statements.push(self.open_sum(scope, (plus, minus), origin));
        }
        statements
    }

    /// Opens the sum of the flow of the branch between `plus` and `minus` of the module `scope` stands in: the `let` that starts its local
    /// at 0.0, to stand ahead of every read of it.
    fn open_sum(&mut self, scope: &mut ElaboratorScope, (plus, minus): (Terminal, Terminal), origin: IrOrigin) -> LoweredStmt {
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: format!("flow${local}"), value_type: ValueType::F64, mutable: true });
        scope.analog.flow_sums.push(FlowSum { frame: scope.values.frame, plus, minus, local });
        let zero = self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), ValueType::F64, origin);
        self.statement(Statement::Let { local, initial_value: zero })
    }

    /// The leaf of a flow no value reads: no branch of the body has this number and no sum the block opens later takes it.
    const UNREAD_LEAF: u32 = u32::MAX / 2;

    /// The branch a `ddx` reads the flow of the sum `sum` as, a number past every branch of the body: the sum is a quantity of the
    /// solve to a derivative (§14.2.3), 1 against itself and constant against any other probe, though no unknown holds it.
    fn leaf_branch(sum: usize) -> u32 {
        u32::MAX - sum as u32
    }

    /// The leaf a `ddx` against the flow between `plus` and `minus` names, a branch with no potential contribution, and whether the
    /// probe names it the other way round than its sum. A flow nothing sums is a leaf no value reads ([`Self::UNREAD_LEAF`]).
    pub(super) fn leaf_flow(&mut self, scope: &mut ElaboratorScope, plus: Terminal, minus: Terminal, origin: &IrOrigin) -> (u32, bool) {
        match Self::sum_of(scope, scope.values.frame, (plus, minus)).or_else(|| self.open_sum_ahead(scope, (plus, minus), origin)) {
            Some(sum) => (Self::leaf_branch(sum), scope.analog.flow_sums[sum].plus != plus),
            None => (Self::UNREAD_LEAF, false),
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

    /// The branches whose flow the code of `module` reads: a call of a flow quantity that is no left side of a contribution, written in
    /// the module or in a function it calls. One given a parameter, of a function or of a closure, names its branch at each call alone:
    /// it may be any branch the module gives a flow.
    fn flow_read_branches(&mut self, scope: &ElaboratorScope, module: DeclarationId) -> Vec<(Terminal, Terminal)> {
        let written: std::collections::BTreeSet<BodyExpressionId> = self.contribution_targets(module).into_iter().filter(|target| self.reads_a_flow(*target)).collect();
        let own = self.module_expressions(module);
        let code = self.with_called_code(&own);
        let (own, called) = code.split_at(own.len());
        let read: Vec<BodyExpressionId> = own.iter().copied().filter(|expression| self.reads_a_flow(*expression) && !written.contains(expression)).collect();
        let (through_a_parameter, named): (Vec<_>, Vec<_>) = read.into_iter().partition(|expression| self.names_a_closure_parameter(*expression));
        let any = !through_a_parameter.is_empty() || called.iter().any(|expression| self.reads_a_flow(*expression) && !self.is_code_of_a_flow_probe(*expression));
        let probes = named.into_iter().chain(written.into_iter().filter(|_| any));
        probes.flat_map(|probe| self.branches_named(scope, probe)).collect()
    }

    /// Whether `expression` is a call of a flow quantity.
    fn reads_a_flow(&self, expression: BodyExpressionId) -> bool {
        matches!(&self.state.design.expression_node(expression).kind, BodyExpressionKind::Call { callee, .. } if self.quantity_role(*callee) == Some(ProbeRole::Flow))
    }

    /// Whether `expression` is code of a function that is a flow quantity itself (`i`): a call of it is the probe.
    fn is_code_of_a_flow_probe(&self, expression: BodyExpressionId) -> bool {
        let owner = self.state.design.expression_node(expression).owner;
        self.state.design.probe_role(PomResolution::Declaration(owner)) == Some(ProbeRole::Flow)
    }

    /// Whether the probe `probe` is given a parameter of a closure: it names no branch of the module, each call of the closure does.
    fn names_a_closure_parameter(&self, probe: BodyExpressionId) -> bool {
        let mut inside = self.call_arguments(probe).into_iter().flat_map(|argument| self.expressions_in(argument));
        inside.any(|inside| self.state.design.path_declaration(inside).is_some_and(|name| matches!(&self.state.design.declaration_data(name).kind, DeclarationKind::Binding(data) if data.origin == BindingOrigin::ClosureParam)))
    }

    /// The branches the probe `probe` names: one, or, where an argument reads a variable of a loop around the probe that `scope` does
    /// not stand in, one for each iteration (§11 rule 12). A node an iteration names and does not have is left to the lowering of the
    /// probe there, which reports it unless the code of that iteration is dropped.
    pub(super) fn branches_named(&mut self, scope: &ElaboratorScope, probe: BodyExpressionId) -> Vec<(Terminal, Terminal)> {
        let arguments = self.call_arguments(probe);
        let named: Vec<DeclarationId> = arguments.iter().flat_map(|argument| self.expressions_in(*argument)).filter_map(|inside| self.state.design.path_declaration(inside)).collect();
        let over_a_loop = self.ranges_around(probe).iter().any(|around| around.variable.is_some_and(|variable| named.contains(&variable)));
        let outer = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        let passes = if over_a_loop { self.passes_around(probe, &LoopPass::default(), &outer) } else { None };
        let Some(passes) = passes else { return self.branch_named(scope, &arguments).into_iter().collect() };
        let mut within = ElaboratorScope::sub_scope(scope);
        let reported = self.state.diagnostics.len();
        let mut found = Vec::new();
        // a loop `scope` stands in is at the iteration it holds
        for pass in passes.into_iter().filter(|pass| pass.agrees_with(&scope.values.unrolled)) {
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
        let Some(made) = scope.analog.branches.get(branch).map(|b| (b.plus, b.minus)) else { return };
        let Some(sum) = Self::sum_of(scope, scope.values.frame, made).map(|at| scope.analog.flow_sums[at]) else { return };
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

    /// The place in the table of sums of the one of the flow of the branch between `ends` of the instance of `owner`; `None` where no
    /// local sums it.
    pub(super) fn sum_of(scope: &ElaboratorScope, owner: usize, ends: (Terminal, Terminal)) -> Option<usize> {
        scope.analog.flow_sums.iter().position(|sum| sum.frame == owner && Self::same_branch((sum.plus, sum.minus), ends))
    }
}
