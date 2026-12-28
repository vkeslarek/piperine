//! What has no derivative with respect to one param, and how far it reaches (§23.3 rule 5): a discrete value without one takes the
//! derivative of every unknown whose equations are solved together with those that read it, and of no other. The rest of the circuit
//! keeps its numbers.

use piperine_analog_solver::device::SlotMark;
use std::collections::{BTreeMap, BTreeSet};

use crate::circuit::result::Result;
use crate::protocol::{DeliveredChange, Motion};

/// The blocks of a matrix no entry connects: a tangent of one never reaches another.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct MatrixBlocks {
    /// By row, which is by unknown: the least row of its block.
    first: Vec<usize>,
}

impl MatrixBlocks {
    /// The blocks of a matrix of order `size` with an entry at each of `positions`.
    pub(super) fn of(size: usize, positions: &[(usize, usize)]) -> MatrixBlocks {
        let mut blocks = MatrixBlocks { first: (0..size).collect() };
        for (row, column) in positions {
            let (row, column) = (blocks.root(*row), blocks.root(*column));
            blocks.first[row.max(column)] = row.min(column);
        }
        blocks.first = (0..size).map(|row| blocks.root(row)).collect();
        blocks
    }

    /// The block of `row`, by its least row.
    pub(super) fn of_row(&self, row: usize) -> usize {
        self.first[row]
    }

    /// The unknowns of the blocks of `rows`.
    pub(super) fn together_with(&self, rows: &[usize]) -> Vec<bool> {
        let blocks: BTreeSet<usize> = rows.iter().map(|row| self.first[*row]).collect();
        self.first.iter().map(|first| blocks.contains(first)).collect()
    }

    /// The least row known to be connected to `row`.
    fn root(&self, mut row: usize) -> usize {
        while self.first[row] != row {
            row = self.first[row];
        }
        row
    }

    /// The unknowns that `from` marks and all that move with them or with one of `slots`: `reading` tells the equations that read an
    /// unknown so marked or a slot, in the value a term adds or in one it keeps for a later solve. The matrix has no entry for a kept one.
    pub(super) fn reached(&self, from: Vec<bool>, slots: &[SlotMark], reading: impl Fn(&[bool], &[SlotMark]) -> Result<Vec<usize>>) -> Result<Vec<bool>> {
        let mut reached = from;
        loop {
            let moved = reading(&reached, slots)?.into_iter().chain((0..reached.len()).filter(|unknown| reached[*unknown]));
            let blocks: BTreeSet<usize> = moved.filter_map(|row| self.first.get(row).copied()).collect();
            let wider: Vec<bool> = self.first.iter().map(|first| blocks.contains(first)).collect();
            if wider == reached {
                return Ok(reached);
            }
            reached = wider;
        }
    }
}

/// What has no derivative with respect to one param, each with the number of its reason.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Losses {
    /// By unknown. One that lost its derivative stays without it to the end of the run: its charges remember the time it had none.
    unknowns: Vec<Option<u32>>,
    /// By unknown, one that stands on a corner at the last point: the next solve may give it one again.
    turned: Vec<Option<u32>>,
    /// The slots last changed at an instant whose time has no derivative.
    late: BTreeMap<u32, u32>,
    /// What of the slots has a value with none.
    carried: BTreeMap<SlotMark, u32>,
}

