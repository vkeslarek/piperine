//! Rows 8, 9 and 10 of T1 (Appendix B.2.1), the positions that admit `param`: a bound param value (a placement's block, an
//! alias's block, a template), the `where` of a param or of a module, and the initial value of a signal, a port or a node. A
//! read later than `param` is the row's code (`E0321`, `E0318`, `E0304`, `E0210`; `E0323` for an `analysis`-stage read at
//! rows 8 and 10, `analysis_reads.rs`), written in the position or reached through a function, and an instance placed there is
//! `E0352` (row 8) or the row's own code. Row 11 (the `where` of a signal) has no form to judge: the grammar has none yet.

use super::RowRule;

/// The rule of the rows that admit `param`.
pub(super) struct ParamRows;

impl RowRule for ParamRows {
    /// Rows 8, 9 and 10.
    fn rows(&self) -> &'static [u8] {
        &[8, 9, 10]
    }

    /// The judge reports a read written in these positions: no check where a value, a `where` or an initial value is typed says it.
    fn judges_written(&self) -> bool {
        true
    }

    /// The judge reports an instance placed in these positions.
    fn judges_placements(&self) -> bool {
        true
    }
}
