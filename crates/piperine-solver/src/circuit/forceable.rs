//! A node the host may hold at a voltage during a transient (`CircuitInstance::forceable`): the names of the branch
//! unknown and of the discrete net bind adds for it, and where bind put them.

use piperine_analog_solver::device::ForceRow;
use piperine_analog_solver::netlist::{AnalogReference, BranchIdentifier};
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};

use crate::protocol::ObservationKind;

/// A node named forceable, as the recipe keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct ForceableNode {
    /// The name the node has in `CircuitBuilder::node`.
    pub name: String,
    /// The node's unknown.
    pub node: AnalogReference,
}

impl ForceableNode {
    /// What the name of every force net starts with.
    const NET_PREFIX: &'static str = "$force:";
    /// The alignment of a force net, bytes.
    const NET_ALIGNMENT: u32 = 8;

    /// The text that names the row to a reader: `force(<node>)`.
    pub fn label(&self) -> String {
        format!("force({})", self.name)
    }

    /// The branch whose unknown is the current of the source that holds the node.
    pub fn branch(&self) -> BranchIdentifier {
        BranchIdentifier::from(self.label())
    }

    /// The net the host commits a force and a release to, `$force:<node>`: all zero, no force, until the first commit.
    /// It has no initial commit, so a node that is never forced adds nothing to any instant.
    pub(crate) fn net(&self) -> DigitalNetSpec {
        DigitalNetSpec { analog_reads: true, ..DigitalNetSpec::discrete(&format!("{}{}", Self::NET_PREFIX, self.name), ForceRow::SLOT_SIZE as u32, Self::NET_ALIGNMENT) }
    }
}

/// A node named forceable once it is bound.
#[derive(Clone, Debug, PartialEq)]
pub struct BoundForce {
    /// The node.
    pub node: ForceableNode,
    /// The unknown of its row: the current through the source that holds the node, from the node to `gnd`.
    pub current: AnalogReference,
    /// The net the host commits a force and a release to.
    pub net: DigitalNetId,
}

impl BoundForce {
    /// What a sink reads of a change of a force net to `bytes`: the force of the node to a voltage, or its release.
    /// `path`, the net's name, becomes the node's.
    pub(crate) fn observed(path: &mut String, bytes: &[u8]) -> ObservationKind {
        if path.starts_with(ForceableNode::NET_PREFIX) {
            path.drain(..ForceableNode::NET_PREFIX.len());
        }
        match ForceRow::held(bytes) {
            Some(voltage) => ObservationKind::Force { bytes: voltage.to_le_bytes().to_vec() },
            None => ObservationKind::Release,
        }
    }
}
