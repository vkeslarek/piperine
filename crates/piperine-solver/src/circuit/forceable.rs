//! A node the host may hold at a voltage during a transient (`CircuitInstance::forceable`): the names of the branch
//! unknown and of the discrete net bind adds for it, and where bind put them.

use piperine_analog_solver::device::ForceRow;
use piperine_analog_solver::netlist::{AnalogReference, BranchIdentifier};
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};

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

    /// The net the host forces to hold the node, `$force:<node>`: all zero, no force, while it is not forced. No device
    /// writes it, so a release gives it that again. It has no initial commit, so a node that is never forced adds nothing
    /// to any instant.
    pub(crate) fn net(&self) -> DigitalNetSpec {
        DigitalNetSpec { analog_reads: true, ..DigitalNetSpec::discrete(&Self::net_of(&self.name), ForceRow::SLOT_SIZE as u32, Self::NET_ALIGNMENT) }
    }

    /// The name of the net that holds the node `node`.
    pub(crate) fn net_of(node: &str) -> String {
        format!("{}{node}", Self::NET_PREFIX)
    }

    /// The node the net `net` holds; `None` for a net that is no force net.
    pub(crate) fn held_by(net: &str) -> Option<&str> {
        net.strip_prefix(Self::NET_PREFIX)
    }

    /// The bytes of the net that hold the node at `voltage`: the voltage in bytes 0 to 7, and 1 in byte 8.
    pub(crate) fn bytes(voltage: f64) -> Vec<u8> {
        let mut bytes = vec![0; ForceRow::SLOT_SIZE];
        bytes[..8].copy_from_slice(&voltage.to_le_bytes());
        bytes[8] = 1;
        bytes
    }
}

/// A node named forceable once it is bound.
#[derive(Clone, Debug, PartialEq)]
pub struct BoundForce {
    /// The node.
    pub node: ForceableNode,
    /// The unknown of its row: the current through the source that holds the node, from the node to `gnd`.
    pub current: AnalogReference,
    /// The net the host forces to hold the node.
    pub net: DigitalNetId,
}

impl BoundForce {
    /// The name a sink reads the observation of a force or a release under: the node's, for the net that holds one.
    pub(crate) fn rename(path: &mut String) {
        if ForceableNode::held_by(path).is_some() {
            path.drain(..ForceableNode::NET_PREFIX.len());
        }
    }

    /// The bytes a sink reads of the force of a force net to `bytes`: the voltage.
    pub(crate) fn voltage(bytes: &[u8]) -> &[u8] {
        &bytes[..size_of::<f64>()]
    }
}
