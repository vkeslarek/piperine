//! One call of an entry over buffers whose surroundings are watched: `EntryBuffers` puts every read and write of a frame between guard bytes at an
//! address of a chosen alignment, `EntryAnswer` is what the call gave, comparable with another call's.
//!
//! The call itself is `DeviceHandle`'s, as the solvers make it, so the kit holds a device to what the solvers do and needs no `unsafe`.

use piperine_abi::caller::{CallError, CallStatus, DeviceHandle, ElementSource, RequestedCommit, ViewHandle};
use piperine_abi::device::ReactionOutcome;
use piperine_abi::raw::{RawFailureMessage, status};
use piperine_abi::shape::specification::{TypedRead, TypedWrite};

use piperine_abi::shape::write_floats::WriteFloats;

use crate::operands::OperandPoint;

/// The bytes of one read or one write, with guard bytes on both sides. It is not copied: a copy would stand at another alignment.
#[derive(Debug)]
pub struct GuardedBuffer {
    storage: Vec<u8>,
    start: usize,
    length: usize,
}

impl GuardedBuffer {
    /// The guard bytes on each side.
    const GUARD_LENGTH: usize = 64;
    /// What a guard byte holds.
    const GUARD: u8 = 0xa5;
    /// The alignment of a buffer at offset 0: that of the widest value a device may read in one instruction.
    const ALIGNMENT: usize = 16;

    /// A buffer of `length` zero bytes, `offset` bytes after an aligned address.
    pub fn new(length: usize, offset: usize) -> GuardedBuffer {
        let storage = vec![Self::GUARD; 2 * Self::GUARD_LENGTH + Self::ALIGNMENT + offset + length];
        let first = storage.as_ptr() as usize + Self::GUARD_LENGTH;
        let start = Self::GUARD_LENGTH + first.next_multiple_of(Self::ALIGNMENT) - first + offset;
        let mut buffer = GuardedBuffer { storage, start, length };
        buffer.bytes_mut().fill(0);
        buffer
    }

    /// The bytes of the read or the write.
    pub fn bytes(&self) -> &[u8] {
        &self.storage[self.start..self.start + self.length]
    }

    /// The bytes of the read or the write, to fill.
    pub fn bytes_mut(&mut self) -> &mut [u8] {
        &mut self.storage[self.start..self.start + self.length]
    }

    /// How far from the buffer a guard byte was changed: negative before its start, from 0 past its end.
    fn changed_guard(&self) -> Option<isize> {
        let changed = |bytes: &[u8]| bytes.iter().position(|byte| *byte != Self::GUARD);
        let end = self.start + self.length;
        changed(&self.storage[end..]).map(|at| at as isize).or_else(|| changed(&self.storage[..self.start]).map(|at| at as isize - self.start as isize))
    }
}

/// One commit a reaction asked for, kept.
#[derive(Clone, Debug)]
pub struct RecordedCommit {
    /// The commit site it named.
    pub commit_site: u32,
    /// The element of the target.
    pub element: u64,
    /// The first byte written.
    pub offset: u32,
    /// The bytes.
    pub bytes: Vec<u8>,
    /// The delay, in seconds.
    pub after: f64,
}

impl RecordedCommit {
    /// A copy of `commit`.
    fn of(commit: &RequestedCommit<'_>) -> RecordedCommit {
        RecordedCommit { commit_site: commit.commit_site, element: commit.element, offset: commit.offset, bytes: commit.bytes.to_vec(), after: commit.after }
    }
}

impl PartialEq for RecordedCommit {
    /// Two commits are equal when every byte handed to the queue is, the delay's included.
    fn eq(&self, other: &RecordedCommit) -> bool {
        let key = |commit: &RecordedCommit| (commit.commit_site, commit.element, commit.offset, commit.after.to_bits());
        key(self) == key(other) && self.bytes == other.bytes
    }
}

/// What one call gave.
#[derive(Clone, Debug)]
pub enum EntryAnswer {
    /// A function answered `OK`.
    Evaluated {
        /// The bytes of each write.
        writes: Vec<Vec<u8>>,
        /// The value of each partial.
        partials: Vec<f64>,
    },
    /// A reaction answered `OK` or `FINISH`.
    Committed {
        /// Whether it ends the analysis.
        finish: bool,
        /// Its commits, in the order it asked for them.
        commits: Vec<RecordedCommit>,
    },
    /// `FAULT`, with the text of the message.
    Faulted(String),
    /// `RESHAPE`, with the text of the message.
    NeedsAnotherShape(String),
    /// A status the entry does not allow, as the caller names it.
    Forbidden(String),
}

