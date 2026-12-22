//! Row 15 of T1 (Appendix B.2.1), the positions of `delay` that admit `analysis`: the `td` when `max` is left out, and the
//! `max` when it is given (`E0452`, §14.6.2). The delay line is sized once for the analysis, so a `td` or a `max` that reaches
//! a probe, a carrier or the environment of the solve, written there or through a function or a `let`, is reported by the
//! judge; any expression constant during the analysis stands there, a function's result and `temperature()` included. With
//! a `max`, `td` is any expression of stage at most `continuous` and is no position of this row.

use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, Design, PomResolution};

use super::super::judge::PositionSites;
use super::RowRule;

/// The rule of the row that admits `analysis` for the `td` of a `delay`.
pub(super) struct DelayRow;

impl RowRule for DelayRow {
    /// Row 15.
    fn rows(&self) -> &'static [u8] {
        &[15]
    }

    /// The judge reports a `td` written in the call: the lowering of `delay` no longer says it.
    fn judges_written(&self) -> bool {
        true
    }
}

/// The arguments of a `delay` call, recorded once the call is bound.
pub(in crate::types) struct DelayArguments;

impl DelayArguments {
    /// Record, from `slots` (`x`, `td`, `max`), `td` as a position of row 15 when `max` is left out or is `None`, and `max` when it
    /// is given: the delay line is sized once by whichever bounds it (§14.6.2). A `max` that is a value input of the enclosing
    /// module leaves `td` a position only where the caller gives that input `None`, so `td` is recorded as conditional on it.
    pub(in crate::types) fn note(positions: &mut PositionSites, design: &Design, slots: &[Option<BodyExpressionId>]) {
        let time = slots.get(1).copied().flatten();
        let maximum = slots.get(2).copied().flatten();
        if let Some(maximum) = maximum.filter(|maximum| !design.names_none(*maximum)) {
            positions.note(maximum, 15, "the `max` of a `delay`");
            if let (Some(time), Some(input)) = (time, Self::named_declaration(design, maximum)) {
                positions.note_conditional(time, 15, "the `td` of a `delay` with no `max`", input);
            }
        } else if let Some(time) = time {
            positions.note(time, 15, "the `td` of a `delay` with no `max`");
        }
    }

    /// The declaration `expression` names, when it is a path.
    pub(in crate::types) fn named_declaration(design: &Design, expression: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &design.expression_node(expression).kind else { return None };
        match design.path_node(*path).segments.last().map(|segment| segment.resolution) {
            Some(PomResolution::Declaration(declaration)) => Some(declaration),
            _ => None,
        }
    }
}
