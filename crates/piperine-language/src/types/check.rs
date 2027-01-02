//! The declaration worklist: from the top module, every module it places, every function it
//! calls and every constant it reads is checked once, in first-reach order.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::evaluation::{ConstPosition, DemandChain};

use crate::refusal::{Refusal, RefusedForm};
use crate::msl::{Diagnostic, Span};
use crate::pom::{DeclarationId, DeclarationKind, Design, DesignDiagnostic, BodyExpressionId, FileId};

use super::attributes::AttributeCatalogue;
use super::generics::tables::GenericsTables;
use super::analog::tables::AnalogTables;
use super::carrier::tables::CarrierTables;
use super::module::tables::ModuleTables;
use super::value::tables::ValueTables;
use super::value::ExpressionTyping;
use super::carrier::CarrierTyping;
use super::analog::AnalogTyping;
use super::module::ModuleTyping;
use super::traits::TraitTyping;
use super::generics::GenericsSolver;
use super::generics::instance_limit::InstanceLimit;
use super::pattern::PatternTyping;
use super::discarded_values::DiscardedValues;
use super::stage::{PositionJudge, PositionSites, StageInference, StructuralParams, StructuralSites};
use super::{CheckedType, Types};

/// Where the expression being checked is written: the §14 table allows a core primitive by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TypeCheckContext {
    /// A module body.
    Module,
    /// An `analog` block.
    Analog,
    /// A reaction body (`on ev { .. }`).
    Reaction,
    /// A `fn` or a closure.
    Function,
    /// A const context (§8.1.21): a param default, a `where`, a `const` initializer.
    Const,
}



/// One pass over the reachable set: the state it fills and the declarations it still has to check. Everything it learns
/// goes into the tables of [`CheckState`]; the design is only read.
pub(super) struct Checker<'d> {
    /// The design, the diagnostics, and one table per concern.
    pub(super) state: CheckState<'d>,
    /// The declarations reached and not checked yet.
    worklist: DeclarationWorklist,
    /// Whether this check judges the declarations themselves (the crate check and the pass of its own a top starts), where an
    /// alias's block is checked; the check of a top types an alias's bindings at each placement through it.
    judges_declarations: bool,
}

/// Everything one check holds, one table per concern: what a form of one concern learns is read from that concern's
/// table, and what the elaborator reads afterwards is the result.
pub(super) struct CheckState<'d> {
    /// The design being checked, only read.
    pub(super) design: &'d Design,
    /// What the check has reported so far.
    pub(super) diagnostics: Diagnostics,
    /// The state of value expressions (§1.5, §3): the declaration and the place being checked, the control flow, the
    /// locals, closures, structs and enums.
    pub(super) values: ValueTables,
    /// The state of module bodies (§8): `let`s, placements, reads through templates, node choices, records.
    pub(super) modules: ModuleTables,
    /// The state of analog behaviour (§14): continuity and derivatives.
    pub(super) analog: AnalogTables,
    /// The state of discrete carriers (§12, §13): what the module drives and the definitions being checked.
    pub(super) carriers: CarrierTables,
    /// The state of generic items (§3.8): the item and the substitutions under which signatures are typed.
    pub(super) generics: GenericsTables,
    /// The traits and `impl`s of the design (§3.7), built once.
    pub(super) traits: std::rc::Rc<super::ImplTable<'d>>,
    /// Method lookup over `traits` (§3.7.8), built once with the crates each crate sees.
    pub(super) lookup: std::rc::Rc<super::MethodLookup<'d>>,
    /// The literal variables of the check (§1.4.4): the open types of unsuffixed float and integer literals, kept across the
    /// declarations a declaration checks ahead.
    pub(super) literals: super::value::literal_variables::LiteralVariables,
    /// The expressions standing at a position of T1 (Appendix B.2.1), which the judge of the positions reads once every
    /// declaration is typed.
    pub(super) positions: PositionSites,
    /// The tables the elaborator reads once the check is done: types, callees, layouts, instantiations.
    pub(super) result: Types<'d>,
}

