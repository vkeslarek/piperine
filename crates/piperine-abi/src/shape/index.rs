//! Typed indices (ABI §1.3): one index type per table of a shape, so an index
//! into one table does not compile where another table's index is wanted.
//! Each is a struct of one field, the position in its table.

/// The position of a continuous pin in its table of a shape.
///
/// A different table's index does not compile where this one is wanted:
///
/// ```compile_fail
/// use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex};
///
/// struct Wanting;
///
/// impl Wanting {
///     fn continuous(index: ContinuousPinIndex) -> u32 {
///         index.position()
///     }
/// }
///
/// Wanting::continuous(DiscretePinIndex::at(0));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ContinuousPinIndex(u32);

impl ContinuousPinIndex {
    /// The index at the given position of the table.
    pub const fn at(position: u32) -> Self {
        Self(position)
    }

    /// The position in the table.
    pub const fn position(self) -> u32 {
        self.0
    }
}

/// The position of a discrete pin in its table of a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DiscretePinIndex(u32);

impl DiscretePinIndex {
    /// The index at the given position of the table.
    pub const fn at(position: u32) -> Self {
        Self(position)
    }

    /// The position in the table.
    pub const fn position(self) -> u32 {
        self.0
    }
}

/// The position of a event pin in its table of a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EventPinIndex(u32);

impl EventPinIndex {
    /// The index at the given position of the table.
    pub const fn at(position: u32) -> Self {
        Self(position)
    }

    /// The position in the table.
    pub const fn position(self) -> u32 {
        self.0
    }
}

/// The position of a term in its table of a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TermIndex(u32);

impl TermIndex {
    /// The index at the given position of the table.
    pub const fn at(position: u32) -> Self {
        Self(position)
    }

    /// The position in the table.
    pub const fn position(self) -> u32 {
        self.0
    }
}

/// The position of a limit in its table of a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LimitIndex(u32);

impl LimitIndex {
    /// The index at the given position of the table.
    pub const fn at(position: u32) -> Self {
        Self(position)
    }

    /// The position in the table.
    pub const fn position(self) -> u32 {
        self.0
    }
}

/// The position of a small-signal source in its table of a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SmallSignalSourceIndex(u32);

impl SmallSignalSourceIndex {
    /// The index at the given position of the table.
    pub const fn at(position: u32) -> Self {
        Self(position)
    }

    /// The position in the table.
    pub const fn position(self) -> u32 {
        self.0
    }
}

/// The position of a crossing in its table of a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CrossingIndex(u32);

impl CrossingIndex {
    /// The index at the given position of the table.
    pub const fn at(position: u32) -> Self {
        Self(position)
    }

    /// The position in the table.
    pub const fn position(self) -> u32 {
        self.0
    }
}

/// The position of a operating-point variable in its table of a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OperatingPointVariableIndex(u32);

impl OperatingPointVariableIndex {
    /// The index at the given position of the table.
    pub const fn at(position: u32) -> Self {
        Self(position)
    }

    /// The position in the table.
    pub const fn position(self) -> u32 {
        self.0
    }
}

/// The position of a trace in its table of a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TraceIndex(u32);

impl TraceIndex {
    /// The index at the given position of the table.
    pub const fn at(position: u32) -> Self {
        Self(position)
    }

    /// The position in the table.
    pub const fn position(self) -> u32 {
        self.0
    }
}

/// The position of a function in its table of a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FunctionIndex(u32);

impl FunctionIndex {
    /// The index at the given position of the table.
    pub const fn at(position: u32) -> Self {
        Self(position)
    }

    /// The position in the table.
    pub const fn position(self) -> u32 {
        self.0
    }
}

/// The position of a reaction in its table of a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ReactionIndex(u32);

impl ReactionIndex {
    /// The index at the given position of the table.
    pub const fn at(position: u32) -> Self {
        Self(position)
    }

    /// The position in the table.
    pub const fn position(self) -> u32 {
        self.0
    }
}

/// The position of a commit site in its table of a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommitSiteIndex(u32);

impl CommitSiteIndex {
    /// The index at the given position of the table.
    pub const fn at(position: u32) -> Self {
        Self(position)
    }

    /// The position in the table.
    pub const fn position(self) -> u32 {
        self.0
    }
}

/// The position of a read among the reads of one function or reaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ReadPosition(u32);

impl ReadPosition {
    /// The read position at the given place of the list.
    pub const fn at(position: u32) -> Self {
        Self(position)
    }

    /// The place in the list.
    pub const fn position(self) -> u32 {
        self.0
    }
}

/// The position of a write among the writes of one function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WritePosition(u32);

impl WritePosition {
    /// The write position at the given place of the list.
    pub const fn at(position: u32) -> Self {
        Self(position)
    }

    /// The place in the list.
    pub const fn position(self) -> u32 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every index keeps the position it was made at.
    struct IndexRoundTrip;

    impl IndexRoundTrip {
        fn positions() -> Vec<u32> {
            vec![ContinuousPinIndex::at(3).position(), DiscretePinIndex::at(3).position(), EventPinIndex::at(3).position(), TermIndex::at(3).position(), LimitIndex::at(3).position(), SmallSignalSourceIndex::at(3).position(), CrossingIndex::at(3).position(), OperatingPointVariableIndex::at(3).position(), TraceIndex::at(3).position(), FunctionIndex::at(3).position(), ReactionIndex::at(3).position(), CommitSiteIndex::at(3).position(), ReadPosition::at(3).position(), WritePosition::at(3).position()]
        }
    }

    #[test]
    fn every_index_keeps_its_position() {
        assert!(IndexRoundTrip::positions().iter().all(|position| *position == 3));
        assert_eq!(IndexRoundTrip::positions().len(), 14);
    }
}
