//! The sparse linear system of the stamps. A full factorization, with partial pivoting, is `faer`'s; the ones after it keep
//! its pivot order and pattern ([`crate::math::kept_factors`]) while the pivots stand.
use std::sync::Arc;

use crate::error::{AnalogError, SolverDomain};
use crate::math::linear::{AsIndex, Stamp, StampTable, Term};
use crate::math::number::NumberScalar;
use faer::dyn_stack::{MemBuffer, MemStack};
use faer::perm::PermRef;
use faer::sparse::linalg::{LuError, colamd};
use faer::sparse::linalg::lu::simplicial::{self, SimplicialLu};
use faer::sparse::{Pair, SparseColMat, SparseColMatRef, SymbolicSparseColMat, Triplet};
use crate::math::kept_factors::KeptFactors;

use crate::math::singular::StructuralRank;
use ndarray::Array1;

/// The order the columns of a matrix pattern are eliminated in (the library's column approximate minimum degree), made once
/// for a pattern. It orders the columns for any row pivoting. An order of `A + A^T`, which assumes the diagonal pivots, fills
/// less on some patterns and loses the small flows of a circuit: with the pivots taken by magnitude, the currents of a
/// ring oscillator came out with a backward error of 1 and its Newton never settled.
#[derive(Clone)]
pub struct FaerSymbolicMatrix {
    size: usize,
    /// The column eliminated at each position.
    columns: Arc<Vec<usize>>,
    /// The position each column is eliminated at.
    positions: Arc<Vec<usize>>,
}

impl FaerSymbolicMatrix {
    /// The order of the matrix.
    pub fn size(&self) -> usize {
        self.size
    }

    /// The elimination order of the pattern `stamps` fill in a matrix of order `size`.
    pub fn new<A: AsIndex, E: NumberScalar>(
        size: usize,
        stamps: Vec<Stamp<A, E>>,
    ) -> crate::error::Result<Self> {
        let failed = |cause: Box<dyn std::error::Error + Send + Sync>| {
            AnalogError::cause(SolverDomain::SpaceMatrix, "The library threw an error while trying to create the symbolic matrix", cause)
        };
        let positions: Vec<Pair<usize, usize>> = stamps
            .iter()
            .filter_map(|stamp| match stamp {
                Stamp::Matrix(row, column, _) => Some(Pair { row: row.as_index()?, col: column.as_index()? }),
                Stamp::RightHandSide(..) => None,
            })
            .collect();
        if !StructuralRank::is_full(size, positions.iter().map(|entry| (entry.row, entry.col))) {
            return Err(AnalogError::simple(
                SolverDomain::SpaceMatrix,
                "the pattern of the matrix is structurally singular: its rows cannot be matched with its columns",
            ));
        }
        let (structure, _) = SymbolicSparseColMat::try_new_from_indices(size, size, &positions).map_err(|error| failed(Box::new(error)))?;
        let (mut columns, mut inverse) = (vec![0; size], vec![0; size]);
        let mut memory = MemBuffer::try_new(colamd::order_scratch::<usize>(size, size, structure.compute_nnz()))
            .map_err(|_| failed(Box::new(faer::sparse::FaerError::OutOfMemory)))?;
        colamd::order(&mut columns, &mut inverse, structure.as_ref(), colamd::Control::default(), MemStack::new(&mut memory))
            .map_err(|error| failed(Box::new(error)))?;
        Ok(Self { size, columns: Arc::new(columns), positions: Arc::new(inverse) })
    }
}

/// The matrix of a system and the value of it each stamped entry adds to.
struct MatrixSlots<E: NumberScalar> {
    /// Per entry, in the order they are stamped, the place of its position among the values of `matrix`.
    of_entry: Vec<usize>,
    /// The matrix, each value the sum of its entries in the order they were stamped.
    matrix: SparseColMat<usize, E>,
}

