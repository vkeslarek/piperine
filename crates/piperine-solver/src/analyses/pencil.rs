//! The finite roots of `det(sC − A)` for the descriptor pencil `(A, C)` of a linearized circuit.
//!
//! The rows of a source, of a node without a capacitance or of a loop of capacitances give the pencil roots at infinity. Read
//! from a decomposition those are large numbers, as large as the fast poles of a transistor, and no bound on the size tells one
//! from the other. So the infinite part is taken out before any root is computed: rows are combined until every row either holds a
//! derivative or holds none, and a row without one, `0 = Σ a_j x_j`, gives one unknown by the others and leaves with it. What is
//! left has a regular `C`, and its roots are all of the finite ones.
//!
//! The same exact combining of rows gives the solution of the pencil beside `s = 0` where the static part has none
//! ([`ZeroFrequencyPencil`]): the limit a transfer function has at zero frequency, or the proof that it has none.

use ndarray::Array2;
use num_complex::Complex;
use piperine_analog_solver::error::{AnalogError, SolverDomain};

/// A matrix whose entries know the largest term that was added to them, so an entry that cancelled is 0 and not its rounding.
#[derive(Clone, Debug)]
struct TermMatrix {
    /// The entries.
    entries: Array2<f64>,
    /// The magnitude of the largest term of each entry.
    terms: Array2<f64>,
}

impl TermMatrix {
    /// How many roundings of its largest term an entry may be and still be 0.
    const ROUNDINGS: f64 = 16.0;

    /// The matrix `entries`, each entry its own largest term.
    fn new(entries: &Array2<f64>) -> TermMatrix {
        TermMatrix { entries: entries.clone(), terms: entries.mapv(f64::abs) }
    }

    /// Adds `value` to the entry at (`row`, `column`).
    fn add(&mut self, row: usize, column: usize, value: f64) {
        let term = self.terms[[row, column]].max(value.abs());
        let sum = self.entries[[row, column]] + value;
        self.terms[[row, column]] = term;
        self.entries[[row, column]] = if sum.abs() <= Self::ROUNDINGS * f64::EPSILON * term { 0.0 } else { sum };
    }

    /// Makes the entry at (`row`, `column`) `value`, its own largest term.
    fn set(&mut self, row: usize, column: usize, value: f64) {
        self.entries[[row, column]] = value;
        self.terms[[row, column]] = value.abs();
    }

    /// Adds `factor` times row `source` to row `target`, over `columns`.
    fn add_row(&mut self, target: usize, source: usize, factor: f64, columns: &[usize]) {
        for &column in columns {
            self.add(target, column, factor * self.entries[[source, column]]);
        }
    }

    /// The largest entry of the rows `rows` and the columns `columns`, each measured against the largest of its own row and of
    /// its own column; `None` when all are 0.
    fn pivot(&self, rows: &[usize], columns: &[usize]) -> Option<(usize, usize)> {
        let size = |row: usize, column: usize| self.entries[[row, column]].abs();
        let widths: Vec<f64> = rows.iter().map(|&row| columns.iter().map(|&column| size(row, column)).fold(0.0, f64::max)).collect();
        let heights: Vec<f64> = columns.iter().map(|&column| rows.iter().map(|&row| size(row, column)).fold(0.0, f64::max)).collect();
        let entries = rows.iter().zip(&widths).flat_map(|(&row, width)| columns.iter().zip(&heights).map(move |(&column, height)| (row, column, width, height)));
        entries
            .filter(|&(row, column, _, _)| size(row, column) > 0.0)
            .map(|(row, column, width, height)| ((size(row, column) / width) * (size(row, column) / height), (row, column)))
            .max_by(|(one, _), (other, _)| one.total_cmp(other))
            .map(|(_, place)| place)
    }
}

/// The system `(G + sC)·x = b` beside `s = 0`, for a circuit whose `G` alone gives no solution: one that integrates, or a node that
/// only capacitors reach.
///
/// A combination of rows whose `G` part is 0 reads `s·(c·x) = b`, so it is divided by `s`: `c` takes its place in `G` and its right
/// side turns into a term in `1/s`. Once `G` is regular the solution is a series in `s` whose terms in `1/s, 1/s², …` say what grows
/// without bound as the frequency falls, and whose constant term is the limit of all the rest.
#[derive(Clone, Debug)]
pub(crate) struct ZeroFrequencyPencil {
    /// `G`.
    fixed: TermMatrix,
    /// `C`.
    derivative: TermMatrix,
    /// The right side: column `k` is its term in `s⁻ᵏ`.
    drive: TermMatrix,
}