/// The reached declarations, each checked once, in first-reach order.
#[derive(Default)]
struct DeclarationWorklist {
    /// The declarations already put on the queue.
    queued: BTreeSet<DeclarationId>,
    /// The declarations already checked, so one reached ahead of the queue (`check_ahead`) is not
    /// checked twice.
    checked: BTreeSet<DeclarationId>,
    /// The declarations reached and waiting to be checked.
    queue: VecDeque<DeclarationId>,
    /// The declarations whose check is open, outermost first: a demand that reaches one of them depends on itself.
    open: Vec<DeclarationId>,
    /// The declarations each check reached, by the declaration checked: what a demand of it demands in turn.
    reached_from: BTreeMap<DeclarationId, Vec<DeclarationId>>,
    /// The declarations demanded already, with everything they reach: a demand of one again is done.
    answered: BTreeSet<DeclarationId>,
    /// The demands under way, outermost first, after the open checks: the rest of the chain a demand that reaches itself names.
    demand_path: Vec<DeclarationId>,
}

/// The diagnostics a check reports, one per construct.
#[derive(Default)]
pub(super) struct Diagnostics {
    /// The diagnostics reported so far, in report order.
    pub(super) list: Vec<DesignDiagnostic>,
    /// The spans already reported: one diagnostic per construct.
    pub(super) reported_spans: BTreeSet<(FileId, usize, usize)>,
    /// The warnings (§0.2), in report order. They are no refusal, so [`Diagnostics::count`] does not count them.
    pub(super) warnings: Vec<DesignDiagnostic>,
    /// The spans already warned about, by code: one warning per construct.
    pub(super) warned_spans: BTreeSet<(FileId, usize, usize, String)>,
}

impl<'d> CheckState<'d> {
    /// The empty state of a check of `design`.
    fn new(design: &'d Design) -> Self {
        let traits = super::ImplTable::new(design);
        let lengths = traits.written_lengths();
        if lengths.is_empty() {
            return Self::over(design, traits);
        }
        // the lengths the headers write (`impl Bit<[bool; W]>`) are evaluated by a check of their own, whose faults the check of
        // the `impl` says again
        let mut reader = Checker { state: Self::over(design, traits.clone()), worklist: DeclarationWorklist::default(), judges_declarations: false };
        let numbers = lengths.into_iter().filter_map(|length| reader.expressions().fold_integer(length, ConstPosition::ArrayLength).map(|number| (length, number))).collect();
        Self::over(design, traits.with_lengths(&numbers))
    }

    /// The empty state of a check of `design` that reads its traits and `impl`s in `traits`.
    fn over(design: &'d Design, traits: super::ImplTable<'d>) -> Self {
        let traits = std::rc::Rc::new(traits);
        CheckState {
            design,
            diagnostics: Diagnostics::default(),
            values: ValueTables::default(),
            modules: ModuleTables::default(),
            analog: AnalogTables::new(design),
            carriers: CarrierTables::default(),
            generics: GenericsTables::default(),
            traits: std::rc::Rc::clone(&traits),
            lookup: std::rc::Rc::new(super::MethodLookup::new(design, std::rc::Rc::clone(&traits))),
            literals: Default::default(),
            positions: PositionSites::default(),
            result: Types::empty(design, std::rc::Rc::clone(&traits)),
        }
    }
}

impl<'d> Checker<'d> {
    /// A check of `design` with nothing reached yet.
    pub(super) fn new(design: &'d Design) -> Self {
        Checker { state: CheckState::new(design), worklist: DeclarationWorklist::default(), judges_declarations: false }
    }

    /// The view that types value expressions.
    pub(super) fn expressions(&mut self) -> ExpressionTyping<'_, 'd> {
        ExpressionTyping::new(self)
    }

    /// The view that types patterns.
    pub(super) fn patterns(&mut self) -> PatternTyping<'_, 'd> {
        PatternTyping::new(self)
    }

    /// The view that solves generic items.
    pub(super) fn generics(&mut self) -> GenericsSolver<'_, 'd> {
        GenericsSolver::new(self)
    }

