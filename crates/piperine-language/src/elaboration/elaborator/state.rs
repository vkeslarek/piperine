//! Everything one elaboration run holds: [`ElaborationState`].

use piperine_ir::IrBuilder;

use super::origin::Locator;
use crate::elaboration::analog::state::AnalogSites;
use crate::elaboration::constants::ConstEval;
use crate::elaboration::digital::state::DigitalTables;
use crate::elaboration::functions::state::FunctionTables;
use crate::elaboration::structure::state::StructureTables;
use crate::elaboration::structure::structural::StructuralOverrides;
use crate::elaboration::value::state::ExpressionTables;
use crate::pom::{Design, DesignDiagnostic};
use crate::types::Types;

/// Everything one elaboration run holds: the inputs it only reads, the IR being built and what it reported, and one
/// table per concern. A table is filled and read by the lowering of its concern; the root fields are read by all.
pub(in crate::elaboration) struct ElaborationState<'d, 't> {
    /// The design being elaborated, only read.
    pub(in crate::elaboration) design: &'d Design,
    /// The types the check gave the design, only read.
    pub(in crate::elaboration) types: &'t Types<'d>,
    /// The constant evaluator every concern folds through (§8.1.21).
    pub(in crate::elaboration) constants: ConstEval<'d, 't>,
    /// The IR being built.
    pub(in crate::elaboration) builder: IrBuilder,
    /// The source position of a declaration, an expression or a statement: the origin of what lowers from it.
    pub(in crate::elaboration) locator: Locator<'d>,
    /// The params the host bound before the run.
    pub(in crate::elaboration) overrides: StructuralOverrides,
    /// Every trait and `impl` of the design: what a call through a bound resolves against (`methods.rs`).
    pub(in crate::elaboration) impls: std::rc::Rc<crate::types::ImplTable<'d>>,
    /// What the run has reported so far, in report order.
    pub(in crate::elaboration) diagnostics: Vec<DesignDiagnostic>,
    /// The comparisons of lengths and widths that could not be made, a side of each having no value: they refuse a run nothing else
    /// refuses (`Elaboration::hold_what_was_deferred`).
    pub(in crate::elaboration) open_comparisons: Vec<DesignDiagnostic>,
    /// The state of value code (§1.5, §3): the type, continuity and origin of every IR expression, the divergences, the
    /// type arena.
    pub(in crate::elaboration) values: ExpressionTables,
    /// The state of functions (§3.4): the IR function of each variant a call reached.
    pub(in crate::elaboration) functions: FunctionTables,
    /// The state of analog code (§14): natures, ammeters, loops and call cycles.
    pub(in crate::elaboration) analog: AnalogSites,
    /// The state of discrete code (§12, §13): the carriers, drives, events and reactions of the body, the resolved nets.
    pub(in crate::elaboration) digital: DigitalTables,
    /// The state of module bodies and the placed tree (§8): bodies, plans, key params, frames, generated items, reads
    /// through children.
    pub(in crate::elaboration) structure: StructureTables,
    /// What the run has cost so far.
    pub(in crate::elaboration) statistics: super::RunStatistics,
    /// The IR name of every function no `impl` and no trait holds, found when first asked.
    pub(in crate::elaboration) free_function_names: std::cell::OnceCell<super::naming::FreeFunctionNames>,
    /// The arenas of the design grouped by what the lowerings ask of them, built when first asked.
    pub(in crate::elaboration) design_index: std::cell::OnceCell<super::design_index::DesignIndex>,
    /// The name of every closure of the design, found when first asked.
    pub(in crate::elaboration) closure_names: std::cell::OnceCell<std::collections::BTreeMap<crate::pom::BodyExpressionId, String>>,
}

impl<'d, 't> ElaborationState<'d, 't> {
    /// The state of a run over `design`, typed as `types`, with the params the host bound (`overrides`) and the reads
    /// through a child of a child the runs before it found (`demands`).
    pub(in crate::elaboration) fn new(design: &'d Design, types: &'t Types<'d>, overrides: StructuralOverrides, demands: crate::elaboration::structure::reach::demands::NestedDemands) -> Self {
        ElaborationState {
            design,
            types,
            constants: ConstEval::new(design, types),
            builder: IrBuilder::new(),
            locator: Locator::new(design),
            overrides,
            impls: types.impl_table(),
            diagnostics: Vec::new(),
            open_comparisons: Vec::new(),
            values: ExpressionTables::default(),
            functions: FunctionTables::default(),
            analog: AnalogSites::default(),
            digital: DigitalTables::default(),
            structure: StructureTables::new(demands),
            statistics: super::RunStatistics::default(),
            free_function_names: std::cell::OnceCell::new(),
            closure_names: std::cell::OnceCell::new(),
            design_index: std::cell::OnceCell::new(),
        }
    }
}