impl ZeroFrequencyPencil {
    /// The system of the square matrices `fixed` and `derivative`, with no right side yet.
    pub(crate) fn new(fixed: &Array2<f64>, derivative: &Array2<f64>) -> ZeroFrequencyPencil {
        let size = fixed.nrows();
        ZeroFrequencyPencil { fixed: TermMatrix::new(fixed), derivative: TermMatrix::new(derivative), drive: TermMatrix::new(&Array2::zeros((size, size + 2))) }
    }

    /// Whether the matrix `fixed` alone gives a solution: no combination of its rows is 0.
    pub(crate) fn is_regular(fixed: &Array2<f64>) -> bool {
        let size = fixed.nrows();
        Self::new(fixed, &Array2::zeros((size, size))).factor().1.is_empty()
    }

    /// The solution for the right side `drive`: the vectors of its terms in `s⁰, s⁻¹, …`, the first one always there. `None` for a
    /// system that is singular at every `s`.
    pub(crate) fn terms(&self, drive: &[f64]) -> Option<Vec<Vec<f64>>> {
        let mut system = self.clone();
        for (row, value) in drive.iter().enumerate() {
            system.drive.add(row, 0, *value);
        }
        // each division takes a root at 0 from the determinant, whose degree is at most the number of rows
        for _ in 0..=drive.len() {
            let (pivots, idle) = system.factor();
            if idle.is_empty() {
                return Some(system.expand(&pivots));
            }
            system.divide(&idle);
        }
        None
    }

    /// Combines rows until `G` is triangular over its pivots, `(row, column)` in order. The rows it leaves with no `G` part.
    fn factor(&mut self) -> (Vec<(usize, usize)>, Vec<usize>) {
        let all: Vec<usize> = (0..self.fixed.entries.nrows()).collect();
        let powers: Vec<usize> = (0..self.drive.entries.ncols()).collect();
        let (mut rows, mut columns, mut pivots) = (all.clone(), all.clone(), Vec::new());
        while let Some((pivot_row, pivot_column)) = self.fixed.pivot(&rows, &columns) {
            rows.retain(|&row| row != pivot_row);
            for &row in &rows {
                let factor = -self.fixed.entries[[row, pivot_column]] / self.fixed.entries[[pivot_row, pivot_column]];
                if factor != 0.0 {
                    self.fixed.add_row(row, pivot_row, factor, &columns);
                    self.fixed.entries[[row, pivot_column]] = 0.0;
                    self.derivative.add_row(row, pivot_row, factor, &all);
                    self.drive.add_row(row, pivot_row, factor, &powers);
                }
            }
            columns.retain(|&column| column != pivot_column);
            pivots.push((pivot_row, pivot_column));
        }
        (pivots, rows)
    }

    /// Divides each row of `idle`, which has no `G` part, by `s`.
    fn divide(&mut self, idle: &[usize]) {
        for &row in idle {
            for column in 0..self.fixed.entries.ncols() {
                self.fixed.set(row, column, self.derivative.entries[[row, column]]);
                self.derivative.set(row, column, 0.0);
            }
            for power in (1..self.drive.entries.ncols()).rev() {
                self.drive.set(row, power, self.drive.entries[[row, power - 1]]);
            }
            self.drive.set(row, 0, 0.0);
        }
    }

    /// The terms of the solution, `G` being triangular over `pivots`: `G·x_k = b_k − C·x_(k+1)`, from the highest power of `1/s`
    /// that drives anything down.
    fn expand(&self, pivots: &[(usize, usize)]) -> Vec<Vec<f64>> {
        let size = pivots.len();
        let highest = (0..self.drive.entries.ncols()).rev().find(|&power| self.drive.entries.column(power).iter().any(|value| *value != 0.0)).unwrap_or(0);
        let mut terms: Vec<Vec<f64>> = vec![vec![0.0; size]; highest + 1];
        for power in (0..=highest).rev() {
            let mut right = TermMatrix::new(&Array2::from_shape_fn((size, 1), |(row, _)| self.drive.entries[[row, power]]));
            if let Some(above) = terms.get(power + 1) {
                for ((row, column), slope) in self.derivative.entries.indexed_iter() {
                    right.add(row, 0, -slope * above[column]);
                }
            }
            for (solved, &(row, column)) in pivots.iter().enumerate().rev() {
                let value = right.entries[[row, 0]] / self.fixed.entries[[row, column]];
                terms[power][column] = value;
                for &(earlier, _) in &pivots[..solved] {
                    right.add(earlier, 0, -self.fixed.entries[[earlier, column]] * value);
                }
            }
        }
        terms
    }
}