impl<E: NumberScalar> MatrixSlots<E> {
    /// The matrix of order `size` that `entries` fill.
    fn of(size: usize, entries: &[Triplet<usize, usize, E>]) -> crate::error::Result<Self> {
        let positions: Vec<Pair<usize, usize>> = entries.iter().map(|entry| Pair { row: entry.row, col: entry.col }).collect();
        let (structure, _) = SymbolicSparseColMat::try_new_from_indices(size, size, &positions).map_err(|error| {
            AnalogError::cause(SolverDomain::SpaceMatrix, "The library threw an error while trying to create the LHS of the sparse matrix", Box::new(error))
        })?;
        let columns = structure.col_ptr();
        // the rows of a column the library made are in order, and hold that of every entry of it
        let of_entry: Vec<usize> = entries
            .iter()
            .map(|entry| columns[entry.col] + structure.row_idx()[columns[entry.col]..columns[entry.col + 1]].partition_point(|row| *row < entry.row))
            .collect();
        let mut values = vec![E::zero(); structure.row_idx().len()];
        for (entry, place) in entries.iter().zip(&of_entry) {
            values[*place] += entry.val;
        }
        Ok(Self { of_entry, matrix: SparseColMat::new(structure, values) })
    }
}

/// The full factorization of the library, with partial pivoting, and what it works in.
struct FullFactorization<E: NumberScalar> {
    factors: SimplicialLu<usize, E>,
    /// The row of the matrix pivoted at each position.
    row_of_position: Vec<usize>,
    /// The position each row of the matrix was pivoted at.
    position_of_row: Vec<usize>,
    /// Made at the first factorization.
    memory: Option<MemBuffer>,
    /// The values of the matrix with its rows scaled, which is what is factored.
    scaled: Vec<E>,
}

impl<E: NumberScalar> FullFactorization<E> {
    /// Nothing factored yet, of order `size`.
    fn new(size: usize) -> Self {
        Self { factors: SimplicialLu::new(), row_of_position: vec![0; size], position_of_row: vec![0; size], memory: None, scaled: Vec::new() }
    }

    /// Factors `matrix`, its rows scaled, in the column order of `symbolic`, choosing its pivots, and gives the factors and
    /// the scale to `kept`.
    fn factor(&mut self, symbolic: &FaerSymbolicMatrix, matrix: SparseColMatRef<'_, usize, E>, kept: &mut KeptFactors<E>) -> Result<(), LuError> {
        let size = symbolic.size;
        let memory = match &mut self.memory {
            Some(memory) => memory,
            empty => {
                let required = simplicial::factorize_simplicial_numeric_lu_scratch::<usize, E>(size, size);
                empty.insert(MemBuffer::try_new(required).map_err(|_| faer::sparse::FaerError::OutOfMemory)?)
            }
        };
        let order = PermRef::new_checked(&symbolic.columns, &symbolic.positions, size);
        kept.scale.take(matrix, &mut self.scaled);
        let matrix = SparseColMatRef::new(matrix.symbolic(), self.scaled.as_slice());
        simplicial::factorize_simplicial_numeric_lu(
            &mut self.row_of_position,
            &mut self.position_of_row,
            &mut self.factors,
            matrix,
            order,
            MemStack::new(memory),
        )?;
        kept.keep(&self.factors, &self.position_of_row);
        Ok(())
    }
}

/// The factors, the working memory and the vector of the solves of one system, kept from one to the next.
struct SolveWorkspace<E: NumberScalar> {
    /// The factors in the order the last full factorization chose.
    kept: KeptFactors<E>,
    full: FullFactorization<E>,
    /// What the first solution leaves of the right side, then the move that solves it.
    remainder: Vec<E>,
}

impl<E: NumberScalar> SolveWorkspace<E> {
    /// The workspace of a system of order `size`.
    fn new(size: usize) -> Self {
        Self { kept: KeptFactors::new(size), full: FullFactorization::new(size), remainder: vec![num_traits::zero(); size] }
    }

    /// Solves `matrix * solution = right` in the column order of `symbolic`, then once more with the same factors for the
    /// remainder that `remainder` writes; when it answers `false` the solution stays as the factors gave it.
    ///
    /// The factors are those of the kept order while its pivots stand, and of a full factorization otherwise.
    fn solve(
        &mut self,
        symbolic: &FaerSymbolicMatrix,
        matrix: SparseColMatRef<'_, usize, E>,
        right: &[E],
        solution: &mut [E],
        remainder: impl FnOnce(&[E], &mut [E]) -> bool,
    ) -> Result<(), LuError> {
        if !self.kept.replay(&symbolic.columns, matrix) {
            self.full.factor(symbolic, matrix, &mut self.kept)?;
        }
        solution.copy_from_slice(right);
        self.kept.solve_in_place(&symbolic.columns, solution);
        if remainder(solution, &mut self.remainder) {
            self.kept.solve_in_place(&symbolic.columns, &mut self.remainder);
            solution.iter_mut().zip(&self.remainder).for_each(|(value, moved)| *value += *moved);
        }
        // the pivots give a zero the sign of the order of elimination, which is no part of the answer
        solution.iter_mut().for_each(|value| *value += num_traits::zero());
        Ok(())
    }
}

