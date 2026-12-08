//! What an [`IrBuilder`](crate::IrBuilder) refuses: an id or a slot the builder never handed out.

use std::fmt;

use crate::ids::{BodyId, InstanceId, IrNetId};

/// A builder call that named an id or a slot outside what the builder holds. The ids come from the
/// builder itself, so this is a caller that mixed builders or kept a stale id, never a user's input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildError {
    /// A body id past the end of the body arena.
    BodyOutOfRange {
        /// The requested body id.
        body: BodyId,
        /// The number of bodies in the arena.
        count: usize,
    },
    /// A net id past the end of the net arena.
    NetOutOfRange {
        /// The requested net id.
        net: IrNetId,
        /// The number of nets in the arena.
        count: usize,
    },
    /// An instance id past the end of the instance arena.
    InstanceOutOfRange {
        /// The requested instance id.
        instance: InstanceId,
        /// The number of instances in the arena.
        count: usize,
    },
    /// A node slot past the nodes of the instance at `instance` (its path).
    NodeSlotOutOfRange {
        /// The path of the instance whose node binding was requested.
        instance: String,
        /// The requested node slot in the instance.
        slot: u32,
        /// The number of node slots in the instance.
        count: usize,
    },
    /// A carrier slot past the nets bound to the instance at `instance` (its path).
    CarrierSlotOutOfRange {
        /// The path of the instance whose carrier binding was requested.
        instance: String,
        /// The requested carrier slot in the instance.
        carrier: u32,
        /// The number of net bindings in the instance.
        count: usize,
    },
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BuildError::BodyOutOfRange { body, count } => write!(f, "body id {} out of range ({count} bodies)", body.0),
            BuildError::NetOutOfRange { net, count } => write!(f, "net id {} out of range ({count} nets)", net.0),
            BuildError::InstanceOutOfRange { instance, count } => write!(f, "instance id {} out of range ({count} instances)", instance.0),
            BuildError::NodeSlotOutOfRange { instance, slot, count } => write!(f, "instance {instance}: node slot {slot} out of range ({count} nodes)"),
            BuildError::CarrierSlotOutOfRange { instance, carrier, count } => write!(f, "instance {instance}: carrier {carrier} out of range ({count} nets bound)"),
        }
    }
}

impl std::error::Error for BuildError {}