/// The pencil `(A, C)` of `C·x' = A·x`, with the rows and the unknowns that are still in it.
#[derive(Clone, Debug)]
pub(crate) struct DescriptorPencil {
    /// `A`, the static part.
    fixed: TermMatrix,
    /// `C`, the part of the derivatives.
    derivative: TermMatrix,
    /// The rows left.
    rows: Vec<usize>,
    /// The unknowns left.
    columns: Vec<usize>,
}

impl DescriptorPencil {
    /// The pencil of the square matrices `fixed` and `derivative`.
    pub(crate) fn new(fixed: &Array2<f64>, derivative: &Array2<f64>) -> DescriptorPencil {
        let size = fixed.nrows();
        DescriptorPencil { fixed: TermMatrix::new(fixed), derivative: TermMatrix::new(derivative), rows: (0..size).collect(), columns: (0..size).collect() }
    }

    /// The finite roots, a complex one with its conjugate, unsorted. A pencil whose determinant is 0 for every `s` has none
    /// to give and is refused.
    pub(crate) fn finite_roots(mut self) -> crate::circuit::result::Result<Vec<Complex<f64>>> {
        self.drop_instantaneous();
        while let Some(fixed_rows) = self.separate() {
            self.remove_unknown(&fixed_rows)?;
            self.drop_instantaneous();
        }
        if self.rows.is_empty() {
            return Ok(Vec::new());
        }
        let regular = RegularPencil::of(&self);
        let roots = regular.roots()?;
        Ok(regular.corrected(&roots))
    }

    /// The time constant, in seconds, under which a derivative is no state of a circuit. A junction that is off has a charge whose
    /// slope is 1e-60 F: its root of 1e60 rad/s would leave no digit of the others. No circuit is that fast: light crosses 3e-22 m
    /// in 1e-30 s, and the smallest charge over a conductance a device has, 1e-18 F over 1 S, is 1e12 times as long. A coefficient
    /// between the two bounds stays and its root is listed, however large.
    const INSTANTANEOUS: f64 = 1e-30;

    /// Takes out each entry of `C` that is under [`INSTANTANEOUS`](Self::INSTANTANEOUS) beside the static part of its row and of
    /// its column. A row or a column with no static part says no time constant and keeps its entries.
    fn drop_instantaneous(&mut self) {
        let (mut row_scale, mut column_scale) = (vec![1.0f64; self.rows.len()], vec![1.0f64; self.columns.len()]);
        for _ in 0..3 {
            for (position, &row) in self.rows.iter().enumerate() {
                row_scale[position] = self.columns.iter().zip(&column_scale).map(|(&column, scale)| self.fixed.entries[[row, column]].abs() / scale).fold(0.0, f64::max);
            }
            for (position, &column) in self.columns.iter().enumerate() {
                let sized = self.rows.iter().zip(&row_scale).filter(|(_, scale)| **scale > 0.0);
                let height = sized.map(|(&row, scale)| self.fixed.entries[[row, column]].abs() / scale).fold(0.0, f64::max);
                column_scale[position] = if height > 0.0 { height } else { 1.0 };
            }
        }
        for (&row, row_scale) in self.rows.iter().zip(&row_scale) {
            for (&column, column_scale) in self.columns.iter().zip(&column_scale) {
                if self.derivative.entries[[row, column]].abs() / column_scale < Self::INSTANTANEOUS * row_scale {
                    self.derivative.entries[[row, column]] = 0.0;
                }
            }
        }
    }

    /// Combines rows until the rows that hold a derivative are independent in it. The rows that hold none, or `None` when each
    /// row holds one.
    fn separate(&mut self) -> Option<Vec<usize>> {
        let mut rows = self.rows.clone();
        let mut columns = self.columns.clone();
        while let Some((pivot_row, pivot_column)) = self.derivative.pivot(&rows, &columns) {
            rows.retain(|&row| row != pivot_row);
            for &row in &rows {
                let factor = -self.derivative.entries[[row, pivot_column]] / self.derivative.entries[[pivot_row, pivot_column]];
                if factor != 0.0 {
                    self.derivative.add_row(row, pivot_row, factor, &columns);
                    self.derivative.entries[[row, pivot_column]] = 0.0;
                    self.fixed.add_row(row, pivot_row, factor, &self.columns);
                }
            }
            columns.retain(|&column| column != pivot_column);
        }
        (!rows.is_empty()).then_some(rows)
    }

