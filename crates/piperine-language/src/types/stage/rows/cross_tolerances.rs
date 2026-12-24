//! Row 17 of T1 (Appendix B.2.1, D-3), the `ttol` and `etol` of `cross`: the two parameters of the intrinsic function are written
//! `#[stage(param)]`, so an argument later than `param` (a carrier, a probe, an `analysis`-stage read), written there or reached
//! through a function, a `let` or an operand, is `E0444`. The solver reads the two values once, when the instance is bound
//! (§13 rule 21). A value that is not finite and positive is `E0510`, at elaboration when it is known there and in the run
//! otherwise, which is no stage and is said where the value is read.

use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind, Design};

use super::super::judge::PositionSites;
use super::super::{Stage, StageContract};
use super::RowRule;

/// The rule of the row of the tolerances of `cross`.
pub(super) struct CrossTolerances;

impl RowRule for CrossTolerances {
    /// Row 17.
    fn rows(&self) -> &'static [u8] {
        &[17]
    }

    /// The judge reports a tolerance written in the call: no check says it where the call is typed.
    fn judges_written(&self) -> bool {
        true
    }
}

/// The arguments of a function over a carrier that stand at a parameter written `#[stage(param)]`, recorded once the call is bound.
pub(in crate::types) struct CrossToleranceArguments;

impl CrossToleranceArguments {
    /// Record, for each parameter of `function` whose declaration limits its argument to `param`, the argument `slots` holds for it
    /// as a position of row 17; `slots` has one entry per parameter, in order.
    pub(in crate::types) fn note(positions: &mut PositionSites, design: &Design, function: DeclarationId, slots: &[Option<BodyExpressionId>]) {
        let contract = StageContract::of(design, function);
        let parameters = design.declaration_data(function).children.iter().filter(|child| matches!(design.declaration_data(**child).kind, DeclarationKind::FnParam(_)));
        for (parameter, slot) in parameters.zip(slots) {
            if let (Some(Stage::Param), Some(argument)) = (contract.limit(*parameter), slot) {
                positions.note(*argument, 17, "the `ttol` or `etol` of a `cross`");
            }
        }
    }
}
