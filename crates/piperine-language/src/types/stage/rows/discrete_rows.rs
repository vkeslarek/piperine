//! Rows 12, 13 and 14 of T1 (Appendix B.2.1), the positions that admit `discrete`: a definition, an anonymous definition and the
//! delay of its `after` (`E0336`), an argument of an `in` port, which is an anonymous definition (`E0316`), and the argument of
//! `at` (`E0442`). A read later than `discrete` is the row's code, written in the position or reached through a function, a
//! `let` or a value input the definition of a callee reads, and the message names the chain. A placement is allowed in them.

use super::RowRule;

/// The rule of the rows that admit `discrete`.
pub(super) struct DiscreteRows;

impl RowRule for DiscreteRows {
    /// Rows 12, 13 and 14.
    fn rows(&self) -> &'static [u8] {
        &[12, 13, 14]
    }

    /// The judge reports a read written in these positions: no check where a definition, an `in` argument or `at` is typed says it.
    fn judges_written(&self) -> bool {
        true
    }
}
