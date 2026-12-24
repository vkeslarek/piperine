//! Row 4 of T1 (Appendix B.2.1), what chooses structure: the template at the head of a placement (`E0362`) and an index that names a
//! node, or the element of an array of carriers a connection, a definition or an event head stands for (`E0188`). Whether such an
//! expression folds is known once the loops around it are unrolled (§11 rule 12) and the params of the placement are given, so
//! elaboration judges its stage. The judge says what elaboration does not read: an `emit` in it, and an instance placed there; and
//! the † of the row makes structural the params it reads.

use super::RowRule;

/// The rule of the row of what chooses structure.
pub(super) struct StructureRows;

impl RowRule for StructureRows {
    /// Row 4.
    fn rows(&self) -> &'static [u8] {
        &[4]
    }

    /// Elaboration folds what stands there, per placement and per iteration.
    fn judges_stage(&self) -> bool {
        false
    }
}
