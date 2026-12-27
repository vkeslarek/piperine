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

/// A stamp that adds something, by the indices of its unknowns: what the sums over one assembly walk, without the zeros and
/// the references the stamps carry.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Term<E> {
    /// The row it adds to.
    pub row: usize,
    /// The unknown a matrix entry multiplies; `None` for a right-hand side.
    pub column: Option<usize>,
    pub value: E,
}

/// One contribution to a linear system's matrix or right-hand side.
#[derive(Debug, Clone)]
pub enum Stamp<A: AsIndex, E: NumberScalar> {
    /// A matrix contribution at a row and column.
    Matrix(A, A, E),
    /// A right-hand-side contribution at a row.
    RightHandSide(A, E),
}

/// The stamps of one assembly in a buffer its owner keeps. An assembly mostly stamps the entries of the one before it, in their
/// order: such a stamp writes its value over the kept one, and its references are copied only where the entry has changed.
#[derive(Debug, Clone)]
pub struct StampList<A: AsIndex, E: NumberScalar> {
    /// The stamps written since the last [`clear`](Self::clear), then those of an earlier assembly not written over yet.
    stamps: Vec<Stamp<A, E>>,
    /// How many stamps were written since the last clear.
    written: usize,
    /// Whether a value that is not finite may be among them.
    suspect: bool,
}

impl<A: AsIndex, E: NumberScalar> Default for StampList<A, E> {
    fn default() -> Self {
        Self { stamps: Vec::new(), written: 0, suspect: false }
    }
}

impl<A: AsIndex + Clone, E: NumberScalar> StampList<A, E> {
    /// Starts an assembly: the list is empty, and what it held is kept to be written over.
    pub fn clear(&mut self) {
        self.written = 0;
        self.suspect = false;
    }

    /// Whether every stamp written is finite, told without a walk over them: `false` also after [`replace`](Self::replace),
    /// whose stamps were not looked at. A value changed through [`as_mut_slice`](Self::as_mut_slice) is its changer's.
    pub fn all_finite(&self) -> bool {
        !self.suspect
    }

    /// Adds `value` at `row` and `column` of the matrix.
    pub fn matrix(&mut self, row: &A, column: &A, value: E) {
        self.suspect |= !value.is_finite();
        match self.stamps.get_mut(self.written) {
            Some(Stamp::Matrix(kept_row, kept_column, kept)) if kept_row.as_index() == row.as_index() && kept_column.as_index() == column.as_index() => *kept = value,
            _ => self.place(Stamp::Matrix(row.clone(), column.clone(), value)),
        }
        self.written += 1;
    }

    /// Adds `value` at `row` of the right side.
    pub fn right_hand_side(&mut self, row: &A, value: E) {
        self.suspect |= !value.is_finite();
        match self.stamps.get_mut(self.written) {
            Some(Stamp::RightHandSide(kept_row, kept)) if kept_row.as_index() == row.as_index() => *kept = value,
            _ => self.place(Stamp::RightHandSide(row.clone(), value)),
        }
        self.written += 1;
    }

    /// Puts `stamp` at the place of the next one.
    fn place(&mut self, stamp: Stamp<A, E>) {
        match self.stamps.get_mut(self.written) {
            Some(kept) => *kept = stamp,
            None => self.stamps.push(stamp),
        }
    }

    /// Holds the stamps of `stamps` and no other.
    pub fn replace(&mut self, stamps: Vec<Stamp<A, E>>) {
        self.written = stamps.len();
        self.stamps = stamps;
        self.suspect = true;
    }

    /// The stamps written since the last clear.
    pub fn as_slice(&self) -> &[Stamp<A, E>] {
        &self.stamps[..self.written]
    }

    /// The stamps written since the last clear, to change their values.
    pub fn as_mut_slice(&mut self) -> &mut [Stamp<A, E>] {
        &mut self.stamps[..self.written]
    }

    /// The stamps written since the last clear, the buffer given up.
    pub fn into_vec(mut self) -> Vec<Stamp<A, E>> {
        self.stamps.truncate(self.written);
        self.stamps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list after an assembly that stamped `first` and another that stamped `second`.
    struct TwoAssemblies;

    impl TwoAssemblies {
        fn of(first: &[(usize, usize, f64)], second: &[(usize, usize, f64)]) -> Vec<(usize, usize, f64)> {
            let mut list = StampList::default();
            for assembly in [first, second] {
                list.clear();
                assembly.iter().for_each(|(row, column, value)| list.matrix(row, column, *value));
            }
            let read = |stamp: &Stamp<usize, f64>| match stamp {
                Stamp::Matrix(row, column, value) => (*row, *column, *value),
                Stamp::RightHandSide(..) => panic!("only the matrix is stamped"),
            };
            list.as_slice().iter().map(read).collect()
        }
    }

    #[test]
    fn a_list_holds_the_stamps_of_its_last_assembly_alone() {
        let first = [(0, 0, 1.0), (0, 1, 2.0), (1, 1, 3.0)];
        for second in [&[(0, 0, 4.0), (0, 1, 5.0), (1, 1, 6.0)][..], &[(1, 0, 4.0), (0, 1, 5.0)], &[], &[(0, 0, 4.0), (1, 1, 5.0), (1, 1, 6.0), (1, 0, 7.0)]] {
            assert_eq!(TwoAssemblies::of(&first, second), second);
        }
    }

    #[test]
    fn a_right_side_takes_the_place_of_a_matrix_entry() {
        let mut list: StampList<usize, f64> = StampList::default();
        list.matrix(&0, &0, 1.0);
        list.clear();
        list.right_hand_side(&0, 2.0);
        assert!(matches!(list.as_slice(), [Stamp::RightHandSide(0, value)] if *value == 2.0));
    }
}
