//! The `analog` block of a body: its statements lowered in source order. Probes, environment
//! reads and sites are lowered here; the contribution to a branch is `contribute.rs`.

use super::AnalogLowering;
use super::site_shadow::MarkedSite;
use super::node_choice::{NodeOperand, NodeProbe, ProbePurpose};
use piperine_ir::{BinaryOp, UnaryOp, ValueAnalysisKind, Branch, BranchKind, ValueEnvironment, Expression, ExpressionId as LoweredExpr, IrOrigin, AnalogSite, StatementId as LoweredStmt, Terminal, TypeConstant, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::constants::ConstTree;
use crate::elaboration::value::compound::EnumLayout;
use crate::elaboration::value::optional_inputs::OptionalInputRead;
use crate::pom::{BehaviorKind, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, LanguageItem, PomResolution, PathId};

impl AnalogLowering<'_, '_, '_> {
    /// The statements of the `analog` block bound to `module`, in source order; `None` when it
    /// has none. Every `analog` block of the module is lowered in source order into the one body
    /// (§10 rule 7); each binding is its own local, so two blocks keep their names apart.
    pub(in crate::elaboration) fn lower_analog(&mut self, scope: &mut ElaboratorScope, module: DeclarationId) -> Option<Vec<LoweredStmt>> {
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return None };
        let blocks = data.behaviors.clone();
        let mut stmts = None;
        self.state.structure.frames[scope.values.frame].analog_begun = true;
        let sums = self.open_flow_sums(scope, module);
        let opened = sums.len();
        if !sums.is_empty() {
            stmts = Some(sums);
        }
        // the body `let`s the `analog` blocks read are bound once for all of them (`bound_lets.rs`)
        scope.values.named.open_root(scope.values.locals.len());
        for block in blocks {
            self.lower_analog_block(scope, block, &mut stmts);
        }
        if let Some(all) = &mut stmts {
            self.bind_unread_explicit_nodes(scope);
            all.extend(scope.values.named.take_statements());
        }
        let published = self.contribute_published_body_lets(scope);
        if !published.is_empty() {
            stmts.get_or_insert_with(Vec::new).extend(published);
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

    /// Lowers one behavior block of a module when it is an `analog` one, adding its statements to `stmts`.
    fn lower_analog_block(&mut self, scope: &mut ElaboratorScope, block: DeclarationId, stmts: &mut Option<Vec<LoweredStmt>>) {
        let decl = self.state.design.declaration_data(block).clone();
        let DeclarationKind::Behavior(behavior) = &decl.kind else { return };
        // A `digital` block is lowered as reactions (`events.rs`).
        if behavior.kind != BehaviorKind::Analog {
            return;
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
        // `v(a, b?)` of a node left out: the function leaves before the probe
        if let Some(exit) = self.values().exit_of_a_node(scope, &operands) {
            let exit = exit?;
            return Some(self.values().fit_to(exit, &ty));
        }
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
                self.broken_invariant(scope.values.file, span, "a probe of more than two nodes reached lowering");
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
        // a flow a placed child contributes to is a sum or an unknown of the child's body (`reach/published_lets.rs`)
        let frame = scope.values.frame;
        if self.state.structure.frames[frame].is_reached() && self.contributes_to(scope, (plus, minus)) {
            if !self.structure().child_alone_computes(frame) {
                let span = self.state.design.expression_node(expr).span;
                self.refuse_unheld_flow(scope, span);
            }
            return None;
        }
        if self.state.digital.structure.solved_branches.is_some() {
            return self.solved_flow(scope, plus, minus, origin);
        }
        let span = self.state.design.expression_node(expr).span;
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
        for target in self.contribution_targets(module) {
            let BodyExpressionKind::Call { callee, .. } = self.state.design.expression_node(target).kind.clone() else { continue };
            if self.quantity_role(callee) != Some(crate::pom::ProbeRole::Potential) {
                continue;
            }
            let written = self.branches_named(scope, target).into_iter().find(|ends| *ends == (plus, minus) || *ends == (minus, plus));
            if written.is_some() {
                return written;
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
                self.broken_invariant(scope.values.file, span, &format!("the core primitive `{name}` reached lowering"));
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
    /// from the solve's flag, which is false in an analysis at a transient's last instant (§16.4 rule 2), and the analysis global
    /// the DC sweep sets at each of its points.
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
            LanguageItem::AnalysisFunction => {
                let kind = args.first().and_then(|argument| self.analysis_kind(scope, *argument))?;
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
                self.broken_invariant(scope.values.file, span, &format!("the core primitive `{name}` reached lowering"));
                None
            }
        }
    }

    /// The kind of analysis the argument `expr` of `analysis` folds to. The argument is `#[stage(const)]`, so it folds over the
    /// frame's key params and, beneath a placement, over the values the placement gives. `None` after a diagnostic.
    fn analysis_kind(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<ValueAnalysisKind> {
        let chain = self.structure().placement_chain(scope.values.frame);
        let keys = scope.values.keys.clone();
        let folded = match self.structure().folded_tree(&keys, &chain, expr) {
            Some(tree) => Ok(tree),
            None => {
                let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
                self.state.constants.tree(expr, &bindings)
            }
        };
        let tag = match folded {
            Ok(ConstTree::Scalar(TypeConstant::Integer(tag))) => Some(tag),
            Ok(_) => None,
            Err(fault) => {
                self.const_fault(&fault, "the kind of an `analysis`");
                return None;
            }
        };
        let items = self.state.design.language_items();
        let named = [
            (LanguageItem::AnalysisDc, ValueAnalysisKind::Dc),
            (LanguageItem::AnalysisTransient, ValueAnalysisKind::Transient),
            (LanguageItem::AnalysisAc, ValueAnalysisKind::Ac),
            (LanguageItem::AnalysisNoise, ValueAnalysisKind::Noise),
        ]
        .into_iter()
        .find(|(item, _)| items.declaration(*item).and_then(|variant| EnumLayout::variant_tag(self.state.design, variant)) == tag)
        .map(|(_, kind)| kind);
        if named.is_none() {
            self.internal_error("the kind of an `analysis` folded to no variant of `Analysis`");
        }
        named
    }

    /// A `limit` read as a value: its node where the call stands, over the potential of the branch it names. Below the top of the
    /// block `site_shadow.rs` moves the node there, `enabled` where the call is reached (§14.7.4, §14 rule 9). Read outside an
    /// `analog` block, which is at the accepted solution, it is that potential: the limited iterate is the unlimited one (§14.7.5).
    fn lower_limit(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        if !scope.analog.in_analog_block {
            return self.called_branch_potential(scope, expr);
        }
        // a loop that stays a loop reads a site once per iteration, and a site has one result per solve (§14.7.5a, `E0416`);
        // the loop an inlined call that leaves early runs its body in runs it once
        if scope.values.loops.len() > scope.values.inline_exits.len() {
            let call = self.site_called_at(scope, MarkedSite::Limit(scope.analog.limits.len() as u32), expr);
            self.refuse_repeated(Some(call));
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
        self.mark_site(node, self.site_called_at(scope, MarkedSite::Limit(site), expr));
        Some(node)
    }

    /// An `ac_stim` read as a value: its node where the call stands. It needs no enable, since a term in an arm not taken does
    /// not read the stimulus. Read outside an `analog` block, which is at the accepted solution, a stimulus is its large-signal
    /// value, 0 (§14.3.1); so it is in a copy of the code of a signal (`reach/signal_copies.rs`).
    fn lower_stimulus(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, args: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        if !scope.analog.in_analog_block || self.state.analog.copies_a_signal {
            return Some(self.emit(Expression::Real(piperine_ir::IrReal::new(0.0)), ty, origin));
        }
        let [magnitude, rest @ ..] = args else { return None };
        let site = scope.analog.stimuli.len() as u32;
        // the first site is the analysis `ac`; a later one is numbered, since the transpiler prints a site by its name
        let name = if site == 0 { "ac".to_string() } else { format!("ac{site}") };
        scope.analog.stimuli.push(AnalogSite { name, origin: origin.clone(), enabled: None });
        let magnitude = self.values().lower_expression(scope, *magnitude)?;
        // the phase is the payload of the `Option` input it was given as; left out or `None`, it is 0 (§14.3.1)
        let phase = match rest {
            [phase, ..] => self.values().payload_or_zero(scope, *phase)?,
            [] => None,
        };
        let stimulus = self.emit(Expression::Stimulus { site, magnitude, phase }, ty, origin);
        self.mark_site(stimulus, self.site_called_at(scope, MarkedSite::Stimulus(site), expr));
        Some(stimulus)
    }

    /// When `expr`, a statement of a block, is `bound_step(dt)` (§14.10): the call appended to `out`, marked, so that
    /// `site_shadow.rs` puts the `BoundStep` at the top of the block, under the conditions the call is reached through
    /// (§14.10.2). `Some(false)` after a diagnostic, `None` for any other expression.
    pub(in crate::elaboration) fn lower_bound_step(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, expr: BodyExpressionId) -> Option<bool> {
        let expr = self.state.design.inside_parentheses(expr);
        let node = self.state.design.expression_node(expr).clone();
        let BodyExpressionKind::Call { arguments: args, .. } = &node.kind else { return None };
        if self.state.types.core_item(expr) != Some(LanguageItem::BoundStep) {
            return None;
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
        let marked = self.marked_call(self.site_called_at(scope, MarkedSite::BoundStep(site), expr), vec![value], None, origin);
        out.push(self.statement(piperine_ir::Statement::Expression(marked)));
        Some(true)
    }

    /// A node argument: a port or signal of the body, or ground; parentheses around it name the same node (`v((x))`).
    pub(in crate::elaboration) fn lower_terminal(&mut self, scope: &ElaboratorScope, arg: BodyExpressionId) -> Option<Terminal> {
        let arg = self.digital().written_element(scope, arg);
        // `None` in the place of a probe's second node is the reference (§14.1)
        if self.state.design.names_none(arg) {
            return Some(Terminal::Ground);
        }
        if self.is_optional_node(self.typed(arg).as_ref()) {
            return self.optional_terminal(scope, arg);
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
                    self.broken_invariant(file, node.span, "a field of an element of an array of bundles that is no node reached lowering");
                    None
                });
            }
            return self.structure().reached_terminal(scope, arg);
        }
        if let BodyExpressionKind::Index { .. } = &node.kind {
            // one node of an array of nodes: its index folds, per iteration of an unrolled loop (CV-26)
            return self.digital().node_element(scope, arg)?.or_else(|| {
                self.broken_invariant(file, node.span, "an index of a value that is no array of nodes reached lowering");
                None
            });
        }
        let BodyExpressionKind::Path(path) = &node.kind else {
            self.broken_invariant(file, node.span, "a node argument that is not a name reached lowering");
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
            PomResolution::Declaration(decl) if let Some(bound) = self.named_hardware(scope, decl) => self.lower_terminal(scope, bound),
            // a name of an array pattern is the node of the array the caller named
            PomResolution::Declaration(decl) if let Some(node) = scope.digital.element_nodes.get(&decl).copied() => Some(node),
            // a node declared in generation: the iteration's element, or the arm was not elaborated (`generation.rs`)
            PomResolution::Declaration(decl) if self.state.structure.generated.of(decl).is_some_and(|iterations| iterations.is_empty() || self.state.types.node_array(decl).is_some()) && matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Signal(_)) => {
                if self.state.structure.generated.of(decl).is_some_and(Vec::is_empty) {
                    self.structure().refer_outside_generation(file, node.span, decl, None);
                    return None;
                }
                self.digital().node_element(scope, arg)?.or_else(|| {
                    self.broken_invariant(file, node.span, "a generated node outside the generation that declares it, without an index reached lowering");
                    None
                })
            }
            PomResolution::Declaration(decl) => match self.structure().frame_node(scope.values.frame, decl) {
                Some(terminal) => Some(terminal),
                None => {
                    self.broken_invariant(file, node.span, "a name that is not a node of this module reached lowering");
                    None
                }
            },
            PomResolution::Ground => Some(Terminal::Ground),
            _ => {
                self.broken_invariant(file, node.span, "a node argument that is not a node reached lowering");
                None
            }
        }
    }
}
