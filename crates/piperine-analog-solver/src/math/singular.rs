//! Which unknowns make a Jacobian singular (§17.1, `E0503`): those the null
//! space of the dense matrix of the stamps moves, by singular value
//! decomposition. Two nodes that each have no path are two directions of that
//! space, and both are named. It runs only on failure, and not above
//! [`MAX_DENSE`] unknowns.
use crate::error::{AnalogError, RunCode, SolverDomain};
use crate::math::linear::{AsIndex, Stamp};
use crate::math::number::NumberScalar;
use faer::Mat;

/// The largest system the dense diagnosis is attempted on.
pub const MAX_DENSE: usize = 2000;

/// An unknown counts when the null space moves it by more than this fraction of
/// what it moves the unknown it moves most.
const NULL_COMPONENT: f64 = 1e-6;

/// The structural rank of a square sparse pattern: a maximum matching of its rows with the columns they hold an
/// entry in. A pattern with no perfect matching is singular whatever its values are, and the symbolic LU does not
/// take it.
pub(crate) struct StructuralRank {
    /// The columns each row holds an entry in.
    columns: Vec<Vec<usize>>,
    /// The row matched with each column.
    row_of_column: Vec<Option<usize>>,
    /// The column matched with each row.
    column_of_row: Vec<Option<usize>>,
}

impl StructuralRank {
    /// The row matched to each column by a maximum matching of the entries `(row, column)` of a matrix of order `size`,
    /// the diagonal matched wherever it has an entry; `None` when some row has no column of its own: the pattern is
    /// structurally singular.
    pub(crate) fn matching(size: usize, entries: impl Iterator<Item = (usize, usize)>) -> Option<Vec<usize>> {
        let mut rank = StructuralRank { columns: vec![Vec::new(); size], row_of_column: vec![None; size], column_of_row: vec![None; size] };
        for (row, column) in entries {
            if row == column {
                rank.assign(row, column);
            }
            rank.columns[row].push(column);
        }
        let mut visited = vec![usize::MAX; size];
        let full = (0..size).all(|row| rank.column_of_row[row].is_some() || rank.augment(row, &mut visited));
        if full { rank.row_of_column.into_iter().collect() } else { None }
    }
    /// Matches `row` with `column`.
    fn assign(&mut self, row: usize, column: usize) {
        self.row_of_column[column] = Some(row);
        self.column_of_row[row] = Some(column);
    }

    /// Finds an augmenting path from the unmatched row `start` and flips it; `false` when there is none. The search
    /// keeps its own stack, so a long path does not use the thread's.
    fn augment(&mut self, start: usize, visited: &mut [usize]) -> bool {
        let mut path = vec![(start, 0)];
        while let Some((row, next)) = path.last_mut() {
            let Some(&column) = self.columns[*row].get(*next) else {
                path.pop();
                continue;
            };
            *next += 1;
            if visited[column] == start {
                continue;
            }
            visited[column] = start;
            match self.row_of_column[column] {
                Some(owner) => path.push((owner, 0)),
                None => {
                    self.flip(path, column);
                    return true;
                }
            }
        }
        false
    }

    /// Gives the last row of `path` the free `column`, and each row before it the column its successor gave up.
    fn flip(&mut self, mut path: Vec<(usize, usize)>, mut column: usize) {
        while let Some((row, _)) = path.pop() {
            let given_up = self.column_of_row[row];
            self.assign(row, column);
            let Some(next) = given_up else { break };
            column = next;
        }
    }
}

/// The diagnosis of one singular Jacobian.
#[derive(Debug, Clone, PartialEq)]
pub struct SingularityReport {
    /// The unknowns the null space of the matrix moves, in index order.
    pub unknowns: Vec<usize>,
    /// `Some(size)` when the system was above [`MAX_DENSE`] and not diagnosed.
    pub skipped: Option<usize>,
}

