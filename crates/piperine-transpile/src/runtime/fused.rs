//! The run-time of a fused unit (design.md §8.3, §8.4): the flat state its kernels read
//! (`FlatState`) and the commits of its member reactions (`MemberCommits`).
//!
//! **Two phases.** A pass runs every triggered member reaction on one snapshot, and only then applies what they
//! committed: each reaction's commits are kept, with the member statement they go through and the ordinal of the
//! call, and applied to `next`, the copy of `registers` the pass commits, in the engine's own C2 order (statement
//! index, then call order, then the order they were made). A commit that moves a slot's bytes keeps the old bytes in
//! the slot's previous slot when it has one, as the store does for a net (`PREVIOUS`, ABI §7.1); every commit sets the
//! slot's bit of the commit mask. A commit through a statement of the unit (a boundary output, a record) is handed on
//! as it is.

use piperine_abi::device::Fault;
use piperine_abi::raw::status;

use super::pin::Carried;

/// The flat state of a unit: one contiguous block of bytes, read by the kernels at the offsets their rows hold.
#[derive(Debug)]
pub struct FlatState;

impl FlatState {
    /// The real held in the eight bytes at `at`, little-endian (`REAL`, ABI §4.2).
    pub fn real(work: &[u8], at: usize) -> f64 {
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&work[at..at + 8]);
        f64::from_le_bytes(bytes)
    }
}

/// A register slot of `registers`: where its bytes and its previous bytes are, and its bit of the commit mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegisterSlot {
    /// Its first byte in `registers`.
    pub offset: u32,
    /// Its length in bytes.
    pub length: u32,
    /// The first byte of its previous slot, or `RegisterSlot::NO_PREVIOUS`.
    pub previous: u32,
    /// The byte of the commit mask that holds its bit.
    pub mask_byte: u32,
    /// Its bit in that byte.
    pub mask_bit: u8,
}

impl RegisterSlot {
    /// A slot no member reads the `PREVIOUS` of.
    pub const NO_PREVIOUS: u32 = u32::MAX;
}

/// One commit of a member reaction, as it was made.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MemberCommit {
    /// Where it goes: a register slot, or a statement of the unit's reaction (`MemberCommits::UNIT`).
    target: u32,
    /// The member statement it went through.
    statement: u32,
    /// The ordinal of the call that made it, in the order the member reactions ran.
    call: u32,
    /// The order it was made in.
    made: u32,
    /// Where in the target the bytes go.
    offset: u32,
    /// Its bytes: a range of `MemberCommits::bytes`.
    start: u32,
    /// How many bytes.
    length: u32,
    /// The delay it was made with, in seconds; a fused commit is due at the next microstep.
    after: f64,
}

/// The commits of the member reactions of one pass, made on one snapshot and applied after the last one ran. Its two
/// lists are kept from pass to pass, so once they have grown a pass allocates nothing.
#[derive(Debug, Default)]
pub struct MemberCommits {
    /// The commits, in the order they were made.
    entries: Vec<MemberCommit>,
    /// Their bytes, one after another.
    bytes: Vec<u8>,
    /// Where each statement of the running member reaction goes: one entry per member statement.
    targets: &'static [u32],
    /// The ordinal of the running call.
    call: u32,
    /// Whether a `finish` was reached in this pass (§19 Resolution).
    finished: bool,
}

impl MemberCommits {
    /// The flag of a target that is a statement of the unit's reaction (a boundary output or a record), not a slot.
    pub const UNIT: u32 = 1 << 31;

    /// The commits of a pass, none made yet.
    pub fn new() -> MemberCommits {
        MemberCommits::default()
    }

