//! Row 15 of T1 (Appendix B.2.1), the positions of `delay` that admit `analysis`: the `td` when `max` is left out, and the
//! `max` when it is given (`E0452`, §14.6.2). The delay line is sized once for the analysis, so a `td` or a `max` that reaches
//! a probe, a carrier or the environment of the solve, written there or through a function or a `let`, is reported by the
//! judge; any expression constant during the analysis stands there, a function's result and `temperature()` included. With
//! a `max`, `td` is any expression of stage at most `continuous` and is no position of this row.

use crate::pom::BodyExpressionId;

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
    /// Record, from `slots` (`x`, `td`, `max`), `td` as a position of row 15 when `max` is left out, and `max` when it is given:
    /// the delay line is sized once by whichever bounds it (§14.6.2).
    pub(in crate::types) fn note(positions: &mut PositionSites, slots: &[Option<BodyExpressionId>]) {
        match (slots.get(1), slots.get(2)) {
            (Some(Some(time)), None | Some(None)) => positions.note(*time, 15, "the `td` of a `delay` with no `max`"),
            (_, Some(Some(maximum))) => positions.note(*maximum, 15, "the `max` of a `delay`"),
            _ => {}
        }
    }
}
