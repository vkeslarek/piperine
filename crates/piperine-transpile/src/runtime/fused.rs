//! The run-time of a fused unit (design.md §8.3, §8.4): the flat state its kernels read
//! (`FlatState`: loaded from the frame, its `changed` and trigger bytes, stored back) and the commits of its member
//! reactions (`MemberCommits`).
//!
//! **A slot's change.** A slot of `registers` or `derived` changed in this microstep when its pin did and the slot's
//! bytes differ from the same bytes of the pin's `PREVIOUS`. The pin's initial write (`CHANGED` with `PREVIOUS` equal to
//! `VALUE`, which no later write gives: a later write is a change only when the bytes move) marks every slot that has an
//! initial value, as the engine marks every member net at the start (`BlockPlace`, `ChangePlace`).
//!
//! **Two phases.** A pass runs every triggered member reaction on one snapshot, and only then applies what they
//! committed: each reaction's commits are kept, with the member statement they go through and the ordinal of the
//! call, and applied to `next`, the copy of `registers` the pass commits, in the engine's own C2 order (member
//! reaction, then statement index, then the order they were made). A commit that moves a slot's bytes keeps the old bytes in
//! the slot's previous slot when it has one, as the store does for a net (`PREVIOUS`, ABI §7.1); every commit sets the
//! slot's bit of the commit mask. A commit to a boundary output and a record are handed on as they
//! are, each through the statement of the unit that stands for its member statement alone: the queue transports per
//! statement (part IV §12.1.4), so two statements of the source never share one of the unit.
//!
//! **Tracked mode** (design.md §9). A unit in `FusionMode::Tracked` runs a definition only when a value it reads moved
//! since the definitions last ran (`ChangeMemo`): the memo keeps every value the definitions read and write as they
//! were when they last ran, a definition whose reads all hold the memo's bytes writes the memo's value again, and the
//! others run. Definitions are functions of the bytes they read, so the result is the full order's, whatever the
//! calls between (a rejected step, a host write): the memo is keyed by bytes, not by calls.

use piperine_abi::device::{Fault, ReactionOutcome};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::status;
use piperine_abi::shape::index::{CommitSiteIndex, ReadPosition, WritePosition};

use super::commits::SharedCommits;
use super::pin::Carried;
use super::tables::{LibraryTables, RowTable, TableSection};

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

    /// The integer held in the eight bytes at `at`, little-endian (`I64`, ABI §4.2).
    pub fn integer(work: &[u8], at: usize) -> i64 {
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&work[at..at + 8]);
        i64::from_le_bytes(bytes)
    }

    /// Copies read `i` of a function's frame to `work` at `places[i]`, for every read.
    pub fn load_function(work: &mut [u8], cx: &FunctionFrameLens<'_>, places: &[u32]) -> Result<(), Fault> {
        for (i, at) in places.iter().enumerate() {
            cx.with_bytes(ReadPosition::at(i as u32), |bytes| work[*at as usize..*at as usize + bytes.len()].copy_from_slice(bytes))?;
        }
        Ok(())
    }

    /// Copies read `i` of a reaction's frame to `work` at `places[i]`, for every read.
    pub fn load_reaction(work: &mut [u8], cx: &ReactionFrameLens<'_>, places: &[u32]) -> Result<(), Fault> {
        for (i, at) in places.iter().enumerate() {
            cx.with_bytes(ReadPosition::at(i as u32), |bytes| work[*at as usize..*at as usize + bytes.len()].copy_from_slice(bytes))?;
        }
        Ok(())
    }

    /// Fills write `j` of a function's frame with the bytes of `work` at `places[j]`, for every write.
    pub fn store_function(work: &[u8], cx: &mut FunctionFrameLens<'_>, places: &[u32]) -> Result<(), Fault> {
        for (j, at) in places.iter().enumerate() {
            cx.with_write_bytes(WritePosition::at(j as u32), |out| out.copy_from_slice(&work[*at as usize..*at as usize + out.len()]))?;
        }
        Ok(())
    }

    /// Marks each block whose pin made its initial write in this microstep: `CHANGED` set and `PREVIOUS` equal to
    /// `VALUE`.
    pub fn blocks(work: &mut [u8], blocks: &[BlockPlace]) {
        for block in blocks {
            let (value, previous, length) = (block.value as usize, block.previous as usize, block.length as usize);
            let initial = work[block.flags as usize] != 0 && work[value..value + length] == work[previous..previous + length];
            work[block.flags as usize + 1] = u8::from(initial);
        }
    }

    /// The `changed` byte of each slot of `changes`: every slot with an initial value at its block's initial write, else
    /// whether its block changed and its bytes moved from the block's `PREVIOUS`.
    pub fn changes(work: &mut [u8], changes: &[ChangePlace]) {
        for change in changes {
            let flags = change.flags as usize;
            let (value, previous, length) = (change.value as usize, change.previous as usize, change.length as usize);
            let changed = if work[flags + 1] != 0 { change.initial } else { work[flags] != 0 && work[value..value + length] != work[previous..previous + length] };
            work[change.changed as usize] = u8::from(changed);
        }
    }

    /// The `u32` held in the four bytes at `at`, little-endian.
    pub fn count(work: &[u8], at: usize) -> u32 {
        u32::from_le_bytes([work[at], work[at + 1], work[at + 2], work[at + 3]])
    }

    /// Moves the flat state to the next microstep of a closed domain, before its definitions run again: `registers`
    /// takes `next` when the last group committed it (a change when its bytes move), each boundary input is unchanged
    /// (a stable input changes only at an instant's first microstep), each output keeps its value before the pass and
    /// takes the last group's commit to it, and `derived` keeps its value before the pass.
    pub fn advance(work: &mut [u8], places: &LaterPlaces, groups: &PassGroups) {
        let registers = &places.registers;
        let (value, length, next) = (registers.value as usize, registers.length as usize, places.next as usize);
        let mask = places.next as usize + places.mask.0 as usize;
        let committed = work[mask..mask + places.mask.1 as usize].iter().any(|byte| *byte != 0);
        let changed = committed && work[next..next + length] != work[value..value + length];
        if changed {
            work.copy_within(value..value + length, registers.previous as usize);
            work.copy_within(next..next + length, value);
        }
        work[registers.flags as usize] = u8::from(changed);
        for at in &places.inputs {
            work[*at as usize] = 0;
        }
        for output in &places.outputs {
            work.copy_within(output.value as usize..(output.value + output.length) as usize, output.before as usize);
        }
        for (statement, offset, bytes) in groups.last_group() {
            if let Some(output) = places.outputs.iter().find(|output| output.is_committed_by(statement)) {
                let at = (output.value + offset) as usize;
                work[at..at + bytes.len()].copy_from_slice(bytes);
            }
        }
        let derived = &places.derived;
        work.copy_within(derived.value as usize..(derived.value + derived.length) as usize, places.derived_before as usize);
    }

    /// After the definitions ran again: `derived` and each output changed when its bytes moved, its `PREVIOUS` then
    /// the value before the pass.
    pub fn settle(work: &mut [u8], places: &LaterPlaces) {
        let derived = &places.derived;
        let changed = Self::moved(work, derived.value, places.derived_before, derived.length, derived.previous);
        work[derived.flags as usize] = u8::from(changed);
        for output in &places.outputs {
            let changed = Self::moved(work, output.value, output.before, output.length, output.previous);
            work[output.changed as usize] = u8::from(changed);
        }
    }

    /// Whether the `length` bytes at `value` moved from those at `before`; when they did, `previous` takes `before`.
    fn moved(work: &mut [u8], value: u32, before: u32, length: u32, previous: u32) -> bool {
        let (value, before, length) = (value as usize, before as usize, length as usize);
        let moved = work[value..value + length] != work[before..before + length];
        if moved {
            work.copy_within(before..before + length, previous as usize);
        }
        moved
    }

    /// The trigger byte of each member reaction of `triggers`: whether one of its events fired, `fired` holding the
    /// fired bytes of every trigger, each trigger's a run of it. Whether any did.
    pub fn triggers(work: &mut [u8], triggers: &[TriggerPlace], fired: &[u32]) -> bool {
        let mut any = false;
        for trigger in triggers {
            let fired = fired[trigger.first as usize..(trigger.first + trigger.count) as usize].iter().any(|at| work[*at as usize] != 0);
            work[trigger.trigger as usize] = u8::from(fired);
            any |= fired;
        }
        any
    }
}

