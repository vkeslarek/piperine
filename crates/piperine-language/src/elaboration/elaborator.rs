//! The entry point and the pass order of one elaboration run: `Types::check` first, then the
//! passes over what it reached, each writing through `IrBuilder`. What every concern reads of the run (its
//! diagnostics, the types it was given, the nodes it emits, the queries of the design) is `impl Elaboration` in the
//! files below `elaborator/`.

mod analog_loop_passes;
mod analog_explicit_readers;
mod analog_explicit_elements;
mod analog_contributed_signals;
mod diagnose;
mod documented_items;
mod emitted;
mod imports;
mod intrinsic_reach;
mod iterations;
mod naming;
mod line_table;
mod origin;
mod public_items;
mod queries;
mod scope;
mod state;
mod typing;

pub(super) use intrinsic_reach::IntrinsicReach;
pub use documented_items::DocumentedItem;
pub(super) use scope::ElaboratorScope;
pub(super) use state::ElaborationState;

use piperine_ir::Terminal;
use crate::types::GenericValue;
use crate::types::CheckedType;
use crate::pom::BodyExpressionKind;
use crate::pom::BodyExpressionId;
use crate::elaboration::analog::AnalogLowering;
use crate::elaboration::digital::DigitalLowering;
use crate::elaboration::functions::FunctionLowering;
use crate::elaboration::structure::StructureLowering;
use crate::elaboration::value::ValueLowering;

use piperine_ir::{BodyId, Ir, IrBuilder};

use super::constants::{Bindings};
use super::digital::loops::DriveLoops;
use super::analog::signal_flow::SignalFlowCheck;
use super::structure::reach::demands::NestedDemands;
use super::structure::structural::{BodyKey, BodyVariants, StructuralOverrides};
use crate::msl::{Diagnostic};
use crate::pom::{DeclarationId, DeclarationKind, Design, DesignDiagnostic};
use crate::types::{Types};

/// The entry point: `Elaborator::new(&design).run("Top")`.
#[derive(Debug, Clone)]
pub struct Elaborator<'d> {
    design: &'d Design,
}

impl<'d> Elaborator<'d> {
    /// An elaborator that reads `design` without changing its authored structure.
    pub fn new(design: &'d Design) -> Self {
        Elaborator { design }
    }

    /// Elaborate `top`, a module of the root crate.
    ///
    /// The front-end and type-check diagnostics come back unchanged; an unknown top is one
    /// diagnostic naming it, and so is a top with a result (`E0811`). A discrete port of the
    /// top is a net the host drives (§5.2.3), and a node port is driven by the host source the IR
    /// gains for it (§8.1.14, `host_sources.rs`).
    pub fn run(self, top: &str) -> Result<Ir, Vec<DesignDiagnostic>> {
        self.run_with(top, &StructuralOverrides::none())
    }

    /// [`run`](Self::run) with the params a host bound before the run: a binding of a key param
    /// selects the variant of its value at that instance (`StructuralOverrides`); any other is ignored.
    pub fn run_with(self, top: &str, overrides: &StructuralOverrides) -> Result<Ir, Vec<DesignDiagnostic>> {
        self.run_with_statistics(top, overrides).0
    }

    /// [`run_with`](Self::run_with), and what the run cost ([`RunStatistics`]).
    pub fn run_with_statistics(self, top: &str, overrides: &StructuralOverrides) -> (Result<Ir, Vec<DesignDiagnostic>>, RunStatistics) {
        let mut statistics = RunStatistics::default();
        let types = match Types::check(self.design, top) {
            Ok(types) => types,
            Err(diagnostics) => return (Err(diagnostics), statistics),
        };
        let top_decl = types.reached()[0];
        // the reads the text names through children of children are the demands of the first run (`reach/seed.rs`); a run that meets
        // one its tables lack (a hop through a type-parameter template) says so, and is made again with it
        // (`reach/demands.rs`)
        let mut demands = NestedDemands::known(Elaboration::new(self.design, &types, overrides.clone(), NestedDemands::default()).structure().static_demands());
        loop {
            let (result, found) = Elaboration::new(self.design, &types, overrides.clone(), demands).run(top_decl, &mut statistics);
            statistics.passes += 1;
            if !found.has_wanted() {
                return (result, statistics);
            }
            demands = found.learned();
        }
    }
}

