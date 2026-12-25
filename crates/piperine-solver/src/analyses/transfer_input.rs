//! The input a transfer analysis (`tf`, `pz`) excites: a voltage source, whose branch has an unknown of its own, or a current
//! source, which has none and is excited by a unit current injected at its two nodes (SPICE `.tf` takes both). And the output it
//! measures: a potential or the current of a branch.

use piperine_analog_solver::error::{AnalogError, SolverDomain};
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

    /// The rows of the input, each with its factor: 1 on the branch of a voltage source; for a current source -1 at the node the
    /// current leaves and +1 at the node it enters. Ground has no row. They are the right side of the unit excitation, and, summed
    /// over a solution, the current of the branch or the voltage the unit current develops, `V(minus) - V(plus)`.
    pub fn rows(&self) -> Vec<(usize, f64)> {
        let rows: Vec<(&AnalogReference, f64)> = match self {
            ResolvedTransferInput::Voltage(branch) => vec![(branch, 1.0)],
            ResolvedTransferInput::Current { plus, minus } => vec![(plus, -1.0), (minus, 1.0)],
        };
        rows.into_iter().filter_map(|(reference, value)| reference.index().map(|row| (row, value))).collect()
    }
}

/// What a transfer analysis measures, found in a netlist: a node's potential, from a second node when there is one, or the current
/// of a branch.
#[derive(Clone, Debug)]
pub struct ResolvedTransferOutput {
    /// The node or the branch.
    measured: AnalogReference,
    /// The node its potential is taken from; `None` for ground, and for a branch.
    reference: Option<AnalogReference>,
}

impl ResolvedTransferOutput {
    /// The output `measured`, taken from `reference`, in `netlist`; the error says which is missing, in the domain `domain`.
    pub fn resolve(netlist: &AnalogNetlist, measured: &AnalogVariable, reference: Option<&NodeIdentifier>, domain: SolverDomain) -> Result<ResolvedTransferOutput, AnalogError> {
        let find = |variable: &AnalogVariable, what: &str| netlist.reference_for(variable).cloned().ok_or_else(|| AnalogError::simple(domain, format!("{what} not found in circuit")));
        let reference = reference.filter(|_| measured.is_node()).map(|node| find(&AnalogVariable::Node(node.clone()), "output reference node"));
        Ok(ResolvedTransferOutput { measured: find(measured, "output variable")?, reference: reference.transpose()? })
    }

    /// Whether the output is a potential.
    pub fn is_voltage(&self) -> bool {
        self.measured.variable().is_node()
    }

    /// The rows of the output, each with its factor: summed over a solution they give the output.
    pub fn rows(&self) -> Vec<(usize, f64)> {
        let reference = self.reference.iter().filter_map(|node| Some((node.index()?, -1.0)));
        self.measured.index().map(|row| (row, 1.0)).into_iter().chain(reference).collect()
    }
}