/// How a later pass of a closed domain ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaterPass {
    /// It ran and its group is kept.
    Kept,
    /// No member reaction was triggered: the domain converged, and the pass made no group.
    Converged,
    /// It faulted, panicked or finished: its group is dropped, and it runs again at its own microstep.
    Dropped,
}

/// A boundary output of a closed domain, as a later pass moves it: its edge, the copy of its value before the pass,
/// and the statements of the unit's reaction that commit it, one per member statement that does (none when a definition
/// drives it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutputPlace {
    /// The first byte of its value.
    pub value: u32,
    /// The first byte of its `PREVIOUS`.
    pub previous: u32,
    /// Its `CHANGED` byte.
    pub changed: u32,
    /// The first byte of its value before the pass.
    pub before: u32,
    /// Its length.
    pub length: u32,
    /// The first statement that commits it.
    pub first_statement: u32,
    /// How many statements commit it, one after the other.
    pub statement_count: u32,
}

impl OutputPlace {
    /// Whether `statement` of the unit's reaction commits it.
    fn is_committed_by(&self, statement: u32) -> bool {
        (self.first_statement..self.first_statement + self.statement_count).contains(&statement)
    }
}

/// What a later pass of a closed domain moves before it runs: what the engine holds at the next microstep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaterPlaces {
    /// `registers`.
    pub registers: BlockPlace,
    /// The first byte of `next`.
    pub next: u32,
    /// The commit mask in `registers` (and in `next`): its first byte and length.
    pub mask: (u32, u32),
    /// `derived`.
    pub derived: BlockPlace,
    /// The first byte of the copy of `derived` before the pass.
    pub derived_before: u32,
    /// The `CHANGED` byte of each boundary input.
    pub inputs: Vec<u32>,
    /// Each boundary output.
    pub outputs: Vec<OutputPlace>,
}

/// A state pin as loaded into the flat state: its `VALUE`, its `PREVIOUS`, and two flag bytes, its `CHANGED` byte and
/// whether this is its initial write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockPlace {
    /// The first byte of its value.
    pub value: u32,
    /// The first byte of its `PREVIOUS`.
    pub previous: u32,
    /// Its length.
    pub length: u32,
    /// Its `CHANGED` byte; the byte after it holds whether this is its initial write.
    pub flags: u32,
}

/// The `changed` byte of a slot of a state pin, and what it is computed from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChangePlace {
    /// The byte it sets.
    pub changed: u32,
    /// The slot's first byte.
    pub value: u32,
    /// The same byte of the block's `PREVIOUS`.
    pub previous: u32,
    /// The slot's length.
    pub length: u32,
    /// The flags of its block (`BlockPlace::flags`).
    pub flags: u32,
    /// Whether the slot has an initial value: a change at the block's initial write.
    pub initial: bool,
}

/// The trigger byte of a member reaction and where the fired bytes of the events it listens to are: a run of the
/// fired bytes of every trigger of its unit, held once, one after the other (`UnitPlaces::fired`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TriggerPlace {
    /// The byte it sets.
    pub trigger: u32,
    /// The first of its fired bytes.
    pub first: u32,
    /// How many fired bytes it has: one per event of its `on`.
    pub count: u32,
}

