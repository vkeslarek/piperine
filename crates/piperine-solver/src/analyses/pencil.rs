//! The finite roots of `det(sC − A)` for the descriptor pencil `(A, C)` of a linearized circuit.
//!
//! The rows of a source, of a node without a capacitance or of a loop of capacitances give the pencil roots at infinity. Read
//! from a decomposition those are large numbers, as large as the fast poles of a transistor, and no bound on the size tells one
//! from the other. So the infinite part is taken out before any root is computed: rows are combined until every row either holds a
//! derivative or holds none, and a row without one, `0 = Σ a_j x_j`, gives one unknown by the others and leaves with it. What is
//! left has a regular `C`, and its roots are all of the finite ones.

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
}
