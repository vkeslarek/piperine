//! The factors of a sparse matrix as the last full factorization chose them, kept by their positions: a matrix of the same
//! pattern is factored again in that order (the replay), without a search for pivots or for the pattern.

use crate::math::number::NumberScalar;
use faer::sparse::SparseColMatRef;
use faer::sparse::linalg::lu::simplicial::SimplicialLu;

/// The entries of a triangle of the factors, column after column; rows are positions.
#[derive(Debug)]
struct Triangle<E> {
    /// Where each column starts in `entries`, and where the last one ends.
    starts: Vec<usize>,
    entries: Vec<(usize, E)>,
}

impl<E: NumberScalar> Triangle<E> {
    fn new() -> Self {
        Self { starts: vec![0], entries: Vec::new() }
    }

    fn clear(&mut self) {
        self.starts.truncate(1);
        self.entries.clear();
    }

    fn end_column(&mut self) {
        self.starts.push(self.entries.len());
    }

    fn column(&self, position: usize) -> &[(usize, E)] {
        &self.entries[self.starts[position]..self.starts[position + 1]]
    }
}

/// `P A Q = L U` of one matrix, and what is needed to make it again of another with the same pattern.
///
/// The pattern is the structural one: an entry that happened to be 0 when the pivots were chosen is in it.
#[derive(Debug)]
pub(crate) struct KeptFactors<E> {
    /// `L` without its unit diagonal.
    lower: Triangle<E>,
    /// `U` without its diagonal, each column in the order its entries are computed in.
    upper: Triangle<E>,
    /// The diagonal of `U`.
    diagonal: Vec<E>,
    /// The position each row of `A` is pivoted at.
    position_of_row: Vec<usize>,
    /// Whether an order is held: none before the first factorization, nor after [`forget`](Self::forget).
    held: bool,
    /// One value per position: the column a replay is factoring, or the middle of a solve.
    work: Vec<E>,
}

impl<E: NumberScalar> KeptFactors<E> {
    /// The smallest pivot a replay accepts, beside the largest value of its column the pivot could have been taken from
    /// (ngspice's `pivrel`).
    const RELATIVE_PIVOT: f64 = 1e-3;

    /// The factors of a matrix of order `size`, none held yet.
    pub(crate) fn new(size: usize) -> Self {
        Self {
            lower: Triangle::new(),
            upper: Triangle::new(),
            diagonal: Vec::with_capacity(size),
            position_of_row: vec![0; size],
            held: false,
            work: vec![E::zero(); size],
        }
    }

    /// Lets go of the order: the next matrix is factored in full.
    pub(crate) fn forget(&mut self) {
        self.held = false;
    }

    /// Takes the order, the pattern and the values of `factors`, whose rows of `A` were pivoted at `position_of_row`.
    pub(crate) fn keep(&mut self, factors: &SimplicialLu<usize, E>, position_of_row: &[usize]) {
        let (lower, upper) = (factors.l_factor_unsorted(), factors.u_factor_unsorted());
        self.lower.clear();
        self.upper.clear();
        self.diagonal.clear();
        for position in 0..self.work.len() {
            // the library puts the unit diagonal first in a column of `L`, and the diagonal last in one of `U`
            let mut below = lower.symbolic().row_idx_of_col(position).zip(lower.val_of_col(position).iter().copied());
            below.next();
            self.lower.entries.extend(below);
            self.lower.end_column();
            let above = upper.symbolic().row_idx_of_col(position).zip(upper.val_of_col(position).iter().copied());
            self.upper.entries.extend(above);
            if let Some((_, pivot)) = self.upper.entries.pop() {
                self.diagonal.push(pivot);
            }
            self.upper.end_column();
        }
        self.position_of_row.copy_from_slice(position_of_row);
        self.held = true;
    }

    /// Factors `matrix`, its columns taken in the order `columns`, in the kept order. `false` when no order is held, or when
    /// a pivot is 0, not finite, or too small beside its column: the factors are then not those of `matrix`, and no order is
    /// held.
    pub(crate) fn replay(&mut self, columns: &[usize], matrix: SparseColMatRef<'_, usize, E>) -> bool {
        if !self.held {
            return false;
        }
        for (position, &column) in columns.iter().enumerate() {
            if !self.replay_column(position, column, matrix) {
                self.held = false;
                return false;
            }
        }
        true
    }

    /// Makes column `position` of the factors from column `column` of `matrix`; whether its pivot stands.
    fn replay_column(&mut self, position: usize, column: usize, matrix: SparseColMatRef<'_, usize, E>) -> bool {
        let above = self.upper.starts[position]..self.upper.starts[position + 1];
        let below = self.lower.starts[position]..self.lower.starts[position + 1];
        for &(at, _) in &self.upper.entries[above.clone()] {
            self.work[at] = E::zero();
        }
        self.work[position] = E::zero();
        for &(at, _) in &self.lower.entries[below.clone()] {
            self.work[at] = E::zero();
        }
        for (row, value) in matrix.symbolic().row_idx_of_col(column).zip(matrix.val_of_col(column)) {
            self.work[self.position_of_row[row]] += *value;
        }
        for entry in above {
            let at = self.upper.entries[entry].0;
            let value = self.work[at];
            self.upper.entries[entry].1 = value;
            for &(under, factor) in self.lower.column(at) {
                self.work[under] -= factor * value;
            }
        }
        let pivot = self.work[position];
        let size = NumberScalar::abs(pivot);
        let mut largest = size;
        for &(at, _) in &self.lower.entries[below.clone()] {
            let candidate = self.work[at];
            if !NumberScalar::is_finite(&candidate) {
                return false;
            }
            largest = largest.max(NumberScalar::abs(candidate));
        }
        if !NumberScalar::is_finite(&pivot) || size == 0.0 || size < Self::RELATIVE_PIVOT * largest {
            return false;
        }
        self.diagonal[position] = pivot;
        let inverse = E::one() / pivot;
        for entry in below {
            let at = self.lower.entries[entry].0;
            self.lower.entries[entry].1 = self.work[at] * inverse;
        }
        true
    }

    /// Solves `A x = b`: `values` holds `b`, by row, and is given `x`, by column; `columns` is the order of the factorization.
    pub(crate) fn solve_in_place(&mut self, columns: &[usize], values: &mut [E]) {
        for (row, &value) in values.iter().enumerate() {
            self.work[self.position_of_row[row]] = value;
        }
        for position in 0..self.diagonal.len() {
            let value = self.work[position];
            for &(under, factor) in self.lower.column(position) {
                self.work[under] -= factor * value;
            }
        }
        for position in (0..self.diagonal.len()).rev() {
            let value = self.work[position] / self.diagonal[position];
            values[columns[position]] = value;
            for &(over, factor) in self.upper.column(position) {
                self.work[over] -= factor * value;
            }
        }
    }

    /// Solves `A^T x = b`: `values` holds `b`, by column, and is given `x`, by row.
    pub(crate) fn solve_transposed_in_place(&mut self, columns: &[usize], values: &mut [E]) {
        for (position, &column) in columns.iter().enumerate() {
            let mut value = values[column];
            for &(over, factor) in self.upper.column(position) {
                value -= factor * self.work[over];
            }
            self.work[position] = value / self.diagonal[position];
        }
        for position in (0..self.diagonal.len()).rev() {
            let mut value = self.work[position];
            for &(under, factor) in self.lower.column(position) {
                value -= factor * self.work[under];
            }
            self.work[position] = value;
        }
        for (row, value) in values.iter_mut().enumerate() {
            *value = self.work[self.position_of_row[row]];
        }
    }
}