/// What a unit keeps between two calls: its flat state, the commits of a pass and the groups of a call, kept only to
/// spare an allocation (each call loads the state from its frame), and the memo of a tracked unit, whose bytes are a
/// value's key, never a value taken for the frame's.
#[derive(Debug)]
pub struct FusedScratch {
    /// The flat state.
    pub work: Vec<u8>,
    /// The commits of the running pass.
    pub commits: MemberCommits,
    /// The groups of the running call.
    pub groups: PassGroups,
    /// What the definitions last read and wrote (a tracked unit only).
    pub memo: ChangeMemo,
}

impl FusedScratch {
    /// A flat state of `size` bytes.
    pub fn new(size: usize) -> FusedScratch {
        FusedScratch { work: vec![0u8; size], commits: MemberCommits::new(), groups: PassGroups::default(), memo: ChangeMemo::default() }
    }
}

/// A range of the flat state a tracked unit compares: a value a definition reads or writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackedRange {
    /// Its first byte.
    pub at: u32,
    /// Its length.
    pub length: u32,
}

impl TrackedRange {
    /// Its bytes in `bytes`.
    fn of(self, bytes: &[u8]) -> &[u8] {
        &bytes[self.at as usize..(self.at + self.length) as usize]
    }
}

/// The change flags of a tracked unit (design.md §9): one byte per `TrackedRange`, set when the range's bytes differ
/// from the memo, the bytes the definitions last read and wrote. A definition runs when a range it reads is flagged;
/// one that does not run writes the memo's value, which it computed from the same bytes.
///
/// A guard is a definition's row of ranges: its write first, then each range it reads.
#[derive(Debug, Default)]
pub struct ChangeMemo {
    /// The flat state as the definitions last left it; empty before they first ran.
    bytes: Vec<u8>,
    /// One flag per range.
    flags: Vec<u8>,
    /// Whether the memo holds nothing yet: every definition runs, those that read nothing included.
    fresh: bool,
    /// How many definitions ran: a diagnostic counter.
    evaluated: u64,
}

impl ChangeMemo {
    /// Before the definitions: each range a definition writes (`written`) takes the memo's value, and each range is
    /// flagged when it differs from the memo. Before the definitions first ran every range is flagged.
    pub fn begin(&mut self, work: &mut [u8], ranges: &[TrackedRange], written: &[u32]) {
        self.flags.clear();
        self.fresh = self.bytes.len() != work.len();
        if self.fresh {
            self.flags.resize(ranges.len(), 1);
            return;
        }
        for k in written {
            let range = ranges[*k as usize];
            let (from, to) = (range.at as usize, (range.at + range.length) as usize);
            work[from..to].copy_from_slice(&self.bytes[from..to]);
        }
        self.flags.extend(ranges.iter().map(|range| u8::from(range.of(work) != range.of(&self.bytes))));
    }

    /// Runs `definition` when a range of `guard` it reads is flagged, or when the memo holds nothing yet (a definition
    /// that reads nothing runs then, once), then flags its write when its bytes moved.
    pub fn run(&mut self, work: &mut [u8], ranges: &[TrackedRange], guard: &[u32], definition: impl FnOnce(&mut [u8]) -> Result<(), Fault>) -> Result<(), Fault> {
        let Some((write, reads)) = guard.split_first() else { return Ok(()) };
        if !self.fresh && !reads.iter().any(|k| self.flags[*k as usize] != 0) {
            return Ok(());
        }
        definition(work)?;
        self.evaluated += 1;
        let range = ranges[*write as usize];
        let moved = self.fresh || range.of(work) != range.of(&self.bytes);
        self.flags[*write as usize] |= u8::from(moved);
        Ok(())
    }

    /// After the definitions: the memo takes every range as they leave it.
    pub fn end(&mut self, work: &[u8], ranges: &[TrackedRange]) {
        if self.bytes.len() != work.len() {
            self.bytes = vec![0u8; work.len()];
        }
        for range in ranges {
            let (from, to) = (range.at as usize, (range.at + range.length) as usize);
            self.bytes[from..to].copy_from_slice(&work[from..to]);
        }
    }

    /// How many definitions ran, over every call: a diagnostic counter.
    pub fn evaluated(&self) -> u64 {
        self.evaluated
    }
}

/// Where a group starts among the groups of a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupMark {
    /// Its first commit.
    entry: usize,
    /// Its first byte.
    byte: usize,
}

/// One commit of a group: through statement `statement` of the unit's reaction, `length` bytes at `offset` of its
/// target, held at `start` of the groups' bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GroupCommit {
    statement: u32,
    offset: u32,
    start: u32,
    length: u32,
}

/// The groups of one call of a unit's reaction, one per pass, each opened by a commit through statement 0
/// (`registers`): the whole block when the pass committed a register, zero bytes when it committed none (design.md
/// §8.4, the group marker). The pass's commits through the unit's other statements follow, in the order the pass
/// applied them. The groups are handed to the frame only at the end of the call, so a pass can be discarded whole.
#[derive(Debug, Default)]
pub struct PassGroups {
    entries: Vec<GroupCommit>,
    bytes: Vec<u8>,
}

impl PassGroups {
    /// The statement of the unit's reaction that commits `registers`.
    pub const REGISTERS: u32 = 0;