    /// The view that judges traits and `impl`s.
    pub(super) fn trait_typing(&mut self) -> TraitTyping<'_, 'd> {
        TraitTyping::new(self)
    }

    /// The view that types module bodies.
    pub(super) fn modules(&mut self) -> ModuleTyping<'_, 'd> {
        ModuleTyping::new(self)
    }

    /// The view that types analog behaviour.
    pub(super) fn analog(&mut self) -> AnalogTyping<'_, 'd> {
        AnalogTyping::new(self)
    }

    /// The view that types discrete carriers.
    pub(super) fn carriers(&mut self) -> CarrierTyping<'_, 'd> {
        CarrierTyping::new(self)
    }

    /// `E0904` for every attribute of the design that Appendix A.1 does not allow where it is written.
    fn report_misplaced_attributes(&mut self) {
        for misplaced in AttributeCatalogue::misplaced(self.state.design) {
            self.coded(misplaced.file, "E0904", misplaced.span, misplaced.message, "an attribute A.1 does not allow here");
        }
    }

    /// Check `top` and everything it reaches: the table, which holds the warnings, or the errors with the warnings, in
    /// source order.
    pub(super) fn run(mut self, top: DeclarationId) -> Result<Types<'d>, Vec<DesignDiagnostic>> {
        self.report_misplaced_attributes();
        self.reach(top);
        self.drain();
        DiscardedValues::new(&mut self).judge_blocks();
        let settled = self.state.literals.settled();
        self.state.result.settle_float_widths(&settled);
        self.state.result.settled_literals = super::Substitution::new();
        let headers = Checker::new(self.state.design).every_impl_header();
        self.state.result.adopt_impl_headers(headers);
        for found in Checker::new(self.state.design).declaration_diagnostics() {
            self.report(found.file, found.diagnostic);
        }
        self.modules().report_unread_template_locals();
        self.modules().judge_node_choices();
        PositionJudge::new(&mut self).judge();
        if !self.state.diagnostics.list.is_empty() {
            let mut found = std::mem::take(&mut self.state.diagnostics.warnings);
            found.append(&mut self.state.diagnostics.list);
            Self::in_source_order(&mut found);
            return Err(found);
        }
        Ok(self.judge_structure())
    }

    /// The result of a check that reported no error: the stage of each expression, the params that decide the structure
    /// of a body, and what the check kept on the way.
    fn judge_structure(self) -> Types<'d> {
        let typed: Vec<BodyExpressionId> = (0..self.state.result.expressions.len()).map(|i| BodyExpressionId(i as u32)).filter(|e| self.state.result.expressions[e.index()].is_some()).collect();
        let stages = StageInference::new(self.state.design, &self.state.result, self.state.analog.bindings()).of_every(typed);
        let mut roots = self.state.positions.structural_roots().to_vec();
        let sites = StructuralSites::new(self.state.design, &self.state.result, self.state.positions.given_inputs());
        roots.extend(sites.roots());
        let optional_inputs = sites.optional_inputs();
        let reader = StructuralParams::new(self.state.design, &self.state.result, &stages, self.state.analog.bindings());
        let read = reader.of_positions(&roots, self.state.positions.template_heads());
        let needed: Vec<BodyExpressionId> = roots.iter().chain(self.state.positions.bound_values()).copied().collect();
        let defaults: Vec<BodyExpressionId> = self.state.positions.default_owners().keys().copied().collect();
        let instance_reads = reader.instance_reads(&needed, &defaults);
        let template_params = reader.of_template_heads(self.state.positions.template_heads());
        let mut warnings = self.state.diagnostics.warnings;
        Self::in_source_order(&mut warnings);
        let mut result = self.state.result;
        result.warnings = warnings;
        result.folded_lengths = super::folded_lengths::FoldedLengths::of_a_settled_check();
        // the largest type of an item was read while some of its expressions had none
        result.counted_parts = super::type_parts::CountedParts::default();
        result.stages = stages;
        result.structural_params = read.all();
        result.variant_structural_params = read.variant_alone();
        result.template_params = template_params;
        result.instance_reads = instance_reads;
        result.assigned = self.state.values.into_assigned();
        // whether an optional input of a core module is given is read by the evaluator over the checked design (row 15 †)
        let deciding = StructuralParams::new(self.state.design, &result, &result.stages, self.state.analog.bindings()).deciding_presence(&result, &optional_inputs);
        // whether an optional is given may be decided by the value of a param, which is then read whole
        result.variant_structural_params.retain(|param| !deciding.contains(param));
        result.structural_params.extend(deciding);
        // every other rule has marked its params: what the default of one fixed at elaboration reads is fixed too (§8.1.2)
        let by_defaults = StructuralParams::new(self.state.design, &result, &result.stages, self.state.analog.bindings()).of_fixed_defaults(self.state.positions.default_owners());
        for param in &by_defaults.whole {
            result.variant_structural_params.remove(param);
        }
        let by_variant = by_defaults.variant_alone().into_iter().filter(|param| !result.structural_params.contains(param)).collect::<Vec<_>>();
        result.variant_structural_params.extend(by_variant);
        result.structural_params.extend(by_defaults.all());
        result
    }

    /// Check every declaration of `items`, and what they reach, and keep only the diagnostics, in
    /// source order: the errors and the warnings of the whole-model check (`crate_check.rs`), which builds no table.
    pub(super) fn run_model(mut self, items: &[DeclarationId]) -> (Vec<DesignDiagnostic>, Vec<DesignDiagnostic>) {
        self.judges_declarations = true;
        self.report_misplaced_attributes();
        for item in items {
            self.reach(*item);
        }
        self.drain();
        DiscardedValues::new(&mut self).judge_blocks();
        PositionJudge::new(&mut self).judge();
        InstanceLimit::new(&mut self).judge_recorded();
        self.generic_lists_of_types();
        self.expressions().judge_constant_values();
        let mut warnings = std::mem::take(&mut self.state.diagnostics.warnings);
        Self::in_source_order(&mut warnings);
        (self.sorted_diagnostics(), warnings)
    }

    /// The diagnostics of the declarations written outside `std` that are judged whether or not a top reaches them, as the
    /// whole-model check holds them: the rules of §3.1 and §3.7 for every `impl` (overlap among them) and the block of every
    /// alias (§8.6.4), the arrays of every generic instance written (Appendix C.2.1), the generic parameter list of every type (§3.8) and
    /// the value of every `const` (§3.9). Such a fault is one of the design, not of one
    /// top; a checker of its own judges them, so the table of the top lists nothing they read.
    fn declaration_diagnostics(mut self) -> Vec<DesignDiagnostic> {
        self.judges_declarations = true;
        for index in 0..self.state.design.declaration_count() {
            let decl = DeclarationId(index as u32);
            if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Impl(_) | DeclarationKind::Alias(_)) && !self.state.design.is_declared_in_std(decl) {
                self.reach(decl);
            }
        }
        for constant in self.expressions().constants_with_one_value() {
            self.reach(constant);
        }
        self.drain();
        self.generic_lists_of_types();
        DiscardedValues::new(&mut self).judge_blocks();
        InstanceLimit::new(&mut self).judge_written();
        self.expressions().judge_constant_values();
        self.sorted_diagnostics()
    }

    /// The header of every trait `impl` of the design, what a bare use of every trait stands for, and what the bounds of its parameters write, reached or not, read by a checker of their
    /// own so the table of the top reaches nothing more: the elaborator chooses among all the `impl`s that apply to a type, so
    /// what it reads may not depend on which ones the check of the top happened to reach.
    pub(super) fn every_impl_header(mut self) -> Types<'d> {
        for index in 0..self.state.design.declaration_count() {
            let decl = DeclarationId(index as u32);
            if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Impl(_) | DeclarationKind::Trait(_)) {
                crate::types::generics::bounds::BoundCheck::new(&mut self).record_impl_header(decl);
            }
        }
        let settled = self.state.literals.settled();
        self.state.result.settle_float_widths(&settled);
        self.state.result
    }

    /// The generic parameter list of every struct, enum and trait keeps the rules of §3.8, used or not. A use of one reads the
    /// list where it is written, and the check of its declaration does not, so their lists are judged here.
    fn generic_lists_of_types(&mut self) {
        for index in 0..self.state.design.declaration_count() {
            let decl = DeclarationId(index as u32);
            let data = self.state.design.declaration_data(decl);
            if data.generics_span.is_some() && matches!(data.kind, DeclarationKind::Struct(_) | DeclarationKind::Enum(_) | DeclarationKind::Trait(_)) {
                self.generics().generic_signature(decl);
            }
        }
    }

    /// Check the worklist until it is empty, and with it the hand-written layout of every type the check of a top used; then the conflicts between definitions and the coercions of a closure that captures to a
    /// function pointer, which wait for every value of the check.
    fn drain(&mut self) {
        loop {
            while let Some(decl) = self.worklist.queue.pop_front() {
                self.declaration(decl);
            }
            // a check that judges declarations is seeded with the ones it judges, every `impl` among them
            let reprs = !self.judges_declarations && self.trait_typing().reach_hand_written_reprs();
            if !self.modules().reach_instance_defaults() && !reprs {
                break;
            }
        }
        self.modules().record_conflicts();
        self.expressions().refuse_capturing_pointers();
    }

    /// The diagnostics so far, in source order.
    fn sorted_diagnostics(self) -> Vec<DesignDiagnostic> {
        let mut diagnostics = self.state.diagnostics.list;
        Self::in_source_order(&mut diagnostics);
        diagnostics
    }

    /// Orders diagnostics by file and then by the start of their primary span.
    fn in_source_order(diagnostics: &mut [DesignDiagnostic]) {
        diagnostics.sort_by_key(|d| (d.file, d.diagnostic.span().start));
    }

    /// Run `body` with `context` as the place being checked, then restore the one outside.
    pub(super) fn within<R>(&mut self, context: TypeCheckContext, body: impl FnOnce(&mut Self) -> R) -> R {
        let outer = self.state.values.replace_context(context);
        let result = body(self);
        self.state.values.set_context(outer);
        result
    }

    /// The declaration whose check is the innermost one open.
    pub(super) fn innermost_open(&self) -> Option<DeclarationId> {
        self.worklist.open.last().copied()
    }

    /// Put a declaration on the worklist the first time it is reached.
    pub(super) fn reach(&mut self, decl: DeclarationId) {
        if let Some(reaching) = self.worklist.open.last() {
            self.worklist.reached_from.entry(*reaching).or_default().push(decl);
        }
        if self.worklist.queued.insert(decl) {
            self.state.result.reached.push(decl);
            self.worklist.queue.push_back(decl);
            // a function of an `impl` brings its `impl` along: the declaration rules of the block and the types it writes
            // (the arguments of its trait) are judged once, wherever a function of it is first reached
            if let Some(owner) = self.state.design.declaration_data(decl).parent.filter(|owner| matches!(self.state.design.declaration_data(*owner).kind, DeclarationKind::Impl(_))) {
                self.reach(owner);
            }
        }
    }

    /// Check `module` now, out of queue order, when it is not checked yet: a read of a child's
    /// `let` needs the type of its value (`reach/fields.rs`). The state of the declaration being checked
    /// is set aside and restored; a module already checked (or being checked) is left alone.
    pub(super) fn check_ahead(&mut self, module: DeclarationId) {
        if self.worklist.checked.contains(&module) {
            return;
        }
        self.reach(module);
        let (carriers, modules) = (self.state.carriers.save(), self.state.modules.save());
        let saved = self.state.values.save();
        self.declaration(module);
        self.state.values.restore(saved);
        self.state.carriers.restore(carriers);
        self.state.modules.restore(modules);
    }

    /// Check one declaration of the worklist, once: a module, a function, a constant, a type, an alias or an `impl`; nothing else is reached.
    fn declaration(&mut self, decl: DeclarationId) {
        if !self.worklist.checked.insert(decl) {
            return;
        }
        self.worklist.open.push(decl);
        self.state.values.begin_declaration(decl);
        let literals = self.state.literals.mark();
        let outer_parameters = self.state.literals.enter_declaration(self.generic_parameters_of(decl));
        match &self.state.design.declaration_data(decl).kind {
            DeclarationKind::Module(_) => self.modules().module(decl),
            DeclarationKind::Fn(_) => self.expressions().function(decl),
            DeclarationKind::Const(_) => self.expressions().constant(decl),
            DeclarationKind::Impl(_) => self.trait_typing().coherence(decl),
            // a struct and an enum are typed where they are declared, used or not (VIS-03): its fields, variants, derives and repr
            DeclarationKind::Struct(_) | DeclarationKind::Enum(_) => self.expressions().declared_type(decl),
            // an alias's block is checked where it is declared (§8.6.4); its bindings are typed again at each placement and
            // template written through it, with the arguments given there (§8.6.6, §8.6.9)
            DeclarationKind::Alias(_) if self.judges_declarations => self.modules().alias_declaration(decl),
            DeclarationKind::Alias(_) => {}
            // no name reads any other declaration as a value, and the parser refuses an item where the grammar does not place it
            other => self.unreachable_declaration(decl, RefusedForm::declaration_name(other)),
        }
        self.expressions().report_uncalled_closures();
        self.modules().settle_counts();
        self.expressions().close_literals(literals);
        self.state.literals.leave_declaration(outer_parameters);
        self.worklist.open.pop();
    }

    /// Demand the check of `decl` now, and of every function and constant its check reaches, before an evaluation reads
    /// them (P3.2): a length or a const argument the checker evaluates calls what it calls fully typed. `Err` with the chain
    /// when the demand reaches a declaration whose own check is still open: the value depends on itself (§1.2.3, `E0188`). An open
    /// `impl` is no value: its rules read a constant it gives (`[bool; Self::WIDTH]` of its trait), and that constant is demanded itself.
    pub(super) fn demand(&mut self, decl: DeclarationId) -> Result<(), DemandChain> {
        if self.worklist.open.contains(&decl) {
            if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Impl(_)) {
                return Ok(());
            }
            let path: Vec<DeclarationId> = self.worklist.open.iter().chain(&self.worklist.demand_path).copied().collect();
            return DemandChain::closed_by(&path, decl).map_or(Ok(()), Err);
        }
        if !self.worklist.answered.insert(decl) {
            return Ok(());
        }
        self.check_ahead(decl);
        let reached = self.worklist.reached_from.get(&decl).cloned().unwrap_or_default();
        self.worklist.demand_path.push(decl);
        let reads: Vec<DeclarationId> = reached.into_iter().filter(|next| self.evaluation_reads(*next)).collect();
        let answer = reads.into_iter().try_for_each(|next| self.demand(next));
        self.worklist.demand_path.pop();
        answer
    }

    /// What `body` gives, with the declarations it reached while the check of the innermost open declaration ran it: what
    /// an expression typed by `body` names.
    pub(super) fn reaching<R>(&mut self, body: impl FnOnce(&mut Self) -> R) -> (R, Vec<DeclarationId>) {
        let reaching = self.worklist.open.last().copied();
        let before = reaching.and_then(|decl| self.worklist.reached_from.get(&decl)).map_or(0, Vec::len);
        let result = body(self);
        let reached = reaching.and_then(|decl| self.worklist.reached_from.get(&decl)).map_or_else(Vec::new, |all| all[before.min(all.len())..].to_vec());
        (result, reached)
    }

    /// Whether an evaluation reads the declaration `decl` when it reaches it: a function, a constant, or the `impl` a method
    /// of which it calls.
    fn evaluation_reads(&self, decl: DeclarationId) -> bool {
        matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Fn(_) | DeclarationKind::Const(_) | DeclarationKind::Impl(_))
    }

    /// The generic parameters a body of `decl` may name: its own, and those of the `impl` it is written in.
    fn generic_parameters_of(&self, decl: DeclarationId) -> Vec<DeclarationId> {
        let design = self.state.design;
        let parameters_of = |item: DeclarationId| design.declaration_data(item).children.iter().copied().filter(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::GenericParam(_))).collect::<Vec<_>>();
        let mut parameters = parameters_of(decl);
        if let Some(parent) = design.declaration_data(decl).parent.filter(|parent| matches!(design.declaration_data(*parent).kind, DeclarationKind::Impl(_))) {
            parameters.extend(parameters_of(parent));
        }
        parameters
    }

    /// `P0004` at the declaration `decl`, a `form` nothing reaches.
    fn unreachable_declaration(&mut self, decl: DeclarationId, form: &str) {
        let data = self.state.design.declaration_data(decl);
        let (file, span) = (data.file, data.span);
        self.broken_invariant(file, span, &format!("the check reached a {form}, which is no value"));
    }

    /// The file the expression `expr` is written in.
    pub(super) fn file_of_expression(&self, expr: BodyExpressionId) -> FileId {
        self.state.design.declaration_data(self.state.design.expression_node(expr).owner).file
    }

    /// One diagnostic per construct: [`Diagnostics::report`], asked of the checker by every concern.
    pub(super) fn report(&mut self, file: FileId, diagnostic: Diagnostic) {
        self.state.diagnostics.report(file, diagnostic);
    }

    /// A warning at `span` with its code `Wppnn`: [`Diagnostics::warn`].
    pub(super) fn warn(&mut self, file: FileId, code: &'static str, span: Span, message: String, label: &str) {
        self.state.diagnostics.warn(file, Diagnostic::warning(code, message, span, label));
    }

    /// A diagnostic of a rule of the specification that carries its own code: [`Diagnostics::coded`].
    pub(super) fn coded(&mut self, file: FileId, code: &'static str, span: Span, message: String, label: &str) {
        self.state.diagnostics.coded(file, code, span, message, label);
    }

    /// Refuses with `code` the const expression `expression`, whose value no fold gives. When the judge of the positions finds an
    /// `emit` or an instance in it, that is why it does not fold, and the judge's words replace these.
    pub(super) fn does_not_fold(&mut self, file: FileId, code: &'static str, expression: BodyExpressionId, message: String, label: &str) {
        let span = self.state.design.expression_node(expression).span;
        self.state.positions.note_unfolded(expression, code);
        self.coded(file, code, span, message, label);
    }

    /// `P0001` at `span`, naming `form`: [`Diagnostics::refuse`].
    pub(super) fn refuse(&mut self, file: FileId, span: Span, form: impl Into<RefusedForm>) {
        self.state.diagnostics.refuse(file, span, form);
    }

    /// `P0001` at `span`, naming `form` with `details`: [`Diagnostics::refuse_with`].
    pub(super) fn refuse_with(&mut self, file: FileId, span: Span, form: impl Into<RefusedForm>, details: impl IntoIterator<Item = String>) {
        self.state.diagnostics.refuse_with(file, span, form, details);
    }

    /// `P0004` at `span`: the check was left with no answer for `what` and nothing said why (a bug in the checker, not in
    /// the model). After another diagnostic the missing answer is that fault, said once.
    pub(super) fn broken_invariant(&mut self, file: FileId, span: Span, what: &str) {
        if self.state.diagnostics.count() == 0 {
            self.coded(file, "P0004", span, format!("internal error: {what}"), "this is a bug in the checker, not in the model");
        }
    }

    /// `E0180`: a plain type mismatch at `span`, naming both types.
    pub(super) fn mismatch(&mut self, file: FileId, span: Span, expected: &CheckedType, found: &CheckedType) {
        let (expected, found) = (expected.name(self.state.design), found.name(self.state.design));
        self.mismatch_text(file, span, &expected, &found);
    }

    /// `E0180` with the two types already written out.
    pub(super) fn mismatch_text(&mut self, file: FileId, span: Span, expected: &str, found: &str) {
        self.mismatch_coded(file, span, "E0180", expected, found);
    }

    /// A mismatch under the code of the rule that was broken; a read through an untyped template is the module concern's to
    /// report, so it is asked first. An expression that never gives a value fits any type (§1.5.16).
    pub(super) fn mismatch_coded(&mut self, file: FileId, span: Span, code: &'static str, expected: &str, found: &str) {
        if found == CheckedType::NEVER_NAME {
            return;
        }
        if self.modules().untyped_template_read(file, span, found) {
            return;
        }
        self.report(file, Diagnostic::new(code, format!("mismatched types: expected `{expected}`, found `{found}`"), span, format!("expected `{expected}`, found `{found}`")));
    }
}

