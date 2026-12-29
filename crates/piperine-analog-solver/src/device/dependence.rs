//! Which equations of a linear system take part in what: the direction the pattern of a matrix gives a circuit.
//!
//! Each equation is matched with the unknown it is solved for ([`Matching`]). An equation then reads the others through its
//! entries, and what an equation affects, and what it needs, are walks over those reads. The answer does not depend on the matching
//! chosen: any two give the same blocks and the same order between them.

use super::differentiation::Matching;

/// A term's partial against an unknown, whose response is no ratio of polynomials in `s`: a `delay`'s or a `convolve`'s (§16.2).
#[derive(Clone, Debug, PartialEq)]
pub struct TranscendentalEntry {
    /// `<instance path>.<term>`, and the source it was written at.
    pub term: String,
    /// The operator and its response, as §16.2 writes them.
    pub response: &'static str,
    /// The equation the term adds to.
    pub row: usize,
    /// The unknown it reads.
    pub column: usize,
}

/// The reads between the equations of a square pattern.
#[derive(Debug)]
pub struct Dependence {
    /// Per equation, those whose unknown it reads.
    needs: Vec<Vec<usize>>,
    /// Per equation, those that read its unknown.
    readers: Vec<Vec<usize>>,
    /// Per equation, the unknown it is solved for.
    unknown_of: Vec<usize>,
    /// Per unknown, the equation solved for it.
    equation_of: Vec<usize>,
}

impl Dependence {
    /// The reads of the pattern `adjacency`, the unknowns of each equation; `None` for one that is singular whatever its values are.
    pub fn of(adjacency: &[Vec<usize>]) -> Option<Dependence> {
        let matching = Matching::maximum(adjacency, adjacency.len());
        let unknown_of = matching.column_of_row.into_iter().collect::<Option<Vec<usize>>>()?;
        let equation_of = matching.row_of_column.into_iter().collect::<Option<Vec<usize>>>()?;
        let needs: Vec<Vec<usize>> = adjacency.iter().map(|unknowns| unknowns.iter().map(|unknown| equation_of[*unknown]).collect()).collect();
        let mut readers = vec![Vec::new(); needs.len()];
        for (equation, needed) in needs.iter().enumerate() {
            for other in needed {
                readers[*other].push(equation);
            }
        }
        Some(Dependence { needs, readers, unknown_of, equation_of })
    }

    /// The unknown `equation` is solved for.
    pub fn unknown_of(&self, equation: usize) -> usize {
        self.unknown_of[equation]
    }

    /// The equations, marked, through which a right side in the equations `driven` reaches the unknowns `measured`.
    pub fn between(&self, driven: &[usize], measured: &[usize]) -> Vec<bool> {
        let affected = Self::reached(&self.readers, driven.to_vec());
        let needed = Self::reached(&self.needs, measured.iter().map(|unknown| self.equation_of[*unknown]).collect());
        affected.into_iter().zip(needed).map(|(affected, needed)| affected && needed).collect()
    }

    /// Whether the entry of `equation` against `unknown` carries a signal between the marked equations of `path`.
    pub fn is_on(&self, path: &[bool], equation: usize, unknown: usize) -> bool {
        path[equation] && path[self.equation_of[unknown]]
    }

    /// What `pending` reaches along `edges`, itself with it.
    fn reached(edges: &[Vec<usize>], mut pending: Vec<usize>) -> Vec<bool> {
        let mut reached = vec![false; edges.len()];
        while let Some(equation) = pending.pop() {
            if !std::mem::replace(&mut reached[equation], true) {
                pending.extend(&edges[equation]);
            }
        }
        reached
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The patterns the tests read.
    struct Patterns;

    impl Patterns {
        /// `x0 = u`, `x1 = x0 + x2`, `x2 = x1`, `x3 = x1`, `x4 = x0`, each equation solved for the unknown of its number.
        fn loop_with_a_reader() -> Dependence {
            Dependence::of(&[vec![0], vec![1, 0, 2], vec![2, 1], vec![3, 1], vec![4, 0]]).expect("a regular pattern")
        }
    }

    #[test]
    fn a_path_holds_the_loops_it_goes_through_and_no_branch_beside_it() {
        let found = Patterns::loop_with_a_reader();
        let path = found.between(&[0], &[3]);
        assert_eq!(path, [true, true, true, true, false]);
        assert!(found.is_on(&path, 2, 1) && !found.is_on(&path, 4, 0));
        assert_eq!(found.between(&[1], &[0]), [false; 5], "nothing goes back from the loop to its drive");
    }

    #[test]
    fn an_entry_is_in_a_loop_when_its_equation_reaches_what_it_reads() {
        let found = Patterns::loop_with_a_reader();
        assert_eq!(found.between(&[2], &[1]), [false, true, true, false, false]);
        assert_eq!(found.between(&[4], &[0]), [false; 5]);
    }

    #[test]
    fn an_equation_with_no_unknown_of_its_own_has_no_direction() {
        assert!(Dependence::of(&[vec![0], vec![0]]).is_none());
    }
}