/// What one run of the [`Elaborator`] cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RunStatistics {
    /// How many times the design was elaborated: one, plus one for each run that met a read through a child of a child its tables
    /// lacked (a hop through a type-parameter template, `reach/demands.rs`) or a `let` a reader cannot compute
    /// (`reach/published_lets.rs`), or an explicit node of an operator that a reader of a child's value reaches; zero when the type check refused the design.
    pub passes: usize,
    /// How many statements the inputs of the sites of the `analog` blocks added, written again ahead of the arm or the inlined call
    /// their site stands in (§14 rule 9): at most one for each statement of the source.
    pub shadow_statements: usize,
    /// How many statements the passes that differentiate added: at most one for each statement and variable of a `ddx` (§14.2.3).
    pub tangent_statements: usize,
    /// How many def-use tables of `analog` blocks the runs built for reads of `inst.analog.name`: one for each block read, in
    /// each run (`reach/block_dependencies.rs`).
    pub dependency_tables: usize,
    /// How many statements the slices of those blocks kept, all together: the work of their backward work lists.
    pub slice_steps: usize,
}

/// One run: its state and the order of its passes. A concern's lowering is a view of it (`values`, `functions`, `analog`,
/// `digital`, `structure`); what every concern reads of the run is `impl Elaboration` in the files below `elaborator/`.
pub(super) struct Elaboration<'d, 't> {
    /// The inputs of the run, the IR being built, and one table per concern.
    pub(super) state: ElaborationState<'d, 't>,
}