    /// Forgets every group.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes.clear();
    }

    /// Keeps a commit of `bytes` at `offset` through `statement`.
    pub fn push(&mut self, statement: u32, offset: u32, bytes: &[u8]) {
        let start = self.bytes.len() as u32;
        self.bytes.extend_from_slice(bytes);
        self.entries.push(GroupCommit { statement, offset, start, length: bytes.len() as u32 });
    }

    /// Opens a group: its `registers` commit, whose bytes `close` gives. Returns where the group starts.
    pub fn open(&mut self) -> GroupMark {
        let mark = self.mark();
        self.entries.push(GroupCommit { statement: Self::REGISTERS, offset: 0, start: mark.byte as u32, length: 0 });
        mark
    }

    /// Gives the group opened at `mark` its `registers` commit: `registers` when a bit of its commit mask is set,
    /// none (the zero-length marker) when none is.
    pub fn close(&mut self, mark: GroupMark, registers: &[u8], mask: (u32, u32)) {
        let (from, length) = (mask.0 as usize, mask.1 as usize);
        if registers[from..from + length].iter().any(|byte| *byte != 0) {
            let start = self.bytes.len() as u32;
            self.bytes.extend_from_slice(registers);
            self.entries[mark.entry].start = start;
            self.entries[mark.entry].length = registers.len() as u32;
        }
    }

    /// Drops the group opened at `mark` and every commit after it: a pass discarded whole.
    pub fn discard(&mut self, mark: GroupMark) {
        self.entries.truncate(mark.entry);
        self.bytes.truncate(mark.byte);
    }

    /// The commits of the last group but its `registers` commit, as `(statement, offset, bytes)`.
    pub fn last_group(&self) -> impl Iterator<Item = (u32, u32, &[u8])> {
        let start = self.entries.iter().rposition(|entry| entry.statement == Self::REGISTERS).map_or(self.entries.len(), |k| k + 1);
        self.entries[start..].iter().map(|entry| (entry.statement, entry.offset, &self.bytes[entry.start as usize..(entry.start + entry.length) as usize]))
    }

    /// Where the next group would start.
    pub fn mark(&self) -> GroupMark {
        GroupMark { entry: self.entries.len(), byte: self.bytes.len() }
    }

    /// Hands every commit to the frame, group by group, in the order kept.
    pub fn flush(&self, cx: &ReactionFrameLens<'_>) -> Result<(), Fault> {
        for entry in &self.entries {
            let bytes = &self.bytes[entry.start as usize..(entry.start + entry.length) as usize];
            cx.commit_site(CommitSiteIndex::at(entry.statement)).commit_bytes_at(entry.offset, bytes, 0.0)?;
        }
        Ok(())
    }
}

/// The unit's private pin `replay`, the last read of `evaluate`: the definitions a replay runs alone. Its first four
/// bytes (`asked`) are 0 in every call of a run. When a call of `evaluate` fails, the engine replays the evaluation on a
/// copy of its store in the order the functions run unfused, and runs each definition through a call whose `asked` is
/// nonzero: bit `p % 8` of byte `4 + p / 8` then marks each definition, by its position `p` in the static order, that
/// the call runs. Every other definition's slot is written as zero, so the call is pure in what it reads (ABI §8.4).
#[derive(Debug)]
pub struct DefinitionReplay;

impl DefinitionReplay {
    /// Whether read `read` of the frame (the pin `replay`) asks for a replay: its first four bytes are not zero.
    pub fn asked(cx: &FunctionFrameLens<'_>, read: u32) -> Result<bool, Fault> {
        cx.with_bytes(ReadPosition::at(read), |bytes| bytes.get(..4).is_some_and(|asked| asked != [0u8; 4]))
    }

    /// The marks of read `read` of the frame (the pin `replay`): its bytes after `asked`.
    pub fn marks(cx: &FunctionFrameLens<'_>, read: u32) -> Result<Vec<u8>, Fault> {
        cx.with_bytes(ReadPosition::at(read), |bytes| bytes.get(4..).unwrap_or(&[]).to_vec())
    }

    /// Whether `marks` marks the definition at position `position` of the static order.
    pub fn marked(marks: &[u8], position: u32) -> bool {
        marks.get(position as usize / 8).is_some_and(|byte| byte & (1 << (position % 8)) != 0)
    }
}

/// Runs a member's kernel so that a fault or a panic in it names the member: its ordinal is committed through the
/// unit's `fault` statement (1), and the fault is returned (the panic resumed) unchanged, as the member's own call
/// would have ended (design.md §8.5).
#[derive(Debug)]
pub struct FusedGuard;

impl FusedGuard {
    /// The statement of the unit's reaction that commits the ordinal of the member that faulted.
    pub const FAULT: u32 = 1;

    /// Runs `kernel`, the code of member `ordinal`. With no frame (a later pass of a closed domain, which is discarded
    /// whole when it faults) nothing is committed. Always inlined into the unit's loop over its member rows, so a
    /// member costs no call of its own whatever the size of the loop's function (left to itself, the inliner kept it
    /// out of line once the rows came from the table file).
    #[inline(always)]
    pub fn run(cx: Option<&ReactionFrameLens<'_>>, ordinal: u32, kernel: impl FnOnce() -> Result<(), Fault>) -> Result<(), Fault> {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(kernel)) {
            Ok(Ok(())) => Ok(()),
            Ok(Err(fault)) => {
                if let Some(cx) = cx {
                    Self::name(cx, ordinal)?;
                }
                Err(fault)
            }
            Err(panic) => {
                if let Some(cx) = cx {
                    let _named = Self::name(cx, ordinal);
                }
                std::panic::resume_unwind(panic)
            }
        }
    }

    /// Runs `definitions`, the definitions of the unit's function `evaluate`, which keep in the cell they are given the
    /// position in the static order of the definition that runs. A fault or a panic in one names that definition, and
    /// so its member: one more than its position is written into write `write` of the frame (the unit's
    /// `evaluate_fault`; 0, which the pin starts at, names none), and the fault is returned (the panic resumed)
    /// unchanged, as the member's own call would have ended.
    pub fn defining(cx: &mut FunctionFrameLens<'_>, write: u32, definitions: impl FnOnce(&mut u32) -> Result<(), Fault>) -> Result<(), Fault> {
        let mut definition = 0u32;
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| definitions(&mut definition))) {
            Ok(Ok(())) => Ok(()),
            Ok(Err(fault)) => {
                cx.write(WritePosition::at(write), &(definition + 1))?;
                Err(fault)
            }
            Err(panic) => {
                let _named = cx.write(WritePosition::at(write), &(definition + 1));
                std::panic::resume_unwind(panic)
            }
        }
    }

    /// Runs `pass`, a later pass of a closed domain: a fault, a panic or a finish in it is `LaterPass::Dropped`.
    pub fn later(pass: impl FnOnce() -> Result<LaterPass, Fault>) -> LaterPass {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(pass)) {
            Ok(Ok(end)) => end,
            Ok(Err(_)) | Err(_) => LaterPass::Dropped,
        }
    }

    /// Commits `ordinal` through the `fault` statement.
    fn name(cx: &ReactionFrameLens<'_>, ordinal: u32) -> Result<(), Fault> {
        cx.commit_site(CommitSiteIndex::at(Self::FAULT)).commit_bytes_at(0, &ordinal.to_le_bytes(), 0.0)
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
    /// Whether it is a record, which the engine observes when the reaction makes it (in the order made), not when commits
    /// are applied (in C2 order).
    record: bool,
}

