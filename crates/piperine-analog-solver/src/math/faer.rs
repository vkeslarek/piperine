//! The `faer` sparse LU linear system: symbolic analysis + numeric
//! factorization.
use crate::error::AnalogError;
use crate::math::linear::{AsIndex, Stamp};
use crate::math::number::NumberScalar;
use faer::prelude::{Solve, SparseColMat};
use faer::sparse::Triplet;
use faer::sparse::linalg::solvers::SymbolicLu;
use faer::Col;

use crate::math::singular::StructuralRank;
use ndarray::Array1;

/// Reusable symbolic sparse LU analysis of a matrix pattern.
#[derive(Clone)]
pub struct FaerSymbolicMatrix {
    size: usize,
    pattern: SymbolicLu<usize>,
}

impl FaerSymbolicMatrix {
    /// The order of the matrix.
    pub fn size(&self) -> usize {
        self.size
    }

    /// The symbolic analysis of the pattern `stamps` fill in a matrix of order `size`.
    pub fn new<A: AsIndex, E: NumberScalar>(
        size: usize,
        stamps: Vec<Stamp<A, E>>,
    ) -> crate::error::Result<Self> {
        let mut triplets = Vec::new();

        for stamp in stamps {
            if let Stamp::Matrix(r, c, val) = stamp
                && let (Some(ri), Some(ci)) = (r.as_index(), c.as_index()) {
                    triplets.push(Triplet::new(ri, ci, val));
                }
        }

        if !StructuralRank::is_full(size, triplets.iter().map(|entry| (entry.row, entry.col))) {
            return Err(AnalogError::simple(
                crate::error::SolverDomain::SpaceMatrix,
                "the pattern of the matrix is structurally singular: its rows cannot be matched with its columns",
            ));
        }

        let mat = SparseColMat::try_new_from_triplets(size, size, &triplets).map_err(|err| {
            AnalogError::cause(
                crate::error::SolverDomain::SpaceMatrix,
                "The library threw an error while trying to create the symbolic matrix",
                Box::new(err),
            )
        })?;

        let pattern = SymbolicLu::try_new(mat.symbolic()).map_err(|err| {
            AnalogError::cause(
                crate::error::SolverDomain::SpaceMatrix,
                "The library threw an error while trying to create the symbolic matrix",
                Box::new(err),
            )
        })?;

        Ok(Self { size, pattern })
    }
}

/// Stamped sparse matrix and right-hand side for a numeric LU solve.
pub struct FaerSparseLinearSystem<E: NumberScalar> {
    /// Matrix contributions, including entries at repeated coordinates.
    pub triplets: Vec<Triplet<usize, usize, E>>,
    /// Accumulated right-hand-side contributions by row.
    pub right_hand_side_vector: Vec<E>,
    /// Number of unknowns and equations.
    pub size: usize,
}

impl<E: NumberScalar> FaerSparseLinearSystem<E> {
    /// Clear the stamped triplets and the RHS vector in-place, without
    /// reallocating, so the buffer is reused across Newton iterations.
    ///
    /// The symbolic LU (`SymbolicLu`) is already reused for a whole run; this
    /// closes the other half of per-iteration allocation cost — the `Vec`
    /// rebuild that `FaerSparseLinearSystem::new` would do. Call this instead of
    /// reconstructing the system each iteration.
    pub fn reset(&mut self) {
        self.triplets.clear();
        self.right_hand_side_vector.fill(E::zero());
    }
}

impl FaerSparseLinearSystem<f64> {
}

impl<E: NumberScalar> FaerSparseLinearSystem<E> {
    /// An empty system of order `size`.
    pub fn new(size: usize) -> Self {
        Self {
            triplets: Vec::with_capacity(size * 4),
            right_hand_side_vector: vec![E::zero(); size],
            size,
        }
    }

    /// Adds every stamp of `stamps`, which the caller keeps (and can refill) afterwards.
    pub fn apply_stamps_from<A: AsIndex>(&mut self, stamps: &[Stamp<A, E>]) {
        for stamp in stamps {
            match stamp {
                Stamp::Matrix(r, c, val) => {
                    if let (Some(ri), Some(ci)) = (r.as_index(), c.as_index()) {
                        self.triplets.push(Triplet::new(ri, ci, *val));
                    }
                }
                Stamp::RightHandSide(r, val) => {
                    if let Some(ri) = r.as_index() {
                        self.right_hand_side_vector[ri] += *val;
                    }
                }
            }
        }
    }

    /// Adds every stamp of `stamps`.
    pub fn apply_stamps<A: AsIndex>(&mut self, stamps: Vec<Stamp<A, E>>) {
        self.apply_stamps_from(&stamps);
    }