impl SingularityReport {
    /// Diagnoses the stamped matrix by its null space, subject to the dense size limit.
    pub fn of<A: AsIndex, E: NumberScalar>(size: usize, stamps: &[Stamp<A, E>]) -> Self {
        if size > MAX_DENSE {
            return Self { unknowns: Vec::new(), skipped: Some(size) };
        }
        let mut dense = Mat::<E>::zeros(size, size);
        for stamp in stamps {
            if let Stamp::Matrix(r, c, value) = stamp
                && let (Some(row), Some(col)) = (r.as_index(), c.as_index())
                && row < size
                && col < size
            {
                dense[(row, col)] += *value;
            }
        }
        Self::scale_rows(&mut dense);
        Self { unknowns: Self::moved_unknowns(&dense), skipped: None }
    }

    /// Divides each row of `matrix` by its largest entry. It moves no vector out of the null space nor into it, and
    /// a node tied by a small conductance is no longer lost beside a large one.
    fn scale_rows<E: NumberScalar>(matrix: &mut Mat<E>) {
        for row in 0..matrix.nrows() {
            let entries = (0..matrix.ncols()).map(|col| matrix[(row, col)]);
            let Some(largest) = entries.max_by(|a, b| NumberScalar::abs(*a).total_cmp(&NumberScalar::abs(*b))) else { continue };
            if NumberScalar::abs(largest) > 0.0 {
                for col in 0..matrix.ncols() {
                    matrix[(row, col)] = matrix[(row, col)] / largest;
                }
            }
        }
    }

    /// The unknowns the null space of the square `matrix` moves: the space of the singular vectors whose values are zero to
    /// rounding, and of the smallest one in any case, since the solve failed.
    fn moved_unknowns<E: NumberScalar>(matrix: &Mat<E>) -> Vec<usize> {
        let size = matrix.nrows();
        let Ok(decomposition) = matrix.svd() else { return Vec::new() };
        if size == 0 {
            return Vec::new();
        }
        let values = decomposition.S().column_vector();
        let rounding = size as f64 * f64::EPSILON * NumberScalar::abs(values[0]);
        let null: Vec<usize> = (0..size).filter(|&k| k + 1 == size || NumberScalar::abs(values[k]) <= rounding).collect();
        let moved: Vec<f64> = (0..size).map(|i| null.iter().map(|&k| NumberScalar::abs(decomposition.V()[(i, k)]).powi(2)).sum::<f64>().sqrt()).collect();
        let largest = moved.iter().copied().fold(0.0, f64::max);
        (0..size).filter(|&i| moved[i] > NULL_COMPONENT * largest).collect()
    }

    /// The run error of a linear solve that failed (`what` says how): `E0507`
    /// when a stamp itself is non-finite, else `E0503` with the undetermined
    /// unknowns (or the note that the diagnosis was skipped).
    pub fn error<A: AsIndex, E: NumberScalar>(
        domain: SolverDomain,
        size: usize,
        stamps: &[Stamp<A, E>],
        what: &str,
    ) -> AnalogError {
        let non_finite = stamps.iter().any(|s| match s {
            Stamp::Matrix(_, _, v) | Stamp::RightHandSide(_, v) => !v.is_finite(),
        });
        if non_finite {
            return AnalogError::run(RunCode::E0507, domain, format!("{what}: a stamp is non-finite"));
        }
        let report = Self::of(size, stamps);
        match report.skipped {
            Some(n) => AnalogError::run(
                RunCode::E0503,
                domain,
                format!("{what}; {n} unknowns are above the {MAX_DENSE} the diagnosis covers, so none are named"),
            ),
            None => AnalogError::run(RunCode::E0503, domain, what).with_unknowns(report.unknowns),
        }
    }
}

#[cfg(test)]
mod tests {
    use num_complex::Complex;

    use super::*;

    #[derive(Clone, Copy)]
    struct StampIndex(Option<usize>);
    impl AsIndex for StampIndex {
        fn as_index(&self) -> Option<usize> {
            self.0
        }
    }

    /// A matrix the stamp tests sum.
    struct StampMatrix;

