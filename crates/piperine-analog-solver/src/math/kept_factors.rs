//! The factors of a sparse matrix as the last full factorization chose them, kept by their positions: a matrix of the same
//! pattern is factored again in that order (the replay), without a search for pivots or for the pattern.

use crate::math::number::NumberScalar;
use faer::sparse::SparseColMatRef;

/// The entries of one of the two factors, column after column; rows are positions.
#[derive(Debug)]
struct FactorColumns<E> {
    /// Where each column starts in `entries`, and where the last one ends.
    starts: Vec<usize>,
    entries: Vec<(usize, E)>,
}

impl<E: NumberScalar> FactorColumns<E> {
    /// A factor of no column.
    fn new() -> Self {
        Self { starts: vec![0], entries: Vec::new() }
    }

    /// Makes it a factor of no column, keeping its room.
    fn clear(&mut self) {
        self.starts.truncate(1);
        self.entries.clear();
    }

    /// Ends the column whose entries were pushed since the last end.
    fn end_column(&mut self) {
        self.starts.push(self.entries.len());
    }

    /// The entries of the column at `position`.
    fn column(&self, position: usize) -> &[(usize, E)] {
        &self.entries[self.starts[position]..self.starts[position + 1]]
    }
}

/// The factor each row of a matrix is multiplied by before its pivots are chosen: the power of two that brings the largest
/// entry of the row under 2. Pivots taken by magnitude compare rows of unlike sizes (a companion row holds `1 / h`, a
/// branch row ones), and unscaled they can lose every digit of a small unknown. A power of two rounds nothing.
#[derive(Debug)]
pub(crate) struct RowFactors {
    of_row: Vec<f64>,
}

impl RowFactors {
    /// Every factor 1, for `size` rows.
    fn new(size: usize) -> Self {
        Self { of_row: vec![1.0; size] }
    }

    /// Takes the factors of the rows of `matrix` and writes to `values` its values scaled by them.
    pub(crate) fn take<E: NumberScalar>(&mut self, matrix: SparseColMatRef<'_, usize, E>, values: &mut Vec<E>) {
        self.of_row.fill(0.0);
        for column in 0..matrix.ncols() {
            for (row, value) in matrix.symbolic().row_idx_of_col(column).zip(matrix.val_of_col(column)) {
                self.of_row[row] = self.of_row[row].max(NumberScalar::abs(*value));
            }
        }
        for largest in &mut self.of_row {
            // a row of zeros, or one not finite, is left as it is for the factorization to refuse
            *largest = if *largest > 0.0 && largest.is_finite() { (-largest.log2().floor()).exp2() } else { 1.0 };
        }
        values.clear();
        for column in 0..matrix.ncols() {
            let rows = matrix.symbolic().row_idx_of_col(column).zip(matrix.val_of_col(column));
            values.extend(rows.map(|(row, value)| value.scaled(self.of_row[row])));
        }
    }
}

/// `P R A Q = L U` of one matrix, `R` its [`RowFactors`], and what is needed to make it again of another with the same pattern.
///
/// The pattern is the structural one: an entry that happened to be 0 when the pivots were chosen is in it.
#[derive(Debug)]
pub(crate) struct KeptFactors<E> {
    /// `L` without its unit diagonal.
    lower: FactorColumns<E>,
    /// `U` without its diagonal, each column in the order its entries are computed in.
    upper: FactorColumns<E>,
    /// The diagonal of `U`.
    diagonal: Vec<E>,
    /// The position each row of `A` is pivoted at.
    position_of_row: Vec<usize>,
    /// The factors of the rows, as the last full factorization took them.
    pub(crate) scale: RowFactors,
    /// Whether an order is held: none before the first factorization, nor after [`forget`](Self::forget).
    held: bool,
    /// One value per position: the column a replay is factoring, or the middle of a solve.
    work: Vec<E>,
}

impl<E: NumberScalar> KeptFactors<E> {
    /// The smallest pivot a replay accepts, beside the largest value of its column the pivot could have been taken from
    /// (ngspice's `pivrel`).
    const RELATIVE_PIVOT: f64 = 1e-3;

    /// The position of a row not pivoted yet.
    const UNPIVOTED: usize = usize::MAX;

    /// The factors of a matrix of order `size`, none held yet.
    pub(crate) fn new(size: usize) -> Self {
        Self {
            lower: FactorColumns::new(),
            upper: FactorColumns::new(),
            diagonal: Vec::with_capacity(size),
            position_of_row: vec![0; size],
            scale: RowFactors::new(size),
            held: false,
            work: vec![E::zero(); size],
        }
    }

    /// Lets go of the order: the next matrix is factored in full.
    pub(crate) fn forget(&mut self) {
        self.held = false;
    }

    /// Empties the factors for a full factorization, which gives them column by column: the entries of `U` in the order
    /// they are computed in, those of `L` by the row of the matrix they stand in, then [`end_column`](Self::end_column).
    pub(crate) fn begin(&mut self) {
        self.held = false;
        self.lower.clear();
        self.upper.clear();
        self.diagonal.clear();
        self.position_of_row.fill(Self::UNPIVOTED);
    }

    /// The position `row` of the matrix is pivoted at, when one is yet.
    pub(crate) fn position_of(&self, row: usize) -> Option<usize> {
        Some(self.position_of_row[row]).filter(|&position| position != Self::UNPIVOTED)
    }

    /// The column of `L` at `position`, its rows those of the matrix until [`finish`](Self::finish).
    pub(crate) fn lower_column(&self, position: usize) -> &[(usize, E)] {
        self.lower.column(position)
    }

    /// Adds to the column of `U` being made the entry at `position`.
    pub(crate) fn push_upper(&mut self, position: usize, value: E) {
        self.upper.entries.push((position, value));
    }

    /// Adds to the column of `L` being made the entry of `row`.
    pub(crate) fn push_lower(&mut self, row: usize, value: E) {
        self.lower.entries.push((row, value));
    }

    /// Ends the column being made, pivoted on `row` with the value `pivot`.
    pub(crate) fn end_column(&mut self, row: usize, pivot: E) {
        self.position_of_row[row] = self.diagonal.len();
        self.diagonal.push(pivot);
        self.lower.end_column();
        self.upper.end_column();
    }

    /// Ends the factorization: the rows of `L` become positions, and the order is held.
    pub(crate) fn finish(&mut self) {
        for entry in &mut self.lower.entries {
            entry.0 = self.position_of_row[entry.0];
        }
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
            self.work[self.position_of_row[row]] += value.scaled(self.scale.of_row[row]);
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
            self.work[self.position_of_row[row]] = value.scaled(self.scale.of_row[row]);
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
            *value = self.work[self.position_of_row[row]].scaled(self.scale.of_row[row]);
        }
    }
}
