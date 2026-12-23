//! The `analog` block of a body: its statements lowered in source order. Probes, environment
//! reads and sites are lowered here; the contribution to a branch is `contribute.rs`.

use super::AnalogLowering;
use super::node_choice::{NodeOperand, NodeProbe, ProbePurpose};
use piperine_ir::{BinaryOp, UnaryOp, ValueAnalysisKind, Branch, BranchKind, ValueEnvironment, Expression, ExpressionId as LoweredExpr, IrOrigin, AnalogSite, StatementId as LoweredStmt, Terminal, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::bound_lets::NamedValues;
use crate::refusal::forms::AnalogForm;
use crate::pom::{BehaviorKind, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, LanguageItem, PomResolution, BodyStatementId, BodyStatementKind, PathId};

impl AnalogLowering<'_, '_, '_> {
    /// The statements of the `analog` block bound to `module`, in source order; `None` when it
    /// has none. Every `analog` block of the module is lowered in source order into the one body
    /// (§10 rule 7); each binding is its own local, so two blocks keep their names apart.
    pub(in crate::elaboration) fn lower_analog(&mut self, scope: &mut ElaboratorScope, module: DeclarationId) -> Option<Vec<LoweredStmt>> {
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return None };
        let blocks = data.behaviors.clone();
        let mut stmts = None;
        let sums = self.open_flow_sums(scope, module);
        let opened = sums.len();
        if !sums.is_empty() {
            stmts = Some(sums);
        }
        // the body `let`s the `analog` blocks read twice or more are bound once, at the top (`bound_lets.rs`)
        let bodies: Vec<BodyStatementId> = blocks.iter().filter_map(|block| match &self.state.design.declaration_data(*block).kind {
            DeclarationKind::Behavior(behavior) if behavior.kind == BehaviorKind::Analog => Some(behavior.body.clone()),
            _ => None,
        }).flatten().collect();
        scope.values.named = NamedValues::of_function(self.values().count_named_reads(&bodies));
        for block in blocks {
            let decl = self.state.design.declaration_data(block).clone();
            let DeclarationKind::Behavior(behavior) = &decl.kind else { continue };
            // A `digital` block is lowered as reactions (`events.rs`).
            if behavior.kind != BehaviorKind::Analog {
                continue;
            }
            // After a diagnostic the block is empty: no `Ir` is built anyway.
            scope.analog.top_level_initializers = self.top_level_initializers(&behavior.body);
            scope.analog.in_analog_code = true;
            scope.analog.in_analog_block = true;
            let outer = std::mem::replace(&mut scope.values.position, crate::types::PositionRow::numbered(23));
            let (mut lowered, value) = self.values().lower_statements(scope, &behavior.body).unwrap_or_default();
            scope.values.position = outer;
            scope.analog.in_analog_block = false;
            scope.analog.in_analog_code = false;
            // At the top of the block a trailing expression without `;` is a statement like any other.
            if let Some(value) = value {
                lowered.push(self.statement(piperine_ir::Statement::Expression(value)));
            }
            stmts.get_or_insert_with(Vec::new).extend(lowered);
        }
        self.patch_flow_reads();
        // The statements that add to a flow sum run ahead of those that read it (`flow_order.rs`).
        if let Some(all) = stmts.take() {
            let span = self.state.design.declaration_data(module).span;
            stmts = self.order_flow_sums(scope, all, opened, span);
        }
        scope.analog.bound_body_lets = scope.values.named.bound_lets().clone();
        scope.values.named = NamedValues::default();
        // the children's `let`s the blocks read are computed ahead of them (`analog_reads.rs`)
        let prelude = std::mem::take(&mut scope.analog.prelude);
        if !prelude.is_empty() {
            stmts.get_or_insert_with(Vec::new).splice(0..0, prelude);
        }
        // The `bound_step` calls met under a condition or in a nested block go last, at the top.
        let steps = std::mem::take(&mut scope.analog.hoisted_steps);
        if !steps.is_empty() {
            stmts.get_or_insert_with(Vec::new).extend(steps);
        }
        stmts
    }

    /// A probe: a potential one is a `Probe` over the terminals of its nodes (one node is a probe against ground), dispatched
    /// where a node is chosen in the run (`node_choice.rs`).
    pub(in crate::elaboration) fn lower_probe(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let node = self.state.design.expression_node(expr).clone();
        let BodyExpressionKind::Call { callee, arguments: args, .. } = &node.kind else { return None };
        // The type checker lets a module read the flow of a branch it drives with a potential.
        let flow = match &self.state.design.expression_node(*callee).kind {
            BodyExpressionKind::Path(path) => self.state.design.path_node(*path).segments.last().is_some_and(|s| self.state.design.probe_role(s.resolution) == Some(crate::pom::ProbeRole::Flow)),
            _ => false,
        };
        // a probe is a call of its function: its nodes are the arguments as the checker bound them, in the order of the parameters
        let operands: Vec<BodyExpressionId> = match self.state.types.binding(expr) {
            Some(slots) => slots.iter().flatten().copied().collect(),
            None => args.iter().map(|arg| arg.value).collect(),
        };
        let operands = operands.into_iter().map(NodeOperand::Written).collect();
        self.lower_node_probe(scope, NodeProbe { probe: expr, operands, purpose: ProbePurpose::Read { flow }, value_type: ty, origin })
    }

    /// The probe of the branch `terminals` name, its value: a potential, or with `flow` the flow.
    pub(super) fn probe_read(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, terminals: &[Terminal], flow: bool, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let (plus, minus) = match *terminals {
            [plus] => (plus, Terminal::Ground),
            [plus, minus] => (plus, minus),
            _ => {
                let span = self.state.design.expression_node(expr).span;
                self.refuse(scope.values.file, span, AnalogForm::ProbeOfMoreThanTwoNodes);
                return None;
            }
        };
        if flow {
            return self.lower_flow_read(scope, expr, plus, minus, origin);
        }
        Some(self.emit(Expression::Probe { plus, minus }, ty, origin))
    }

    /// `i(a, b)` read as a value: the flow of the branch `(a, b)` the module gives a potential
    /// contribution (amendment A5), negated when the read names the branch the other way round.
    /// A branch with no potential contribution is the sum of the module's flow contributions to it (`flow_sum`), except in
    /// a value that is differentiated, where it is a leaf (`flow_leaf_branch`).
    fn lower_flow_read(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, plus: Terminal, minus: Terminal, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        let (branch, reversed) = match self.potential_branch(scope, plus, minus) {
            Some(found) => found,
            None if scope.analog.differentiated => self.flow_leaf_branch(scope, plus, minus),
            None => return self.flow_sum(scope, plus, minus, span, &origin),
        };
        let flow = self.emit(Expression::Flow { branch }, ValueType::F64, origin.clone());
        if !reversed {
            return Some(flow);
        }
        Some(self.emit(Expression::Unary { operator: piperine_ir::UnaryOp::Neg, expression: flow }, ValueType::F64, origin))
    }

    /// The branch between `plus` and `minus`, whether it is named the other way round, for the flow a `ddx` reads as a
    /// leaf of its derivative though the module gives the branch no potential contribution: the branch a flow
    /// contribution made, or a flow branch the read makes. The derivative of the leaf against itself is 1 (§14.2.3),
    /// and the leaf is recorded in `flow_leaves`, since the value of such a flow is not read anywhere yet.
    pub(super) fn flow_leaf_branch(&mut self, scope: &mut ElaboratorScope, plus: Terminal, minus: Terminal) -> (u32, bool) {
        let existing = scope.analog.branches.iter().position(|b| (b.plus, b.minus) == (plus, minus) || (b.plus, b.minus) == (minus, plus));
        let (branch, reversed) = match existing {
            Some(at) => (at as u32, scope.analog.branches[at].plus != plus),
            None => {
                scope.analog.branches.push(Branch { plus, minus, kind: BranchKind::Flow });
                (scope.analog.branches.len() as u32 - 1, false)
            }
        };
        scope.analog.flow_leaves.push(branch);
        (branch, reversed)
    }

    /// The potential branch between `plus` and `minus`, and whether it is named the other way
    /// round. A branch is numbered at its first contribution; a flow read written before that
    /// contribution numbers it from the potential contribution the module's `analog` block
    /// writes, wherever it sits in it (under an `if`, in a nested block).
    pub(super) fn potential_branch(&mut self, scope: &mut ElaboratorScope, plus: Terminal, minus: Terminal) -> Option<(u32, bool)> {
        let same = |b: &Branch| (b.plus, b.minus) == (plus, minus) || (b.plus, b.minus) == (minus, plus);
        let existing = scope.analog.branches.iter().position(same);
        if let Some(at) = existing
            && scope.analog.branches[at].kind == BranchKind::Potential
        {
            return Some((at as u32, scope.analog.branches[at].plus != plus));
        }
        let (p, m) = self.written_potential(scope, plus, minus)?;
        match existing {
            Some(at) => Some((at as u32, scope.analog.branches[at].plus != plus)),
            None => {
                scope.analog.branches.push(Branch { plus: p, minus: m, kind: BranchKind::Potential });
                Some((scope.analog.branches.len() as u32 - 1, p != plus))
            }
        }
    }

    /// The ends, as the module's `analog` block writes them, of a potential contribution to the
    /// branch between `plus` and `minus`; `None` when the block has none.
    pub(super) fn written_potential(&mut self, scope: &ElaboratorScope, plus: Terminal, minus: Terminal) -> Option<(Terminal, Terminal)> {
        let module = self.state.structure.frames.get(scope.values.frame)?.module;
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return None };
        for block in data.behaviors.clone() {
            let DeclarationKind::Behavior(behavior) = &self.state.design.declaration_data(block).kind.clone() else { continue };
            if behavior.kind != BehaviorKind::Analog {
                continue;
            }
            for stmt in crate::pom::BodyWalk::new(self.state.design).nested_statements(&behavior.body) {
                let BodyStatementKind::Contribution { left: lhs, .. } = self.state.design.statement_node(stmt).kind.clone() else { continue };
                let BodyExpressionKind::Call { callee, arguments: args, .. } = self.state.design.expression_node(lhs).kind.clone() else { continue };
                let potential = self.quantity_role(callee) == Some(crate::pom::ProbeRole::Potential);
                if !potential {
                    continue;
                }
                let ends: Option<Vec<Terminal>> = args.iter().map(|a| self.lower_terminal(scope, a.value)).collect();
                let (p, m) = match ends.as_deref() {
                    Some([p]) => (*p, Terminal::Ground),
                    Some([p, m]) => (*p, *m),
                    _ => continue,
                };
                if (p, m) == (plus, minus) || (p, m) == (minus, plus) {
                    return Some((p, m));
                }
            }
        }
        None
    }

    /// A placement of a core module of `std::core::structure` read as a value: a `limit`, a `ddt`, a `delay` or a `noise`
    /// site, or a `convolve` site. Its arguments are read port by port, as the checker bound them (§3.2): one left out never
    /// moves a later one into its place. A site is numbered when it
    /// is met, so numbering follows the source.
    pub(in crate::elaboration) fn lower_core_module(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, item: LanguageItem, written: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        let slots: Vec<Option<BodyExpressionId>> = match self.state.types.binding(expr) {
            Some(slots) => slots.to_vec(),
            None => written.iter().copied().map(Some).collect(),
        };
        // every module but `delay` and `convolve` leaves only trailing ports out, so its arguments stay in place without them
        let args: Vec<BodyExpressionId> = slots.iter().flatten().copied().collect();
        match item {
            LanguageItem::Limit => self.lower_limit(scope, expr, &args, ty, origin),
            // `abstol` written as an `Option` (`Some(x)`, `None`) is not lowered as a value: an `f64` is its `Some` (§3.2.3)
            LanguageItem::Ddt if args.get(1).is_some_and(|tolerance| !self.state.types.implicit_some(*tolerance)) => {
                self.refuse_with(scope.values.file, span, AnalogForm::CorePrimitive, ["`ddt` with an `abstol` written as an `Option`".to_string()]);
                None
            }
            LanguageItem::Ddt => self.lower_derivative(scope, expr, &args, origin),
            LanguageItem::Delay => self.lower_delay(scope, expr, &slots, origin),
            LanguageItem::LastAccepted => self.lower_last_accepted_option(scope, expr, &args, ty, origin),
            LanguageItem::Noise => self.lower_noise(scope, expr, &args, origin),
            // `reltol` may be left out while `abstol` is given: the arguments are read slot by slot
            LanguageItem::Convolve => {
                let args = super::convolutions::ConvolveArguments::of(&slots)?;
                self.lower_convolve(scope, expr, &args, origin)
            }
            _ => {
                let name = self.state.design.language_items().declaration(item).and_then(|declaration| self.state.design.declaration_data(declaration).name.clone()).map_or_else(String::new, |name| name.text);
                self.refuse_with(scope.values.file, span, AnalogForm::CorePrimitive, [name]);
                None
            }
        }
    }

    /// The arguments of the call `call`, written `written`, in the order of the parameters of its callee as the checker
    /// bound them (§3.2), those left out omitted.
    pub(in crate::elaboration) fn bound_arguments(&self, call: BodyExpressionId, written: &[BodyExpressionId]) -> Vec<BodyExpressionId> {
        match self.state.types.binding(call) {
            Some(slots) => slots.iter().flatten().copied().collect(),
            None => written.to_vec(),
        }
    }

    /// `is_operating_point()` (§11.1.1): an equilibrium solve that is no point of a DC sweep, `is_static() && !dc_sweep`, read
    /// from the solve's flag and the analysis global the DC sweep sets at each of its points.
    fn lower_is_operating_point(&mut self, ty: ValueType, origin: IrOrigin) -> LoweredExpr {
        let at_rest = self.emit(Expression::Environment(ValueEnvironment::Static), ValueType::Bool, origin.clone());
        let swept = self.emit(Expression::Environment(ValueEnvironment::Analysis(ValueAnalysisKind::DcSweep)), ValueType::Bool, origin.clone());
        let unswept = self.emit(Expression::Unary { operator: UnaryOp::Not, expression: swept }, ValueType::Bool, origin.clone());
        self.emit(Expression::Binary { operator: BinaryOp::And, left: at_rest, right: unswept }, ty, origin)
    }

    /// A call of a core function of `std/core.msl` (§14): an environment read, an `ac_stim` site, a `ddx` or a
    /// `simparam`.
    pub(in crate::elaboration) fn lower_core_function(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, item: LanguageItem, args: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        // the arguments in the order of the parameters, however they are written; only a trailing one is left out
        let bound = self.bound_arguments(expr, args);
        let args = bound.as_slice();
        match item {
            LanguageItem::Temperature => self.lower_temperature(ty, origin),
            LanguageItem::Gmin => Some(self.emit(Expression::Environment(ValueEnvironment::Gmin), ty, origin)),
            LanguageItem::SourceScale => Some(self.emit(Expression::Environment(ValueEnvironment::SourceScale), ty, origin)),
            LanguageItem::Now => Some(self.emit(Expression::Environment(ValueEnvironment::Time), ty, origin)),
            // The analog block reads the sweep's frequency; a function reads its caller's, a reaction sees 0 (§14.4.4).
            LanguageItem::Frequency if scope.analog.in_analog_code => Some(self.emit(Expression::Environment(ValueEnvironment::Frequency), ty, origin)),
            LanguageItem::Frequency => Some(self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), ty, origin)),
            LanguageItem::IsStatic => Some(self.emit(Expression::Environment(ValueEnvironment::Static), ty, origin)),
            LanguageItem::IsOperatingPoint => Some(self.lower_is_operating_point(ty, origin)),
            // The checker lets `analysis` take a variant of `Analysis` alone.
            LanguageItem::AnalysisFunction => {
                let kind = args.first().and_then(|argument| self.analysis_kind(*argument))?;
                Some(self.emit(Expression::Environment(ValueEnvironment::Analysis(kind)), ty, origin))
            }
            LanguageItem::AcStim if args.get(1).is_some_and(|phase| !self.state.types.implicit_some(*phase)) => {
                self.refuse_with(scope.values.file, span, AnalogForm::CorePrimitive, ["`ac_stim` with a phase written as an `Option`".to_string()]);
                None
            }
            LanguageItem::AcStim => self.lower_stimulus(scope, expr, args, ty, origin),
            LanguageItem::Ddx => self.lower_ddx(scope, expr, args, origin),
            LanguageItem::Simparam => self.lower_simparam(scope, args, ty, origin),
            // one form for every message: a `str` is a value, written where it stands or chosen in the run
            LanguageItem::Panic => {
                let message = self.values().lower_expression(scope, *args.first()?)?;
                Some(self.values().emit_panic(message, &ty, origin))
            }
            _ => {
                let name = self.state.design.language_items().declaration(item).and_then(|declaration| self.state.design.declaration_data(declaration).name.clone()).map_or_else(String::new, |name| name.text);
                self.refuse_with(scope.values.file, span, AnalogForm::CorePrimitive, [name]);
                None
            }
        }
    }

    /// The kind of analysis the argument `expr` of `analysis` names: a variant of `Analysis`.
    fn analysis_kind(&self, expr: BodyExpressionId) -> Option<ValueAnalysisKind> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expr).kind else { return None };
        let resolution = self.state.design.path_node(*path).segments.last().map(|s| s.resolution)?;
        match self.state.design.language_items().resolved(resolution)? {
            LanguageItem::AnalysisDc => Some(ValueAnalysisKind::Dc),
            LanguageItem::AnalysisTransient => Some(ValueAnalysisKind::Transient),
            LanguageItem::AnalysisAc => Some(ValueAnalysisKind::Ac),
            LanguageItem::AnalysisNoise => Some(ValueAnalysisKind::Noise),
            _ => None,
        }
    }

    /// A `limit` read as a value. Under a condition (an `if` or `match` arm, the right of `&&` or
    /// `||`) it carries `enabled`, the conjunction of the enclosing conditions lowered standalone,
    /// and its `x` and `seed` are lowered standalone too (§14.7.4, §14 rule 9): the solver's `limit`
    /// function evaluates them whatever control flow surrounds the call. In a closure it is `E0350`
    /// from the type checker (§8.3.4); in any other nested form (an `Option` method) it is `P0001`.
    fn lower_limit(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, args: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        if !self.core_site_allowed(scope, span, "limit") {
            return None;
        }
        // the result of a `limit` is one named value (§14.7.2a): read again where code stands alone, it is its site
        if scope.analog.read_made_sites
            && let Some(node) = scope.analog.limit_calls.get(&expr).copied()
        {
            return self.limit_site_read(scope, node, expr);
        }
        // read at a converged solution, as a reaction reads it (§14.7.5), `limit(x, f, seed)` is `x`: the limited iterate is
        // the unlimited one
        if scope.analog.at_solution || scope.digital.in_reaction {
            return self.values().lower_expression(scope, *args.first()?);
        }
        // a loop that stays a loop reads a site once per iteration, and a site has one result per solve (§14.7.5a, `E0416`)
        if !scope.values.loops.is_empty() {
            let message = "a `limit` inside a loop that is not unrolled is refused: a site has one result per solve, and the loop would read it once per iteration; give the loop a constant trip count and nothing a `break` leaves (§11 rule 12)".to_string();
            self.report(scope.values.file, crate::msl::Diagnostic::new("E0416", message, span, "a `limit` site in a loop that is not unrolled"));
            return None;
        }
        // the value a `let` holds after an assignment reads the site the block made, or the argument of a call it did not make
        if scope.analog.read_limit_sites {
            return match scope.analog.limit_calls.get(&expr).copied() {
                Some(node) => self.limit_site_read(scope, node, expr),
                None => self.values().lower_expression(scope, *args.first()?),
            };
        }
        self.lower_limit_site(scope, expr, args, ty, origin)
    }

    /// The site a `limit` makes: `enabled` under a condition, its input lowered standalone; `None` after a diagnostic.
    fn lower_limit_site(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, args: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        let enabled = self.standalone_guard(scope, span, "a `limit`")?;
        let site = scope.analog.limits.len() as u32;
        let named = match scope.analog.limit_name.take() {
            Some((at, name)) if at == expr => name,
            _ => format!("limit{site}"),
        };
        // two sites written with one name (the same `let` in two branches) are two functions: a later one is numbered, as a later `ac_stim` is, since the transpiler prints a site by its name
        let mut name = named.clone();
        while scope.analog.limits.iter().any(|earlier| earlier.name == name) {
            name = if name == named { format!("{named}{site}") } else { format!("{name}_") };
        }
        scope.analog.limits.push(AnalogSite { name, origin: origin.clone(), enabled });
        let (x, f, seed) = match enabled {
            None => {
                let mut lowered = Vec::new();
                for arg in args.iter().take(2) {
                    lowered.push(self.values().lower_expression(scope, *arg));
                }
                if let Some(seed) = args.get(2) {
                    lowered.push(self.values().lower_payload(scope, *seed));
                }
                let mut lowered = lowered.into_iter();
                (lowered.next()??, lowered.next()??, lowered.next().flatten())
            }
            Some(_) => {
                // `f` is a closure whose parameters are locals of the body: it stays where it is.
                let mut standalone = Self::standalone_scope(scope);
                standalone.analog.read_made_sites = true;
                let x = self.values().lower_expression(&mut standalone, *args.first()?);
                let f = self.values().lower_expression(scope, *args.get(1)?);
                let seed = match args.get(2) {
                    Some(seed) => Some(self.values().lower_payload(&mut standalone, *seed)),
                    None => None,
                };
                if !standalone.values.locals.is_empty() {
                    self.refuse(scope.values.file, span, AnalogForm::GuardedLimitWhoseInputBindsLocal);
                    return None;
                }
                let seed = match seed {
                    Some(seed) => Some(seed?),
                    None => None,
                };
                (x?, f?, seed)
            }
        };
        let node = self.emit(Expression::Limit { site, unlimited: x, limiter: f, seed }, ty, origin);
        scope.analog.limit_calls.insert(expr, node);
        Some(node)
    }

    /// An `ac_stim` read as a value. Under a condition its magnitude and phase are lowered
    /// standalone; it needs no enable, since a term in an arm not taken does not read the stimulus.
    fn lower_stimulus(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, args: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        if !self.core_site_allowed(scope, span, "ac_stim") {
            return None;
        }
        // read by the host at the accepted solution, a stimulus is its large-signal value, 0 (§14.3.1)
        if scope.analog.observed {
            return Some(self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), ty, origin));
        }
        let site = scope.analog.stimuli.len() as u32;
        // the first site is the analysis `ac`; a later one is numbered, since the transpiler prints a site by its name
        let name = if site == 0 { "ac".to_string() } else { format!("ac{site}") };
        scope.analog.stimuli.push(AnalogSite { name, origin: origin.clone(), enabled: None });
        let guarded = !scope.analog.guards.is_empty();
        let mut standalone = Self::standalone_scope(scope);
        let mut lowered = Vec::new();
        // the phase is the payload of the `Option` input it was given as
        for (index, arg) in args.iter().enumerate() {
            let at = if guarded { &mut standalone } else { &mut *scope };
            let value = if index == 0 { self.values().lower_expression(at, *arg) } else { self.values().lower_payload(at, *arg) };
            lowered.push(value);
        }
        if guarded {
            scope.adopt_standalone(&mut standalone);
        }
        if !standalone.values.locals.is_empty() {
            self.refuse(scope.values.file, span, AnalogForm::GuardedAcStimWhoseInputBindsLocal);
            return None;
        }
        let mut lowered = lowered.into_iter();
        let (mag, phase) = (lowered.next()??, lowered.next().flatten());
        let stimulus = self.emit(Expression::Stimulus { site, magnitude: mag, phase }, ty, origin);
        if scope.analog.value_input {
            // the site function is found in a statement of the block: the value input reads the site, this writes it
            let write = self.statement(piperine_ir::Statement::Expression(stimulus));
            scope.analog.hoisted_steps.push(write);
        }
        Some(stimulus)
    }

    /// Whether a `limit` or `ac_stim` may stand where `scope` is: not inside an `Option` method
    /// (`P0001`; a closure is `E0350` from the type checker before this runs).
    fn core_site_allowed(&mut self, scope: &ElaboratorScope, span: crate::msl::Span, name: &str) -> bool {
        if scope.analog.nesting > 0 {
            self.refuse_with(scope.values.file, span, AnalogForm::InsideOptionMethod, [name.to_string()]);
            return false;
        }
        true
    }

    /// When `expr`, a statement of a block, is `bound_step(dt)` (§14.10): a `BoundStep` appended
    /// to `out`, and `Some(false)` after a diagnostic (a `bound_step` under an `if`, a `match` or
    /// in a nested block is not lowered). `None` for any other expression.
    pub(in crate::elaboration) fn lower_bound_step(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, expr: BodyExpressionId) -> Option<bool> {
        let expr = self.peel_parentheses(expr);
        let node = self.state.design.expression_node(expr).clone();
        let BodyExpressionKind::Call { arguments: args, .. } = &node.kind else { return None };
        if self.state.types.core_item(expr) != Some(LanguageItem::BoundStep) {
            return None;
        }
        if scope.analog.nesting > 0 {
            self.refuse(scope.values.file, node.span, AnalogForm::BoundStepInsideClosureOrOptionMethod);
            return Some(false);
        }
        let [arg] = &args[..] else { return Some(false) };
        // the value the host reads caps no step
        if scope.analog.observed {
            return Some(true);
        }
        // Under a condition or in a nested block the call moves to the top of the analog block with
        // `when`, the conjunction of its conditions (§14.10.2), its step lowered standalone.
        let nested = !scope.analog.guards.is_empty() || !scope.analog.branch_conditions.is_empty() || scope.analog.block_depth > 0;
        let when = if nested { self.standalone_guard(scope, node.span, "a `bound_step`") } else { Some(None) };
        let Some(mut when) = when else { return Some(false) };
        for condition in scope.analog.branch_conditions.clone() {
            when = Some(match when {
                Some(held) => {
                    let origin = self.expression_origin(expr);
                    self.emit(Expression::Binary { operator: BinaryOp::And, left: held, right: condition }, ValueType::Bool, origin)
                }
                None => condition,
            });
        }
        let mut standalone = Self::standalone_scope(scope);
        let value = if nested { self.values().lower_expression(&mut standalone, arg.value) } else { self.values().lower_expression(scope, arg.value) }?;
        if !standalone.values.locals.is_empty() {
            self.refuse(scope.values.file, node.span, AnalogForm::BoundStepUnderConditionWhoseStepBinds);
            return Some(false);
        }
        let site = scope.analog.bounds;
        scope.analog.bounds += 1;
        let stmt = self.statement(piperine_ir::Statement::BoundStep { site, value, when });
        if nested {
            scope.analog.hoisted_steps.push(stmt);
        } else {
            out.push(stmt);
        }
        Some(true)
    }

    /// A node argument: a port or signal of the body, or ground; parentheses around it name the same node (`v((x))`).
    pub(in crate::elaboration) fn lower_terminal(&mut self, scope: &ElaboratorScope, arg: BodyExpressionId) -> Option<Terminal> {
        let arg = self.peel_parentheses(arg);
        // `None` in the place of a probe's second node is the reference (§14.1)
        if self.state.design.names_none(arg) {
            return Some(Terminal::Ground);
        }
        // `if k > 0.5 { x } else { p }`: the node the choice folds to at elaboration (`node_choice.rs`)
        if let Some(chosen) = self.chosen_node(scope, arg) {
            let chosen = chosen?;
            return match chosen.place {
                Some(place) => self.structure().bundle_terminal(scope, &place),
                None => self.lower_terminal(scope, chosen.expression),
            };
        }
        let node = self.state.design.expression_node(arg).clone();
        let file = self.state.design.declaration_data(node.owner).file;
        // what names one node here makes structure, or is read of each bundle the run may choose before (`node_choice.rs`)
        if matches!(node.kind, BodyExpressionKind::Field { .. } | BodyExpressionKind::Index { .. }) && self.structure().run_chosen_bundle(scope, arg).is_some() {
            self.structure().refuse_run_chosen_bundle(scope, arg);
            return None;
        }
        if let BodyExpressionKind::Field { .. } = &node.kind {
            // a node field of an element of an array of bundles (`d[k].p`) is that node of its leaf (struct of arrays, `bundles.rs`)
            if self.structure().bundle_leaf(scope, arg).is_some_and(|place| !place.elements.is_empty()) {
                return self.digital().node_element(scope, arg)?.or_else(|| {
                    self.refuse(file, node.span, AnalogForm::FieldOfElementOfArrayOfBundles);
                    None
                });
            }
            return self.structure().reached_terminal(scope, arg);
        }
        if let BodyExpressionKind::Index { .. } = &node.kind {
            // one node of an array of nodes: its index folds, per iteration of an unrolled loop (CV-26)
            return self.digital().node_element(scope, arg)?.or_else(|| {
                self.refuse(file, node.span, AnalogForm::IndexOfValueThatIsNoArray);
                None
            });
        }
        let BodyExpressionKind::Path(path) = &node.kind else {
            self.refuse(file, node.span, AnalogForm::NodeArgumentThatIsNotName);
            return None;
        };
        self.lower_named_terminal(scope, arg, *path)
    }

    /// The terminal the path `path` (the node argument `arg`) names: a handle's node, a generated node, a node of the
    /// frame or `gnd`.
    fn lower_named_terminal(&mut self, scope: &ElaboratorScope, arg: BodyExpressionId, path: PathId) -> Option<Terminal> {
        let node = self.state.design.expression_node(arg).clone();
        let file = self.state.design.declaration_data(node.owner).file;
        match self.state.design.path_node(path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution) {
            // a handle is the node the caller passed (`references.rs`)
            PomResolution::Declaration(decl) if let Some(bound) = scope.digital.handles.get(&decl).copied() => self.lower_terminal(scope, bound),
            // a node declared in generation: the iteration's element, or the arm was not elaborated (`generation.rs`)
            PomResolution::Declaration(decl) if self.state.structure.generated.of(decl).is_some_and(|iterations| iterations.is_empty() || self.state.types.node_array(decl).is_some()) && matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Signal(_)) => {
                if self.state.structure.generated.of(decl).is_some_and(Vec::is_empty) {
                    self.structure().refer_outside_generation(file, node.span, decl, None);
                    return None;
                }
                self.digital().node_element(scope, arg)?.or_else(|| {
                    self.refuse(file, node.span, AnalogForm::GeneratedNodeOutsideGenerationThatDeclaresIt);
                    None
                })
            }
            PomResolution::Declaration(decl) => match self.structure().frame_node(scope.values.frame, decl) {
                Some(terminal) => Some(terminal),
                None => {
                    self.refuse(file, node.span, AnalogForm::NameThatIsNotNodeOfThis);
                    None
                }
            },
            PomResolution::Ground => Some(Terminal::Ground),
            _ => {
                self.refuse(file, node.span, AnalogForm::NodeArgumentThatIsNotNode);
                None
            }
        }
    }
}
