//! The `analog` block of a body: its statements lowered in source order. Probes, environment
//! reads and sites are lowered here; the contribution to a branch is `contribute.rs`.

use super::AnalogLowering;
use super::site_shadow::MarkedSite;
use super::node_choice::{NodeOperand, NodeProbe, ProbePurpose};
use piperine_ir::{BinaryOp, UnaryOp, ValueAnalysisKind, Branch, BranchKind, ValueEnvironment, Expression, ExpressionId as LoweredExpr, IrOrigin, AnalogSite, Local, Statement, StatementId as LoweredStmt, Terminal, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::optional_inputs::{OptionalInput, OptionalInputRead};
use crate::refusal::forms::AnalogForm;
use crate::pom::{BehaviorKind, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, LanguageItem, PomResolution, BodyStatementKind, PathId};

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
        // the body `let`s the `analog` blocks read are bound once for all of them (`bound_lets.rs`)
        scope.values.named.open_root(scope.values.locals.len());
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
            let all = stmts.get_or_insert_with(Vec::new);
            all.extend(scope.values.named.take_statements());
            all.extend(lowered);
            all.extend(self.contribute_published_lets(scope, block));
        }
        // the inputs of the sites go to the top of the block (`site_shadow.rs`)
        stmts = stmts.map(|statements| self.hoist_sites(scope, statements));
        // The statements that add to a flow sum run ahead of those that read it (`flow_order.rs`).
        if let Some(all) = stmts.take() {
            let span = self.state.design.declaration_data(module).span;
            stmts = self.order_flow_sums(scope, all, opened, span);
        }
        scope.analog.bound_body_lets.extend(scope.values.named.outermost_lets());
        scope.values.named.close();
        // the children's `let`s the blocks read are computed ahead of them (`analog_reads.rs`)
        let prelude = std::mem::take(&mut scope.analog.prelude);
        if !prelude.is_empty() {
            let prelude = self.hoist_sites(scope, prelude);
            stmts.get_or_insert_with(Vec::new).splice(0..0, prelude);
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
        // an explicit node has no unknown to probe: its potential is its expression (`explicit_nodes.rs`)
        if let Some(value) = self.lower_explicit_potential(scope, plus, minus, &origin) {
            return value;
        }
        Some(self.probe_from(scope, plus, minus, ty, origin))
    }

    /// A probe of the potential between `plus` and `minus`, neither an explicit node, read by the module of the frame `scope` stands in
    /// (`instance_results.rs`).
    pub(in crate::elaboration) fn probe_from(&mut self, scope: &ElaboratorScope, plus: Terminal, minus: Terminal, ty: ValueType, origin: IrOrigin) -> LoweredExpr {
        let probe = self.emit(Expression::Probe { plus, minus }, ty, origin);
        if self.state.structure.frames.len() > 1 {
            self.state.analog.probe_readers.insert(probe, scope.values.frame);
        }
        probe
    }

    /// `i(a, b)` read as a value: the flow of the branch `(a, b)` the module gives a potential
    /// contribution (amendment A5), negated when the read names the branch the other way round.
    /// A branch with no potential contribution is the sum of the module's flow contributions to it (`flow_sum`).
    fn lower_flow_read(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, plus: Terminal, minus: Terminal, origin: IrOrigin) -> Option<LoweredExpr> {
        if self.state.digital.structure.solved_branches.is_some() {
            return self.solved_flow(scope, plus, minus, origin);
        }
        let span = self.state.design.expression_node(expr).span;
        let frame = scope.values.frame;
        let (flow, reversed) = match self.potential_branch(scope, plus, minus) {
            Some((branch, reversed)) => (self.read_branch_flow(scope, frame, branch, origin.clone())?, reversed),
            None => return self.flow_sum(scope, frame, (plus, minus), span, &origin),
        };
        if !reversed {
            return Some(flow);
        }
        Some(self.emit(Expression::Unary { operator: piperine_ir::UnaryOp::Neg, expression: flow }, ValueType::F64, origin))
    }

    /// The potential branch between `plus` and `minus`, and whether it is named the other way
    /// round. A branch is numbered at its first contribution; a flow read written before that
    /// contribution numbers it from the potential contribution the module's `analog` block
    /// writes, wherever it sits in it (under an `if`, in a nested block).
    pub(super) fn potential_branch(&mut self, scope: &mut ElaboratorScope, plus: Terminal, minus: Terminal) -> Option<(u32, bool)> {
        let frame = scope.values.frame;
        let existing = scope.analog.branches.between(frame, plus, minus);
        if let Some(found) = existing
            && scope.analog.branches.get(found.index).is_some_and(|branch| branch.kind == BranchKind::Potential)
        {
            return Some((found.index, found.reversed));
        }
        let (p, m) = self.written_potential(scope, plus, minus)?;
        match existing {
            Some(found) => Some((found.index, found.reversed)),
            None => Some((scope.analog.branches.add(frame, Branch { plus: p, minus: m, kind: BranchKind::Potential }), p != plus)),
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
                let BodyExpressionKind::Call { callee, .. } = self.state.design.expression_node(lhs).kind.clone() else { continue };
                if self.quantity_role(callee) != Some(crate::pom::ProbeRole::Potential) {
                    continue;
                }
                let written = self.branches_named(scope, lhs).into_iter().find(|ends| *ends == (plus, minus) || *ends == (minus, plus));
                if written.is_some() {
                    return written;
                }
            }
        }
        None
    }

    /// A placement of a core module of `std::core::structure` read as a value: a `noise` site. Its arguments are read
    /// port by port, as the checker bound them (§3.2): one left out never moves a later one into its place. A site is numbered when
    /// it is met, so numbering follows the source.
    pub(in crate::elaboration) fn lower_core_module(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, item: LanguageItem, written: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        let slots: Vec<Option<BodyExpressionId>> = match self.state.types.binding(expr) {
            Some(slots) => slots.to_vec(),
            None => written.iter().copied().map(Some).collect(),
        };
        // the module leaves only its trailing port out, so its arguments stay in place without it
        let args: Vec<BodyExpressionId> = slots.iter().flatten().copied().collect();
        match item {
            LanguageItem::Noise => self.lower_noise(scope, expr, &args, origin),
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

    /// A call of a core function of `std/core.msl` (§14): an environment read, an `ac_stim` site, a `ddx`, a
    /// `simparam` or the history of a carrier.
    pub(in crate::elaboration) fn lower_core_function(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, item: LanguageItem, args: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        // the arguments in the order of the parameters, however they are written; only a trailing one is left out
        let bound = self.bound_arguments(expr, args);
        let args = bound.as_slice();
        match item {
            item if item.reads_a_carrier_history() => self.lower_history(scope, expr, item, ty, origin),
            LanguageItem::Limit => self.lower_limit(scope, expr, ty, origin),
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
            LanguageItem::AcStim => self.lower_stimulus(scope, expr, args, ty, origin),
            LanguageItem::Ddx => self.lower_ddx(scope, expr, args, origin),
            LanguageItem::Simparam => self.lower_simparam(scope, args, ty, origin),
            // one form for every message: a `str` is a value, written where it stands or chosen in the run
            LanguageItem::Panic => {
                let message = self.values().lower_expression(scope, *args.first()?)?;
                Some(self.values().emit_panic(message, None, &ty, origin))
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

    /// A `limit` read as a value: its node where the call stands, over the potential of the branch it names. Below the top of the
    /// block `site_shadow.rs` moves the node there, `enabled` where the call is reached (§14.7.4, §14 rule 9). Read outside an
    /// `analog` block, which is at the accepted solution, it is that potential: the limited iterate is the unlimited one (§14.7.5). In
    /// an `Option` method it is `P0001`.
    fn lower_limit(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        if !scope.analog.in_analog_block {
            return self.called_branch_potential(scope, expr);
        }
        if !self.core_site_allowed(scope, span, "limit") {
            return None;
        }
        // a loop that stays a loop reads a site once per iteration, and a site has one result per solve (§14.7.5a, `E0416`);
        // the loop an inlined call that leaves early runs its body in runs it once
        if scope.values.loops.len() > scope.values.inline_exits.len() {
            let message = "a `limit` inside a loop that is not unrolled is refused: a site has one result per solve, and the loop would read it once per iteration; give the loop a constant trip count and nothing a `break` leaves (§11 rule 12)".to_string();
            self.report(scope.values.file, crate::msl::Diagnostic::new("E0416", message, span, "a `limit` site in a loop that is not unrolled"));
            return None;
        }
        self.lower_limit_site(scope, expr, ty, origin)
    }

    /// The site a `limit` makes; `None` after a diagnostic.
    fn lower_limit_site(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        // one slot per parameter: `a`, `f`, `seed`, `b`
        let [_, Some(limiter), seed, _] = self.values().call_slots(expr)[..] else {
            self.internal_error("a `limit` was not bound parameter by parameter");
            return None;
        };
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
        scope.analog.limits.push(AnalogSite { name, origin: origin.clone(), enabled: None });
        let unlimited = self.called_branch_potential(scope, expr);
        let limiter = self.values().lower_expression(scope, limiter);
        let seed = self.values().optional_input(scope, seed, OptionalInputRead::Expression)?;
        let node = self.emit(Expression::Limit { site, unlimited: unlimited?, limiter: limiter?, seed }, ty, origin);
        self.mark_site(node, MarkedSite::Limit(site));
        Some(node)
    }

    /// An `ac_stim` read as a value: its node where the call stands. It needs no enable, since a term in an arm not taken does
    /// not read the stimulus. Read outside an `analog` block, which is at the accepted solution, a stimulus is its large-signal
    /// value, 0 (§14.3.1); so it is in a copy of the code of a signal (`reach/signal_copies.rs`).
    fn lower_stimulus(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, args: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        if !self.core_site_allowed(scope, span, "ac_stim") {
            return None;
        }
        if !scope.analog.in_analog_block || self.state.analog.copies_a_signal {
            return Some(self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), ty, origin));
        }
        let [magnitude, rest @ ..] = args else { return None };
        let site = scope.analog.stimuli.len() as u32;
        // the first site is the analysis `ac`; a later one is numbered, since the transpiler prints a site by its name
        let name = if site == 0 { "ac".to_string() } else { format!("ac{site}") };
        scope.analog.stimuli.push(AnalogSite { name, origin: origin.clone(), enabled: None });
        let magnitude = self.values().lower_expression(scope, *magnitude)?;
        let phase = self.stimulus_phase(scope, rest.first().copied())?;
        let stimulus = self.emit(Expression::Stimulus { site, magnitude, phase }, ty, origin);
        self.mark_site(stimulus, MarkedSite::Stimulus(site));
        Some(stimulus)
    }

    /// The phase of an `ac_stim` given `phase`: `Some(None)` for none, which is 0 (§14.3.1). One only the run settles is read there, its
    /// payload or 0. `None` after a diagnostic.
    fn stimulus_phase(&mut self, scope: &mut ElaboratorScope, phase: Option<BodyExpressionId>) -> Option<Option<LoweredExpr>> {
        let arg = match self.values().optional_presence(scope, phase, OptionalInputRead::Expression)? {
            OptionalInput::Left => return Some(None),
            OptionalInput::Given(value) => return Some(Some(value)),
            OptionalInput::Unsettled(arg) | OptionalInput::Refused(arg, _) => arg,
        };
        let origin = self.expression_origin(arg);
        let given = self.values().lower_expression(scope, arg)?;
        let (option, variant) = (self.type_of(given), self.values().present_variant()?);
        let payload_type = self.values().option_payload(&option)?;
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: "phase".to_string(), value_type: option.clone(), mutable: false });
        let bound = self.statement(Statement::Let { local, initial_value: given });
        let held = self.emit(Expression::Local(local), option, origin.clone());
        let condition = self.emit(Expression::IsVariant { expression: held, variant }, ValueType::Bool, origin.clone());
        let then = self.emit(Expression::VariantField { expression: held, variant, field: 0 }, payload_type.clone(), origin.clone());
        let otherwise = self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), payload_type.clone(), origin.clone());
        let chosen = self.emit(Expression::If { condition, then, otherwise }, payload_type.clone(), origin.clone());
        Some(Some(self.emit(Expression::Block { statements: vec![bound], value: Some(chosen) }, payload_type, origin)))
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

    /// When `expr`, a statement of a block, is `bound_step(dt)` (§14.10): the call appended to `out`, marked, so that
    /// `site_shadow.rs` puts the `BoundStep` at the top of the block, under the conditions the call is reached through
    /// (§14.10.2). `Some(false)` after a diagnostic, `None` for any other expression.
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
        // the value the host reads caps no step, nor does a copy of the code of a signal
        if !scope.analog.in_analog_block || self.state.analog.copies_a_signal {
            return Some(true);
        }
        let Some(value) = self.values().lower_expression(scope, arg.value) else { return Some(false) };
        let site = scope.analog.bounds;
        scope.analog.bounds += 1;
        let origin = self.expression_origin(expr);
        let marked = self.marked_call(MarkedSite::BoundStep(site), vec![value], None, origin);
        out.push(self.statement(piperine_ir::Statement::Expression(marked)));
        Some(true)
    }

    /// A node argument: a port or signal of the body, or ground; parentheses around it name the same node (`v((x))`).
    pub(in crate::elaboration) fn lower_terminal(&mut self, scope: &ElaboratorScope, arg: BodyExpressionId) -> Option<Terminal> {
        let arg = self.named_place(scope, arg);
        // `None` in the place of a probe's second node is the reference (§14.1)
        if self.state.design.names_none(arg) {
            return Some(Terminal::Ground);
        }
        // `if k > 0.5 { x } else { p }`: the node the choice folds to at elaboration (`node_choice.rs`)
        if let Some(chosen) = self.chosen_node(scope, arg) {
            let (chosen, span) = (chosen?, self.state.design.expression_node(arg).span);
            return match chosen.place {
                Some(place) => self.structure().bundle_terminal(scope, &place, span),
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
            if self.structure().is_bundle_element_field(scope, arg) {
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
