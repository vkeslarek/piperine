//! The nodes held through a transient's operating point (docs/spec §16, H1): each is tied to its initial value by a potential
//! source to `gnd`. A hold needs no unknown of its own: its source fixes the potential of the node and its flow balances the
//! node's current, so the balance of the node says nothing more and its row becomes `v = value`. A potential source of the
//! circuit that the holds close a loop with is then left with no equation for its flow, and the solve is singular (H4).

use std::collections::BTreeSet;

use piperine_analog_solver::error::{AnalogError, RunCode};
use piperine_analog_solver::math::linear::Stamp;
use piperine_analog_solver::netlist::AnalogReference;

use crate::circuit::bind::Hold;

/// The held nodes of an equilibrium solve; none outside a transient's operating point.
#[derive(Debug, Default)]
pub struct HeldNodes {
    /// The nodes and the potential each is held at.
    holds: Vec<Hold>,
    /// The `(node, unknown)` pairs of the last assembly: the unknowns the current balance of each held node read.
    balances: BTreeSet<(usize, usize)>,
}

impl HeldNodes {
    /// The nodes of `holds`, each held.
    pub fn new(holds: Vec<Hold>) -> HeldNodes {
        HeldNodes { holds, balances: BTreeSet::new() }
    }

    /// The rows of the held nodes.
    pub(crate) fn rows(&self) -> Vec<usize> {
        self.holds.iter().filter_map(|hold| hold.reference.index()).collect()
    }

    /// Replaces the row of each held node in `stamps` with `v = value`. The entries of the row stay, as zeros, so the pattern
    /// of the matrix is the same at every iteration.
    pub(crate) fn hold(&mut self, stamps: &mut Vec<Stamp<AnalogReference, f64>>) {
        let held: BTreeSet<usize> = self.holds.iter().filter_map(|hold| hold.reference.index()).collect();
        if held.is_empty() {
            return;
        }
        self.balances.clear();
        for stamp in stamps.iter_mut() {
            match stamp {
                Stamp::Matrix(row, column, value) => {
                    let Some(node) = row.index().filter(|node| held.contains(node)) else { continue };
                    if let Some(unknown) = column.index().filter(|_| *value != 0.0) {
                        self.balances.insert((node, unknown));
                    }
                    *value = 0.0;
                }
                Stamp::RightHandSide(row, value) => {
                    if row.index().is_some_and(|node| held.contains(&node)) {
                        *value = 0.0;
                    }
                }
            }
        }
        for hold in &self.holds {
            stamps.push(Stamp::Matrix(hold.reference.clone(), hold.reference.clone(), 1.0));
            stamps.push(Stamp::RightHandSide(hold.reference.clone(), hold.value));
        }
    }

    /// `error`, a singular solve also naming the held nodes whose balance reads one of the unknowns it names: the holds of the
    /// loop beside its sources (H4).
    pub(crate) fn named(&self, error: AnalogError) -> AnalogError {
        let AnalogError::Run(run) = &error else { return error };
        if error.code() != Some(RunCode::E0503) || run.unknowns.is_empty() {
            return error;
        }
        let mut unknowns = run.unknowns.clone();
        for (node, unknown) in &self.balances {
            if run.unknowns.contains(unknown) && !unknowns.contains(node) {
                unknowns.push(*node);
            }
        }
        error.with_unknowns(unknowns)
    }
}