impl MemberCommit {
    /// The order the pass applies it in: the commits in C2 order (ABI §9.2: the member reaction, which is its call, a
    /// pass running the reactions of one member in source order; its statement; the order made), then the records in the
    /// order the member reactions made them, which is the order the event engine observes them in.
    fn order(&self) -> (bool, u32, u32, u32) {
        if self.record { (true, self.call, 0, self.made) } else { (false, self.call, self.statement, self.made) }
    }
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
    /// The first byte each statement of the running member reaction commits inside its target (the range of a commit
    /// to a field); none when every statement commits its target from the first byte.
    offsets: &'static [u32],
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
        self.begin_within(targets, &[]);
    }

    /// Starts the next member reaction, whose statement `k` goes to `targets[k]` from the byte `offsets[k]` on: the
    /// member's statement commits a field of its carrier, and the target holds the whole carrier.
    pub fn begin_within(&mut self, targets: &'static [u32], offsets: &'static [u32]) {
        self.targets = targets;
        self.offsets = offsets;
        self.call += 1;
    }

    /// Keeps a commit through member statement `statement` of `length` bytes at `offset`, written by `fill`.
    fn keep(&mut self, statement: u32, offset: u32, length: usize, after: f64, record: bool, fill: impl FnOnce(&mut [u8])) {
        let target = self.targets.get(statement as usize).copied().unwrap_or(u32::MAX);
        let offset = offset + self.offsets.get(statement as usize).copied().unwrap_or(0);
        let start = self.bytes.len();
        self.bytes.resize(start + length, 0);
        fill(&mut self.bytes[start..]);
        let made = self.entries.len() as u32;
        self.entries.push(MemberCommit { target, statement, call: self.call, made, offset, start: start as u32, length: length as u32, after, record });
    }

    /// `carrier <- value after delay` through member statement `statement`.
    pub fn commit<T: Carried>(&mut self, statement: u32, value: T, after: f64) {
        self.keep(statement, 0, T::WIDTH, after, false, |out| value.encode(out));
    }

    /// `st.n <- value`: the value's bytes at `offset` inside the range member statement `statement` declares.
    pub fn commit_range<T: Carried>(&mut self, statement: u32, offset: u32, value: T, after: f64) {
        self.keep(statement, offset, T::WIDTH, after, false, |out| value.encode(out));
    }

    /// A record through member statement `statement`: the whole layout of its stream's `RECORD` pin.
    pub fn record(&mut self, statement: u32, bytes: &[u8]) {
        self.keep(statement, 0, bytes.len(), 0.0, true, |out| out.copy_from_slice(bytes));
    }

    /// `finish(value)` (§19 Resolution): the analysis ends when `value` is true.
    pub fn finish(&mut self, value: bool) {
        if value {
            self.finished = true;
        }
    }

    /// Keeps every commit `made` holds, in the order it made them, as this member reaction's, and its `finish` when it asked for one:
    /// a kernel whose closures make commits makes them in a `SharedCommits` and hands them over when it ends. A commit that names an
    /// element or fires an event pin is never fused, and is a fault.
    pub fn absorb(&mut self, made: &SharedCommits) -> Result<(), Fault> {
        made.each_plain_commit(|statement, offset, bytes, after, record| {
            self.keep(statement, offset, bytes.len(), after, record, |out| out.copy_from_slice(bytes));
        })
        .map_err(|statement| Fault::new(status::FAULT, format!("a fused commit through statement {statement} names an element or fires an event pin; it is never fused")))?;
        if made.outcome() == ReactionOutcome::Finish {
            self.finish(true);
        }
        Ok(())
    }

    /// Whether a reaction of this pass asked to end the analysis.
    pub fn finished(&self) -> bool {
        self.finished
    }

    /// Applies every commit of the pass in C2 order (member reaction, statement, the order made), then hands over the records in
    /// the order they were made (`MemberCommit::order`): a commit to a register slot moves the slot's bytes in `next`
    /// and sets its mask bit (its previous slot is `settle_previous`'s); a commit through a statement of the unit goes
    /// to `unit` as `(statement, offset, bytes)`. A commit with a delay, or through a statement with no target, is a
    /// fault: neither is ever fused.
    pub fn apply(&mut self, next: &mut [u8], slots: &[RegisterSlot], unit: &mut dyn FnMut(u32, u32, &[u8])) -> Result<(), Fault> {
        if !self.entries.is_sorted_by_key(MemberCommit::order) {
            self.entries.sort_unstable_by_key(MemberCommit::order);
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

    /// Gives the previous slot of each of `slots` what `PREVIOUS` is after the pass, `before` being `registers` as the
    /// pass read them and `next` what its commits left: the commits a microstep lands on one net settle to one write
    /// (part III §12.1.1), so a slot that settled to other bytes keeps the bytes it had before the pass, whatever
    /// its commits wrote in between, and a slot that settled to the bytes it had keeps its previous bytes.
    pub fn settle_previous(before: &[u8], next: &mut [u8], slots: &[RegisterSlot]) {
        for slot in slots.iter().filter(|slot| slot.previous != RegisterSlot::NO_PREVIOUS) {
            let (value, previous) = (slot.offset as usize, slot.previous as usize);
            let length = slot.length as usize;
            let kept = if next[value..value + length] != before[value..value + length] { value } else { previous };
            next[previous..previous + length].copy_from_slice(&before[kept..kept + length]);
        }
    }

    /// Lands `bytes` at `offset` of `slot` in `next` and sets the slot's mask bit, whatever the bytes are. The previous
    /// slot is left as it is: the pass settles it once, after every commit (`settle_previous`).
    fn land(next: &mut [u8], slot: &RegisterSlot, offset: u32, bytes: &[u8]) {
        let at = (slot.offset + offset) as usize;
        next[at..at + bytes.len()].copy_from_slice(bytes);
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
    fn records_come_in_the_order_they_were_made_not_the_order_of_their_statements() {
        // the second call's record is made at member statement 0, the first call's at statement 1: the engine observes them
        // in call order, so the unit hands them over in call order
        static RECORDS: [u32; 2] = [MemberCommits::UNIT | 5, MemberCommits::UNIT | 6];
        let mut commits = MemberCommits::new();
        commits.begin(&RECORDS);
        commits.record(1, &[1]);
        commits.begin(&RECORDS);
        commits.record(0, &[2]);
        let mut unit = Vec::new();
        commits.apply(&mut [0u8; 4], &SLOTS, &mut |statement, _, bytes| unit.push((statement, bytes.to_vec()))).expect("applies");
        assert_eq!(unit, [(6, vec![1]), (5, vec![2])]);
    }

    #[test]
    fn commits_a_kernels_closure_made_are_kept_for_the_member_in_order() {
        // a kernel whose closure makes a record makes its commits in a `SharedCommits` and hands them over when it ends: the record
        // between two commits is kept with them, and a `finish` it asked for is the member's
        static RECORDS: [u32; 3] = [MemberCommits::UNIT | 1, MemberCommits::UNIT | 2, MemberCommits::UNIT | 3];
        let made = super::SharedCommits::new();
        made.commit(0, true, 0.0);
        made.clone().record(1, &[9]);
        made.commit(2, false, 0.0);
        made.finish(true);
        let mut commits = MemberCommits::new();
        commits.begin(&RECORDS);
        commits.absorb(&made).expect("plain commits are kept");
        assert!(commits.finished());
        let mut unit = Vec::new();
        commits.apply(&mut [0u8; 4], &SLOTS, &mut |statement, _, bytes| unit.push((statement, bytes.to_vec()))).expect("applies");
        assert_eq!(unit, [(1, vec![1]), (3, vec![0]), (2, vec![9])], "the commits, then the record, each in the order made");
    }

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
    fn the_later_reaction_wins_a_slot_the_earlier_one_commits_through_a_later_statement() {
        // part IV §12.1.2: `on e { b <- 1; a <- 1; } on e { a <- 2; }` leaves `a` at 2
        static FIRST: [u32; 2] = [1, 0];
        static SECOND: [u32; 1] = [0];
        let mut commits = MemberCommits::new();
        commits.begin(&FIRST);
        commits.commit(0, UnsignedInteger::<8>::new(1), 0.0);
        commits.commit(1, UnsignedInteger::<8>::new(1), 0.0);
        commits.begin(&SECOND);
        commits.commit(0, UnsignedInteger::<8>::new(2), 0.0);
        let mut next = [0u8; 4];
        commits.apply(&mut next, &SLOTS, &mut |_, _, _| {}).expect("applies");
        assert_eq!(next, [2, 1, 0, 0b11], "`a` holds the later reaction's 2, `b` the 1 of the first");
    }

    #[test]
    fn the_later_reaction_reaches_a_boundary_output_last() {
        // two reactions that commit one output of the unit, statement 5: the engine keeps the last one handed over
        static FIRST: [u32; 2] = [1, MemberCommits::UNIT | 5];
        static SECOND: [u32; 1] = [MemberCommits::UNIT | 5];
        let mut commits = MemberCommits::new();
        commits.begin(&FIRST);
        commits.commit(1, UnsignedInteger::<8>::new(1), 0.0);
        commits.begin(&SECOND);
        commits.commit(0, UnsignedInteger::<8>::new(2), 0.0);
        let mut unit = Vec::new();
        commits.apply(&mut [0u8; 4], &SLOTS, &mut |statement, _, bytes| unit.push((statement, bytes.to_vec()))).expect("applies");
        assert_eq!(unit, [(5, vec![1]), (5, vec![2])]);
    }

    #[test]
    fn two_statements_on_one_slot_apply_in_the_engines_order() {
        // C2 (part IV §12.1.2, ABI §9.2): (reaction, statement, order made). Reaction 1 commits `a` <- 5 through its
        // statement 2, reaction 2 commits `a` <- 6 through its statement 0: the later reaction in source applies last,
        // whatever the statement index
        static FIRST: [u32; 3] = [0, 0, 0];
        let mut commits = MemberCommits::new();
        commits.begin(&FIRST);
        commits.commit(2, UnsignedInteger::<8>::new(5), 0.0);
        commits.begin(&FIRST);
        commits.commit(0, UnsignedInteger::<8>::new(6), 0.0);
        // and within one reaction, the statement, then the order made: statement 2 before the two runs of statement 1,
        // 7 then 8
        commits.commit(2, UnsignedInteger::<8>::new(9), 0.0);
        commits.commit(1, UnsignedInteger::<8>::new(7), 0.0);
        commits.commit(1, UnsignedInteger::<8>::new(8), 0.0);
        let before = [1u8, 0, 0, 0];
        let mut next = before;
        commits.apply(&mut next, &SLOTS, &mut |_, _, _| {}).expect("applies");
        MemberCommits::settle_previous(&before, &mut next, &SLOTS);
        assert_eq!(next[0], 9, "5 (reaction 1), then of reaction 2: 6 (statement 0), 7 and 8 (statement 1, in order), 9 (statement 2)");
        assert_eq!(next[2], 1, "the previous slot holds the bytes before the pass (part III §12.1.1)");
        assert_eq!(next[3], 0b01);
    }

    #[test]
    fn a_commit_to_a_field_lands_at_the_field_of_its_slot() {
        // `u.b <- 9`: member statement 1 commits the second byte of a two-byte register, statement 0 the first
        static PAIR: [RegisterSlot; 1] = [RegisterSlot { offset: 0, length: 2, previous: RegisterSlot::NO_PREVIOUS, mask_byte: 2, mask_bit: 0 }];
        static FIELDS: [u32; 3] = [0, 0, MemberCommits::UNIT | 4];
        static FIELD_OFFSETS: [u32; 3] = [0, 1, 1];
        let mut commits = MemberCommits::new();
        commits.begin_within(&FIELDS, &FIELD_OFFSETS);
        commits.commit(1, UnsignedInteger::<8>::new(9), 0.0);
        commits.commit(2, UnsignedInteger::<8>::new(7), 0.0);
        let mut next = [1u8, 2, 0];
        let mut unit = Vec::new();
        commits.apply(&mut next, &PAIR, &mut |statement, offset, bytes| unit.push((statement, offset, bytes.to_vec()))).expect("applies");
        assert_eq!(next, [1, 9, 0b1], "the first field keeps its byte");
        assert_eq!(unit, [(4, 1, vec![7])], "a field of a boundary output goes to the unit's statement at the field's byte");
    }

    #[test]
    fn the_previous_slot_of_a_pass_is_the_value_before_the_pass() {
        // `a` holds 1 with 0 before it; one pass commits it 6 then 5: its `PREVIOUS` is 1, not the 6 in between
        let before = [1u8, 0, 0, 0];
        let mut commits = MemberCommits::new();
        commits.begin(&TARGETS);
        commits.commit(0, UnsignedInteger::<8>::new(6), 0.0);
        commits.commit(0, UnsignedInteger::<8>::new(5), 0.0);
        let mut next = before;
        commits.apply(&mut next, &SLOTS, &mut |_, _, _| {}).expect("applies");
        MemberCommits::settle_previous(&before, &mut next, &SLOTS);
        assert_eq!(next, [5, 0, 1, 0b01]);
        // the next pass commits it 9 then 5 again: it settles to the bytes it had, so its `PREVIOUS` stays 1
        let before = [5u8, 0, 1, 0];
        commits.clear();
        commits.begin(&TARGETS);
        commits.commit(0, UnsignedInteger::<8>::new(9), 0.0);
        commits.commit(0, UnsignedInteger::<8>::new(5), 0.0);
        let mut next = before;
        commits.apply(&mut next, &SLOTS, &mut |_, _, _| {}).expect("applies");
        MemberCommits::settle_previous(&before, &mut next, &SLOTS);
        assert_eq!(next, [5, 0, 1, 0b01], "the mask bit is set, the previous slot is not the 9 in between");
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

/// The places of a fused unit, read once from the table file: the sections of the kinds `TableSection::EVALUATE_READS`
/// to `TableSection::LATER_OUTPUTS` its owner holds, each a row per place, decoded into the values its `evaluate_`,
/// `heads_`, `events_`, `react_`, `pass_` and `later_` take. A unit holds every section, empty when it has no such place,
/// but the later places, which only a closed domain has.
#[derive(Debug)]
pub struct UnitPlaces {
    /// The place of each cell `evaluate` reads, but its last, the pin `replay`.
    pub evaluate_reads: Vec<u32>,
    /// The place of each cell `evaluate` writes.
    pub evaluate_writes: Vec<u32>,
    /// The place of each cell `events` reads.
    pub events_reads: Vec<u32>,
    /// The place of each cell `react` reads.
    pub react_reads: Vec<u32>,
    /// The blocks whose initial write `heads_` marks.
    pub blocks: Vec<BlockPlace>,
    /// The `changed` byte of each slot a member reads the `CHANGED` of.
    pub changes: Vec<ChangePlace>,
    /// The trigger byte of each member reaction.
    pub triggers: Vec<TriggerPlace>,
    /// The fired bytes the triggers read, each trigger's a run.
    pub fired: Vec<u32>,
    /// The register slots, in register order.
    pub slots: Vec<RegisterSlot>,
    /// The register slots a member reads the `PREVIOUS` of.
    pub previous_slots: Vec<RegisterSlot>,
    /// Every range a definition reads or writes (the tracked form).
    pub tracked_ranges: Vec<TrackedRange>,
    /// The ranges a definition writes.
    pub written_ranges: Vec<u32>,
    /// What a later pass moves; a closed domain's only.
    later: Option<LaterPlaces>,
}

impl UnitPlaces {
    /// The words of a block row: value, previous, length, flags.
    pub const BLOCK_WIDTH: u32 = 4;
    /// The words of a change row: changed, value, previous, length, flags, initial (0 or 1).
    pub const CHANGE_WIDTH: u32 = 6;
    /// The words of a trigger row: the trigger byte, its first fired byte in `TableSection::FIRED`, their count.
    pub const TRIGGER_WIDTH: u32 = 3;
    /// The words of a slot row: offset, length, previous, mask byte, mask bit.
    pub const SLOT_WIDTH: u32 = 5;
    /// The words of a tracked range: its first byte, its length.
    pub const RANGE_WIDTH: u32 = 2;
    /// The words of the later places: `registers` (4), `next`, the mask (2), `derived` (4), `derived_before`.
    pub const LATER_WIDTH: u32 = 12;
    /// The words of a later output: value, previous, changed, before, length, first statement, statement count.
    pub const OUTPUT_WIDTH: u32 = 7;

    /// The places of the unit `owner`, each section checked for its width.
    pub fn read(tables: &LibraryTables<'_>, owner: u32) -> Result<UnitPlaces, Fault> {
        let section = |kind: u32| TableSection::new(owner, kind);
        let fired = UnitPlaces::rows(tables, section(TableSection::FIRED), 1)?;
        let later_section = section(TableSection::LATER);
        let later = if tables.sections().contains(&later_section) { Some(UnitPlaces::later_places(tables, owner)?) } else { None };
        Ok(UnitPlaces {
            evaluate_reads: UnitPlaces::rows(tables, section(TableSection::EVALUATE_READS), 1)?.cells().to_vec(),
            evaluate_writes: UnitPlaces::rows(tables, section(TableSection::EVALUATE_WRITES), 1)?.cells().to_vec(),
            events_reads: UnitPlaces::rows(tables, section(TableSection::EVENTS_READS), 1)?.cells().to_vec(),
            react_reads: UnitPlaces::rows(tables, section(TableSection::REACT_READS), 1)?.cells().to_vec(),
            blocks: UnitPlaces::rows(tables, section(TableSection::BLOCKS), UnitPlaces::BLOCK_WIDTH)?.rows().map(UnitPlaces::block).collect(),
            changes: UnitPlaces::rows(tables, section(TableSection::CHANGES), UnitPlaces::CHANGE_WIDTH)?
                .rows()
                .map(|row| ChangePlace { changed: row[0], value: row[1], previous: row[2], length: row[3], flags: row[4], initial: row[5] != 0 })
                .collect(),
            triggers: UnitPlaces::triggers(&UnitPlaces::rows(tables, section(TableSection::TRIGGERS), UnitPlaces::TRIGGER_WIDTH)?, &fired)?,
            fired: fired.cells().to_vec(),
            slots: UnitPlaces::rows(tables, section(TableSection::SLOTS), UnitPlaces::SLOT_WIDTH)?.rows().map(UnitPlaces::slot).collect(),
            previous_slots: UnitPlaces::rows(tables, section(TableSection::PREVIOUS_SLOTS), UnitPlaces::SLOT_WIDTH)?.rows().map(UnitPlaces::slot).collect(),
            tracked_ranges: UnitPlaces::rows(tables, section(TableSection::TRACKED_RANGES), UnitPlaces::RANGE_WIDTH)?.rows().map(|row| TrackedRange { at: row[0], length: row[1] }).collect(),
            written_ranges: UnitPlaces::rows(tables, section(TableSection::WRITTEN_RANGES), 1)?.cells().to_vec(),
            later,
        })
    }

    /// What a later pass moves, or the fault of a unit whose domain is not closed.
    pub fn later(&self) -> Result<&LaterPlaces, Fault> {
        self.later.as_ref().ok_or_else(|| Fault::new(status::FAULT, "the table file holds no later places of this unit: its domain is not closed".to_string()))
    }

    /// The rows of `section`, a fault when they are not `width` words wide.
    fn rows(tables: &LibraryTables<'_>, section: TableSection, width: u32) -> Result<RowTable, Fault> {
        let rows = tables.rows(section)?;
        if rows.width() != width as usize && rows.count() > 0 {
            return Err(Fault::new(status::FAULT, format!("the {section} holds rows of {} words where a unit reads {width}", rows.width())));
        }
        Ok(rows)
    }

    /// A block row.
    fn block(row: &[u32]) -> BlockPlace {
        BlockPlace { value: row[0], previous: row[1], length: row[2], flags: row[3] }
    }

    /// A slot row.
    fn slot(row: &[u32]) -> RegisterSlot {
        RegisterSlot { offset: row[0], length: row[1], previous: row[2], mask_byte: row[3], mask_bit: row[4] as u8 }
    }

    /// The trigger rows, each run of `fired` it names checked to be in it.
    fn triggers(rows: &RowTable, fired: &RowTable) -> Result<Vec<TriggerPlace>, Fault> {
        let mut triggers = Vec::with_capacity(rows.count());
        for (index, row) in rows.rows().enumerate() {
            let (first, count) = (row[1] as usize, row[2] as usize);
            if first + count > fired.cells().len() {
                return Err(Fault::new(status::FAULT, format!("row {index} of the {} names fired bytes {first} to {} past the {} of {} rows", rows.section(), first + count, fired.section(), fired.count())));
            }
            triggers.push(TriggerPlace { trigger: row[0], first: row[1], count: row[2] });
        }
        Ok(triggers)
    }

    /// The later places of `owner`: the one row of `TableSection::LATER`, its inputs and its outputs.
    fn later_places(tables: &LibraryTables<'_>, owner: u32) -> Result<LaterPlaces, Fault> {
        let section = TableSection::new(owner, TableSection::LATER);
        let rows = UnitPlaces::rows(tables, section, UnitPlaces::LATER_WIDTH)?;
        let row = rows.row(0)?;
        let outputs = UnitPlaces::rows(tables, TableSection::new(owner, TableSection::LATER_OUTPUTS), UnitPlaces::OUTPUT_WIDTH)?
            .rows()
            .map(|output| OutputPlace { value: output[0], previous: output[1], changed: output[2], before: output[3], length: output[4], first_statement: output[5], statement_count: output[6] })
            .collect();
        Ok(LaterPlaces {
            registers: UnitPlaces::block(&row[0..4]),
            next: row[4],
            mask: (row[5], row[6]),
            derived: UnitPlaces::block(&row[7..11]),
            derived_before: row[11],
            inputs: UnitPlaces::rows(tables, TableSection::new(owner, TableSection::LATER_INPUTS), 1)?.cells().to_vec(),
            outputs,
        })
    }
}
