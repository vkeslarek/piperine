//! The input a transfer analysis (`tf`, `pz`) excites: a voltage source, whose branch has an unknown of its own, or a current
//! source, which has none and is excited by a unit current injected at its two nodes (SPICE `.tf` takes both).

use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_analog_solver::math::linear::Stamp;
use piperine_analog_solver::netlist::{AnalogReference, AnalogVariable, BranchIdentifier, AnalogNetlist, NodeIdentifier};

/// What a transfer analysis excites with a unit.
#[derive(Clone, Debug)]
pub enum TransferInput {
    /// A voltage source: a unit potential on its branch unknown.
    Voltage(BranchIdentifier),
    /// A current source: a unit current from `plus` through the source to `minus` (the orientation of a flow contribution
    /// `i(plus, minus) +> x`), so it leaves `plus` and enters `minus`.
    Current {
        /// The node the current leaves.
        plus: NodeIdentifier,
        /// The node the current enters.
        minus: NodeIdentifier,
    },
}

/// A [`TransferInput`] found in a netlist.
#[derive(Clone, Debug)]
pub enum ResolvedTransferInput {
    /// The row of a voltage source's branch unknown.
    Voltage(AnalogReference),
    /// The rows of the two nodes of a current source.
    Current {
        /// The node the current leaves.
        plus: AnalogReference,
        /// The node the current enters.
        minus: AnalogReference,
    },
}

impl TransferInput {
    /// The input in `netlist`; the error names what is missing, in the domain `domain`.
    pub fn resolve(&self, netlist: &AnalogNetlist, domain: SolverDomain) -> Result<ResolvedTransferInput, AnalogError> {
        let missing = |what: String| AnalogError::simple(domain, format!("the transfer input {what} is not in the circuit"));
        match self {
            TransferInput::Voltage(branch) => netlist
                .reference_for(&AnalogVariable::Branch(branch.clone()))
                .cloned()
                .map(ResolvedTransferInput::Voltage)
                .ok_or_else(|| missing(format!("source branch '{}'", branch.component))),
            TransferInput::Current { plus, minus } => {
                let plus_row = netlist.reference_for(&AnalogVariable::Node(plus.clone())).cloned().ok_or_else(|| missing(format!("node '{plus}'")))?;
                let minus_row = netlist.reference_for(&AnalogVariable::Node(minus.clone())).cloned().ok_or_else(|| missing(format!("node '{minus}'")))?;
                Ok(ResolvedTransferInput::Current { plus: plus_row, minus: minus_row })
            }
        }
    }
}

impl ResolvedTransferInput {
    /// Whether the input is a voltage source.
    pub fn is_voltage(&self) -> bool {
        matches!(self, ResolvedTransferInput::Voltage(_))
    }

    /// The right-hand side of the unit excitation: 1 on the branch row of a voltage source; for a current source -1 at the node the
    /// current leaves and +1 at the node it enters (a node row with no index, ground, takes nothing).
    pub fn unit_excitation(&self) -> Vec<Stamp<AnalogReference, f64>> {
        match self {
            ResolvedTransferInput::Voltage(branch) => vec![Stamp::RightHandSide(branch.clone(), 1.0)],
            ResolvedTransferInput::Current { plus, minus } => vec![Stamp::RightHandSide(plus.clone(), -1.0), Stamp::RightHandSide(minus.clone(), 1.0)],
        }
    }

    /// The entries `(row, value)` of the unit excitation column that have a row.
    pub fn excitation_column(&self) -> Vec<(usize, f64)> {
        let rows: Vec<(&AnalogReference, f64)> = match self {
            ResolvedTransferInput::Voltage(branch) => vec![(branch, 1.0)],
            ResolvedTransferInput::Current { plus, minus } => vec![(plus, -1.0), (minus, 1.0)],
        };
        rows.into_iter().filter_map(|(reference, value)| reference.index().map(|row| (row, value))).collect()
    }

    /// The input resistance a unit excitation shows, read from the solution: for a voltage source `-1 / I_branch` (open circuit
    /// when no current flows), for a current source the voltage the unit current develops across the source, `V(minus) - V(plus)`.
    pub fn input_resistance(&self, solution: &ndarray::Array1<f64>) -> f64 {
        match self {
            ResolvedTransferInput::Voltage(branch) => match branch.index().map(|row| solution[row]) {
                Some(current) if current.abs() >= 1e-20 => -1.0 / current,
                _ => 1e20,
            },
            ResolvedTransferInput::Current { plus, minus } => {
                let at = |reference: &AnalogReference| reference.index().map_or(0.0, |row| solution[row]);
                at(minus) - at(plus)
            }
        }
    }
}
