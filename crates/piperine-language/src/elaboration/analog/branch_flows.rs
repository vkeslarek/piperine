//! The flow of a branch the module gives no potential contribution (§11 rule 1, §14.2.3): a local of the `analog` block
//! that every flow contribution to the branch adds to where it stands, in a loop, in a `match` arm or holding a site. A
//! read of the flow reads the local, and the statements that add to it run ahead of the statements that read it
//! (`flow_order.rs`), so the read sees the sum of every contribution wherever it stands.

use super::AnalogLowering;
use super::loop_passes::LoopPass;
use super::state::{FlowRead, FlowSum, FlowTerm};
use piperine_ir::{Addend, BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, Local, Place, Statement, StatementId as LoweredStmt, Terminal, UnaryOp, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementKind, DeclarationId, DeclarationKind, ProbeRole};

/// The leaves of a derivative read as values: each flow leaf is replaced by the sum of the contributions it stands for.
struct LeafValues {
    /// The branch of each leaf and the sum that replaces its flow.
    sums: Vec<(u32, LoweredExpr)>,
    /// What each expression already visited was rewritten to.
    done: std::collections::HashMap<LoweredExpr, LoweredExpr>,
}

impl AnalogLowering<'_, '_, '_> {
    /// `derivative` with every read of the flow of a leaf branch of this scope (`flow_leaves`) replaced by the sum of the
    /// contributions to it: the derivative of the leaf against itself is 1, and a value the derivative reads is the sum
    /// (§14.2.3). `None` after a diagnostic.
    pub(super) fn with_leaf_values(&mut self, scope: &mut ElaboratorScope, derivative: LoweredExpr, span: Span, origin: &IrOrigin) -> Option<LoweredExpr> {
        let mut leaves = scope.analog.flow_leaves.clone();
        leaves.sort_unstable();
        leaves.dedup();
        let mut values = LeafValues { sums: Vec::new(), done: std::collections::HashMap::new() };
        for branch in leaves {
            let ends = scope.analog.branches.get(branch).map(|b| (b.plus, b.minus))?;
            let owner = scope.analog.branches.owner(branch)?;
            let sum = self.flow_sum(scope, owner, ends, span, origin)?;
            values.sums.push((branch, sum));
        }
        Some(self.rewrite_leaves(derivative, &mut values))
    }

    /// The value a `let` holds, read where code evaluates it on its own (a `delay` input, a `noise` density): the value was
    /// lowered so that a `ddx` can differentiate it, which reads the flow of a branch with no potential contribution as a
    /// leaf, and here the read of such a flow is the sum of the contributions to it (§11 rule 1). `None` after a diagnostic.
    pub(in crate::elaboration) fn with_held_flows_as_sums(&mut self, scope: &mut ElaboratorScope, held: LoweredExpr, span: Span, origin: &IrOrigin) -> Option<LoweredExpr> {
        let mut values = LeafValues { sums: Vec::new(), done: std::collections::HashMap::new() };
        let mut open = vec![held];
        let mut seen = std::collections::BTreeSet::new();
        while let Some(at) = open.pop() {
            if !seen.insert(at) {
                continue;
            }
            let Some(kind) = self.state.builder.expression_kind(at).cloned() else { continue };
            if let Expression::Flow { branch } = kind
                && !values.sums.iter().any(|(known, _)| *known == branch)
                && let Some(ends) = scope.analog.branches.get(branch).map(|b| (b.plus, b.minus))
                && let Some(owner) = scope.analog.branches.owner(branch)
                && self.sums_flow(scope, owner, ends)
            {
                let sum = self.flow_sum(scope, owner, ends, span, origin)?;
                values.sums.push((branch, sum));
            }
            open.extend(kind.operands());
        }
        Some(self.rewrite_leaves(held, &mut values))
    }

    /// `expression` with the flow reads of `values` replaced; an expression with no such read is itself.
    fn rewrite_leaves(&mut self, expression: LoweredExpr, values: &mut LeafValues) -> LoweredExpr {
        if let Some(done) = values.done.get(&expression) {
            return *done;
        }
        let Some(kind) = self.state.builder.expression_kind(expression).cloned() else { return expression };
        let rewritten = match &kind {
            Expression::Flow { branch } => values.sums.iter().find(|(leaf, _)| leaf == branch).map_or(expression, |(_, sum)| *sum),
            _ => self.rewrite_operands(expression, &kind, values),
        };
        values.done.insert(expression, rewritten);
        rewritten
    }

    /// `expression` rebuilt over rewritten operands, itself when none changed.
    fn rewrite_operands(&mut self, expression: LoweredExpr, kind: &Expression, values: &mut LeafValues) -> LoweredExpr {
        let operands = kind.operands();
        let rewritten: Vec<LoweredExpr> = operands.iter().map(|operand| self.rewrite_leaves(*operand, values)).collect();
        if rewritten == operands {
            return expression;
        }
        let Some(rebuilt) = kind.with_operands(&rewritten) else { return expression };
        let value_type = self.state.builder.expression_type(expression).cloned().unwrap_or(ValueType::F64);
        let Some(origin) = self.state.builder.expression_origin(expression).cloned() else { return expression };
        self.emit(rebuilt, value_type, origin)
    }

    /// The flow of the branch between `plus` and `minus` of the instance of `owner` as a read of its local, negated when the read names the branch
    /// the other way round than the sum does; `None` after a diagnostic: the
    /// module reads the flow where the `analog` block holds no local for it.
    pub(super) fn flow_sum(&mut self, scope: &mut ElaboratorScope, owner: usize, (plus, minus): (Terminal, Terminal), span: Span, origin: &IrOrigin) -> Option<LoweredExpr> {
        let Some(at) = scope.analog.flow_sums.iter().position(|sum| sum.frame == owner && Self::same_branch((sum.plus, sum.minus), (plus, minus))) else {
            let message = "the flow of a branch without a potential contribution is read where the analog block holds no sum of it".to_string();
            self.report(scope.values.file, Diagnostic::new("E0353", message, span, "no unknown holds the flow here"));
            return None;
        };
        let local = scope.analog.flow_sums[at].local;
        // where code stands alone the sum is no local: a pending, patched when every contribution is known
        let value = if scope.analog.flow_reads_pending {
            let pending = self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), ValueType::F64, origin.clone());
            self.state.analog.flow_reads.push(FlowRead { pending, frame: owner, plus: scope.analog.flow_sums[at].plus, minus: scope.analog.flow_sums[at].minus, span, file: scope.values.file });
            pending
        } else {
            self.emit(Expression::Local(local), ValueType::F64, origin.clone())
        };
        if scope.analog.flow_sums[at].plus == plus {
            return Some(value);
        }
        Some(self.emit(Expression::Unary { operator: UnaryOp::Neg, expression: value }, ValueType::F64, origin.clone()))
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
            if self.sums_flow(scope, scope.values.frame, (plus, minus)) || self.written_potential(scope, plus, minus).is_some() {
                continue;
            }
            let local = scope.values.locals.len() as u32;
            scope.values.locals.push(Local { name: format!("flow${local}"), value_type: ValueType::F64, mutable: true });
            scope.analog.flow_sums.push(FlowSum { frame: scope.values.frame, plus, minus, local });
            let origin = self.state.locator.origin(scope.values.file, self.state.design.declaration_data(module).span);
            let zero = self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), ValueType::F64, origin);
            statements.push(self.statement(Statement::Let { local, initial_value: zero }));
        }
        self.state.analog.flow_reads.clear();
        self.state.analog.flow_terms.clear();
        self.state.analog.standalone_flows = self.flows_read_where_code_stands_alone(scope, module);
        statements
    }

    /// The branches whose flow `module` reads in the input of a primitive that evaluates it where code stands alone, or in
    /// the initializer of a `let` such an input reads.
    fn flows_read_where_code_stands_alone(&mut self, scope: &ElaboratorScope, module: DeclarationId) -> Vec<(Terminal, Terminal)> {
        let bindings = self.bindings_read_where_code_stands_alone(module);
        let mut roots: Vec<BodyExpressionId> = self.writes_of_lets(module).into_iter().filter(|(binding, _)| bindings.contains(binding)).map(|(_, initializer)| initializer).collect();
        for expression in self.module_expressions(module) {
            let reads_alone = super::core_sites::CoreSite::of(self.state.types.core_item(expression)).is_some();
            if let (true, BodyExpressionKind::Call { arguments, .. }) = (reads_alone, &self.state.design.expression_node(expression).kind) {
                roots.extend(arguments.iter().map(|argument| argument.value));
            }
        }
        let mut found = Vec::new();
        for root in roots {
            let mut inside = vec![root];
            crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(root, &mut inside);
            for expression in inside {
                let BodyExpressionKind::Call { callee, .. } = self.state.design.expression_node(expression).kind.clone() else { continue };
                if self.quantity_role(callee) == Some(ProbeRole::Flow) {
                    found.extend(self.branches_named(scope, expression));
                }
            }
        }
        found
    }

    /// Records what the contribution `rhs` to the branch `(plus, minus)` adds to the flow sum as code that stands alone reads
    /// it: the right side lowered with no local in reach, under the conditions the contribution sits in, in the
    /// orientation of the sum. A contribution that does not lower there is recorded as such, and refused where a read needs it.
    pub(super) fn record_flow_term(&mut self, scope: &ElaboratorScope, rhs: BodyExpressionId, plus: Terminal, minus: Terminal, span: Span) {
        if !self.state.analog.standalone_flows.iter().any(|ends| Self::same_branch(*ends, (plus, minus))) {
            return;
        }
        let Some(sum) = scope.analog.flow_sums.iter().find(|sum| sum.frame == scope.values.frame && Self::same_branch((sum.plus, sum.minus), (plus, minus))).copied() else { return };
        let reported = self.state.diagnostics.len();
        let term = self.standalone_term(scope, rhs, span, sum.plus != plus);
        self.state.diagnostics.truncate(reported);
        self.state.analog.flow_terms.push(FlowTerm { frame: sum.frame, plus: sum.plus, minus: sum.minus, term });
    }

    /// The right side `rhs` of a contribution lowered with no local in reach, guarded, negated when `negated`.
    fn standalone_term(&mut self, scope: &ElaboratorScope, rhs: BodyExpressionId, span: Span, negated: bool) -> Option<LoweredExpr> {
        let guard = self.standalone_guard(scope, span, "a flow sum")?;
        let mut standalone = Self::standalone_scope(scope);
        let value = self.values().lower_expression(&mut standalone, rhs)?;
        if !standalone.values.locals.is_empty() {
            return None;
        }
        let origin = self.expression_origin(rhs);
        let signed = if negated { self.emit(Expression::Unary { operator: UnaryOp::Neg, expression: value }, ValueType::F64, origin.clone()) } else { value };
        let Some(condition) = guard else { return Some(signed) };
        let zero = self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), ValueType::F64, origin.clone());
        Some(self.emit(Expression::If { condition, then: signed, otherwise: zero }, ValueType::F64, origin))
    }

    /// Patches every read of a flow sum made where code stands alone into the sum of the contributions to its branch: `E0353`
    /// when the sum reads itself, or a contribution to the branch does not lower where code stands alone.
    pub(super) fn patch_flow_reads(&mut self) {
        let reads = std::mem::take(&mut self.state.analog.flow_reads);
        let terms = std::mem::take(&mut self.state.analog.flow_terms);
        let pending_reads: std::collections::BTreeMap<LoweredExpr, usize> = reads.iter().enumerate().map(|(at, read)| (read.pending, at)).collect();
        let mut broken = vec![false; reads.len()];
        for (at, read) in reads.iter().enumerate() {
            let own: Vec<&FlowTerm> = terms.iter().filter(|term| term.frame == read.frame && Self::same_branch((term.plus, term.minus), (read.plus, read.minus))).collect();
            if own.iter().any(|term| term.term.is_none()) {
                self.refuse(read.file, read.span, crate::refusal::forms::AnalogForm::FlowSumContributionThatBindsLocal);
                broken[at] = true;
                continue;
            }
            if self.sum_reads_itself(read, &terms, &reads, &pending_reads) {
                let message = "the flow of a branch without a potential contribution is read where code stands alone, inside a contribution to the same branch: the sum would read itself".to_string();
                self.report(read.file, Diagnostic::new("E0353", message, read.span, "a cycle through the flow"));
                broken[at] = true;
            }
        }
        for (at, read) in reads.iter().enumerate() {
            if !broken[at] {
                self.patch_flow_read(read, &terms);
            }
        }
    }

    /// Whether the terms of the branch `read` names reach, through the pending_reads they hold, a read of the same branch.
    fn sum_reads_itself(&self, read: &FlowRead, terms: &[FlowTerm], reads: &[FlowRead], pending_reads: &std::collections::BTreeMap<LoweredExpr, usize>) -> bool {
        let mut pending = vec![(read.frame, (read.plus, read.minus))];
        let mut visited: Vec<(usize, (Terminal, Terminal))> = Vec::new();
        while let Some((frame, ends)) = pending.pop() {
            for term in terms.iter().filter(|term| term.frame == frame && Self::same_branch((term.plus, term.minus), ends)).filter_map(|term| term.term) {
                for reached in self.pending_reads_in(term, pending_reads) {
                    let next = (reads[reached].frame, (reads[reached].plus, reads[reached].minus));
                    if next.0 == read.frame && Self::same_branch(next.1, (read.plus, read.minus)) {
                        return true;
                    }
                    if !visited.iter().any(|seen| seen.0 == next.0 && Self::same_branch(seen.1, next.1)) {
                        visited.push(next);
                        pending.push(next);
                    }
                }
            }
        }
        false
    }

    /// What the site `expression` names evaluates at every solution (a `last_accepted` reads the previous solution: no input).
    fn site_inputs(&self, expression: LoweredExpr) -> Vec<LoweredExpr> {
        let sites = &self.state.digital.structure;
        let at = |site: &u32| *site as usize;
        match self.state.builder.expression_kind(expression) {
            Some(Expression::Derivative(site)) => sites.derivatives.get(at(site)).map(|derivative| vec![derivative.state]).unwrap_or_default(),
            Some(Expression::Delay(site)) => sites.delays.get(at(site)).map(|delay| [delay.input, delay.time].into_iter().chain(delay.maximum).collect()).unwrap_or_default(),
            Some(Expression::Convolution(site)) => sites.convolutions.get(at(site)).map(|convolution| vec![convolution.input]).unwrap_or_default(),
            Some(Expression::Noise(site)) => sites.noise_sources.get(at(site)).map(|noise| vec![noise.density]).unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// The reads whose pending stands inside `root`.
    fn pending_reads_in(&self, root: LoweredExpr, pending_reads: &std::collections::BTreeMap<LoweredExpr, usize>) -> Vec<usize> {
        let mut found = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut stack = vec![root];
        while let Some(at) = stack.pop() {
            if !seen.insert(at) {
                continue;
            }
            if let Some(read) = pending_reads.get(&at) {
                found.push(*read);
            }
            if let Some(kind) = self.state.builder.expression_kind(at) {
                stack.extend(kind.operands());
            }
            stack.extend(self.site_inputs(at));
        }
        found
    }

    /// Gives the pending of `read` the sum of the terms of its branch, negated when the read names the branch the other
    /// way round than the sum.
    fn patch_flow_read(&mut self, read: &FlowRead, terms: &[FlowTerm]) {
        let origin = self.state.builder.expression_origin(read.pending).cloned();
        let Some(origin) = origin else { return };
        let own: Vec<(Terminal, LoweredExpr)> = terms.iter().filter(|term| term.frame == read.frame && Self::same_branch((term.plus, term.minus), (read.plus, read.minus))).filter_map(|term| term.term.map(|value| (term.plus, value))).collect();
        let mut total: Option<LoweredExpr> = None;
        for (_, value) in own {
            total = Some(match total {
                Some(so_far) => self.emit(Expression::Binary { operator: BinaryOp::Add, left: so_far, right: value }, ValueType::F64, origin.clone()),
                None => value,
            });
        }
        let Some(sum) = total else { return };
        let Some(kind) = self.state.builder.expression_kind(sum).cloned() else { return };
        self.state.builder.replace_expression(read.pending, kind);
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
        let named: Vec<DeclarationId> = arguments.iter().flat_map(|argument| self.expressions_in(*argument)).filter_map(|inside| self.declaration_of_path(inside)).collect();
        let over_a_loop = self.ranges_around(probe).iter().any(|around| around.variable.is_some_and(|variable| named.contains(&variable)));
        let outer = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        let passes = if over_a_loop { self.passes_around(probe, &LoopPass::default(), &outer) } else { None };
        let Some(passes) = passes else { return self.branch_named(scope, &arguments).into_iter().collect() };
        let mut within = Self::standalone_scope(scope);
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
        let Some(sum) = scope.analog.flow_sums.iter().find(|sum| sum.frame == scope.values.frame && Self::same_branch((sum.plus, sum.minus), made)).copied() else { return };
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

    /// Whether the flow of the branch `(plus, minus)` of the instance of `owner` has a local that sums it.
    pub(super) fn sums_flow(&self, scope: &ElaboratorScope, owner: usize, ends: (Terminal, Terminal)) -> bool {
        scope.analog.flow_sums.iter().any(|sum| sum.frame == owner && Self::same_branch((sum.plus, sum.minus), ends))
    }
}