    /// Forgets every commit and the finish of the last pass.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes.clear();
        self.finished = false;
        self.call = 0;
    }

    /// Starts the next member reaction, whose statement `k` goes to `targets[k]`.
    pub fn begin(&mut self, targets: &'static [u32]) {
        self.targets = targets;
        self.call += 1;
    }

    /// Keeps a commit through member statement `statement` of `length` bytes at `offset`, written by `fill`.
    fn keep(&mut self, statement: u32, offset: u32, length: usize, after: f64, fill: impl FnOnce(&mut [u8])) {
        let target = self.targets.get(statement as usize).copied().unwrap_or(u32::MAX);
        let start = self.bytes.len();
        self.bytes.resize(start + length, 0);
        fill(&mut self.bytes[start..]);
        let made = self.entries.len() as u32;
        self.entries.push(MemberCommit { target, statement, call: self.call, made, offset, start: start as u32, length: length as u32, after });
    }

    /// `carrier <- value after delay` through member statement `statement`.
    pub fn commit<T: Carried>(&mut self, statement: u32, value: T, after: f64) {
        self.keep(statement, 0, T::WIDTH, after, |out| value.encode(out));
    }

    /// `st.n <- value`: the value's bytes at `offset` inside the range member statement `statement` declares.
    pub fn commit_range<T: Carried>(&mut self, statement: u32, offset: u32, value: T, after: f64) {
        self.keep(statement, offset, T::WIDTH, after, |out| value.encode(out));
    }

    /// A record through member statement `statement`: the whole layout of its stream's `RECORD` pin.
    pub fn record(&mut self, statement: u32, bytes: &[u8]) {
        self.keep(statement, 0, bytes.len(), 0.0, |out| out.copy_from_slice(bytes));
    }

    /// `finish(value)` (§19 Resolution): the analysis ends when `value` is true.
    pub fn finish(&mut self, value: bool) {
        if value {
            self.finished = true;
        }
    }

    /// Whether a reaction of this pass asked to end the analysis.
    pub fn finished(&self) -> bool {
        self.finished
    }

    /// Applies every commit of the pass in C2 order (member statement, call, the order made): a commit to a register
    /// slot moves the slot's bytes in `next` (keeping the old ones in its previous slot when they move) and sets its
    /// mask bit; a commit through a statement of the unit goes to `unit` as `(statement, offset, bytes)`. A commit with
    /// a delay, or through a statement with no target, is a fault: neither is ever fused.
    pub fn apply(&mut self, next: &mut [u8], slots: &[RegisterSlot], unit: &mut dyn FnMut(u32, u32, &[u8])) -> Result<(), Fault> {
        if !self.entries.is_sorted_by_key(|e| (e.statement, e.call, e.made)) {
            self.entries.sort_unstable_by_key(|e| (e.statement, e.call, e.made));
        }
        for entry in &self.entries {
            let bytes = &self.bytes[entry.start as usize..(entry.start + entry.length) as usize];
            if entry.after != 0.0 {
                return Err(Fault::new(status::FAULT, format!("a fused commit through statement {} is delayed {} s; a delayed commit is never fused", entry.statement, entry.after)));
            }
            if entry.target & Self::UNIT != 0 {
                unit(entry.target & !Self::UNIT, entry.offset, bytes);
                continue;
            }
            let slot = slots.get(entry.target as usize).ok_or_else(|| Fault::new(status::FAULT, format!("a fused commit through statement {} has no slot", entry.statement)))?;
            Self::land(next, slot, entry.offset, bytes);
        }
        Ok(())
    }

    /// Lands `bytes` at `offset` of `slot` in `next`: the previous slot keeps the old bytes when they move, and the
    /// mask bit is set whatever they are.
    fn land(next: &mut [u8], slot: &RegisterSlot, offset: u32, bytes: &[u8]) {
        let at = (slot.offset + offset) as usize;
        if next[at..at + bytes.len()] != *bytes {
            if slot.previous != RegisterSlot::NO_PREVIOUS {
                let (from, length) = (slot.offset as usize, slot.length as usize);
                next.copy_within(from..from + length, slot.previous as usize);
            }
            next[at..at + bytes.len()].copy_from_slice(bytes);
        }
        next[slot.mask_byte as usize] |= 1 << slot.mask_bit;
    }
}

#[cfg(test)]
mod tests {
    use super::{MemberCommits, RegisterSlot};
    use crate::runtime::integer::UnsignedInteger;

