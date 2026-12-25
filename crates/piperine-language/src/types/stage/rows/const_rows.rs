//! Rows 1, 2 and 3 of T1 (Appendix B.2.1), the positions that admit `const`: a `const` initializer, an array length, the bound of
//! a range index, a const generic argument, a discriminant, the `where` of a `fn`; a width; the range or condition of a generation. An expression there later than `const` is reported by the
//! judge, written in the position or reached through a call. The checks that said it where a call was typed (an environment
//! function or a probe in a const context) were one check for every position typed in a const context, rows 7 to 10 included
//! (`param_default.rs`, `param_rows.rs`), and are gone with these rules; what stays is a fault that is no stage (an expression
//! the checker's folder does not reach, a width out of range, a generation range that reads a carrier).

use super::RowRule;

/// The rule of the rows that admit `const`.
pub(super) struct ConstRows;

impl RowRule for ConstRows {
    /// Rows 1 to 3 (rows 7 to 10, typed in a const context too, are `param_default.rs` and `param_rows.rs`).
    fn rows(&self) -> &'static [u8] {
        &[1, 2, 3]
    }

    /// The judge reports an excess written in these positions: no check where the form is typed says it any more.
    fn judges_written(&self) -> bool {
        true
    }
}
