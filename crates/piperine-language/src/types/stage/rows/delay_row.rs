//! Row 15 of T1 (Appendix B.2.1), the position that admits `analysis` and is no other row's: the `td` of `delay` when `max` is
//! left out (`E0452`, §14.6.2). The delay line is sized once for the run, so a `td` that reaches a probe, a carrier or the
//! environment of the solve, written there or through a function, a `let` or a value input, is reported by the judge; with a
//! `max`, `td` is any expression of stage at most `continuous` and is no position of this row.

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
    /// Record `td`, the second slot of `slots` (`x`, `td`, `max`), as a position of row 15 when `max`, the third, is left out.
    pub(in crate::types) fn note(positions: &mut PositionSites, slots: &[Option<BodyExpressionId>]) {
        if let (Some(Some(time)), None | Some(None)) = (slots.get(1), slots.get(2)) {
            positions.note(*time, 15, "the `td` of a `delay` with no `max`");
        }
    }
}