    impl StampMatrix {
        fn stamp(r: usize, c: usize, v: f64) -> Stamp<StampIndex, f64> {
            Stamp::Matrix(StampIndex(Some(r)), StampIndex(Some(c)), v)
        }
    }

    #[test]
    fn a_loop_of_two_potential_sources_is_singular_in_both_flows() {
        // Unknowns: 0 = node a, 1 = flow of v1, 2 = flow of v2. Both sources
        // tie a to ground: the two branch rows are the same equation `a = V`,
        // so the flows are only determined through their sum (the null vector).
        let stamps = vec![StampMatrix::stamp(0, 1, 1.0), StampMatrix::stamp(0, 2, 1.0), StampMatrix::stamp(1, 0, 1.0), StampMatrix::stamp(2, 0, 1.0)];
        let report = SingularityReport::of(3, &stamps);
        assert_eq!(report.unknowns, vec![1, 2], "both flows, never the node");
        assert_eq!(report.skipped, None);
    }

    #[test]
    fn a_node_reached_only_through_capacitors_is_singular_at_dc() {
        // Unknowns: 0 = a driven node (1 S to ground), 1 = a floating node whose
        // only connections are capacitors, which stamp nothing at DC.
        let stamps = vec![StampMatrix::stamp(0, 0, 1.0), StampMatrix::stamp(1, 0, 0.0), StampMatrix::stamp(0, 1, 0.0), StampMatrix::stamp(1, 1, 0.0)];
        let report = SingularityReport::of(2, &stamps);
        assert_eq!(report.unknowns, vec![1]);
    }

    #[test]
    fn every_node_with_no_path_is_named_not_one_of_them() {
        // Unknowns: 0 = a driven node; 1 and 2 = two nodes nothing ties; 3 and 4 = two nodes tied to each other alone. Three
        // directions leave the rows as they are: node 1, node 2, and 3 with 4 together
        let stamps = vec![
            StampMatrix::stamp(0, 0, 1.0),
            StampMatrix::stamp(1, 1, 0.0),
            StampMatrix::stamp(2, 2, 0.0),
            StampMatrix::stamp(3, 3, 1e-3),
            StampMatrix::stamp(3, 4, -1e-3),
            StampMatrix::stamp(4, 3, -1e-3),
            StampMatrix::stamp(4, 4, 1e-3),
        ];
        assert_eq!(SingularityReport::of(5, &stamps).unknowns, vec![1, 2, 3, 4]);
    }

    #[test]
    fn a_node_a_small_conductance_ties_is_not_named_beside_a_large_one() {
        // 1e-12 S to ground is a path, however large the conductance of another node
        let stamps = vec![StampMatrix::stamp(0, 0, 1e6), StampMatrix::stamp(1, 1, 1e-12), StampMatrix::stamp(2, 2, 0.0)];
        assert_eq!(SingularityReport::of(3, &stamps).unknowns, vec![2]);
    }

    #[test]
    fn a_complex_system_is_judged_by_its_values_not_their_magnitudes() {
        // The block of unknowns 0 and 1 is regular (its determinant is -2j) though its four moduli are equal; unknown 2 has no path
        let entry = |r: usize, c: usize, re: f64, im: f64| Stamp::Matrix(StampIndex(Some(r)), StampIndex(Some(c)), Complex::new(re, im));
        let stamps = vec![entry(0, 0, 1.0, 0.0), entry(0, 1, 0.0, 1.0), entry(1, 0, 1.0, 0.0), entry(1, 1, 0.0, -1.0), entry(2, 2, 0.0, 0.0)];
        assert_eq!(SingularityReport::of(3, &stamps).unknowns, vec![2]);
    }

    #[test]
    fn a_singular_system_above_the_dense_bound_says_it_skipped() {
        let size = MAX_DENSE + 1;
        let stamps: Vec<Stamp<StampIndex, f64>> = (1..size).map(|i| StampMatrix::stamp(i, i, 1.0)).collect();
        let report = SingularityReport::of(size, &stamps);
        assert_eq!(report.skipped, Some(size));
        assert!(report.unknowns.is_empty());
    }
}