    /// The matrix entries stamped since the last reset, as `(row, column, value)`: what a
    /// singularity diagnosis reads after a failed solve.
    pub fn matrix_entries(&self) -> Vec<(usize, usize, E)> {
        self.triplets.iter().map(|t| (t.row, t.col, t.val)).collect()
    }
}

impl<E: NumberScalar> FaerSparseLinearSystem<E> {
    /// The largest remainder of a row that balances, relative to its largest term: half the digits of a double.
    const BALANCED_ROW: f64 = 1.5e-8;

    /// Solves the stamped system against `symbolic`, the analysis of its pattern.
    pub fn solve_with_backend(
        &self,
        symbolic: &FaerSymbolicMatrix,
    ) -> crate::error::Result<Array1<E>> {
        self.solve_refined(symbolic, |solution| self.uneven_remainder(solution))
    }

    /// Solves the stamped system against `symbolic`, then once more with the same factors for what `remainder` says that
    /// solution leaves of the right-hand side, `b - A x`; `None` leaves the solution as the factors gave it.
    pub fn solve_refined(
        &self,
        symbolic: &FaerSymbolicMatrix,
        remainder: impl FnOnce(&Array1<E>) -> Option<Vec<E>>,
    ) -> crate::error::Result<Array1<E>> {
        // a circuit whose every node is explicit has no equation: its solution is empty
        if self.size == 0 {
            return Ok(Array1::zeros(0));
        }
        let a = SparseColMat::try_new_from_triplets(self.size, self.size, &self.triplets).map_err(
            |err| AnalogError::cause(crate::error::SolverDomain::SpaceMatrix,
                               "The library threw an error while trying to create the LHS of the sparse matrix", Box::new(err))
        )?;

        let b = Col::from_fn(self.size, |i| self.right_hand_side_vector[i]);

        // REUSE Symbolic
        let lu = faer::sparse::linalg::solvers::Lu::try_new_with_symbolic(
            symbolic.pattern.clone(),
            a.as_ref(),
        )
        .map_err(|err| {
            AnalogError::cause(
                crate::error::SolverDomain::SpaceMatrix,
                "The library threw an error while trying to create the RHS of the sparse matrix",
                Box::new(err),
            )
        })?;

        let mut solution: Array1<E> = lu.solve(&b).as_ref().iter().cloned().collect();
        if let Some(remainder) = remainder(&solution) {
            let correction = lu.solve(&Col::from_fn(self.size, |row| remainder[row]));
            for (value, moved) in solution.iter_mut().zip(correction.as_ref().iter()) {
                *value += *moved;
            }
        }
        Ok(solution)
    }

    /// What `solution` leaves of the right-hand side, `b - A x`, when it is not small beside the terms of some row; `None`
    /// when every row balances, and the solution stands as the factors gave it.
    ///
    /// The error of a factorization is small beside the largest entries of the matrix, not beside those of each row: next
    /// to a companion row of `1 / h`, a node whose one flow is 0 is given a flow of 1e-9. One step of iterative refinement
    /// with the same factors makes the error small beside each row's own terms (R. D. Skeel, "Iterative refinement implies
    /// numerical stability for Gaussian elimination", Math. Comp. 35, 1980).
    fn uneven_remainder(&self, solution: &Array1<E>) -> Option<Vec<E>> {
        let mut remainder = self.right_hand_side_vector.clone();
        let mut largest: Vec<f64> = remainder.iter().map(|value| NumberScalar::abs(*value)).collect();
        for entry in &self.triplets {
            let term = entry.val * solution[entry.col];
            remainder[entry.row] -= term;
            largest[entry.row] = largest[entry.row].max(NumberScalar::abs(term));
        }
        let unbalanced = remainder.iter().zip(&largest).any(|(left, term)| NumberScalar::abs(*left) > Self::BALANCED_ROW * term);
        let finite = remainder.iter().all(NumberScalar::is_finite);
        (unbalanced && finite).then_some(remainder)
    }
}

/// A stamped matrix factored once: it solves for as many right sides as asked, forward and transposed.
pub struct FactoredMatrix {
    /// Its numeric factorization.
    factors: faer::sparse::linalg::solvers::Lu<usize, f64>,
    /// The order of the matrix.
    size: usize,
}

impl FactoredMatrix {
    /// The solution of `J * x = right_side`.
    pub fn solve(&self, right_side: &[f64]) -> crate::error::Result<Vec<f64>> {
        self.finite(self.factors.solve(&self.column(right_side)?))
    }

