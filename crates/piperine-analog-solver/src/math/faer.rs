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
    /// Solve `Jᵀ x = b` reusing the symbolic LU of `J`: the matrix
    /// `J` is factored once and `solve_transpose` is dispatched on the same
    /// factorization — never by building a separate transposed system and
    /// re-factoring it. Sibling of `analyses/noise.rs:240`'s complex adjoint
    /// (D6): same idea, real-valued, a different code path — the spec names
    /// this distinction deliberately so the optimistic "reuse the noise
    /// adjoint" reading cannot survive.
    ///
    /// Reads the same stamped triplets and RHS vector [`solve_with_backend`]
    /// does, against the same [`FaerSymbolicMatrix`] the forward solve was
    /// planned against — one symbolic pattern serves both directions.
    ///
    /// A singular or ill-conditioned `J` fails loud through the existing
    /// [`SolverDomain::SpaceMatrix`] error family — faer reports a
    /// structural deficiency at factor time, and a numerical deficiency
    /// (a structurally full-rank but rank-deficient value) as a non-finite
    /// result, caught here so no `±inf`/`NaN` ever reaches the adjoint
    /// driver. Never garbage.
    pub fn solve_transpose_with_backend(
        &self,
        symbolic: &FaerSymbolicMatrix,
    ) -> crate::error::Result<Array1<f64>> {
        let a = SparseColMat::try_new_from_triplets(self.size, self.size, &self.triplets)
            .map_err(|err| {
                AnalogError::cause(
                    crate::error::SolverDomain::SpaceMatrix,
                    "The library threw an error while trying to create the LHS of the sparse matrix",
                    Box::new(err),
                )
            })?;

        let b = Col::from_fn(self.size, |i| self.right_hand_side_vector[i]);

        let lu = faer::sparse::linalg::solvers::Lu::try_new_with_symbolic(
            symbolic.pattern.clone(),
            a.as_ref(),
        )
        .map_err(|err| {
            AnalogError::cause(
                crate::error::SolverDomain::SpaceMatrix,
                "the transpose solve requires a structurally non-singular Jacobian",
                Box::new(err),
            )
        })?;

        let mut lambda = lu.solve_transpose(&b).as_ref().iter().cloned().collect::<Array1<f64>>();
        // a row of the transposed system holds the column of an unknown: a conductance far above the others beside it, as a
        // closed switch or a shorting resistor stamps, leaves the same error in a multiplier as in a forward solution
        if let Some(remainder) = self.uneven_remainder(&lambda, |entry| (entry.col, entry.row)) {
            let correction = lu.solve_transpose(&Col::from_fn(self.size, |row| remainder[row]));
            for (value, moved) in lambda.iter_mut().zip(correction.as_ref().iter()) {
                *value += *moved;
            }
        }
        // faer's symbolic LU catches *structural* singularity (a rank-
        // deficient sparsity pattern) at `try_new_with_symbolic`, but a
        // numerically singular matrix whose pattern is non-singular slips
        // through with `±inf`/`NaN` in the result. The Newton loop applies
        // the identical finiteness gate (`math/newton_raphson.rs:197`);
        // the adjoint must refuse garbage just as loud — a silent NaN here
        // would propagate as a wrong gradient to every host consumer.
        if lambda.iter().any(|x| !x.is_finite()) {
            return Err(AnalogError::simple(
                crate::error::SolverDomain::SpaceMatrix,
                "the transpose solve returned a non-finite result — the Jacobian is \
                 numerically singular or ill-conditioned",
            ));
        }
        Ok(lambda)
    }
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
        if let Some(remainder) = self.uneven_remainder(&solution, |entry| (entry.row, entry.col)) {
            let correction = lu.solve(&Col::from_fn(self.size, |row| remainder[row]));
            for (value, moved) in solution.iter_mut().zip(correction.as_ref().iter()) {
                *value += *moved;
            }
        }
        Ok(solution)
    }

    /// What `solution` leaves of the right-hand side, `b - A x`, when it is not small beside the terms of some row; `None`
    /// when every row balances, and the solution stands as the factors gave it. `place` gives the row and the column an entry
    /// has in `A`: its own, or the two exchanged for the transposed system.
    ///
    /// The error of a factorization is small beside the largest entries of the matrix, not beside those of each row: next
    /// to a companion row of `1 / h`, a node whose one flow is 0 is given a flow of 1e-9. One step of iterative refinement
    /// with the same factors makes the error small beside each row's own terms (R. D. Skeel, "Iterative refinement implies
    /// numerical stability for Gaussian elimination", Math. Comp. 35, 1980).
    fn uneven_remainder(&self, solution: &Array1<E>, place: impl Fn(&Triplet<usize, usize, E>) -> (usize, usize)) -> Option<Vec<E>> {
        let mut remainder = self.right_hand_side_vector.clone();
        let mut largest: Vec<f64> = remainder.iter().map(|value| NumberScalar::abs(*value)).collect();
        for entry in &self.triplets {
            let (row, column) = place(entry);
            let term = entry.val * solution[column];
            remainder[row] -= term;
            largest[row] = largest[row].max(NumberScalar::abs(term));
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

    // ── dv-gradients T7: the real transpose solve Jᵀλ = b ────────────────────
    //
    // The adjoint primitive (DVG-08). Sibling of the noise adjoint at
    // `analyses/noise.rs:240` — same idea, real-valued, a different code
    // path. The spec (D6) names this distinction deliberately so the
    // optimistic "reuse the noise adjoint" reading cannot survive.

    /// Bare index carrier — the same shape the `reset…` test above uses.
    #[derive(Clone, Copy, Debug)]
    struct FaerIndex(usize);
    impl AsIndex for FaerIndex {
        fn as_index(&self) -> Option<usize> {
            Some(self.0)
        }
    }

    /// A stamped system the tests solve.
    struct StampedSystem;

    impl StampedSystem {
        /// Build a stamped system + its symbolic pattern from raw `(r, c, v)`
        /// rows plus an RHS — the smallest legible assembly of a Jacobian.
        fn assemble(size: usize, matrix: &[(usize, usize, f64)], rhs: &[f64])
            -> (FaerSparseLinearSystem<f64>, FaerSymbolicMatrix)
        {
            let mut stamps: Vec<Stamp<FaerIndex, f64>> = Vec::new();
            for &(r, c, v) in matrix {
                stamps.push(Stamp::Matrix(FaerIndex(r), FaerIndex(c), v));
            }
            for (i, &v) in rhs.iter().enumerate() {
                stamps.push(Stamp::RightHandSide(FaerIndex(i), v));
            }
            let symbolic = FaerSymbolicMatrix::new(size, stamps.clone())
                .expect("symbolic pattern builds");
            let mut system: FaerSparseLinearSystem<f64> = FaerSparseLinearSystem::new(size);
            system.apply_stamps(stamps);
            (system, symbolic)
        }
    }

    // DVG-08: a real transpose solve against a known small system.
    //
    // J = [[2, 5], [1, 3]]   (non-symmetric, det = 1)
    // Jᵀ = [[2, 1], [5, 3]]
    // Solving Jᵀ λ = [1, 0]ᵀ:
    //     2λ₁ + λ₂  = 1
    //     5λ₁ + 3λ₂ = 0
    // → λ₂ = 1 − 2λ₁ → 5λ₁ + 3 − 6λ₁ = 0 → λ₁ = 3, λ₂ = −5
    // Hand-derived expected: λ = [3, −5].
    #[test]
    fn real_transpose_solve_matches_a_hand_computed_lambda() {
        let (system, symbolic) = StampedSystem::assemble(
            2,
            &[(0, 0, 2.0), (0, 1, 5.0), (1, 0, 1.0), (1, 1, 3.0)],
            &[1.0, 0.0],
        );

        let lambda = system
            .solve_transpose_with_backend(&symbolic)
            .expect("transpose solve converges on a well-conditioned 2×2");

        assert_eq!(lambda.len(), 2, "λ has the system size");
        assert!(
            (lambda[0] - 3.0).abs() < 1e-12,
            "λ₀ = 3 (hand-computed), got {}",
            lambda[0]
        );
        assert!(
            (lambda[1] - (-5.0)).abs() < 1e-12,
            "λ₁ = −5 (hand-computed), got {}",
            lambda[1]
        );
    }

    // DVG-08: the existing factorization is reused, not refactored.
    //
    // The proof is structural: the same `FaerSymbolicMatrix` (one symbolic
    // pattern) serves the forward solve `Jx = b` and the transpose solve
    // `Jᵀλ = c` against the same numeric Jacobian. A path that rebuilt a
    // transposed symbolic per direction would need a second pattern object;
    // here, one pattern answers both. The values are checked against the
    // analytic inverse so the assertion is on the math, not just "it ran".
    #[test]
    fn one_symbolic_factorization_serves_both_forward_and_transpose_solves() {
        // Same J as above; the analytic inverse is J⁻¹ = [[3, −5], [−1, 2]]
        // (det = 1). Forward solve Jx = b for b = [4, 1] → x = J⁻¹ b = [7, −2].
        // Transpose solve Jᵀλ = c for c = [1, 0] → λ = [3, −5] (hand-derived
        // above).
        let (system, symbolic) = StampedSystem::assemble(
            2,
            &[(0, 0, 2.0), (0, 1, 5.0), (1, 0, 1.0), (1, 1, 3.0)],
            &[4.0, 1.0],
        );

        // Forward solve against the same pattern.
        let x = system.solve_with_backend(&symbolic).expect("forward solve");
        assert!(
            (x[0] - 7.0).abs() < 1e-12 && (x[1] - (-2.0)).abs() < 1e-12,
            "forward Jx = b matches the analytic inverse: got {:?}",
            x
        );

        // Re-stamp the RHS only — the matrix triplets stay; only `b`
        // changes. This is the exact pattern the adjoint driver uses: one
        // Jacobian, two right-hand sides, one symbolic pattern.
        let mut again: FaerSparseLinearSystem<f64> = FaerSparseLinearSystem::new(2);
        again.apply_stamps(vec![
            Stamp::Matrix(FaerIndex(0), FaerIndex(0), 2.0),
            Stamp::Matrix(FaerIndex(0), FaerIndex(1), 5.0),
            Stamp::Matrix(FaerIndex(1), FaerIndex(0), 1.0),
            Stamp::Matrix(FaerIndex(1), FaerIndex(1), 3.0),
            Stamp::RightHandSide(FaerIndex(0), 1.0),
            Stamp::RightHandSide(FaerIndex(1), 0.0),
        ]);

        let lambda = again
            .solve_transpose_with_backend(&symbolic)
            .expect("transpose solve with the reused symbolic pattern");
        assert!(
            (lambda[0] - 3.0).abs() < 1e-12 && (lambda[1] - (-5.0)).abs() < 1e-12,
            "transpose Jᵀλ = c with the same symbolic pattern matches: got {:?}",
            lambda
        );
    }

    // DVG-08: a singular Jacobian fails loud, never returns garbage.
    //
    // J = [[1, 1], [1, 1]] (rank 1, det = 0). faer reports
    // `LuError::SymbolicSingular`; the piperine wrapper maps every linear-algebra
    // failure into the existing `SolverDomain::SpaceMatrix` error family —
    // the same path a singular forward solve takes, never an `unwrap` or a
    // silent NaN.
    #[test]
    fn singular_system_fails_loud_through_the_existing_error_family() {
        let (system, symbolic) = StampedSystem::assemble(
            2,
            &[(0, 0, 1.0), (0, 1, 1.0), (1, 0, 1.0), (1, 1, 1.0)],
            &[1.0, 0.0],
        );

        let err = system
            .solve_transpose_with_backend(&symbolic)
            .expect_err("singular J must refuse the transpose solve");
        let msg = err.to_string();
        assert!(
            msg.contains("SpaceMatrix") || msg.contains("non-singular"),
            "the failure routes through the SolverDomain error family: {msg}"
        );
    }

    /// Two nodes joined by 1e6 S, and a third tied to the second by 1e-12 S. For an output at the third node the multiplier
    /// there is `1 / (small + 1e-3)`, and that of the second is `small / (large + small + side)` of it: 1e-15, which the factors
    /// alone give to 1e-7, the rounding of the large conductance.
    #[test]
    fn a_small_multiplier_beside_a_large_conductance_is_exact() {
        let (large, small, side) = (1e6, 1e-12, 3e-5);
        let matrix = [
            (0, 0, large), (0, 1, -large), (0, 3, 1.0),
            (1, 0, -large), (1, 1, large + small), (1, 1, side), (1, 2, -small),
            (2, 0, 7e-4), (2, 1, -small), (2, 2, small + 1e-3),
            (3, 0, 1.0),
        ];
        let (system, symbolic) = StampedSystem::assemble(4, &matrix, &[0.0, 0.0, 1.0, 0.0]);
        let multipliers = system.solve_transpose_with_backend(&symbolic).expect("the transposed system solves");
        let exact = small / (small + 1e-3) / (large + small + side);
        assert!((multipliers[1] / exact - 1.0).abs() < 1e-12, "wanted {exact:e}, found {:e}", multipliers[1]);
    }
}
