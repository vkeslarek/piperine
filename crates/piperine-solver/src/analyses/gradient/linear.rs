//! The linear solves of the derivatives: the matrix of a solve as the solver made it, factored once for every param and for the motion
//! of a step's end, with the analysis of its pattern reused while the pattern stays.

use piperine_analog_solver::math::faer::{FaerSparseLinearSystem, FaerSymbolicMatrix, FactoredMatrix};
use piperine_analog_solver::math::linear::Stamp;
use piperine_analog_solver::netlist::AnalogReference;

use super::missing::{MatrixBlocks, MatrixReach};
use crate::circuit::result::Result;

/// How many linear solves the derivatives of a run took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TangentCounts {
    /// Matrices factored: one for each equilibrium and for each stage of an accepted step.
    pub factorizations: usize,
    /// Forward solves over them.
    pub solves: usize,
    /// Transposed solves over them.
    pub transposed_solves: usize,
}

/// The pattern of a matrix and what is known from it alone.
struct Pattern {
    /// Its entries, in the order they are stamped.
    positions: Vec<(usize, usize)>,
    /// Its symbolic analysis.
    symbolic: FaerSymbolicMatrix,
    /// The entries its blocks were made of, those that join two unknowns.
    joining: Vec<(usize, usize)>,
    /// Its blocks.
    blocks: MatrixBlocks,
    /// Which unknowns move with which; `None` where the pattern matches no unknown to some equation.
    matrix_reach: Option<MatrixReach>,
}

/// The linear systems of the derivatives of a run.
pub(super) struct TangentLinear {
    /// The number of unknowns.
    size: usize,
    /// The pattern of the last matrix; `None` before the first.
    pattern: Option<Pattern>,
    /// The equations of the instances that round what they read, in order. The entry of a read a cast rounds is 0, and joins nothing: what
    /// such an instance does with its reads is told from them alone ([`CastInstances`](super::casts::CastInstances)).
    rounding: Vec<usize>,
    /// The blocks before the first matrix: each unknown alone.
    alone: MatrixBlocks,
    /// The solves so far.
    counts: TangentCounts,
}

impl TangentLinear {
    /// The systems of a circuit of `size` unknowns, in which the equations `rounding`, in order, are those of the instances that round what
    /// they read.
    pub(super) fn new(size: usize, rounding: Vec<usize>) -> TangentLinear {
        TangentLinear { size, pattern: None, rounding, alone: MatrixBlocks::of(size, &[]), counts: TangentCounts::default() }
    }

    /// The number of unknowns.
    pub(super) fn size(&self) -> usize {
        self.size
    }

    /// The solves so far.
    pub(super) fn counts(&self) -> TangentCounts {
        self.counts
    }

    /// The blocks of the last matrix.
    pub(super) fn blocks(&self) -> &MatrixBlocks {
        self.pattern.as_ref().map_or(&self.alone, |pattern| &pattern.blocks)
    }

    /// Which unknowns move with which in the last matrix; `None` before the first, and where only its blocks can tell.
    pub(super) fn matrix_reach(&self) -> Option<&MatrixReach> {
        self.pattern.as_ref().and_then(|pattern| pattern.matrix_reach.as_ref())
    }

    /// The matrix `stamps` make, factored.
    pub(super) fn factor(&mut self, stamps: &[Stamp<AnalogReference, f64>]) -> Result<FactoredMatrix> {
        let mut system: FaerSparseLinearSystem<f64> = FaerSparseLinearSystem::new(self.size);
        system.apply_stamps_from(stamps);
        let positions: Vec<(usize, usize)> = system.triplets().iter().map(|entry| (entry.row, entry.col)).collect();
        let is_rounded = |row: usize, value: f64| value == 0.0 && self.rounding.binary_search(&row).is_ok();
        let joining: Vec<(usize, usize)> = system.triplets().iter().filter(|entry| !is_rounded(entry.row, entry.val)).map(|entry| (entry.row, entry.col)).collect();
        let pattern = match self.pattern.take().filter(|pattern| pattern.positions == positions) {
            Some(pattern) if pattern.joining == joining => pattern,
            Some(pattern) => {
                let matrix_reach = MatrixReach::of(self.size, &pattern.positions, &joining);
                Pattern { blocks: MatrixBlocks::of(self.size, &joining), matrix_reach, joining, ..pattern }
            }
            None => {
                let matrix_reach = MatrixReach::of(self.size, &positions, &joining);
                Pattern { symbolic: FaerSymbolicMatrix::new(self.size, stamps.to_vec())?, blocks: MatrixBlocks::of(self.size, &joining), matrix_reach, positions, joining }
            }
        };
        let factored = system.factor(&pattern.symbolic);
        self.pattern = Some(pattern);
        self.counts.factorizations += 1;
        factored
    }

    /// The next iterate of a Newton solve whose stamps are `stamps`.
    pub(super) fn iterate(&mut self, stamps: &[Stamp<AnalogReference, f64>]) -> Result<Vec<f64>> {
        let mut system: FaerSparseLinearSystem<f64> = FaerSparseLinearSystem::new(self.size);
        system.apply_stamps_from(stamps);
        let factored = self.factor(stamps)?;
        self.solve(&factored, &system.right_hand_side_vector)
    }

    /// The solution of `matrix * x = right_side`.
    pub(super) fn solve(&mut self, matrix: &FactoredMatrix, right_side: &[f64]) -> Result<Vec<f64>> {
        self.counts.solves += 1;
        matrix.solve(right_side)
    }

    /// The solutions for every one of `right_sides`, by the fewer solves: one for each, or one transposed solve for each unknown, whose
    /// solution times any right side is that unknown.
    pub(super) fn solve_all(&mut self, matrix: &FactoredMatrix, right_sides: &[Vec<f64>]) -> Result<Vec<Vec<f64>>> {
        if right_sides.len() <= self.size {
            return right_sides.iter().map(|right_side| self.solve(matrix, right_side)).collect();
        }
        let mut solutions = vec![vec![0.0; self.size]; right_sides.len()];
        for unknown in 0..self.size {
            let mut output = vec![0.0; self.size];
            output[unknown] = 1.0;
            self.counts.transposed_solves += 1;
            let weights = matrix.solve_transposed(&output)?;
            for (solution, right_side) in solutions.iter_mut().zip(right_sides) {
                solution[unknown] = weights.iter().zip(right_side).map(|(weight, entry)| weight * entry).sum();
            }
        }
        Ok(solutions)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use piperine_analog_solver::netlist::{AnalogVariable, NodeIdentifier};

    use super::*;

    #[test]
    fn an_entry_of_zero_joins_nothing_where_an_instance_rounds_what_it_reads() {
        let reference = |index: usize| AnalogReference::new(Arc::new(AnalogVariable::Node(NodeIdentifier::Anonymous(index))), index);
        // equation 1 reads unknown 0 with the derivative 0
        let stamps = [(0, 0, 1.0), (1, 0, 0.0), (1, 1, 1.0)].map(|(row, column, value)| Stamp::Matrix(reference(row), reference(column), value));
        let first = |rounding: Vec<usize>| {
            let mut linear = TangentLinear::new(2, rounding);
            linear.factor(&stamps).expect("the identity");
            linear.blocks().clone()
        };
        assert_eq!(first(vec![1]), MatrixBlocks::of(2, &[]));
        assert_eq!(first(Vec::new()), MatrixBlocks::of(2, &[(1, 0)]), "any other 0 may be one of the moment");
    }
}