impl<'d, 't> Elaboration<'d, 't> {
    /// The view that lowers functions.
    pub(super) fn functions(&mut self) -> FunctionLowering<'_, 'd, 't> {
        FunctionLowering::new(self)
    }

    /// The view that lowers discrete code.
    pub(super) fn digital(&mut self) -> DigitalLowering<'_, 'd, 't> {
        DigitalLowering::new(self)
    }

    /// The view that lowers module structure.
    pub(super) fn structure(&mut self) -> StructureLowering<'_, 'd, 't> {
        StructureLowering::new(self)
    }

    /// The view that lowers analog code.
    pub(super) fn analog(&mut self) -> AnalogLowering<'_, 'd, 't> {
        AnalogLowering::new(self)
    }

    /// The view that lowers value code.
    pub(super) fn values(&mut self) -> ValueLowering<'_, 'd, 't> {
        ValueLowering::new(self)
    }

    /// A run over `design`, typed as `types`, with the params the host bound (`overrides`) and the reads through a child
    /// of a child the runs before it found (`demands`).
    fn new(design: &'d Design, types: &'t Types<'d>, overrides: StructuralOverrides, demands: NestedDemands) -> Self {
        Elaboration { state: ElaborationState::new(design, types, overrides, demands) }
    }

    /// Copies the wide integer constants the evaluator made into the IR, in handle order, so each
    /// `Constant::Wide` and `Expr::Wide` the elaboration emitted names the entry it was made as
    /// (`consts/numbers.rs`).
    fn sync_wides(&mut self) {
        for data in self.state.constants.take_new_wides() {
            self.state.builder.wide(data);
        }
    }

    /// The run, and its demands with those it found that its tables did not hold (`reach/demands.rs`): when there are any, the
    /// result is not the run's and the caller runs again with them. What the run cost is added to `statistics`.
    fn run(mut self, top: DeclarationId, statistics: &mut RunStatistics) -> (Result<Ir, Vec<DesignDiagnostic>>, NestedDemands) {
        let result = self.elaborate(top);
        statistics.dependency_tables += self.state.structure.blocks.tables_built();
        statistics.slice_steps += self.state.structure.blocks.slice_steps();
        statistics.shadow_statements += self.state.statistics.shadow_statements;
        statistics.tangent_statements += self.state.statistics.tangent_statements;
        (result, std::mem::take(&mut self.state.structure.nested_demands))
    }

    /// The passes of one run.
    fn elaborate(&mut self, top: DeclarationId) -> Result<Ir, Vec<DesignDiagnostic>> {
        if self.analog().refuse_top_with_result(top) {
            return Err(std::mem::take(&mut self.state.diagnostics));
        }
        self.state.structure.top = Some(top);
        // A module with a result gets no body: its code is lowered in each body that places it (`hoist.rs`). Its natures are still
        // the IR's before any body.
        let reached: Vec<DeclarationId> = self.state.types.reached().iter().copied().filter(|d| matches!(&self.state.design.declaration_data(*d).kind, DeclarationKind::Module(_))).collect();
        let modules: Vec<DeclarationId> = reached.iter().copied().filter(|d| !matches!(&self.state.design.declaration_data(*d).kind, DeclarationKind::Module(m) if m.return_type.is_some())).collect();
        // a generic module has no body of its own: each instance a placement makes is one (`generic_bodies.rs`)
        let with_generic = modules.clone();
        let modules: Vec<DeclarationId> = modules.into_iter().filter(|m| !self.structure().is_generic_module(*m)).collect();
        self.prepare_bodies(&reached, &modules, &with_generic);
        // An unkeyed module keeps the id of its place in first-reach order; a keyed module's
        // variants take the ids after them, on request.
        let unkeyed: Vec<DeclarationId> = modules.iter().copied().filter(|m| self.state.structure.keys.of(*m).is_empty()).collect();
        self.state.structure.body_ids = unkeyed.iter().enumerate().map(|(k, m)| (*m, BodyId(k as u32))).collect();
        self.state.structure.body_variants = BodyVariants::starting_at(unkeyed.len() as u32);
        self.analog().lower_natures(&reached);
        for module in &unkeyed {
            if let Some(id) = self.state.structure.body_ids.get(module).copied() {
                self.structure().lower_body(*module, &Bindings::new(), BodyKey::unkeyed(*module), id);
            }
        }
        self.structure().lower_pending_bodies();
        self.structure().pad_child_nodes();
        let top_instance = self.structure().place_top(top);
        // a body variant the placement asked for after the first padding (the top's own, keyed by a host override) is padded too
        self.structure().pad_child_nodes();
        self.digital().build_resolvers();
        let reprs = self.values().lower_hand_written_reprs();
        self.functions().add_functions();
        self.values().set_hand_written_reprs(reprs);
        // the arguments of an instance nest as deep as the chain of instances does
        crate::stack::Stack::wide(|| self.hold_what_was_deferred());
        // the last net: an elaboration that placed no top and said nothing is refused by name, never an empty `Err`
        if top_instance.is_none() && self.state.diagnostics.is_empty() {
            let (file, span) = (self.state.design.declaration_data(top).file, self.state.design.declaration_data(top).span);
            self.broken_invariant(file, span, "the elaboration of the top module placed no instance and reported nothing");
        }
        match top_instance {
            Some(instance) if self.state.diagnostics.is_empty() => {
                self.sync_wides();
                // a derive of a generic struct or enum holds at an instance where its parts have the trait (H.8 rule 6)
                self.state.builder.settle_instance_derives();
                let ir = std::mem::replace(&mut self.state.builder, IrBuilder::new()).finish(instance);
                self.state.diagnostics.extend(Self::signal_flow_diagnostics(self.state.design, top, &ir));
                self.state.diagnostics.extend(Self::loop_diagnostics(self.state.design, top, &ir));
                if !self.state.diagnostics.is_empty() {
                    return Err(std::mem::take(&mut self.state.diagnostics));
                }
                Self::well_formed(self.state.design, top, ir)
            }
            _ => Err(std::mem::take(&mut self.state.diagnostics)),
        }
    }

    /// What every body reads is found before the first is lowered: the included files, the links, the types and the
    /// params that key a body.
    fn prepare_bodies(&mut self, reached: &[DeclarationId], modules: &[DeclarationId], with_generic: &[DeclarationId]) {
        self.values().read_included_files();
        self.values().resolve_links(reached);
        self.values().find_numbered_function_types();
        self.values().build_type_arena();
        self.structure().plan_params(modules);
        self.structure().classify_module_param_keys(with_generic);
        self.structure().classify_key_params(modules, with_generic);
    }

    /// Holds what no body held in a run nothing refused so far: the obligations of the generic functions that ran only while a
    /// constant was evaluated, then every comparison of two lengths or widths that could not be made, which never passes in silence.
    /// A run refused already said why one has no value.
    fn hold_what_was_deferred(&mut self) {
        let mut held = 0;
        while self.state.diagnostics.is_empty() && let Some(instance) = self.state.types.evaluated_instance(held) {
            self.functions().discharge_evaluated(instance);
            held += 1;
        }
        if self.state.diagnostics.is_empty() {
            for DesignDiagnostic { file, diagnostic } in std::mem::take(&mut self.state.open_comparisons) {
                self.report(file, diagnostic);
            }
        }
    }

    /// The `Ir` itself when `check()` finds nothing; else one `P0004` internal-error diagnostic
    /// per broken invariant, at the top module, and no `Ir`. Never checked in debug builds only:
    /// a lowering gap must not reach the transpiler as an `Ok`.
    pub(super) fn well_formed(design: &Design, top: DeclarationId, ir: Ir) -> Result<Ir, Vec<DesignDiagnostic>> {
        let broken = ir.check();
        if broken.is_empty() {
            return Ok(ir);
        }
        let data = design.declaration_data(top);
        let span = data.name.as_ref().map_or(data.span, |n| n.span);
        Err(broken
            .iter()
            .map(|b| DesignDiagnostic {
                file: data.file,
                diagnostic: Diagnostic::new("P0004", format!("internal error: elaboration produced an ill-formed IR: {} ({} at {})", b.what, b.item, b.origin), span, "this is a bug in the elaborator, not in the model"),
            })
            .collect())
    }

    /// `E0242` for each signal-flow node of `ir` that does not have exactly one potential driver
    /// (§6 rule 2), reported at the top module and naming the node and each driver.
    fn signal_flow_diagnostics(design: &Design, top: DeclarationId, ir: &Ir) -> Vec<DesignDiagnostic> {
        let data = design.declaration_data(top);
        let (file, span) = (data.file, data.name.as_ref().map_or(data.span, |n| n.span));
        SignalFlowCheck::run(ir)
            .into_iter()
            .map(|fault| {
                let drivers = if fault.drivers.is_empty() { "none".to_string() } else { fault.drivers.join(", ") };
                let message = format!("the signal-flow node `{}` has {} potential driver(s), it takes exactly one (§6 rule 2); drivers: {drivers}", fault.node, fault.drivers.len());
                DesignDiagnostic { file, diagnostic: Diagnostic::new("E0242", message, span, "a signal-flow node with the wrong number of potential drivers") }
            })
            .collect()
    }

    /// `E0339` for each loop of undelayed drives of `ir` that the placed tree closes through a one-driver net
    /// (§8.2.3), reported at the top module and naming the drives.
    fn loop_diagnostics(design: &Design, top: DeclarationId, ir: &Ir) -> Vec<DesignDiagnostic> {
        let data = design.declaration_data(top);
        let (file, span) = (data.file, data.name.as_ref().map_or(data.span, |n| n.span));
        DriveLoops::run(ir)
            .into_iter()
            .map(|fault| {
                let message = format!("undelayed definitions of {} depend on each other across instances: a loop through one-driver carriers (§8.2.3)", fault.drives.iter().map(|drive| format!("`{drive}`")).collect::<Vec<_>>().join(", "));
                DesignDiagnostic { file, diagnostic: Diagnostic::new("E0339", message, span, "a loop of definitions") }
            })
            .collect()
    }

}

