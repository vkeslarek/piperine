//! The tangents of what the integrator remembers, for one direction: the charges and their currents. They are kept by
//! instance and term, as the values are, and follow them: recorded with a stage, cloned by a mark, put back with it.

use super::assembly::Assembly;

/// The tangents of the last three rows of one term's history, newest first, as `History` keeps the rows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct ChargeTangent {
    /// Of the term's argument.
    pub(super) charge: [f64; 3],
    /// Of its companion current.
    pub(super) current: [f64; 3],
}

/// The tangents of every history of an assembly for one direction: a param, or the motion of a step's end alone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HistoryTangents {
    /// By instance and term.
    charges: Vec<Vec<ChargeTangent>>,
}

impl HistoryTangents {
    /// The histories of `assembly`, none of which moves.
    pub fn still(assembly: &Assembly) -> HistoryTangents {
        HistoryTangents { charges: assembly.plan().instances.iter().map(|instance| vec![ChargeTangent::default(); instance.terms.len()]).collect() }
    }

    /// Whether no history moves.
    pub fn is_still(&self) -> bool {
        self.charges.iter().flatten().all(|term| term.charge.iter().chain(&term.current).all(|tangent| *tangent == 0.0))
    }
}