    /// Takes one row of `fixed_rows`, `0 = Σ a_j x_j`, solves it for one unknown and puts that into the other rows.
    fn remove_unknown(&mut self, fixed_rows: &[usize]) -> crate::circuit::result::Result<()> {
        let Some((pivot_row, pivot_column)) = self.fixed.pivot(fixed_rows, &self.columns) else {
            return Err(AnalogError::simple(
                SolverDomain::Pz,
                "the pencil is singular: its determinant is 0 at every frequency, so it has no poles or zeros of its own",
            ));
        };
        self.rows.retain(|&row| row != pivot_row);
        self.columns.retain(|&column| column != pivot_column);
        let pivot = self.fixed.entries[[pivot_row, pivot_column]];
        for &column in &self.columns {
            let factor = -self.fixed.entries[[pivot_row, column]] / pivot;
            if factor == 0.0 {
                continue;
            }
            for &row in &self.rows {
                self.fixed.add(row, column, factor * self.fixed.entries[[row, pivot_column]]);
                self.derivative.add(row, column, factor * self.derivative.entries[[row, pivot_column]]);
            }
        }
        Ok(())
    }
}

/// A pencil whose `C` is regular: every root is finite.
#[derive(Clone, Debug)]
struct RegularPencil {
    /// `A`.
    fixed: faer::Mat<f64>,
    /// `C`.
    derivative: faer::Mat<f64>,
}

impl RegularPencil {
    /// How many corrections a root gets.
    const CORRECTIONS: usize = 8;

    /// How far a correction may move a root, as a share of the distance to the nearest other one.
    const NEAR: f64 = 0.01;

    /// What is left of `pencil` once each of its rows holds a derivative.
    fn of(pencil: &DescriptorPencil) -> RegularPencil {
        let size = pencil.rows.len();
        let kept = |matrix: &TermMatrix| faer::Mat::from_fn(size, size, |i, j| matrix.entries[[pencil.rows[i], pencil.columns[j]]]);
        RegularPencil { fixed: kept(&pencil.fixed), derivative: kept(&pencil.derivative) }
    }

    /// The eigenvalues of `C⁻¹A`, its unknowns scaled first.
    fn roots(&self) -> crate::circuit::result::Result<Vec<Complex<f64>>> {
        use faer::linalg::solvers::Solve;
        let mut system = self.derivative.full_piv_lu().solve(&self.fixed);
        Self::balance(&mut system);
        let roots = system.eigenvalues().map_err(|e| AnalogError::simple(SolverDomain::Pz, format!("the eigenvalues of the pencil do not converge: {e:?}")))?;
        Ok(roots.into_iter().map(|root| Complex::new(root.re, root.im)).collect())
    }

    /// Scales each unknown by a power of 2 until its row and its column have sums of one size, which changes no eigenvalue.
    fn balance(system: &mut faer::Mat<f64>) {
        let size = system.nrows();
        let mut settled = false;
        while !settled {
            settled = true;
            for unknown in 0..size {
                let others = || (0..size).filter(move |&other| other != unknown);
                let column: f64 = others().map(|other| system[(other, unknown)].abs()).sum();
                let row: f64 = others().map(|other| system[(unknown, other)].abs()).sum();
                if column == 0.0 || row == 0.0 || !(column * row).is_finite() {
                    continue;
                }
                let scale = ((row / column).log2() / 2.0).round().exp2();
                if column * scale + row / scale < 0.95 * (column + row) {
                    settled = false;
                    for other in 0..size {
                        system[(other, unknown)] *= scale;
                        system[(unknown, other)] /= scale;
                    }
                }
            }
        }
    }

    /// `roots` with each one corrected on the pencil itself: a slow root beside a fast one holds the rounding of the fast one. A
    /// complex root is corrected once and its conjugate follows it.
    fn corrected(&self, roots: &[Complex<f64>]) -> Vec<Complex<f64>> {
        let mut found = Vec::with_capacity(roots.len());
        for (index, &root) in roots.iter().enumerate().filter(|(_, root)| root.im >= 0.0) {
            let nearest = roots.iter().enumerate().filter(|(other, _)| *other != index).map(|(_, other)| (other - root).norm()).fold(f64::INFINITY, f64::min);
            let corrected = self.corrected_root(root, nearest);
            found.push(corrected);
            if root.im > 0.0 {
                found.push(corrected.conj());
            }
        }
        found
    }

