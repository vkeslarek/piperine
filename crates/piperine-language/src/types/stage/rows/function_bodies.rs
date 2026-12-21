//! Row 24 of T1 (Appendix B.2.1): the body of a `fn`, a method or a closure admits what the call site admits, at most
//! `continuous`. A module placed there is `E0350`, an event source included; the judge reports it.

use super::RowRule;

/// The rule of the body of a function.
pub(super) struct FunctionBodies;

impl RowRule for FunctionBodies {
    /// Row 24.
    fn rows(&self) -> &'static [u8] {
        &[24]
    }

    /// The judge reports a module placed in a function body (`E0350`).
    fn judges_placements(&self) -> bool {
        true
    }
}