impl EntryAnswer {
    /// The answer of a call that ended in `error`.
    fn of_error(handle: &DeviceHandle, error: CallError) -> EntryAnswer {
        match CallerRefusal::of(handle.device_type().name().as_str(), &error.message) {
            Some(refusal) => EntryAnswer::Forbidden(refusal.to_string()),
            None if error.call_status() == Some(CallStatus::Reshape) => EntryAnswer::NeedsAnotherShape(error.message),
            None => EntryAnswer::Faulted(error.message),
        }
    }

    /// Whether the call did what was asked.
    pub fn is_done(&self) -> bool {
        matches!(self, EntryAnswer::Evaluated { .. } | EntryAnswer::Committed { .. })
    }

    /// The text a device left with a fault or a request for another shape.
    pub fn failure_text(&self) -> Option<&str> {
        match self {
            EntryAnswer::Faulted(text) | EntryAnswer::NeedsAnotherShape(text) => Some(text),
            _ => None,
        }
    }

    /// The commits of a reaction; none for another answer.
    pub fn commits(&self) -> &[RecordedCommit] {
        match self {
            EntryAnswer::Committed { commits, .. } => commits,
            _ => &[],
        }
    }

    /// The same answer with the partials `demand` does not want left at zero: their values say nothing (ABI §8.4).
    pub fn wanted_only(mut self, demand: PartialDemand) -> EntryAnswer {
        if let EntryAnswer::Evaluated { partials, .. } = &mut self {
            partials.iter_mut().enumerate().filter(|(position, _)| !demand.wants(*position)).for_each(|(_, partial)| *partial = 0.0);
        }
        self
    }

    /// The same answer with every NaN of its writes and partials given one sign and one payload: any NaN is equal to
    /// any NaN, since the operation that makes one fixes neither (ABI §8.4).
    pub fn with_one_nan(mut self, floats: &[WriteFloats]) -> EntryAnswer {
        if let EntryAnswer::Evaluated { writes, partials } = &mut self {
            writes.iter_mut().zip(floats).for_each(|(write, floats)| floats.with_one_nan(write));
            partials.iter_mut().filter(|partial| partial.is_nan()).for_each(|partial| *partial = f64::NAN);
        }
        self
    }

    /// What `other`, a call with the same reads, gave that this one did not; `None` when they agree bit for bit. The text of a fault does not count: it may
    /// hold a count (ABI §12.7).
    pub fn difference(&self, other: &EntryAnswer) -> Option<String> {
        match (self, other) {
            (EntryAnswer::Evaluated { writes, partials }, EntryAnswer::Evaluated { writes: other_writes, partials: other_partials }) => {
                let write = writes.iter().zip(other_writes).position(|(one, two)| one != two);
                let partial = || partials.iter().zip(other_partials).position(|(one, two)| one.to_bits() != two.to_bits());
                write
                    .map(|at| format!("write {at} holds {:02x?} and then {:02x?}", writes[at], other_writes[at]))
                    .or_else(|| partial().map(|at| format!("partial {at} is {:e} and then {:e}", partials[at], other_partials[at])))
            }
            (EntryAnswer::Committed { finish, commits }, EntryAnswer::Committed { finish: other_finish, commits: other_commits }) => {
                (finish != other_finish || commits != other_commits).then(|| format!("it commits {commits:?} (finish: {finish}) and then {other_commits:?} (finish: {other_finish})"))
            }
            _ => (self.status_name() != other.status_name()).then(|| format!("it answers {} and then {}", self.status_name(), other.status_name())),
        }
    }

    /// The word for the answer's status.
    fn status_name(&self) -> &'static str {
        match self {
            EntryAnswer::Evaluated { .. } | EntryAnswer::Committed { .. } => "OK",
            EntryAnswer::Faulted(_) => "FAULT",
            EntryAnswer::NeedsAnotherShape(_) => "RESHAPE",
            EntryAnswer::Forbidden(_) => "a status it does not allow",
        }
    }
}

/// The caller's own words in an error: `DeviceHandle` opens a refusal with the instance's device type, a device's message has no such opening.
pub struct CallerRefusal;