#[cfg(test)]
mod tests {
    use piperine_ir::{InstanceId, IrBuilder, ValueType};

    use super::*;
    use crate::elaboration::digital::carriers::CarrierFrame;

    #[test]
    fn an_ill_formed_ir_becomes_an_internal_error_and_no_ir() {
        let design = Design::builder().source("top.msl", "module Top() { }").build();
        let types = Types::check(&design, "Top").expect("a clean model");
        // No instance at all: the top id dangles, so `check()` has something to say.
        let ir = IrBuilder::new().finish(InstanceId(0));
        assert!(!ir.check().is_empty(), "the crafted IR must be broken");
        let err = Elaboration::well_formed(&design, types.reached()[0], ir).expect_err("no Ir");
        assert!(err.iter().all(|d| d.diagnostic.code == "P0004" && d.diagnostic.message.contains("internal error")), "{err:?}");
    }

    #[test]
    fn a_composite_constant_with_no_form_at_its_type_is_an_internal_error_not_a_panic() {
        // the checker's types never ask `constant_expression` for an array at `bool`; asked anyway, the elaborator says `P0004` at the
        // module being lowered and goes on, so the run ends with that diagnostic and no `Ir`
        let design = Design::builder().source("top.msl", "module Top() { }").build();
        let types = Types::check(&design, "Top").expect("a clean model");
        let top = types.reached()[0];
        let mut elaboration = Elaboration::new(&design, &types, StructuralOverrides::default(), NestedDemands::default());
        elaboration.state.structure.frames = vec![CarrierFrame::root(top)];
        let pair = elaboration.state.builder.aggregate(piperine_ir::AggregateData { value_type: ValueType::Array(Box::new(ValueType::F64), 2), variant: None, parts: vec![piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(1.0)); 2] });
        let origin = piperine_ir::IrOrigin { file: "top.msl".into(), line: 1, column: 1 };
        elaboration.values().constant_expression(piperine_ir::TypeConstant::Aggregate(pair), ValueType::Bool, origin);
        let codes: Vec<&str> = elaboration.state.diagnostics.iter().map(|d| d.diagnostic.code.as_ref()).collect();
        assert_eq!(codes, ["P0004"], "{:?}", elaboration.state.diagnostics);
        let found = &elaboration.state.diagnostics[0];
        assert!(found.diagnostic.message.starts_with("internal error: the composite constant") && found.file == design.declaration_data(top).file, "{found:?}");
    }
}