impl Diagnostics {
    /// How many diagnostics are reported so far: a mark for [`Diagnostics::annotate_since`], and what a form compares before
    /// and after typing a part to know whether that part was refused.
    pub(super) fn count(&self) -> usize {
        self.list.len()
    }

    /// Whether something inside `span` of `file` is refused, by this typing of it or by an earlier one, whose diagnostic
    /// [`Diagnostics::report`] says once.
    pub(super) fn refuses_inside(&self, file: FileId, span: Span) -> bool {
        self.reported_spans.range((file, span.start, 0)..=(file, span.end, usize::MAX)).any(|(_, _, end)| *end <= span.end)
    }

    /// Appends `note` to the message of each diagnostic coded `code` reported after `mark`.
    pub(super) fn annotate_since(&mut self, mark: usize, code: &str, note: &str) {
        for reported in self.list[mark..].iter_mut().filter(|reported| reported.diagnostic.code == code) {
            reported.diagnostic.message.push_str(note);
        }
    }

    /// Gives each diagnostic of `code` reported since `mark` that has no help the line `help`.
    pub(super) fn help_since(&mut self, mark: usize, code: &str, help: &str) {
        for reported in self.list[mark..].iter_mut().filter(|reported| reported.diagnostic.code == code && reported.diagnostic.help.is_none()) {
            reported.diagnostic.help = Some(help.to_string());
        }
    }

