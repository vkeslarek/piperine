//! The full factorization of a sparse matrix: left-looking with threshold partial pivoting (J. R. Gilbert and T. Peierls,
//! "Sparse partial pivoting in time proportional to arithmetic operations", SIAM J. Sci. Stat. Comput. 9, 1988), the
//! diagonal kept as the pivot unless it is small beside its column, as KLU keeps it (T. A. Davis and E. Palamadai
//! Natarajan, "Algorithm 907: KLU", ACM Trans. Math. Softw. 37, 2010). The column order was made for those pivots
//! ([`FaerSymbolicMatrix`](crate::math::faer::FaerSymbolicMatrix)): each pivot taken elsewhere adds fill.

use crate::math::kept_factors::KeptFactors;
use crate::math::number::NumberScalar;
use faer::sparse::SparseColMatRef;
use faer::sparse::linalg::LuError;

/// The mark of a row no position has pivoted.
const FREE: usize = usize::MAX;

/// What a full factorization works in, kept from one to the next.
pub(crate) struct ThresholdFactorization<E: NumberScalar> {
    /// The column being factored, by row of the matrix.
    work: Vec<E>,
    /// The position of the last column each row was reached by.
    reached_by: Vec<usize>,
    /// The rows of the column that a position has pivoted, each after those it takes part in.
    rows_of_pivot: Vec<usize>,
    /// The rows of the column no position has pivoted.
    free: Vec<usize>,
    /// The rows being searched from, each with the entry of its column of `L` to take up next.
    search: Vec<(usize, usize)>,
}

impl<E: NumberScalar> ThresholdFactorization<E> {
    /// The smallest diagonal kept as the pivot, beside the largest value of its column a pivot could be taken from. KLU's
    /// is 0.001; with 0.1 the fill of the circuits measured is the same and a companion matrix of a VBIC pair is solved
    /// as closely as with the largest pivot taken (with 0.001 its transient moved by 0.8 of the tolerance).
    const RELATIVE_PIVOT: f64 = 0.1;

    /// The working memory of a matrix of order `size`.
    pub(crate) fn new(size: usize) -> Self {
        Self {
            work: vec![E::zero(); size],
            reached_by: vec![FREE; size],
            rows_of_pivot: Vec::with_capacity(size),
            free: Vec::with_capacity(size),
            search: Vec::with_capacity(size),
        }
    }

    /// Factors `matrix`, its rows already scaled, its columns taken in the order `columns`, into `factors`. The pivot of
    /// column `c` is that of row `diagonal[c]` when it stands beside its column, and the largest otherwise. A column with
    /// no pivot that is not 0 is refused.
    pub(crate) fn factor(
        &mut self,
        columns: &[usize],
        diagonal: &[usize],
        matrix: SparseColMatRef<'_, usize, E>,
        factors: &mut KeptFactors<E>,
    ) -> Result<(), LuError> {
        factors.begin();
        self.reached_by.fill(FREE);
        self.work.fill(E::zero());
        for (position, &column) in columns.iter().enumerate() {
            self.reach(position, column, matrix, factors);
            for (row, value) in matrix.symbolic().row_idx_of_col(column).zip(matrix.val_of_col(column)) {
                self.work[row] += *value;
            }
            self.eliminate(factors);
            let row = self.pivot(position, diagonal[column], factors).ok_or(LuError::SymbolicSingular { index: column })?;
            self.divide(row, factors);
        }
        factors.finish();
        Ok(())
    }

    /// Finds the rows column `column` fills: those of its entries, and under each pivoted one, the rows of its column of `L`.
    fn reach(&mut self, position: usize, column: usize, matrix: SparseColMatRef<'_, usize, E>, factors: &KeptFactors<E>) {
        self.rows_of_pivot.clear();
        self.free.clear();
        for start in matrix.symbolic().row_idx_of_col(column) {
            if self.reached_by[start] == position {
                continue;
            }
            self.reached_by[start] = position;
            self.search.push((start, 0));
            while let Some(&(row, next)) = self.search.last() {
                let Some(pivoted_at) = factors.position_of(row) else {
                    self.free.push(row);
                    self.search.pop();
                    continue;
                };
                let under = factors.lower_column(pivoted_at);
                let unreached = under[next..].iter().position(|&(row, _)| self.reached_by[row] != position);
                if let Some(offset) = unreached {
                    let (deeper, _) = under[next + offset];
                    self.reached_by[deeper] = position;
                    if let Some(top) = self.search.last_mut() {
                        top.1 = next + offset + 1;
                    }
                    self.search.push((deeper, 0));
                } else {
                    self.rows_of_pivot.push(row);
                    self.search.pop();
                }
            }
        }
    }