    /// The solution of the transposed system, `J^T * x = right_side`, by the same factors.
    pub fn solve_transposed(&self, right_side: &[f64]) -> crate::error::Result<Vec<f64>> {
        self.finite(self.factors.solve_transpose(&self.column(right_side)?))
    }

    /// `right_side` as a column, refused when it is not of the order of the matrix.
    fn column(&self, right_side: &[f64]) -> crate::error::Result<Col<f64>> {
        if right_side.len() != self.size {
            let message = format!("a right side of {} entries for a matrix of order {}", right_side.len(), self.size);
            return Err(AnalogError::simple(crate::error::SolverDomain::SpaceMatrix, message));
        }
        Ok(Col::from_fn(self.size, |row| right_side[row]))
    }

    /// The entries of `solution`, refused when one is not finite: the matrix is singular in its numbers.
    fn finite(&self, solution: Col<f64>) -> crate::error::Result<Vec<f64>> {
        let solution: Vec<f64> = solution.as_ref().iter().copied().collect();
        if solution.iter().any(|value| !value.is_finite()) {
            let message = "a solve with the factored Jacobian returned a non-finite result: the matrix is numerically singular or ill-conditioned";
            return Err(AnalogError::simple(crate::error::SolverDomain::SpaceMatrix, message));
        }
        Ok(solution)
    }
}

impl FaerSparseLinearSystem<f64> {
    /// The stamped matrix factored against `symbolic`, the analysis of its pattern; the right side is not read.
    pub fn factor(&self, symbolic: &FaerSymbolicMatrix) -> crate::error::Result<FactoredMatrix> {
        let failed = |cause: Box<dyn std::error::Error + Send + Sync>| AnalogError::cause(crate::error::SolverDomain::SpaceMatrix, "the Jacobian could not be factored", cause);
        let matrix = SparseColMat::try_new_from_triplets(self.size, self.size, &self.triplets).map_err(|error| failed(Box::new(error)))?;
        let factors = faer::sparse::linalg::solvers::Lu::try_new_with_symbolic(symbolic.pattern.clone(), matrix.as_ref()).map_err(|error| failed(Box::new(error)))?;
        Ok(FactoredMatrix { factors, size: self.size })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_clears_stamps_without_reallocating() {
        use crate::math::linear::{AsIndex, Stamp};

        #[derive(Clone, Copy)]
        struct FaerIndex(usize);
        impl AsIndex for FaerIndex {
            fn as_index(&self) -> Option<usize> { Some(self.0) }
        }

        let mut sys: FaerSparseLinearSystem<f64> = FaerSparseLinearSystem::new(4);
        // Stamp a matrix entry and an RHS entry.
        sys.apply_stamps(vec![
            Stamp::Matrix(FaerIndex(0), FaerIndex(1), 3.0),
            Stamp::RightHandSide(FaerIndex(2), -7.0),
        ]);
        assert_eq!(sys.triplets.len(), 1);
        assert_eq!(sys.right_hand_side_vector[2], -7.0);
        let cap_before = sys.triplets.capacity();

        sys.reset();

        // Cleared: no triplets, RHS back to zero.
        assert!(sys.triplets.is_empty(), "triplets not cleared");
        for v in &sys.right_hand_side_vector {
            assert_eq!(*v, 0.0, "b_vec not zeroed");
        }
        // Capacity retained (no reallocation) — the whole point of reset().
        assert!(
            sys.triplets.capacity() >= cap_before,
            "capacity dropped: {} < {}", sys.triplets.capacity(), cap_before
        );
    }

    #[test]
    fn singular_system_fails_loud_through_the_existing_error_family() {
        // [[1, 1], [1, 1]] has rank 1: its pattern is that of a regular matrix, so the values alone refuse it
        use crate::math::linear::{AsIndex, Stamp};

        #[derive(Clone, Copy, Debug)]
        struct Row(usize);
        impl AsIndex for Row {
            fn as_index(&self) -> Option<usize> { Some(self.0) }
        }
        let entries = [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(row, column)| Stamp::Matrix(Row(row), Row(column), 1.0));
        let symbolic = FaerSymbolicMatrix::new(2, entries.to_vec()).expect("the pattern is regular");
        let mut system: FaerSparseLinearSystem<f64> = FaerSparseLinearSystem::new(2);
        system.apply_stamps(entries.to_vec());
        let refused = system.factor(&symbolic).and_then(|factored| factored.solve_transposed(&[1.0, 0.0])).expect_err("a singular matrix has no solution").to_string();
        assert!(refused.contains("SpaceMatrix") || refused.contains("singular"), "{refused}");
    }
}