impl Elaboration<'_, '_> {
    /// The arguments of the call `call` as the checker bound them, those left out omitted.
    pub(in crate::elaboration) fn call_arguments(&self, call: BodyExpressionId) -> Vec<BodyExpressionId> {
        match (self.state.types.binding(call), &self.state.design.expression_node(call).kind) {
            (Some(slots), _) => slots.iter().flatten().copied().collect(),
            (None, BodyExpressionKind::Call { arguments, .. }) => arguments.iter().map(|argument| argument.value).collect(),
            (None, _) => Vec::new(),
        }
    }

    /// The expression that names an element, or a sub-array, of the array the path `path` names, and its indexes, outermost first: the
    /// path itself and no index where none is written.
    pub(in crate::elaboration) fn element_named(&self, path: BodyExpressionId) -> (BodyExpressionId, Vec<BodyExpressionId>) {
        let design = self.state.design;
        let (mut named, mut indexes, mut at) = (path, Vec::new(), path);
        while let Some(around) = design.parent_expression(at) {
            match &design.expression_node(around).kind {
                BodyExpressionKind::Index { expression, index } if *expression == at => {
                    indexes.push(*index);
                    named = around;
                }
                BodyExpressionKind::Parenthesized(_) => {}
                _ => break,
            }
            at = around;
        }
        (named, indexes)
    }
}

impl Elaboration<'_, '_> {
    /// Whether `ty` is the type of a node, or of a reference to a carrier, that may be left out.
    pub(in crate::elaboration) fn is_optional_node(&self, ty: Option<&CheckedType>) -> bool {
        ty.and_then(|ty| ty.optional_payload(self.state.design)).is_some_and(|payload| matches!(payload, CheckedType::Carrier { .. } | CheckedType::Node(_) | CheckedType::AnyNode))
    }

    /// Whether a value of type `ty` is an enum that holds a node (`Electrical?`, a `Result` of one), or has one in a part.
    pub(in crate::elaboration) fn holds_optional_node(&self, ty: Option<&CheckedType>) -> bool {
        match ty {
            Some(CheckedType::Tuple(parts)) => parts.iter().any(|part| self.holds_optional_node(Some(part))),
            Some(CheckedType::Array(element, _)) => self.holds_optional_node(Some(element)),
            Some(CheckedType::Struct(nominal)) => nominal.arguments.iter().any(|argument| matches!(argument, GenericValue::Type(held) if self.holds_optional_node(Some(held)))),
            Some(CheckedType::Enum(nominal)) => self.is_optional_node(ty) || nominal.arguments.iter().any(|argument| matches!(argument, GenericValue::Type(held) if matches!(held, CheckedType::Node(_) | CheckedType::AnyNode) || self.holds_optional_node(Some(held)))),
            _ => false,
        }
    }
}

impl Elaboration<'_, '_> {
    /// Sets the locals of the body, which `scope` holds, apart while code with a table of its own is lowered: a site that code is
    /// the first to read keeps its inputs over the body's locals ([`AnalogLowering::lower_site_inputs`]), whichever scope reads it.
    /// `false` when they are apart already, for code inside such code; the answer is given to [`Self::restore_body_locals`].
    pub(in crate::elaboration) fn set_aside_body_locals(&mut self, scope: &mut ElaboratorScope) -> bool {
        let parked = &mut self.state.digital.structure.parked_locals;
        if parked.is_some() {
            return false;
        }
        *parked = Some(std::mem::take(&mut scope.values.locals));
        true
    }

    /// Gives `scope` the locals of the body back, when `parked` says that it is where they were.
    pub(in crate::elaboration) fn restore_body_locals(&mut self, scope: &mut ElaboratorScope, parked: bool) {
        if parked {
            scope.values.locals = self.state.digital.structure.parked_locals.take().unwrap_or_default();
        }
    }
}

impl Elaboration<'_, '_> {
    /// The published `let` the node `node` of the body holds a part of, and the part.
    pub(in crate::elaboration) fn published_part(&self, node: u32) -> Option<(DeclarationId, usize)> {
        let mut published = self.state.structure.frames.iter().flat_map(|frame| &frame.published);
        published.find_map(|(binding, nodes)| nodes.iter().position(|held| *held == Terminal::Node(node)).map(|part| (*binding, part)))
    }
}