    /// Takes each pivoted row's value out of the rows under it, a row after all that add to it, and makes the column of `U`.
    fn eliminate(&mut self, factors: &mut KeptFactors<E>) {
        for &row in self.rows_of_pivot.iter().rev() {
            let Some(pivoted_at) = factors.position_of(row) else { continue };
            let value = self.work[row];
            self.work[row] = E::zero();
            for &(under, factor) in factors.lower_column(pivoted_at) {
                self.work[under] -= factor * value;
            }
            factors.push_upper(pivoted_at, value);
        }
    }

    /// The row the column is pivoted on: `diagonal` when it is free and large enough, the largest free one otherwise; `None`
    /// when every free value is 0 or one is not finite.
    fn pivot(&self, position: usize, diagonal: usize, factors: &KeptFactors<E>) -> Option<usize> {
        let mut chosen = None;
        let mut largest = 0.0;
        for &row in &self.free {
            let size = NumberScalar::abs(self.work[row]);
            if !size.is_finite() {
                return None;
            }
            if size > largest {
                largest = size;
                chosen = Some(row);
            }
        }
        let size = NumberScalar::abs(self.work[diagonal]);
        let kept = self.reached_by[diagonal] == position && factors.position_of(diagonal).is_none() && size > 0.0;
        if kept && size >= Self::RELATIVE_PIVOT * largest { Some(diagonal) } else { chosen }
    }

    /// Makes `row` the pivot of the column and the column of `L` the other free rows over it.
    fn divide(&mut self, row: usize, factors: &mut KeptFactors<E>) {
        let pivot = self.work[row];
        self.work[row] = E::zero();
        let inverse = E::one() / pivot;
        for &under in self.free.iter().filter(|&&under| under != row) {
            factors.push_lower(under, self.work[under] * inverse);
            self.work[under] = E::zero();
        }
        factors.end_column(row, pivot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faer::sparse::{SparseColMat, Triplet};

    /// A dense matrix of order 2, factored with each column meant to be pivoted on its own row.
    struct OrderTwo;

    impl OrderTwo {
        /// The position each row is pivoted at.
        fn positions(rows: [[f64; 2]; 2]) -> [Option<usize>; 2] {
            let entries: Vec<Triplet<usize, usize, f64>> =
                (0..2).flat_map(|row| (0..2).map(move |column| Triplet::new(row, column, rows[row][column]))).collect();
            let matrix = SparseColMat::try_new_from_triplets(2, 2, &entries).expect("a matrix");
            let mut factors = KeptFactors::new(2);
            ThresholdFactorization::new(2).factor(&[0, 1], &[0, 1], matrix.as_ref(), &mut factors).expect("the matrix is regular");
            [factors.position_of(0), factors.position_of(1)]
        }
    }

    #[test]
    fn the_diagonal_is_the_pivot_until_it_is_a_tenth_of_the_largest() {
        // 1 beside 3 stays: the column keeps its row although another is larger
        assert_eq!(OrderTwo::positions([[1.0, 5.0], [3.0, 2.0]]), [Some(0), Some(1)]);
        assert_eq!(OrderTwo::positions([[0.4, 5.0], [3.0, 2.0]]), [Some(0), Some(1)]);
        // under a tenth, and 0, the other row is taken
        assert_eq!(OrderTwo::positions([[0.2, 5.0], [3.0, 2.0]]), [Some(1), Some(0)]);
        assert_eq!(OrderTwo::positions([[0.0, 5.0], [3.0, 2.0]]), [Some(1), Some(0)]);
    }
}
