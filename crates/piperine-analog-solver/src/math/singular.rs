//! Which unknowns make a Jacobian singular (§17.1, `E0503`): the null vector
//! of the dense matrix of the stamps, by singular value decomposition. It runs
//! only on failure, and not above [`MAX_DENSE`] unknowns.
use crate::error::{AnalogError, RunCode, SolverDomain};
use crate::math::linear::{AsIndex, Stamp};
use crate::math::number::NumberScalar;
use faer::Mat;

/// The largest system the dense diagnosis is attempted on.
pub const MAX_DENSE: usize = 2000;

/// A component of the null vector counts when it exceeds this fraction of the
/// largest one.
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
    /// Whether the pattern of the `entries` `(row, column)` of a matrix of order `size` has full structural rank.
    pub(crate) fn is_full(size: usize, entries: impl Iterator<Item = (usize, usize)>) -> bool {
        let mut rank = StructuralRank { columns: vec![Vec::new(); size], row_of_column: vec![None; size], column_of_row: vec![None; size] };
        for (row, column) in entries {
            if row == column {
                rank.assign(row, column);
            }
            rank.columns[row].push(column);
        }
        let mut visited = vec![usize::MAX; size];
        (0..size).all(|row| rank.column_of_row[row].is_some() || rank.augment(row, &mut visited))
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
    /// The unknowns in the null vector of the smallest singular value, in index order.
    pub unknowns: Vec<usize>,
    /// `Some(size)` when the system was above [`MAX_DENSE`] and not diagnosed.
    pub skipped: Option<usize>,
}

impl SingularityReport {
    /// Diagnoses the stamped matrix's smallest singular vector, subject to the dense size limit.
    pub fn of<A: AsIndex, E: NumberScalar>(size: usize, stamps: &[Stamp<A, E>]) -> Self {
        if size > MAX_DENSE {
            return Self { unknowns: Vec::new(), skipped: Some(size) };
        }
        let mut dense = Mat::<f64>::zeros(size, size);
        for stamp in stamps {
            if let Stamp::Matrix(r, c, value) = stamp
                && let (Some(row), Some(col)) = (r.as_index(), c.as_index())
                && row < size
                && col < size
            {
                dense[(row, col)] += value.diagnostic_value();
            }
        }
        let unknowns = match dense.svd() {
            Ok(svd) if size > 0 => {
                let null = svd.V().col(size - 1);
                let largest = (0..size).map(|i| null[i].abs()).fold(0.0, f64::max);
                (0..size).filter(|&i| null[i].abs() > NULL_COMPONENT * largest).collect()
            }
            _ => Vec::new(),
        };
        Self { unknowns, skipped: None }
    }

    /// The run error of a linear solve that failed (`what` says how): `E0507`
    /// when a stamp itself is non-finite, else `E0503` with the null-vector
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
    fn a_singular_system_above_the_dense_bound_says_it_skipped() {
        let size = MAX_DENSE + 1;
        let stamps: Vec<Stamp<StampIndex, f64>> = (1..size).map(|i| StampMatrix::stamp(i, i, 1.0)).collect();
        let report = SingularityReport::of(size, &stamps);
        assert_eq!(report.skipped, Some(size));
        assert!(report.unknowns.is_empty());
    }
}