    /// The registers of the tests: `a` (one byte, with a previous slot at 2) and `b` (one byte, none), the mask at 3.
    const SLOTS: [RegisterSlot; 2] = [
        RegisterSlot { offset: 0, length: 1, previous: 2, mask_byte: 3, mask_bit: 0 },
        RegisterSlot { offset: 1, length: 1, previous: RegisterSlot::NO_PREVIOUS, mask_byte: 3, mask_bit: 1 },
    ];

    /// Member statement 0 commits `a`, statement 1 commits `b`, statement 2 is a record of the unit's statement 5.
    static TARGETS: [u32; 3] = [0, 1, MemberCommits::UNIT | 5];

    #[test]
    fn a_fused_pass_reads_the_snapshot_then_applies_every_commit() {
        // two flops swap `a` and `b`: each reads the snapshot, so the swap is exact only when both commits land after
        // both reactions ran (two-phase, design.md §8.3)
        let registers = [1u8, 2, 1, 0];
        let mut commits = MemberCommits::new();
        for (from, to) in [(1usize, 0u32), (0, 1)] {
            commits.begin(&TARGETS);
            let read = registers[from];
            commits.commit(to, UnsignedInteger::<8>::new(u64::from(read)), 0.0);
        }
        let mut next = registers;
        let mut unit = Vec::new();
        commits.apply(&mut next, &SLOTS, &mut |statement, offset, bytes| unit.push((statement, offset, bytes.to_vec()))).expect("applies");
        assert_eq!(next, [2, 1, 1, 0b11], "swapped; `a`'s previous slot keeps 1; both mask bits set");
        assert!(unit.is_empty());
        // a commit of the bytes a slot holds sets its mask bit and keeps its previous slot
        let mut commits = MemberCommits::new();
        commits.begin(&TARGETS);
        commits.commit(0, UnsignedInteger::<8>::new(2), 0.0);
        commits.record(2, &[9, 9]);
        let mut again = [2u8, 1, 7, 0];
        commits.apply(&mut again, &SLOTS, &mut |statement, offset, bytes| unit.push((statement, offset, bytes.to_vec()))).expect("applies");
        assert_eq!(again, [2, 1, 7, 0b01], "no move: the previous slot keeps 7");
        assert_eq!(unit, [(5, 0, vec![9, 9])], "a record goes to its statement of the unit");
    }

    #[test]
    fn two_statements_on_one_slot_apply_in_the_engines_order() {
        // C2: (statement, call, order made). Call 1 commits `a` <- 5 through its statement 2, call 2 commits `a` <- 6
        // through its statement 0: statement 0 applies first, whatever the call order
        static FIRST: [u32; 3] = [0, 0, 0];
        let mut commits = MemberCommits::new();
        commits.begin(&FIRST);
        commits.commit(2, UnsignedInteger::<8>::new(5), 0.0);
        commits.begin(&FIRST);
        commits.commit(0, UnsignedInteger::<8>::new(6), 0.0);
        // and within one call, the order made: statement 1 twice, 7 then 8
        commits.commit(1, UnsignedInteger::<8>::new(7), 0.0);
        commits.commit(1, UnsignedInteger::<8>::new(8), 0.0);
        let mut next = [1u8, 0, 0, 0];
        commits.apply(&mut next, &SLOTS, &mut |_, _, _| {}).expect("applies");
        assert_eq!(next[0], 5, "6 (statement 0), 7 and 8 (statement 1, in order), then 5 (statement 2)");
        assert_eq!(next[2], 8, "the previous slot holds the bytes before the last move");
        assert_eq!(next[3], 0b01);
    }

    #[test]
    fn a_delayed_commit_is_a_fault() {
        let mut commits = MemberCommits::new();
        commits.begin(&TARGETS);
        commits.commit(0, UnsignedInteger::<8>::new(1), 1e-9);
        let mut next = [0u8; 4];
        let fault = commits.apply(&mut next, &SLOTS, &mut |_, _, _| {}).expect_err("a delay is never fused");
        assert!(fault.message.contains("delayed"), "{}", fault.message);
    }
}
