//! The index types of the [`Ir`](crate::Ir) arenas.
//!
//! Each id holds its arena index as a `u32`. They are written out one after another
//! (no macro): ids are data, and the arenas they index never shrink.

use serde::{Deserialize, Serialize};

/// A nature of the design.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NatureId(
    /// The index into the design's nature arena.
    pub u32
);

/// A body: one module variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BodyId(
    /// The index into the design's body arena.
    pub u32
);

/// A function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FunctionId(
    /// The index into the design's function arena.
    pub u32
);

/// An expression node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ExpressionId(
    /// The index into the design's expression arena.
    pub u32
);

/// A statement node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StatementId(
    /// The index into the design's statement arena.
    pub u32
);

/// A placed instance of the elaborated design.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct InstanceId(
    /// The index into the design's instance arena.
    pub u32
);

/// A node of the elaborated design.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NodeId(
    /// The index into the design's node arena.
    pub u32
);

/// A discrete net of the elaborated design: the twin of a node for carriers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct IrNetId(
    /// The index into the design's discrete net arena.
    pub u32
);

/// A source struct or enum of the design: an entry of the type arena.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct IrTypeId(
    /// The index into the design's type arena.
    pub u32
);

/// A composite constant of the design: an entry of the arena of aggregate constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AggregateId(
    /// The index into the design's aggregate constants arena.
    pub u32
);

/// A constant of an integer type wider than 64 bits: an entry of the arena of wide constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct WideId(
    /// The index into the design's wide constants arena.
    pub u32
);

impl WideId {
    /// The index into the wide constants arena.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl NatureId {
    /// The index into the natures arena.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl BodyId {
    /// The index into the bodies arena.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl FunctionId {
    /// The index into the functions arena.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl ExpressionId {
    /// The index into the expressions arena.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl StatementId {
    /// The index into the statements arena.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl InstanceId {
    /// The index into the instances arena.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl NodeId {
    /// The index into the nodes arena.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl IrNetId {
    /// The index into the discrete nets arena.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl IrTypeId {
    /// The index into the type arena.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl AggregateId {
    /// The index into the aggregate constants arena.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}