/// Stamped sparse matrix and right-hand side for a numeric LU solve.
///
/// What a solve needs beside the values is kept for the next: while the stamps come at the same positions and in the same order,
/// a value is written over the last one and nothing is sorted or allocated.
pub struct FaerSparseLinearSystem<E: NumberScalar> {
    /// The matrix entries stamped since the last reset, repeated positions included, then those of an earlier stamping not
    /// written over yet.
    entries: Vec<Triplet<usize, usize, E>>,
    /// How many entries were stamped since the last reset.
    stamped: usize,
    /// The matrix `entries` fill, each value added as its entry is stamped; `None` once their positions have changed.
    slots: Option<MatrixSlots<E>>,
    workspace: SolveWorkspace<E>,
    /// The assembly whose table fills the first entries, when one does.
    tabled: Option<u64>,
    /// Per row, the largest term of a remainder.
    largest: Vec<f64>,
    /// Accumulated right-hand-side contributions by row.
    pub right_hand_side_vector: Vec<E>,
    /// Number of unknowns and equations.
    pub size: usize,
}

impl<E: NumberScalar> FaerSparseLinearSystem<E> {
    /// The largest remainder of a row that balances, relative to its largest term: half the digits of a double.
    const BALANCED_ROW: f64 = 1.5e-8;

    /// An empty system of order `size`.
    pub fn new(size: usize) -> Self {
        Self {
            entries: Vec::with_capacity(size * 4),
            stamped: 0,
            slots: None,
            tabled: None,
            workspace: SolveWorkspace::new(size),
            largest: vec![0.0; size],
            right_hand_side_vector: vec![E::zero(); size],
            size,
        }
    }

    /// Lets go of the order the last factorization chose: the next solve factors in full.
    pub fn forget_order(&mut self) {
        self.workspace.kept.forget();
    }

    /// Starts another stamping: no entry, and a right side of zeros. The positions of the last one are kept to be written over.
    pub fn reset(&mut self) {
        self.stamped = 0;
        self.right_hand_side_vector.fill(E::zero());
        if let Some(slots) = &mut self.slots {
            slots.matrix.val_mut().fill(E::zero());
        }
    }

    /// Adds every stamp of `stamps`, which the caller keeps (and can refill) afterwards.
    pub fn apply_stamps_from<A: AsIndex>(&mut self, stamps: &[Stamp<A, E>]) {
        if self.stamped == 0 {
            self.tabled = None;
        }
        self.apply_each(stamps, |_| ());
    }

    /// [`apply_stamps_from`](Self::apply_stamps_from), appending to `terms` the stamps that are not 0, in their order.
    pub(crate) fn apply_stamps_gathering<A: AsIndex>(&mut self, stamps: &[Stamp<A, E>], terms: &mut Vec<Term<E>>) {
        self.apply_each(stamps, |term| terms.push(term));
    }

    /// Adds the values of a table at its places, first after a [`reset`](Self::reset), and appends to `terms` those that are
    /// not 0, in their order. Once the matrix holds the places of `key`'s table each value goes to its own, with nothing
    /// matched.
    pub(crate) fn apply_table<A>(&mut self, key: u64, table: &StampTable<A>, values: &[E], terms: &mut Vec<Term<E>>) {
        debug_assert_eq!(self.stamped, 0, "a table is applied first");
        let count = table.matrix.len();
        match &mut self.slots {
            Some(slots) if self.tabled == Some(key) && slots.of_entry.len() >= count => {
                let sums = slots.matrix.val_mut();
                for ((entry, &place), &(at, ..)) in self.entries[..count].iter_mut().zip(&slots.of_entry[..count]).zip(&table.matrix) {
                    entry.val = values[at];
                    sums[place] += values[at];
                }
                self.stamped = count;
            }
            _ => {
                for &(at, row, column) in &table.matrix {
                    self.apply_entry(row, column, values[at]);
                }
                self.tabled = Some(key);
            }
        }
        for &(at, row) in &table.right {
            self.right_hand_side_vector[row] += values[at];
        }
        let added = table.places().iter().zip(values).filter(|(_, value)| **value != E::zero());
        terms.extend(added.map(|(place, &value)| Term { row: place.row, column: place.column, value }));
    }

