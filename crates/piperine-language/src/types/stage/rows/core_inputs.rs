//! Row 19 of T1 (Appendix B.2.1), the inputs of `convolve` that describe its kernel once per analysis: `second_integral`,
//! `steady`, `response`, `reltol` and `abstol`, each written `#[stage(analysis)]` on the intrinsic module (Part IV §14.14.1,
//! §14.14.2). What stands there is judged by its content stage (P2.6, `content.rs`): any expression constant during the
//! analysis is legal, a function's result and the environment of the analysis included, and one whose content is later (a
//! closure that reads the solve or a probe, a `steady` that probes, written there or reached through a `let` or a function)
//! is `E0458` at the argument. A `linearized` read written in a closure there is the closure body's own `E0450` (row 24).

use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind, Design};

use super::super::judge::PositionSites;
use super::super::{Stage, StageContract};
use super::RowRule;

/// The rule of the row of the kernel inputs of `convolve`.
pub(super) struct CoreInputs;

impl RowRule for CoreInputs {
    /// Row 19.
    fn rows(&self) -> &'static [u8] {
        &[19]
    }

    /// The judge reports an input whose content is written in the call: no check where the call is typed says it.
    fn judges_written(&self) -> bool {
        true
    }
}

/// The arguments of a core module that stand at a port written `#[stage(analysis)]`, recorded once the call is bound.
pub(in crate::types) struct AnalysisArguments;

impl AnalysisArguments {
    /// Record, for each port of `module` whose declaration limits its argument to `analysis`, the argument `slots` holds for
    /// it as a position of row 19; `slots` has one entry per port, in order.
    pub(in crate::types) fn note(positions: &mut PositionSites, design: &Design, module: DeclarationId, slots: &[Option<BodyExpressionId>]) {
        let contract = StageContract::of(design, module);
        let ports = design.declaration_data(module).children.iter().filter(|child| matches!(design.declaration_data(**child).kind, DeclarationKind::Port(_)));
        for (port, slot) in ports.zip(slots) {
            if let (Some(Stage::Analysis), Some(argument)) = (contract.limit(*port), slot) {
                positions.note(*argument, 19, "an input of `convolve` fixed once per analysis");
            }
        }
    }
}
