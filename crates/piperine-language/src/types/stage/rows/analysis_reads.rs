//! The `E0323` clause of rows 7, 8 and 10 of T1 (Appendix B.2.1): a default of a param, a bound param value or an initial
//! value whose excess is an `analysis`-stage read (`temperature()`, `simparam(..)`, `analysis(..)`, `multiplicity()`, or a
//! function that reads one) is `E0323`, and any later excess keeps the row's own code.

use super::super::judge::PositionSite;
use super::super::Stage;
use super::RowRule;

/// The rule of the `analysis`-stage excess of rows 7, 8 and 10.
pub(super) struct AnalysisReads;

impl RowRule for AnalysisReads {
    /// Rows 7, 8 and 10, whose cells name `E0323` for an `analysis`-stage read.
    fn rows(&self) -> &'static [u8] {
        &[7, 8, 10]
    }

    /// `E0323` when the excess is of stage `analysis` exactly.
    fn code(&self, _site: &PositionSite, stage: Stage) -> Option<&'static str> {
        (stage == Stage::Analysis).then_some("E0323")
    }
}