impl CallerRefusal {
    /// What the caller refused of the device type `name`; `None` for a message of the device.
    pub fn of<'m>(name: &str, message: &'m str) -> Option<&'m str> {
        message.strip_prefix(&format!("instance of device type `{name}`: "))
    }
}

/// Which partials a call asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartialDemand {
    /// Every one.
    Every,
    /// None.
    None,
    /// The first, the third and so on.
    EverySecond,
}

impl PartialDemand {
    /// Whether the partial at `position` is wanted.
    pub fn wants(self, position: usize) -> bool {
        match self {
            PartialDemand::Every => true,
            PartialDemand::None => false,
            PartialDemand::EverySecond => position.is_multiple_of(2),
        }
    }
}

/// The buffers of one frame: one per read, one per write, the partials between guards of their own, and the failure message the last call left.
#[derive(Debug)]
pub struct EntryBuffers {
    reads: Vec<GuardedBuffer>,
    writes: Vec<GuardedBuffer>,
    partials: Vec<f64>,
    message: RawFailureMessage,
}

impl EntryBuffers {
    /// The guard entries on each side of the partials.
    const PARTIAL_GUARDS: usize = 8;
    /// What a guard entry of the partials holds.
    const PARTIAL_GUARD: f64 = -1234.5;

    /// Buffers for `reads`, `writes` and `partials` partials, each read and write `offset` bytes after an aligned address.
    pub fn new(reads: &[TypedRead], writes: &[TypedWrite], partials: usize, offset: usize) -> EntryBuffers {
        EntryBuffers {
            reads: reads.iter().map(|typed| GuardedBuffer::new(typed.byte_length as usize, offset)).collect(),
            writes: writes.iter().map(|typed| GuardedBuffer::new(typed.byte_length as usize, offset)).collect(),
            partials: vec![Self::PARTIAL_GUARD; partials + 2 * Self::PARTIAL_GUARDS],
            message: RawFailureMessage::EMPTY,
        }
    }

    /// The failure message the last call left, as the device wrote it.
    pub fn message(&self) -> &RawFailureMessage {
        &self.message
    }

    /// Evaluates the function at `position` with `reads`, zeroed writes and the partials `demand` asks for.
    pub fn evaluate(&mut self, handle: &DeviceHandle, position: u32, reads: &[Vec<u8>], demand: PartialDemand) -> EntryAnswer {
        self.fill(reads);
        self.writes.iter_mut().for_each(|buffer| buffer.bytes_mut().fill(0));
        let end = self.partials.len() - Self::PARTIAL_GUARDS;
        let partials = &mut self.partials[Self::PARTIAL_GUARDS..end];
        partials.fill(0.0);
        let wanted: Vec<u8> = (0..partials.len()).map(|at| u8::from(demand.wants(at))).collect();
        let mut held = handle.hold();
        let (returned, message) = match held.function_call(position) {
            Ok(mut call) => {
                self.reads.iter().enumerate().for_each(|(at, buffer)| call.read(at, buffer.bytes()));
                self.writes.iter_mut().enumerate().for_each(|(at, buffer)| call.write(at, buffer.bytes_mut()));
                call.run_with_message(&wanted, partials)
            }
            Err(refusal) => (Err(refusal), RawFailureMessage::EMPTY),
        };
        self.message = message;
        match returned {
            Ok(()) => EntryAnswer::Evaluated { writes: self.writes.iter().map(|buffer| buffer.bytes().to_vec()).collect(), partials: self.partials[Self::PARTIAL_GUARDS..end].to_vec() },
            Err(error) => EntryAnswer::of_error(handle, error),
        }
    }