    /// One diagnostic per construct: a second one at the same span is dropped.
    pub(super) fn report(&mut self, file: FileId, diagnostic: Diagnostic) {
        let span = diagnostic.span();
        if self.reported_spans.insert((file, span.start, span.end)) {
            self.list.push(DesignDiagnostic { file, diagnostic });
        }
    }

    /// Takes back the diagnostic of `code` reported at `span`, if there is one, so that another may be said there.
    pub(super) fn withdraw(&mut self, file: FileId, code: &str, span: Span) -> Option<DesignDiagnostic> {
        let at = self.list.iter().position(|found| {
            let primary = found.diagnostic.span();
            found.file == file && found.diagnostic.code == code && (primary.start, primary.end) == (span.start, span.end)
        })?;
        self.reported_spans.remove(&(file, span.start, span.end));
        Some(self.list.remove(at))
    }

    /// One warning per code and construct.
    pub(super) fn warn(&mut self, file: FileId, diagnostic: Diagnostic) {
        let span = diagnostic.span();
        if self.warned_spans.insert((file, span.start, span.end, diagnostic.code.to_string())) {
            self.warnings.push(DesignDiagnostic { file, diagnostic });
        }
    }

    /// Reports `diagnostic` whatever else is already reported at its span: a finding about a relation between constructs (a
    /// loop of definitions) is not the same finding as one about the construct at the span where it is shown.
    pub(super) fn report_distinct(&mut self, file: FileId, diagnostic: Diagnostic) {
        self.list.push(DesignDiagnostic { file, diagnostic });
    }

    /// A diagnostic of a rule of the specification that carries its own code.
    pub(super) fn coded(&mut self, file: FileId, code: &'static str, span: Span, message: String, label: &str) {
        self.report(file, Diagnostic::new(code, message, span, label));
    }

    /// `P0001` at `span`, naming `form`: a construct outside the supported subset.
    pub(super) fn refuse(&mut self, file: FileId, span: Span, form: impl Into<RefusedForm>) {
        self.report(file, Refusal::of(form).diagnostic(span));
    }

    /// `P0001` at `span`, naming `form` with `details` for the `{}` of its words.
    pub(super) fn refuse_with(&mut self, file: FileId, span: Span, form: impl Into<RefusedForm>, details: impl IntoIterator<Item = String>) {
        let refusal = details.into_iter().fold(Refusal::of(form), Refusal::with_detail);
        self.report(file, refusal.diagnostic(span));
    }
}
