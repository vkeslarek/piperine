//! The eight index types of the [`Design`](super::Design) arenas.
//!
//! Each id is a plain `u32` newtype. They are written out one after another
//! (no macro): ids are data, and the arenas they index never shrink.

use serde::{Deserialize, Serialize};

/// A source file of the design.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FileId(pub u32);

/// A crate of the design or of a crate graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CrateId(pub u32);

/// A declaration of any kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DeclarationId(pub u32);

/// An expression node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BodyExpressionId(pub u32);

/// A statement node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BodyStatementId(pub u32);

/// A pattern node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PatternId(pub u32);

/// A type node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BodyTypeId(pub u32);

/// A path node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PathId(pub u32);

impl FileId {
    /// Returns the source file's arena index.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl CrateId {
    /// Returns the crate's index in its graph or design.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl DeclarationId {
    /// Returns the declaration's arena index.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl BodyExpressionId {
    /// Returns the expression's arena index.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl BodyStatementId {
    /// Returns the statement's arena index.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl PatternId {
    /// Returns the pattern's arena index.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl BodyTypeId {
    /// Returns the type's arena index.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl PathId {
    /// Returns the path's arena index.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}