impl Losses {
    /// Nothing is lost of a circuit of `size` unknowns.
    pub(super) fn new(size: usize) -> Losses {
        Losses { unknowns: vec![None; size], turned: vec![None; size], ..Losses::default() }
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

    /// What `mark` marks of its slot has no derivative.
    pub(super) fn lose_slot(&mut self, mark: SlotMark, reason: u32) {
        self.carried.insert(mark, reason);
    }

    /// The slots without a derivative, each with its reason.
    fn lost_slots(&self) -> BTreeMap<SlotMark, u32> {
        let late = self.late.iter().map(|(slot, reason)| (SlotMark::whole(*slot), *reason));
        late.chain(self.carried.iter().map(|(mark, reason)| (*mark, *reason))).collect()
    }

    /// The slots without a derivative.
    pub(super) fn slots(&self) -> Vec<SlotMark> {
        self.lost_slots().into_keys().collect()
    }

    /// Why `unknown` has no derivative; `None` when it has one.
    pub(super) fn unknown(&self, unknown: usize) -> Option<u32> {
        self.unknowns.get(unknown).copied().flatten().or_else(|| self.turned.get(unknown).copied().flatten())
    }

    /// The unknowns `reached` marks stand on a corner at the point; the reason one does first stays.
    pub(super) fn turn(&mut self, reached: &[bool], reason: u32) {
        self.turned.iter_mut().zip(reached).filter(|(_, reached)| **reached).for_each(|(turned, _)| *turned = Some(turned.unwrap_or(reason)));
    }

    /// The unknowns on a corner at the point, marked, by reason.
    pub(super) fn turned(&self) -> BTreeMap<u32, Vec<bool>> {
        let reasons: BTreeSet<u32> = self.turned.iter().flatten().copied().collect();
        reasons.into_iter().map(|reason| (reason, self.turned.iter().map(|turned| *turned == Some(reason)).collect())).collect()
    }

    /// Another solve begins: it stands on no corner yet.
    pub(super) fn clear_turned(&mut self) {
        self.turned.fill(None);
    }

    /// `unknown` has no derivative; the reason it lost it for first stays.
    pub(super) fn lose_unknown(&mut self, unknown: usize, reason: u32) {
        self.unknowns[unknown].get_or_insert(reason);
    }

    /// `unknown` is a value of the host's from here on.
    pub(super) fn regain_unknown(&mut self, unknown: usize) {
        self.unknowns[unknown] = None;
        self.turned[unknown] = None;
    }

    /// Every unknown has its derivative again: an equilibrium remembers no solve before it.
    pub(super) fn forget_unknowns(&mut self) {
        self.unknowns.fill(None);
        self.clear_turned();
    }

    /// Takes the derivative of the unknowns in the blocks of `blocks` that read a value without one; `reading` tells the
    /// equations that read an unknown or a slot. The reason an unknown lost it for first stays.
    pub(super) fn spread(&mut self, blocks: &MatrixBlocks, reading: impl Fn(&[bool], &[SlotMark]) -> Result<Vec<usize>>) -> Result<()> {
        for (reason, slots) in self.by_reason() {
            let from = self.unknowns.iter().map(|lost| *lost == Some(reason)).collect();
            let reached = blocks.reached(from, &slots, &reading)?;
            self.unknowns.iter_mut().zip(reached).filter(|(lost, reached)| *reached && lost.is_none()).for_each(|(lost, _)| *lost = Some(reason));
        }
        Ok(())
    }

    /// Each reason something is lost for, with the slots lost for it.
    fn by_reason(&self) -> BTreeMap<u32, Vec<SlotMark>> {
        let mut reasons: BTreeMap<u32, Vec<SlotMark>> = self.unknowns.iter().flatten().map(|reason| (*reason, Vec::new())).collect();
        for (slot, reason) in self.lost_slots() {
            reasons.entry(reason).or_default().push(slot);
        }
        reasons
    }

    /// Puts 0 in the rows of the blocks without a derivative, which no other row reads, so that the others are solved as they are.
    pub(super) fn clear_rows(&self, rows: &mut [f64]) {
        for (row, _) in rows.iter_mut().zip(&self.unknowns).filter(|(_, lost)| lost.is_some()) {
            *row = 0.0;
        }
    }

    /// Why a value that reads the unknowns and slots `reads` answers for has no derivative; `None` when it reads none without one.
    pub(super) fn reached(&self, reads: impl Fn(&[bool], &[SlotMark]) -> Result<bool>) -> Result<Option<u32>> {
        for (reason, slots) in self.by_reason() {
            let unknowns: Vec<bool> = self.unknowns.iter().map(|lost| *lost == Some(reason)).collect();
            if reads(&unknowns, &slots)? {
                return Ok(Some(reason));
            }
        }
        for (reason, unknowns) in self.turned() {
            if reads(&unknowns, &[])? {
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
        let blocks = MatrixBlocks::of(5, &[(0, 0), (0, 1), (2, 2), (3, 1), (4, 4)]);
        assert_eq!(blocks.first, [0, 0, 2, 0, 4]);
    }

    #[test]
    fn a_slot_takes_the_derivatives_of_its_block_and_of_no_other() {
        let blocks = MatrixBlocks::of(4, &[(0, 1), (2, 2), (3, 3)]);
        let mut losses = Losses::new(4);
        losses.changed(&[DeliveredChange { slot: AnalogCopySlot(7), bytes: vec![1] }], Err(5));
        losses.spread(&blocks, |_, slots| Ok(if slots.iter().any(|mark| mark.slot == 7) { vec![1] } else { vec![] })).unwrap();
        assert_eq!([0, 1, 2, 3].map(|unknown| losses.unknown(unknown)), [Some(5), Some(5), None, None]);
        let mut rows = [1.0; 4];
        losses.clear_rows(&mut rows);
        assert_eq!(rows, [0.0, 0.0, 1.0, 1.0]);
        // the slot is certain again after a change at an instant with a derivative, the unknowns it fed are not
        losses.changed(&[DeliveredChange { slot: AnalogCopySlot(7), bytes: vec![0] }], Ok(0.0));
        assert!(losses.slots().is_empty());
        assert_eq!(losses.unknown(0), Some(5));
    }

    #[test]
    fn a_corner_takes_the_derivative_at_its_point_alone() {
        let mut losses = Losses::new(3);
        losses.turn(&[false, true, false], 4);
        losses.turn(&[false, true, true], 6);
        assert_eq!([0, 1, 2].map(|unknown| losses.unknown(unknown)), [None, Some(4), Some(6)]);
        assert_eq!(losses.reached(|unknowns, _| Ok(unknowns[2])).unwrap(), Some(6));
        // it spreads to no block, and is gone at the next solve
        losses.spread(&MatrixBlocks::of(3, &[(0, 1)]), |_, _| Ok(Vec::new())).unwrap();
        assert_eq!(losses.unknown(0), None);
        losses.clear_turned();
        assert_eq!(losses, Losses::new(3));
    }

    #[test]
    fn what_a_term_keeps_of_an_unknown_goes_on_to_another_block() {
        // slot 7 is read by equation 0; a delay of unknown 1 is read by equation 2, and one of unknown 2 by equation 3
        let blocks = MatrixBlocks::of(5, &[(0, 1), (2, 2), (3, 3), (4, 4)]);
        let reading = |unknowns: &[bool], slots: &[SlotMark]| {
            let read = [(slots.iter().any(|mark| mark.slot == 7), 0), (unknowns[1], 2), (unknowns[2], 3)];
            Ok(read.into_iter().filter(|(is_read, _)| *is_read).map(|(_, equation)| equation).collect())
        };
        assert_eq!(blocks.reached(vec![false; 5], &[SlotMark::whole(7)], reading).unwrap(), [true, true, true, true, false]);
        assert_eq!(blocks.reached(vec![false; 5], &[], reading).unwrap(), [false; 5]);
        assert_eq!(blocks.reached(vec![false, false, true, false, false], &[], reading).unwrap(), [false, false, true, true, false]);
        let mut losses = Losses::new(5);
        losses.lose_slot(SlotMark::whole(7), 5);
        losses.spread(&blocks, reading).unwrap();
        assert_eq!([0, 1, 2, 3, 4].map(|unknown| losses.unknown(unknown)), [Some(5), Some(5), Some(5), Some(5), None]);
    }
}