    /// Adds every stamp of `stamps`, and gives `each` those that are not 0.
    fn apply_each<A: AsIndex>(&mut self, stamps: &[Stamp<A, E>], mut each: impl FnMut(Term<E>)) {
        for stamp in stamps {
            match stamp {
                Stamp::Matrix(r, c, val) => {
                    if let (Some(row), Some(column)) = (r.as_index(), c.as_index()) {
                        self.apply_entry(row, column, *val);
                        if *val != E::zero() {
                            each(Term { row, column: Some(column), value: *val });
                        }
                    }
                }
                Stamp::RightHandSide(r, val) => {
                    if let Some(row) = r.as_index() {
                        self.right_hand_side_vector[row] += *val;
                        if *val != E::zero() {
                            each(Term { row, column: None, value: *val });
                        }
                    }
                }
            }
        }
    }

    /// Adds `value` at `row` and `column` of the matrix.
    fn apply_entry(&mut self, row: usize, column: usize, value: E) {
        match self.entries.get_mut(self.stamped) {
            Some(kept) if kept.row == row && kept.col == column => kept.val = value,
            Some(kept) => {
                *kept = Triplet::new(row, column, value);
                self.slots = None;
            }
            None => {
                self.entries.push(Triplet::new(row, column, value));
                self.slots = None;
            }
        }
        if let Some(slots) = &mut self.slots {
            match slots.of_entry.get(self.stamped) {
                // a zero leaves the sum of its place as it is: most partials are zero where a model stands
                Some(_) if value == E::zero() => {}
                Some(&place) => slots.matrix.val_mut()[place] += value,
                None => self.slots = None,
            }
        }
        self.stamped += 1;
    }

    /// Adds every stamp of `stamps`.
    pub fn apply_stamps<A: AsIndex>(&mut self, stamps: Vec<Stamp<A, E>>) {
        self.apply_stamps_from(&stamps);
    }

    /// The matrix entries stamped since the last reset, repeated positions included.
    pub fn triplets(&self) -> &[Triplet<usize, usize, E>] {
        &self.entries[..self.stamped]
    }

    /// The matrix entries stamped since the last reset, as `(row, column, value)`: what a
    /// singularity diagnosis reads after a failed solve.
    pub fn matrix_entries(&self) -> Vec<(usize, usize, E)> {
        self.triplets().iter().map(|t| (t.row, t.col, t.val)).collect()
    }

    /// Solves the stamped system against `symbolic`, the analysis of its pattern.
    pub fn solve_with_backend(
        &mut self,
        symbolic: &FaerSymbolicMatrix,
    ) -> crate::error::Result<Array1<E>> {
        let mut solution = vec![E::zero(); self.size];
        let mut largest = std::mem::take(&mut self.largest);
        let solved = self.solve_refined(symbolic, &mut solution, |entries, right, solution, remainder| {
            Self::uneven_remainder(entries, right, solution, remainder, &mut largest)
        });
        self.largest = largest;
        solved?;
        Ok(Array1::from(solution))
    }

    /// The matrix of the entries stamped, which is made again when their positions changed.
    fn matrix(&mut self) -> crate::error::Result<()> {
        if self.slots.as_ref().is_some_and(|slots| slots.of_entry.len() == self.stamped) {
            return Ok(());
        }
        // another pattern: the kept order is of the old one
        self.workspace.kept.forget();
        self.slots = Some(MatrixSlots::of(self.size, &self.entries[..self.stamped])?);
        Ok(())
    }

    /// Solves the stamped system against `symbolic` into `solution`, then once more with the same factors for what that solution
    /// leaves of the right-hand side, `b - A x`. `remainder` is given the entries, the right side and the solution, and writes
    /// it; when it answers `false` the solution stays as the factors gave it.
    pub fn solve_refined(
        &mut self,
        symbolic: &FaerSymbolicMatrix,
        solution: &mut [E],
        remainder: impl FnOnce(&[Triplet<usize, usize, E>], &[E], &[E], &mut [E]) -> bool,
    ) -> crate::error::Result<()> {
        // a circuit whose every node is explicit has no equation: its solution is empty
        if self.size == 0 {
            return Ok(());
        }
        self.matrix()?;
        let Some(slots) = &self.slots else { return Ok(()) };
        let entries = &self.entries[..self.stamped];
        let right = &self.right_hand_side_vector;
        self.workspace
            .solve(symbolic, slots.matrix.as_ref(), right, solution, |solution, left| remainder(entries, right, solution, left))
            .map_err(Self::refused)
    }

