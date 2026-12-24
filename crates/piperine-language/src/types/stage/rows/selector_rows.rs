//! Row 16 of T1 (Appendix B.2.1): the selector of a contribution to a branch that has a potential contribution admits `solve`
//! (`E0414`); two kinds enabled together are `E0415` at elaboration when every selector is at most `param`, else `E0418` in the
//! run. Which branch a contribution reaches, and whether that branch has a potential contribution, is known once the nodes
//! of the placements are resolved and the loops are unrolled, so no expression is a site of this row where it is typed: the
//! selector rule of elaboration (`elaboration/analog/selectors.rs`) is its judge, reading the lowered selectors for a probe,
//! a branch flow or any other value of a stage later than `solve`, through a `let` and a function alike, and for a record one writes
//! (`E0601`). The rule here says
//! so to the judge: the row has no check where an expression is typed, and none is left to delete.

use super::RowRule;

/// The rule of the row of a selector.
pub(super) struct SelectorRows;

impl RowRule for SelectorRows {
    /// Row 16.
    fn rows(&self) -> &'static [u8] {
        &[16]
    }

    /// The judge reports a selector written in place whenever a check records one: elaboration records none, so it reports none.
    fn judges_written(&self) -> bool {
        true
    }
}
