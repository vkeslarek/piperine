//! What has no derivative with respect to one param, and how far it reaches (§23.3 rule 5): a discrete value without one takes the
//! derivative of every unknown whose equations are solved together with those that read it, and of no other. The rest of the circuit
//! keeps its numbers.

use std::collections::{BTreeMap, BTreeSet};

use crate::circuit::result::Result;
use crate::protocol::{DeliveredChange, Motion};

/// The blocks of a matrix no entry connects: a tangent of one never reaches another.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Blocks {
    /// By row, which is by unknown: the least row of its block.
    first: Vec<usize>,
}

impl Blocks {
    /// The blocks of a matrix of order `size` with an entry at each of `positions`.
    pub(super) fn of(size: usize, positions: &[(usize, usize)]) -> Blocks {
        let mut blocks = Blocks { first: (0..size).collect() };
        for (row, column) in positions {
            let (row, column) = (blocks.root(*row), blocks.root(*column));
            blocks.first[row.max(column)] = row.min(column);
        }
        blocks.first = (0..size).map(|row| blocks.root(row)).collect();
        blocks
    }

    /// The least row known to be connected to `row`.
    fn root(&self, mut row: usize) -> usize {
        while self.first[row] != row {
            row = self.first[row];
        }
        row
    }

    /// Whether two rows are of one block.
    fn joined(&self, one: usize, other: usize) -> bool {
        self.first.get(one).is_some_and(|first| self.first.get(other) == Some(first))
    }
}

/// What has no derivative with respect to one param, each with the number of its reason.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Losses {
    /// By unknown. One that lost its derivative stays without it to the end of the run: its charges remember the time it had none.
    unknowns: Vec<Option<u32>>,
    /// The slots last changed at an instant whose time has no derivative.
    late: BTreeMap<u32, u32>,
    /// The slots whose value has none.
    carried: BTreeMap<u32, u32>,
}

impl Losses {
    /// Nothing is lost of a circuit of `size` unknowns.
    pub(super) fn new(size: usize) -> Losses {
        Losses { unknowns: vec![None; size], ..Losses::default() }
    }

    /// Before the slots are told again: `changed` were changed at an instant that moves by `instant`.
    pub(super) fn changed(&mut self, changed: &[DeliveredChange], instant: Motion) {
        self.carried.clear();
        for change in changed {
            match instant {
                Ok(_) => self.late.remove(&change.slot.0),
                Err(reason) => self.late.insert(change.slot.0, reason),
            };
        }
    }

    /// The value of `slot` has no derivative.
    pub(super) fn lose_slot(&mut self, slot: u32, reason: u32) {
        self.carried.insert(slot, reason);
    }

    /// The slots without a derivative, each with its reason.
    fn lost_slots(&self) -> BTreeMap<u32, u32> {
        self.late.iter().chain(&self.carried).map(|(slot, reason)| (*slot, *reason)).collect()
    }

    /// The slots without a derivative.
    pub(super) fn slots(&self) -> Vec<u32> {
        self.lost_slots().into_keys().collect()
    }

    /// Why `unknown` has no derivative; `None` when it has one.
    pub(super) fn unknown(&self, unknown: usize) -> Option<u32> {
        self.unknowns.get(unknown).copied().flatten()
    }

    /// `unknown` is a value of the host's from here on.
    pub(super) fn regain_unknown(&mut self, unknown: usize) {
        self.unknowns[unknown] = None;
    }

    /// Every unknown has its derivative again: an equilibrium remembers no solve before it.
    pub(super) fn forget_unknowns(&mut self) {
        self.unknowns.fill(None);
    }

    /// Takes the derivative of the unknowns in the blocks of `blocks` that read a slot without one; `reading` tells the
    /// equations that read a slot. The reason an unknown lost it for first stays.
    pub(super) fn spread(&mut self, blocks: &Blocks, reading: impl Fn(u32) -> Result<Vec<usize>>) -> Result<()> {
        for (slot, reason) in self.lost_slots() {
            let equations = reading(slot)?;
            for (unknown, lost) in self.unknowns.iter_mut().enumerate().filter(|(_, lost)| lost.is_none()) {
                if equations.iter().any(|equation| blocks.joined(unknown, *equation)) {
                    *lost = Some(reason);
                }
            }
        }
        Ok(())
    }

    /// Puts 0 in the rows of the blocks without a derivative, which no other row reads, so that the others are solved as they are.
    pub(super) fn clear_rows(&self, rows: &mut [f64]) {
        for (row, _) in rows.iter_mut().zip(&self.unknowns).filter(|(_, lost)| lost.is_some()) {
            *row = 0.0;
        }
    }

    /// Why a value that reads the unknowns and slots `reads` answers for has no derivative; `None` when it reads none without one.
    pub(super) fn reached(&self, reads: impl Fn(&[bool], &[u32]) -> Result<bool>) -> Result<Option<u32>> {
        let slots = self.lost_slots();
        let reasons: BTreeSet<u32> = self.unknowns.iter().flatten().chain(slots.values()).copied().collect();
        for reason in reasons {
            let unknowns: Vec<bool> = self.unknowns.iter().map(|lost| *lost == Some(reason)).collect();
            let of_reason: Vec<u32> = slots.iter().filter(|(_, lost)| **lost == reason).map(|(slot, _)| *slot).collect();
            if reads(&unknowns, &of_reason)? {
                return Ok(Some(reason));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::AnalogCopySlot;

    #[test]
    fn rows_an_entry_connects_are_one_block() {
        // 0-1 and 3-1 connect 0, 1 and 3; 2 and 4 stand alone
        let blocks = Blocks::of(5, &[(0, 0), (0, 1), (2, 2), (3, 1), (4, 4)]);
        assert_eq!(blocks.first, [0, 0, 2, 0, 4]);
        assert!(blocks.joined(3, 0) && !blocks.joined(2, 0));
    }

    #[test]
    fn a_slot_takes_the_derivatives_of_its_block_and_of_no_other() {
        let blocks = Blocks::of(4, &[(0, 1), (2, 2), (3, 3)]);
        let mut losses = Losses::new(4);
        losses.changed(&[DeliveredChange { slot: AnalogCopySlot(7), bytes: vec![1] }], Err(5));
        losses.spread(&blocks, |slot| Ok(if slot == 7 { vec![1] } else { vec![] })).unwrap();
        assert_eq!([0, 1, 2, 3].map(|unknown| losses.unknown(unknown)), [Some(5), Some(5), None, None]);
        let mut rows = [1.0; 4];
        losses.clear_rows(&mut rows);
        assert_eq!(rows, [0.0, 0.0, 1.0, 1.0]);
        // the slot is certain again after a change at an instant with a derivative, the unknowns it fed are not
        losses.changed(&[DeliveredChange { slot: AnalogCopySlot(7), bytes: vec![0] }], Ok(0.0));
        assert!(losses.slots().is_empty());
        assert_eq!(losses.unknown(0), Some(5));
    }
}