    /// Solves for another right side with the factors of the last solve, in place: `values` holds it by row and is given the
    /// solution by column. Only after a solve that succeeded.
    pub fn solve_kept(&mut self, symbolic: &FaerSymbolicMatrix, values: &mut [E]) {
        if self.size != 0 {
            self.workspace.kept.solve_in_place(&symbolic.columns, values);
        }
    }

    /// The error of a solve the library refused.
    fn refused(cause: LuError) -> AnalogError {
        AnalogError::cause(SolverDomain::SpaceMatrix, "The library threw an error while trying to create the RHS of the sparse matrix", Box::new(cause))
    }

    /// Writes to `remainder` what `solution` leaves of the right-hand side, `b - A x`, and answers whether it is not small beside
    /// the terms of some row; when every row balances the solution stands as the factors gave it.
    ///
    /// The error of a factorization is small beside the largest entries of the matrix, not beside those of each row: next
    /// to a companion row of `1 / h`, a node whose one flow is 0 is given a flow of 1e-9. One step of iterative refinement
    /// with the same factors makes the error small beside each row's own terms (R. D. Skeel, "Iterative refinement implies
    /// numerical stability for Gaussian elimination", Math. Comp. 35, 1980).
    fn uneven_remainder(entries: &[Triplet<usize, usize, E>], right: &[E], solution: &[E], remainder: &mut [E], largest: &mut [f64]) -> bool {
        remainder.copy_from_slice(right);
        largest.iter_mut().zip(remainder.iter()).for_each(|(largest, value)| *largest = NumberScalar::abs(*value));
        for entry in entries {
            let term = entry.val * solution[entry.col];
            remainder[entry.row] -= term;
            largest[entry.row] = largest[entry.row].max(NumberScalar::abs(term));
        }
        let unbalanced = remainder.iter().zip(largest.iter()).any(|(left, term)| NumberScalar::abs(*left) > Self::BALANCED_ROW * term);
        unbalanced && remainder.iter().all(NumberScalar::is_finite)
    }
}

/// A stamped matrix factored once: it solves for as many right sides as asked, forward and transposed.
pub struct FactoredMatrix {
    factors: std::cell::RefCell<KeptFactors<f64>>,
    symbolic: FaerSymbolicMatrix,
}

impl FactoredMatrix {
    /// The solution of `J * x = right_side`.
    pub fn solve(&self, right_side: &[f64]) -> crate::error::Result<Vec<f64>> {
        let mut values = self.column(right_side)?;
        self.factors.borrow_mut().solve_in_place(&self.symbolic.columns, &mut values);
        Self::finite(values)
    }

    /// The solution of the transposed system, `J^T * x = right_side`, by the same factors.
    pub fn solve_transposed(&self, right_side: &[f64]) -> crate::error::Result<Vec<f64>> {
        let mut values = self.column(right_side)?;
        self.factors.borrow_mut().solve_transposed_in_place(&self.symbolic.columns, &mut values);
        Self::finite(values)
    }

    /// `right_side` as a column, refused when it is not of the order of the matrix.
    fn column(&self, right_side: &[f64]) -> crate::error::Result<Vec<f64>> {
        if right_side.len() != self.symbolic.size {
            let message = format!("a right side of {} entries for a matrix of order {}", right_side.len(), self.symbolic.size);
            return Err(AnalogError::simple(crate::error::SolverDomain::SpaceMatrix, message));
        }
        Ok(right_side.to_vec())
    }

    /// `solution`, refused when an entry is not finite: the matrix is singular in its numbers.
    fn finite(solution: Vec<f64>) -> crate::error::Result<Vec<f64>> {
        if solution.iter().any(|value| !value.is_finite()) {
            let message = "a solve with the factored Jacobian returned a non-finite result: the matrix is numerically singular or ill-conditioned";
            return Err(AnalogError::simple(crate::error::SolverDomain::SpaceMatrix, message));
        }
        Ok(solution)
    }
}

