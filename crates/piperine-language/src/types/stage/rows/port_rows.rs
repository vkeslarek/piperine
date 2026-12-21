//! Rows 21 and 23 of T1 (Appendix B.2.1): the connection of a carrier or node port, which admits a reference and whose value is
//! never read (an expression at an `out` port is `E0314`, at a carrier port that is no `in` port `E0315`), and the `analog`
//! block, which admits every stage and emits a trace only (a site reached from it that writes `sim` or `checks` is `E0603`).
//! None of these faults is a stage: each is a kind check said once where the form is typed (`E0314`, `E0315`, `E0603`) or
//! parsed (`E0404`, `E0121`, `E0434`), so the judge has no excess to report at them and no in-place check of a stage is left
//! to delete.

use super::RowRule;

/// The rule of the connection of a port and of the `analog` block.
pub(super) struct PortRows;

impl RowRule for PortRows {
    /// Rows 21 and 23.
    fn rows(&self) -> &'static [u8] {
        &[21, 23]
    }

    /// The judge reports a read written in these positions: none is later than they admit, so none is reported twice.
    fn judges_written(&self) -> bool {
        true
    }
}