    /// Runs the reaction at `position` with `reads`; every commit is taken.
    pub fn react(&mut self, handle: &mut DeviceHandle, position: u32, reads: &[Vec<u8>]) -> EntryAnswer {
        self.fill(reads);
        let mut commits = Vec::new();
        let mut take = |commit: RequestedCommit<'_>| {
            commits.push(RecordedCommit::of(&commit));
            status::OK
        };
        let (returned, message) = match handle.reaction_call(position) {
            Ok(mut call) => {
                self.reads.iter().enumerate().for_each(|(at, buffer)| call.read(at, buffer.bytes()));
                call.run_with_message(&mut take)
            }
            Err(refusal) => (Err(refusal), RawFailureMessage::EMPTY),
        };
        self.message = message;
        match returned {
            Ok(outcome) => EntryAnswer::Committed { finish: outcome == ReactionOutcome::Finish, commits },
            Err(error) => EntryAnswer::of_error(handle, error),
        }
    }

    /// Copies `reads` into the read buffers.
    fn fill(&mut self, reads: &[Vec<u8>]) {
        for (buffer, bytes) in self.reads.iter_mut().zip(reads) {
            buffer.bytes_mut().copy_from_slice(bytes);
        }
    }

    /// Puts another pattern in every buffer, as a caller that uses its memory again does.
    pub fn replace_contents(&mut self) {
        self.reads.iter_mut().chain(&mut self.writes).for_each(|buffer| buffer.bytes_mut().fill(0x3c));
    }

    /// What a call wrote that is not its own: a byte beside a buffer, a read, or an entry beside the partials. `reads` are the bytes it was given.
    pub fn written_outside(&self, reads: &[Vec<u8>]) -> Option<String> {
        let beside = |what: &str, buffers: &[GuardedBuffer]| {
            let (at, distance) = buffers.iter().enumerate().find_map(|(at, buffer)| buffer.changed_guard().map(|distance| (at, distance)))?;
            let side = if distance < 0 { format!("{} bytes before it", -distance) } else { format!("{distance} bytes past its end") };
            Some(format!("it wrote beside {what} {at}, which has {} bytes: {side}", buffers[at].length))
        };
        let read = || self.reads.iter().zip(reads).position(|(buffer, given)| buffer.bytes() != given.as_slice()).map(|at| format!("it changed the bytes of read {at}"));
        beside("write", &self.writes).or_else(|| beside("read", &self.reads)).or_else(read).or_else(|| self.partial_written_outside())
    }

    /// A guard entry of the partials that was changed.
    fn partial_written_outside(&self) -> Option<String> {
        let end = self.partials.len() - Self::PARTIAL_GUARDS;
        let mut guards = self.partials[..Self::PARTIAL_GUARDS].iter().chain(&self.partials[end..]);
        let declared = end - Self::PARTIAL_GUARDS;
        guards.any(|entry| entry.to_bits() != Self::PARTIAL_GUARD.to_bits()).then(|| format!("it wrote beside `partials`, which has {declared} entries"))
    }
}

/// The reads of one frame at one point: the array views it holds, and the bytes of every read. The views point into this value, so it lives until the
/// call that reads them returned.
pub struct PointReads<'p> {
    /// Kept for the views' sake: nothing reads them here.
    _views: Vec<Option<ViewHandle<'p>>>,
    bytes: Vec<Vec<u8>>,
}

