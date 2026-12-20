//! Row 6 of T1 (Appendix B.2.1): the path of `include_str` is read while the design elaborates, so it admits `const`. A path later
//! than `const` is `E0611`, written there or reached through a function; `include_str` itself stands wherever an expression
//! does (`E0610` is retired).

use super::RowRule;

/// The rule of the path of `include_str`.
pub(super) struct IncludePath;

impl RowRule for IncludePath {
    /// Row 6.
    fn rows(&self) -> &'static [u8] {
        &[6]
    }

    /// The judge reports a path written in place: no check where `include_str` is typed says it.
    fn judges_written(&self) -> bool {
        true
    }
}
