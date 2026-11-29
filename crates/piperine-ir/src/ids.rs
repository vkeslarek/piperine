//! The index types of the [`Ir`](crate::Ir) arenas.
//!
//! Each id is a plain `u32` newtype. They are written out one after another
//! (no macro): ids are data, and the arenas they index never shrink.

use serde::{Deserialize, Serialize};

/// A nature of the design.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NatureId(pub u32);

/// A body: one module variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BodyId(pub u32);

/// A function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FunctionId(pub u32);

/// An expression node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ExpressionId(pub u32);

/// A statement node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StatementId(pub u32);

/// A placed instance of the elaborated design.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct InstanceId(pub u32);

/// A node of the elaborated design.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NodeId(pub u32);

/// A discrete net of the elaborated design: the twin of a node for carriers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct IrNetId(pub u32);

/// A source struct or enum of the design: an entry of the type arena.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct IrTypeId(pub u32);

/// A composite constant of the design: an entry of the arena of aggregate constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AggregateId(pub u32);

/// A constant of an integer type wider than 64 bits: an entry of the arena of wide constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct WideId(pub u32);

impl WideId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl NatureId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl BodyId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl FunctionId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl ExpressionId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl StatementId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl InstanceId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl NodeId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl IrNetId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl IrTypeId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl AggregateId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}
