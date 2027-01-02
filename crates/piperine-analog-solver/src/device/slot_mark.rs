//! [`SlotMark`]: what a structural question marks of a discrete slot, all of it or one real of it.

/// A discrete slot that moves or has no derivative: all of it, or the real at one byte of it. A slot that holds a param
/// net is marked by the real, so that a read of another param of the net does not hold the mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SlotMark {
    /// The slot.
    pub slot: u32,
    /// The byte the marked real starts at; `None` for the whole slot.
    pub byte: Option<u32>,
}

impl SlotMark {
    /// Every byte of `slot`.
    pub fn whole(slot: u32) -> SlotMark {
        SlotMark { slot, byte: None }
    }

    /// The real at `byte` of `slot`.
    pub fn real(slot: u32, byte: u32) -> SlotMark {
        SlotMark { slot, byte: Some(byte) }
    }

    /// Whether a read of the `size` bytes of its slot from `offset` on reads what is marked.
    pub fn is_within(self, offset: u32, size: u32) -> bool {
        self.byte.is_none_or(|byte| byte.checked_sub(offset).is_some_and(|at| at < size))
    }
}
