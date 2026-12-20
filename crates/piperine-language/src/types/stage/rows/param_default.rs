//! Row 7 of T1 (Appendix B.2.1): the default of a param admits `const` (a param read there is structural, §8.1.2). A later
//! read is `E0321`, `E0323` for an `analysis`-stage one (`analysis_reads.rs`), and an instance placed there is `E0352`: the
//! judge reports both, written in the default or reached through a function, so no check where a default is typed says them.

use super::RowRule;

/// The rule of the default of a param.
pub(super) struct ParamDefault;

impl RowRule for ParamDefault {
    /// Row 7.
    fn rows(&self) -> &'static [u8] {
        &[7]
    }

    /// The judge reports a read written in the default.
    fn judges_written(&self) -> bool {
        true
    }

    /// The judge reports an instance placed in the default (`E0352`).
    fn judges_placements(&self) -> bool {
        true
    }
}