impl FaerSparseLinearSystem<f64> {
    /// The stamped matrix factored in the column order of `symbolic`; the right side is not read.
    pub fn factor(&self, symbolic: &FaerSymbolicMatrix) -> crate::error::Result<FactoredMatrix> {
        let failed = |cause: Box<dyn std::error::Error + Send + Sync>| AnalogError::cause(crate::error::SolverDomain::SpaceMatrix, "the Jacobian could not be factored", cause);
        let matrix = SparseColMat::try_new_from_triplets(self.size, self.size, self.triplets()).map_err(|error| failed(Box::new(error)))?;
        let mut factors = KeptFactors::new(self.size);
        FullFactorization::new(self.size).factor(symbolic, matrix.as_ref(), &mut factors).map_err(|error| failed(Box::new(error)))?;
        Ok(FactoredMatrix { factors: factors.into(), symbolic: symbolic.clone() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stamps of a matrix of order 4 whose positions repeat, drawn from a fixed sequence, and how they are solved.
    struct RepeatedStamps;

    impl RepeatedStamps {
        /// Sixty entries over ten positions, in an order that is not theirs, whose sums depend on the order they are made in.
        fn drawn(seed: u64) -> Vec<Stamp<usize, f64>> {
            let mut state = seed;
            let mut draw = || {
                state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                state >> 33
            };
            let mut stamps: Vec<Stamp<usize, f64>> = (0..60)
                .map(|entry| {
                    let row = entry * 7 % 4;
                    let column = [row, (row + 1) % 4, 0][entry % 3];
                    Stamp::Matrix(row, column, (draw() as f64 / 1e9 - 1.0) * 10f64.powi((draw() % 9) as i32 - 4))
                })
                .collect();
            stamps.extend((0..4).map(|row| Stamp::RightHandSide(row, draw() as f64 / 1e9)));
            stamps
        }

        /// The solution of a system made for this one solve.
        fn alone(symbolic: &FaerSymbolicMatrix, stamps: &[Stamp<usize, f64>]) -> Vec<u64> {
            Self::kept(&mut FaerSparseLinearSystem::new(4), symbolic, stamps)
        }

        /// The solution of `system`, stamped again with `stamps`.
        fn kept(system: &mut FaerSparseLinearSystem<f64>, symbolic: &FaerSymbolicMatrix, stamps: &[Stamp<usize, f64>]) -> Vec<u64> {
            let mut solution = [0.0; 4];
            system.reset();
            system.apply_stamps_from(stamps);
            system.solve_refined(symbolic, &mut solution, |_, _, _, _| false).expect("a solution");
            solution.iter().map(|value| value.to_bits()).collect()
        }
    }

    #[test]
    fn a_kept_system_gives_the_bits_of_one_made_anew() {
        let symbolic = FaerSymbolicMatrix::new(4, RepeatedStamps::drawn(1)).expect("the pattern is regular");
        let mut system = FaerSparseLinearSystem::new(4);
        for seed in 1..200 {
            let mut stamps = RepeatedStamps::drawn(seed);
            // every third system has fewer entries, and every fifth the same in another order
            if seed % 3 == 0 {
                stamps.truncate(50);
            }
            if seed % 5 == 0 {
                stamps.reverse();
            }
            // as at the start of an analysis: no order is kept from the system before
            system.forget_order();
            assert_eq!(RepeatedStamps::kept(&mut system, &symbolic, &stamps), RepeatedStamps::alone(&symbolic, &stamps), "system {seed}");
        }
    }

    /// Matrices of order 3 of one pattern, every position stamped, solved one after another in one system.
    struct TwoIterations;

    impl TwoIterations {
        fn stamps(rows: [[f64; 3]; 3]) -> Vec<Stamp<usize, f64>> {
            let mut stamps: Vec<Stamp<usize, f64>> =
                (0..3).flat_map(|row| (0..3).map(move |column| Stamp::Matrix(row, column, rows[row][column]))).collect();
            stamps.extend((0..3).map(|row| Stamp::RightHandSide(row, 1.0 + row as f64)));
            stamps
        }

        /// The solution of `second`, in a system that factored `first` before it, and in one that did not.
        fn after_and_alone(first: [[f64; 3]; 3], second: [[f64; 3]; 3]) -> (crate::error::Result<Array1<f64>>, crate::error::Result<Array1<f64>>) {
            let symbolic = FaerSymbolicMatrix::new(3, Self::stamps(first)).expect("the pattern is regular");
            let solve = |system: &mut FaerSparseLinearSystem<f64>, rows| {
                system.reset();
                system.apply_stamps_from(&Self::stamps(rows));
                system.solve_with_backend(&symbolic)
            };
            let mut kept = FaerSparseLinearSystem::new(3);
            solve(&mut kept, first).expect("the first matrix is regular");
            (solve(&mut kept, second), solve(&mut FaerSparseLinearSystem::new(3), second))
        }
    }

    #[test]
    fn a_pivot_that_vanishes_between_two_iterations_is_chosen_again() {
        let (after, alone) = TwoIterations::after_and_alone(
            [[4.0, 1.0, 1.0], [1.0, 4.0, 1.0], [1.0, 1.0, 4.0]],
            [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        );
        assert_eq!(after.expect("a solution"), ndarray::array![2.0, 1.0, 3.0]);
        assert_eq!(alone.expect("a solution"), ndarray::array![2.0, 1.0, 3.0]);
    }

    #[test]
    fn a_pivot_that_turns_small_beside_its_column_is_chosen_again() {
        // in the kept order the pivot would be 1e-20 beside two 1s: the two rows under it would be the same
        let (after, alone) = TwoIterations::after_and_alone(
            [[4.0, 1.0, 1.0], [1.0, 4.0, 1.0], [1.0, 1.0, 4.0]],
            [[1e-20, 1.0, 1.0], [1.0, 1.0, 0.0], [1.0, 0.0, 1.0]],
        );
        assert_eq!(after.expect("a solution"), ndarray::array![2.0, 0.0, 1.0]);
        assert_eq!(alone.expect("a solution"), ndarray::array![2.0, 0.0, 1.0]);
    }

    #[test]
    fn an_entry_that_was_0_at_the_first_factorization_is_in_the_kept_pattern() {
        let (after, alone) = TwoIterations::after_and_alone(
            [[4.0, 0.0, 0.0], [0.0, 4.0, 0.0], [0.0, 0.0, 4.0]],
            [[4.0, 1.0, 0.0], [0.0, 4.0, 1.0], [1.0, 0.0, 4.0]],
        );
        let (after, alone) = (after.expect("a solution"), alone.expect("a solution"));
        assert!(after.iter().zip(&alone).all(|(left, right)| (left - right).abs() <= 1e-12 * right.abs()), "{after} {alone}");
    }

    #[test]
    fn a_matrix_singular_in_its_numbers_is_refused_after_a_kept_order_as_before_one() {
        let (after, alone) = TwoIterations::after_and_alone(
            [[4.0, 1.0, 1.0], [1.0, 4.0, 1.0], [1.0, 1.0, 4.0]],
            [[1.0, 1.0, 0.0], [1.0, 1.0, 0.0], [0.0, 0.0, 0.0]],
        );
        let answer = |solved: crate::error::Result<Array1<f64>>| match solved {
            Ok(solution) => format!("{:?}", solution.iter().map(|value| value.is_finite()).collect::<Vec<_>>()),
            Err(cause) => cause.to_string(),
        };
        assert_eq!(answer(after), answer(alone));
    }

    /// A matrix of the six-level MOSFET ring oscillator of the parity suite (`mosfet/mos6`), a step where companion rows of
    /// `1 / h` stand beside the branch rows, with its right side and the solution of it in 80 decimal digits.
    struct RingOscillator {
        stamps: Vec<Stamp<usize, f64>>,
        solution: Vec<f64>,
    }

    impl RingOscillator {
        fn read() -> Self {
            let (mut stamps, mut solution) = (Vec::new(), Vec::new());
            for line in include_str!("testdata/ring_oscillator_companion.txt").lines() {
                let fields: Vec<&str> = line.split(' ').collect();
                let index = |at: usize| fields[at].parse::<usize>().expect("an index");
                let value = |at: usize| fields[at].parse::<f64>().expect("a value");
                match fields[0] {
                    "M" => stamps.push(Stamp::Matrix(index(1), index(2), value(3))),
                    "R" => stamps.push(Stamp::RightHandSide(index(1), value(2))),
                    "X" => solution.push(value(2)),
                    _ => {}
                }
            }
            Self { stamps, solution }
        }
    }

    /// The small currents beside conductances of 1e14 are what a column order can lose: eliminated in the order of `A + A^T`,
    /// which assumes the diagonal pivots, they come out past the Newton test even after the refinement, and the step never
    /// settles.
    #[test]
    fn the_order_of_the_columns_keeps_the_small_currents() {
        let drawn = RingOscillator::read();
        let size = drawn.solution.len();
        let symbolic = FaerSymbolicMatrix::new(size, drawn.stamps.clone()).expect("the pattern is regular");
        let mut system: FaerSparseLinearSystem<f64> = FaerSparseLinearSystem::new(size);
        system.apply_stamps(drawn.stamps);
        let (mut solution, mut largest) = (vec![0.0; size], vec![0.0; size]);
        system
            .solve_refined(&symbolic, &mut solution, |entries, right, solution, left| {
                FaerSparseLinearSystem::uneven_remainder(entries, right, solution, left, &mut largest)
            })
            .expect("the matrix is regular");
        for (unknown, (found, exact)) in solution.iter().zip(&drawn.solution).enumerate() {
            assert!((found - exact).abs() <= 1e-6 * exact.abs() + 1e-12, "unknown {unknown}: {found:e}, exactly {exact:e}");
        }
    }

    /// A row a hundred million million million times its neighbour: unscaled, the pivot by magnitude is taken in it and the
    /// unknown it dwarfs comes out 0 instead of 1. No refinement runs on a kept factorization, so the factors alone answer.
    #[test]
    fn a_pivot_is_chosen_beside_the_size_of_its_own_row() {
        let mut system: FaerSparseLinearSystem<f64> = FaerSparseLinearSystem::new(2);
        let entries = [(0, 0, 2.0), (0, 1, 2e20), (1, 0, 1.0), (1, 1, 1.0)];
        let stamps: Vec<Stamp<usize, f64>> = entries.iter().map(|&(row, column, value)| Stamp::Matrix(row, column, value)).collect();
        let symbolic = FaerSymbolicMatrix::new(2, stamps.clone()).expect("the pattern is regular");
        system.apply_stamps(stamps);
        let factored = system.factor(&symbolic).expect("the matrix is regular");
        let solution = factored.solve(&[2e20, 2.0]).expect("the solve is finite");
        assert!((solution[0] - 1.0).abs() < 1e-12 && (solution[1] - 1.0).abs() < 1e-12, "{solution:?}");
        // the transposed system, of the same factors: 2 x0 + x1 = 3, 2e20 x0 + x1 = 2e20 + 1
        let transposed = factored.solve_transposed(&[3.0, 2e20 + 1.0]).expect("the solve is finite");
        assert!((transposed[0] - 1.0).abs() < 1e-12 && (transposed[1] - 1.0).abs() < 1e-12, "{transposed:?}");
    }

    #[test]
    fn an_unknown_solved_to_zero_has_no_sign() {
        let stamps: Vec<Stamp<usize, f64>> = vec![Stamp::Matrix(0, 0, -1.0), Stamp::Matrix(1, 1, -1.0), Stamp::RightHandSide(1, 2.0)];
        let mut system = FaerSparseLinearSystem::new(2);
        system.apply_stamps_from(&stamps);
        let symbolic = FaerSymbolicMatrix::new(2, stamps).expect("the pattern is regular");
        let solution = system.solve_with_backend(&symbolic).expect("a solution");
        assert_eq!([solution[0].to_bits(), solution[1].to_bits()], [0.0_f64.to_bits(), (-2.0_f64).to_bits()]);
    }

    #[test]
    fn a_reset_empties_the_system() {
        let mut system: FaerSparseLinearSystem<f64> = FaerSparseLinearSystem::new(4);
        system.apply_stamps(vec![Stamp::Matrix(0, 1, 3.0), Stamp::Matrix(1, 1, 2.0), Stamp::RightHandSide(2, -7.0)]);
        assert_eq!((system.triplets().len(), system.right_hand_side_vector[2]), (2, -7.0));
        system.reset();
        assert!(system.triplets().is_empty() && system.matrix_entries().is_empty());
        assert_eq!(system.right_hand_side_vector, [0.0; 4]);
        system.apply_stamps(vec![Stamp::Matrix(0, 1, 5.0)]);
        assert_eq!(system.matrix_entries(), [(0, 1, 5.0)], "an entry of the last stamping is not read");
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