impl<'p> PointReads<'p> {
    /// The bytes of `reads` at `point`.
    pub fn of(point: &'p OperandPoint, reads: &[TypedRead]) -> PointReads<'p> {
        let views: Vec<Option<ViewHandle<'p>>> = reads.iter().map(|typed| point.array_net(typed.read).map(|net| ViewHandle::new(net as &dyn ElementSource))).collect();
        let bytes = views.iter().zip(reads).map(|(view, typed)| view.as_ref().map_or_else(|| point.bytes(typed), |view| view.view().as_bytes().to_vec())).collect();
        PointReads { _views: views, bytes }
    }

    /// The bytes of each read.
    pub fn bytes(&self) -> &[Vec<u8>] {
        &self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two answers of one write and one partial, each the real given, a NaN given its one form as `EntryPlan::call`
    /// does: how they differ.
    struct Answered;

    impl Answered {
        fn difference(one: f64, two: f64) -> (Option<String>, Option<String>) {
            let floats = [WriteFloats::real()];
            let answer = |write: f64, partial: f64| EntryAnswer::Evaluated { writes: vec![write.to_le_bytes().to_vec()], partials: vec![partial] }.with_one_nan(&floats);
            (answer(one, 0.0).difference(&answer(two, 0.0)), answer(0.0, one).difference(&answer(0.0, two)))
        }
    }

    #[test]
    fn two_results_that_are_no_number_are_equal_and_every_other_value_is_held_bit_for_bit() {
        // ABI §8.4: the operation that makes a NaN fixes neither its sign nor its payload
        let other = f64::from_bits(0xfff8_0000_0000_0001);
        assert_eq!(Answered::difference(f64::NAN, other), (None, None));
        for (one, two) in [(f64::NAN, 1.0), (1.0, f64::NAN), (0.0, -0.0), (f64::INFINITY, f64::NAN)] {
            let (write, partial) = Answered::difference(one, two);
            assert!(write.is_some() && partial.is_some(), "{one} and {two}: {write:?}, {partial:?}");
        }
    }

    #[test]
    fn a_buffer_stands_at_the_offset_asked() {
        for (length, offset) in [(0, 0), (1, 0), (8, 1), (24, 3)] {
            let buffer = GuardedBuffer::new(length, offset);
            assert_eq!(buffer.bytes().len(), length);
            assert_eq!(buffer.bytes().as_ptr() as usize % GuardedBuffer::ALIGNMENT, offset);
            assert_eq!(buffer.changed_guard(), None);
        }
    }

    #[test]
    fn a_byte_written_beside_a_buffer_is_seen_on_both_sides() {
        let writes = vec![GuardedBuffer::new(8, 1)];
        let mut buffers = EntryBuffers { reads: vec![GuardedBuffer::new(1, 0)], writes, partials: vec![EntryBuffers::PARTIAL_GUARD; 2 * EntryBuffers::PARTIAL_GUARDS + 1], message: RawFailureMessage::EMPTY };
        let reads = [vec![0]];
        assert_eq!(buffers.written_outside(&reads), None);
        let (start, end) = (buffers.writes[0].start, buffers.writes[0].start + 8);
        buffers.writes[0].storage[end + 3] = 0;
        assert_eq!(buffers.written_outside(&reads).as_deref(), Some("it wrote beside write 0, which has 8 bytes: 3 bytes past its end"));
        buffers.writes[0].storage[end + 3] = GuardedBuffer::GUARD;
        buffers.writes[0].storage[start - 1] = 0;
        assert_eq!(buffers.written_outside(&reads).as_deref(), Some("it wrote beside write 0, which has 8 bytes: 1 bytes before it"));
        buffers.writes[0].storage[start - 1] = GuardedBuffer::GUARD;
        assert_eq!(buffers.written_outside(&[vec![1]]).as_deref(), Some("it changed the bytes of read 0"));
        buffers.partials[EntryBuffers::PARTIAL_GUARDS + 1] = 0.0;
        assert_eq!(buffers.written_outside(&reads).as_deref(), Some("it wrote beside `partials`, which has 1 entries"));
    }

    #[test]
    fn answers_are_compared_bit_for_bit_and_a_fault_by_its_status() {
        let evaluated = |write: f64, partial: f64| EntryAnswer::Evaluated { writes: vec![write.to_le_bytes().to_vec()], partials: vec![partial] };
        assert_eq!(evaluated(1.0, f64::NAN).difference(&evaluated(1.0, f64::NAN)), None);
        assert!(evaluated(0.0, 1.0).difference(&evaluated(-0.0, 1.0)).is_some_and(|text| text.starts_with("write 0 holds")));
        assert_eq!(evaluated(1.0, 1.0).difference(&evaluated(1.0, 2.0)).as_deref(), Some("partial 0 is 1e0 and then 2e0"));
        assert_eq!(EntryAnswer::Faulted("call 1".into()).difference(&EntryAnswer::Faulted("call 2".into())), None);
        assert_eq!(evaluated(1.0, 1.0).difference(&EntryAnswer::Faulted("no".into())).as_deref(), Some("it answers OK and then FAULT"));
        let commit = RecordedCommit { commit_site: 0, element: 0, offset: 0, bytes: vec![1], after: 0.0 };
        let committed = |commits: &[RecordedCommit]| EntryAnswer::Committed { finish: false, commits: commits.to_vec() };
        assert_eq!(committed(std::slice::from_ref(&commit)).difference(&committed(std::slice::from_ref(&commit))), None);
        assert!(committed(&[commit]).difference(&committed(&[])).is_some());
    }

    #[test]
    fn the_words_of_the_caller_are_told_from_those_of_the_device() {
        assert_eq!(CallerRefusal::of("r", "instance of device type `r`: the entry create returned status RESHAPE"), Some("the entry create returned status RESHAPE"));
        assert_eq!(CallerRefusal::of("r", "the resistance is negative"), None);
    }
}