    /// `root` after Newton's corrections on the determinant, each smaller than the one before; `root` itself when the first one
    /// is not small beside `nearest`, the distance to the nearest other root.
    fn corrected_root(&self, root: Complex<f64>, nearest: f64) -> Complex<f64> {
        let mut found = root;
        let mut bound = Self::NEAR * nearest;
        for _ in 0..Self::CORRECTIONS {
            let Some(correction) = self.correction(found) else { break };
            if correction.norm() >= bound {
                break;
            }
            found -= correction;
            bound = correction.norm() / 2.0;
        }
        found
    }

    /// Newton's correction of the determinant at `s`, `1 / tr((sC − A)⁻¹C)`; `None` where the matrix has no inverse, at a root.
    fn correction(&self, s: Complex<f64>) -> Option<Complex<f64>> {
        use faer::linalg::solvers::Solve;
        let size = self.fixed.nrows();
        let derivative = faer::Mat::from_fn(size, size, |i, j| Complex::new(self.derivative[(i, j)], 0.0));
        let matrix = faer::Mat::from_fn(size, size, |i, j| s * self.derivative[(i, j)] - self.fixed[(i, j)]);
        let solved = matrix.full_piv_lu().solve(&derivative);
        let trace: Complex<f64> = (0..size).map(|i| solved[(i, i)]).sum();
        (trace.re.is_finite() && trace.im.is_finite() && trace.norm() > 0.0).then(|| trace.inv())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ndarray::arr2;

    /// The roots of a pencil, by their real part.
    struct SortedRoots;

    impl SortedRoots {
        /// The finite roots of `det(sC − A)`.
        fn of(fixed: &Array2<f64>, derivative: &Array2<f64>) -> Vec<Complex<f64>> {
            let mut roots = DescriptorPencil::new(fixed, derivative).finite_roots().expect("the pencil is regular");
            roots.sort_by(|a, b| a.re.total_cmp(&b.re).then(a.im.total_cmp(&b.im)));
            roots
        }

        /// Holds `found` to the real roots `wanted`, to twelve digits.
        fn assert_real(found: &[Complex<f64>], wanted: &[f64]) {
            assert_eq!(found.len(), wanted.len(), "{found:?}");
            for (root, value) in found.iter().zip(wanted) {
                assert!((root.re / value - 1.0).abs() < 1e-12 && root.im.abs() < 1e-12 * value.abs(), "wanted {value:e}, found {root:?}");
            }
        }
    }

    #[test]
    fn poles_eight_decades_apart_are_all_found() {
        // two stages, 1e-3 S with 1e-7 F and 1e-1 S with 1e-13 F, the second driven by the first: -1e4 and -1e12 rad/s
        let fixed = arr2(&[[-1e-3, 0.0], [5e-2, -1e-1]]);
        let derivative = arr2(&[[1e-7, 0.0], [0.0, 1e-13]]);
        SortedRoots::assert_real(&SortedRoots::of(&fixed, &derivative), &[-1e12, -1e4]);
    }

    #[test]
    fn a_capacitance_across_a_source_gives_no_root() {
        // a source holds the first node, beside 1e-6 F to ground and 1e-3 S to the second node, which has 1e-9 F: the flow of the
        // source is a derivative of its voltage, a double root at infinity
        let fixed = arr2(&[[-1e-3, 1e-3, -1.0], [1e-3, -1e-3, 0.0], [1.0, 0.0, 0.0]]);
        let derivative = arr2(&[[1e-6, 0.0, 0.0], [0.0, 1e-9, 0.0], [0.0, 0.0, 0.0]]);
        SortedRoots::assert_real(&SortedRoots::of(&fixed, &derivative), &[-1e6]);
    }

    #[test]
    fn a_floating_capacitance_is_one_state() {
        // 3e-12 F between two nodes, each with 1e-3 S to ground: the two are in series, 5e-4 S
        let fixed = arr2(&[[-1e-3, 0.0], [0.0, -1e-3]]);
        let derivative = arr2(&[[3e-12, -3e-12], [-3e-12, 3e-12]]);
        SortedRoots::assert_real(&SortedRoots::of(&fixed, &derivative), &[-5e-4 / 3e-12]);
    }

    #[test]
    fn a_charge_that_is_off_is_no_state() {
        // the two stages above and a third node of 1e-3 S and 1e-60 F, driven by the second and seen by the first
        let fixed = arr2(&[[-1e-3, 0.0, 1e-9], [5e-2, -1e-1, 0.0], [0.0, 2e-3, -1e-3]]);
        let derivative = arr2(&[[1e-7, 0.0, 0.0], [0.0, 1e-13, 0.0], [0.0, 0.0, 1e-60]]);
        // the third node is twice the second, so the first two rows are [-1e-3, 2e-9] and [5e-2, -1e-1]
        let determinant = |s: f64| (1e-7 * s + 1e-3) * (1e-13 * s + 1e-1) - 5e-2 * 2e-9;
        let found = SortedRoots::of(&fixed, &derivative);
        assert_eq!(found.len(), 2, "{found:?}");
        for root in &found {
            let (below, above) = (root.re * (1.0 + 1e-10), root.re * (1.0 - 1e-10));
            assert!(root.im == 0.0 && determinant(below) * determinant(above) < 0.0, "{found:?}");
        }
    }

    #[test]
    fn a_pencil_of_no_determinant_is_refused() {
        let failure = DescriptorPencil::new(&arr2(&[[1.0, 1.0], [0.0, 0.0]]), &arr2(&[[1.0, 0.0], [0.0, 0.0]])).finite_roots();
        assert!(matches!(&failure, Err(AnalogError::Simple { domain: SolverDomain::Pz, detail }) if detail.contains("singular")), "{failure:?}");
    }

    /// The solutions the tests of zero frequency read.
    struct ZeroFrequencyPencilTests;

    impl ZeroFrequencyPencilTests {
        /// The terms of the solution of `(G + sC)·x = b` beside `s = 0`.
        fn terms(fixed: &Array2<f64>, derivative: &Array2<f64>, drive: &[f64]) -> Option<Vec<Vec<f64>>> {
            ZeroFrequencyPencil::new(fixed, derivative).terms(drive)
        }
    }

    #[test]
    fn a_node_between_two_capacitors_has_the_divider_of_its_capacitances_at_zero_frequency() {
        // a source holds the first node; 1e-9 F to the second, 3e-9 F from it to ground: a quarter, and no current of the source
        let fixed = arr2(&[[0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]]);
        let derivative = arr2(&[[1e-9, -1e-9, 0.0], [-1e-9, 4e-9, 0.0], [0.0, 0.0, 0.0]]);
        assert!(!ZeroFrequencyPencil::is_regular(&fixed));
        let found = ZeroFrequencyPencilTests::terms(&fixed, &derivative, &[0.0, 0.0, 1.0]).expect("a solution");
        assert!((found[0][0] - 1.0).abs() < 1e-15 && (found[0][1] - 0.25).abs() < 1e-15 && found[0][2] == 0.0, "{found:?}");
        assert!(found[1..].iter().flatten().all(|value| *value == 0.0), "{found:?}");
    }

    #[test]
    fn an_integral_of_an_integral_has_a_second_negative_power() {
        // s·x = u, s·y = x, u = 1, and z = u beside them
        let fixed = arr2(&[[0.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
        let derivative = arr2(&[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 0.0]]);
        let found = ZeroFrequencyPencilTests::terms(&fixed, &derivative, &[1.0, 0.0, 1.0]).expect("a solution");
        assert_eq!(found, vec![vec![0.0, 0.0, 1.0], vec![1.0, 0.0, 0.0], vec![0.0, 1.0, 0.0]]);
    }

    #[test]
    fn the_constant_term_holds_what_the_faster_roots_leave() {
        // s·x = u and y = x/(1 + 2s): 1/(s(1 + 2s)) = 1/s − 2 + …
        let fixed = arr2(&[[0.0, 0.0], [-1.0, 1.0]]);
        let derivative = arr2(&[[1.0, 0.0], [0.0, 2.0]]);
        assert_eq!(ZeroFrequencyPencilTests::terms(&fixed, &derivative, &[1.0, 0.0]).expect("a solution"), vec![vec![0.0, -2.0], vec![1.0, 1.0]]);
    }

    #[test]
    fn a_system_singular_at_every_frequency_has_no_terms() {
        assert!(ZeroFrequencyPencilTests::terms(&arr2(&[[1.0, 1.0], [0.0, 0.0]]), &arr2(&[[1.0, 0.0], [0.0, 0.0]]), &[1.0, 0.0]).is_none());
    }
}
