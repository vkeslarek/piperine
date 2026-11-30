//! Linear-system vocabulary: the `Stamp` (matrix/rhs entry) currency
//! devices pay, and the type of the linear system the Newton solver builds (`faer.rs`).
use crate::math::number::NumberScalar;

/// Maps a circuit reference to its linear-system unknown, when one exists.
pub trait AsIndex {
    /// Returns the unknown index, or `None` for an unmapped reference.
    fn as_index(&self) -> Option<usize>;
}

impl AsIndex for usize {
    fn as_index(&self) -> Option<usize> {
        Some(*self)
    }
}

/// One contribution to a linear system's matrix or right-hand side.
#[derive(Debug, Clone)]
pub enum Stamp<A: AsIndex, E: NumberScalar> {
    /// A matrix contribution at a row and column.
    Matrix(A, A, E),
    /// A right-hand-side contribution at a row.
    RightHandSide(A, E),
}
