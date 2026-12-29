//! The lenses over a call's frame (ABI §8): what a device sees when it runs a function or a reaction. A lens
//! hands out copies only: a typed value is read by copy through a pointer of any alignment (ABI §8.1.3) and
//! written by copy, so no method returns a reference to a typed value. A lens reaches one buffer per read and one per
//! write, in the shape's own order, each cut to the length the shape gives its aspect: under a thunk it cuts them from
//! the raw frame one access at a time, and holds no vector.

use std::cell::RefCell;

use crate::device::Fault;
use crate::raw::{PlainOldData, RawArrayView, RawReaction, RawShape, aspect, status};
use crate::shape::index::{CommitSiteIndex, ReadPosition, WritePosition};
use crate::thunk::FrameWindow;

/// Where a lens finds the buffers of its frame, shared by both lenses: slices a caller cut, or the raw frame a thunk
/// received, cut one buffer per access.
#[derive(Debug)]
enum FrameBuffers<'a> {
    /// One slice per read and one per write, in their order.
    Cut {
        /// The bytes of each read.
        reads: Vec<&'a [u8]>,
        /// The buffer of each write.
        writes: Vec<&'a mut [u8]>,
    },
    /// The raw frame.
    Window(FrameWindow<'a>),
}

impl<'a> FrameBuffers<'a> {
    /// The number of reads.
    fn read_count(&self) -> usize {
        match self {
            FrameBuffers::Cut { reads, .. } => reads.len(),
            FrameBuffers::Window(window) => window.read_count(),
        }
    }

    /// The number of writes.
    fn write_count(&self) -> usize {
        match self {
            FrameBuffers::Cut { writes, .. } => writes.len(),
            FrameBuffers::Window(window) => window.write_count(),
        }
    }

    /// The buffer of the write at `at`, if the frame has it.
    fn write_at(&mut self, at: usize) -> Option<&mut [u8]> {
        match self {
            FrameBuffers::Cut { writes, .. } => writes.get_mut(at).map(|buffer| &mut **buffer),
            FrameBuffers::Window(window) => window.write(at),
        }
    }

    /// A copy of the type `T` from the read at `position`.
    fn value<T: PlainOldData>(&self, position: ReadPosition) -> Result<T, Fault> {
        let bytes = self.bytes(position)?;
        T::copy_from_bytes(bytes)
            .ok_or_else(|| Fault::new(status::FAULT, format!("read {} holds {} bytes, too few for {} bytes", position.position(), bytes.len(), size_of::<T>())))
    }

    /// What `read` makes of the bytes of the read at `position`, for a value whose layout no Rust type has (a
    /// carrier's pin, a record); the bytes are lent for the call of `read` alone.
    fn with_bytes<R>(&self, position: ReadPosition, read: impl FnOnce(&[u8]) -> R) -> Result<R, Fault> {
        Ok(read(self.bytes(position)?))
    }

    /// The array a whole-array read holds, as the view the call lends (ABI §8.6).
    fn array(&self, position: ReadPosition) -> Result<RawArrayView, Fault> {
        let bytes = self.bytes(position)?;
        RawArrayView::from_bytes(bytes)
            .ok_or_else(|| Fault::new(status::FAULT, format!("read {} holds {} bytes, too few for an array view", position.position(), bytes.len())))
    }

    /// The bytes of the read at `position`.
    fn bytes(&self, position: ReadPosition) -> Result<&'a [u8], Fault> {
        let at = position.position() as usize;
        let found = match self {
            FrameBuffers::Cut { reads, .. } => reads.get(at).copied(),
            FrameBuffers::Window(window) => window.read(at),
        };
        found.ok_or_else(|| Fault::new(status::FAULT, format!("read {at} does not exist: the call has {} reads", self.read_count())))
    }
}

/// One read of a call's frame, held apart from the lens so that the lens still writes while it is read. Its bytes are
/// lent, as the lens lends them, for the call of `read` alone.
#[derive(Debug, Clone, Copy)]
pub struct FrameRead<'a> {
    bytes: &'a [u8],
}

impl<'a> FrameRead<'a> {
    /// The read over `bytes`.
    pub fn of(bytes: &'a [u8]) -> FrameRead<'a> {
        FrameRead { bytes }
    }

    /// What `read` makes of the bytes of the read.
    pub fn with_bytes<R>(&self, read: impl FnOnce(&[u8]) -> R) -> R {
        read(self.bytes)
    }
}

/// The lens of a function: its reads, its writes, its partials.
#[derive(Debug)]
pub struct FunctionFrameLens<'a> {
    /// The reads, and one buffer per write, in write order, holding the bytes the last call left in it.
    buffers: FrameBuffers<'a>,
    /// One byte per partial: nonzero when the caller wants it.
    wanted: &'a [u8],
    /// One real per partial, zeroed.
    partials: &'a mut [f64],
}

impl<'a> FunctionFrameLens<'a> {
    /// A lens over a frame already cut to the buffers of the function: one per read, one per write, and one entry of
    /// `wanted` and of `partials` per declared partial. Panics (a `FAULT` under a thunk) when `wanted` and `partials`
    /// differ in length.
    pub fn new(
        reads: Vec<&'a [u8]>,
        writes: Vec<&'a mut [u8]>,
        wanted: &'a [u8],
        partials: &'a mut [f64],
    ) -> Self {
        assert_eq!(wanted.len(), partials.len(), "one wanted flag per partial");
        Self { buffers: FrameBuffers::Cut { reads, writes }, wanted, partials }
    }

    /// A lens over the raw frame of a function, `window`, and one entry of `wanted` and of `partials` per declared
    /// partial; the thunk's form, which holds no vector.
    pub(crate) fn over(window: FrameWindow<'a>, wanted: &'a [u8], partials: &'a mut [f64]) -> Self {
        Self { buffers: FrameBuffers::Window(window), wanted, partials }
    }

    /// A copy of the type `T` from the read at `position`.
    pub fn read<T: PlainOldData>(&self, position: ReadPosition) -> Result<T, Fault> {
        self.buffers.value(position)
    }

    /// The array a whole-array read holds, as the view the call lends (ABI §8.6).
    pub fn array(&self, position: ReadPosition) -> Result<RawArrayView, Fault> {
        self.buffers.array(position)
    }

    /// What `read` makes of the bytes of the read at `position`: for a value whose layout no Rust type has (a
    /// carrier's pin, a composite, a session parameter), decoded by the code that knows the layout. The bytes are
    /// lent for the call of `read` alone.
    pub fn with_bytes<R>(&self, position: ReadPosition, read: impl FnOnce(&[u8]) -> R) -> Result<R, Fault> {
        self.buffers.with_bytes(position, read)
    }

    /// The read at `position`, held for as long as the call's frame: a value decoded as it is read, a part at a time, is
    /// not copied first.
    pub fn held_read(&self, position: ReadPosition) -> Result<FrameRead<'a>, Fault> {
        self.buffers.bytes(position).map(FrameRead::of)
    }

    /// Lends the bytes of the write at `position` to `write`, to encode a value whose layout no Rust type has (a
    /// carrier's pin, a trace record).
    pub fn with_write_bytes<R>(&mut self, position: WritePosition, write: impl FnOnce(&mut [u8]) -> R) -> Result<R, Fault> {
        Ok(write(self.write_buffer(position)?))
    }

    /// The buffer of the write at `position`.
    fn write_buffer(&mut self, position: WritePosition) -> Result<&mut [u8], Fault> {
        let count = self.buffers.write_count();
        match self.buffers.write_at(position.position() as usize) {
            Some(buffer) => Ok(buffer),
            None => Err(Fault::new(status::FAULT, format!("write {} does not exist: the function has {count}", position.position()))),
        }
    }

    /// Writes a copy of `value` to the write at `position`, whose buffer holds exactly its bytes: a stimulus strength
    /// is one write of two reals.
    pub fn write<T: PlainOldData>(&mut self, position: WritePosition, value: &T) -> Result<(), Fault> {
        let bytes = value.as_bytes();
        let buffer = self.write_buffer(position)?;
        if buffer.len() != bytes.len() {
            return Err(Fault::new(status::FAULT, format!("write {} holds {} bytes, not {}", position.position(), buffer.len(), bytes.len())));
        }
        buffer.copy_from_slice(bytes);
        Ok(())
    }

    /// Gives the values of the partials, one per declared partial, in the order they were declared.
    pub fn partials(&mut self, values: &[f64]) -> Result<(), Fault> {
        if self.partials.len() != values.len() {
            return Err(Fault::new(status::FAULT, format!("{} partials given, {} declared", values.len(), self.partials.len())));
        }
        self.partials.copy_from_slice(values);
        Ok(())
    }

    /// Gives the value of the partial declared `partial`th alone, so a function computes only the partials the caller
    /// wants ([`wanted`](Self::wanted)).
    pub fn partial(&mut self, partial: usize, value: f64) -> Result<(), Fault> {
        let declared = self.partials.len();
        let Some(slot) = self.partials.get_mut(partial) else {
            return Err(Fault::new(status::FAULT, format!("partial {partial} does not exist: {declared} are declared")));
        };
        *slot = value;
        Ok(())
    }

    /// Whether the caller wants the partial declared `partial`th.
    pub fn wanted(&self, partial: usize) -> bool {
        self.wanted.get(partial).is_some_and(|flag| *flag != 0)
    }
}

/// What a commit site commits to, as the routing of a commit needs it: whether the target is an event pin, and
/// the element count of a discrete target (0 for a single value).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommitSiteTarget {
    event: bool,
    element_count: u64,
}

impl CommitSiteTarget {
    /// The target of a commit site: an event pin when `event`, otherwise a discrete pin of `element_count` elements
    /// (0 for a single value).
    pub const fn new(event: bool, element_count: u64) -> Self {
        Self { event, element_count }
    }
}

/// The targets of the commit sites of one reaction, in site order, taken once from its shape.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommitTargets {
    targets: Vec<CommitSiteTarget>,
}

impl CommitTargets {
    /// The targets of a reaction's commit sites, in site order, as a reaction run without a shape (a test of the
    /// code a reaction runs) names them.
    pub fn new(targets: Vec<CommitSiteTarget>) -> Self {
        Self { targets }
    }

    /// The targets of the commit sites of a reaction: an event pin, or the discrete pin each site names with its
    /// element count. A site whose discrete pin does not exist has a single value as its target.
    pub fn of(shape: &RawShape<'_>, reaction: &RawReaction<'_>) -> Self {
        let targets = reaction
            .commit_sites
            .iter()
            .map(|site| match site.target.aspect {
                aspect::EVENT_PIN_FIRED => CommitSiteTarget { event: true, element_count: 0 },
                _ => CommitSiteTarget { event: false, element_count: shape.discrete_pins.get(site.target.index as usize).map_or(0, |pin| pin.element_count) },
            })
            .collect();
        Self { targets }
    }
}

/// Where a reaction lens hands each commit (ABI §8.6): `(commit site, element, offset inside the site's range,
/// bytes, after)` to a status. The element is 0 for a single value and for an event pin.
pub type CommitQueueSink<'a> = dyn FnMut(u32, u64, u32, &[u8], f64) -> u32 + 'a;

/// The lens of a reaction: its reads and its commit sites.
pub struct ReactionFrameLens<'a> {
    /// The reads.
    buffers: FrameBuffers<'a>,
    /// Where the commits go, borrowed for one commit at a time.
    queue: RefCell<&'a mut CommitQueueSink<'a>>,
    /// The targets of the reaction's commit sites.
    targets: &'a CommitTargets,
}

impl std::fmt::Debug for ReactionFrameLens<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("ReactionFrameLens").field("reads", &self.buffers).field("targets", &self.targets).finish_non_exhaustive()
    }
}

impl<'a> ReactionFrameLens<'a> {
    /// A lens over a frame already cut to the reads of the reaction, the commit queue its commits go to, and the
    /// targets of its commit sites.
    pub fn new(
        reads: Vec<&'a [u8]>,
        queue: &'a mut CommitQueueSink<'a>,
        targets: &'a CommitTargets,
    ) -> Self {
        Self { buffers: FrameBuffers::Cut { reads, writes: Vec::new() }, queue: RefCell::new(queue), targets }
    }

    /// A lens over the raw frame of a reaction, `window`, the commit queue its commits go to, and the targets of its
    /// commit sites; the thunk's form, which holds no vector.
    pub(crate) fn over(window: FrameWindow<'a>, queue: &'a mut CommitQueueSink<'a>, targets: &'a CommitTargets) -> Self {
        Self { buffers: FrameBuffers::Window(window), queue: RefCell::new(queue), targets }
    }

    /// A copy of the type `T` from the read at `position`.
    pub fn read<T: PlainOldData>(&self, position: ReadPosition) -> Result<T, Fault> {
        self.buffers.value(position)
    }

    /// The array a whole-array read holds, as the view the call lends (ABI §8.6).
    pub fn array(&self, position: ReadPosition) -> Result<RawArrayView, Fault> {
        self.buffers.array(position)
    }

    /// What `read` makes of the bytes of the read at `position`, for a value whose layout no Rust type has; the
    /// bytes are lent for the call of `read` alone.
    pub fn with_bytes<R>(&self, position: ReadPosition, read: impl FnOnce(&[u8]) -> R) -> Result<R, Fault> {
        self.buffers.with_bytes(position, read)
    }

    /// The read at `position`, held for as long as the call's frame: a value decoded as it is read, a part at a time, is
    /// not copied first.
    pub fn held_read(&self, position: ReadPosition) -> Result<FrameRead<'a>, Fault> {
        self.buffers.bytes(position).map(FrameRead::of)
    }

    /// The commit site `site` of the reaction, to commit through.
    pub fn commit_site(&self, site: CommitSiteIndex) -> CommitSiteHandle<'_, 'a> {
        let target = self.targets.targets.get(site.position() as usize).copied();
        CommitSiteHandle { queue: &self.queue, site: site.position(), target, element: None }
    }
}

/// A commit site of the running reaction: the one place a reaction commits through. Its one commit goes to the
/// commit queue's one `commit` entry (ABI §8.6), with the element the target asks for: 0 for a single value and
/// for an event pin, and the element named with [`element`](Self::element), below the count, for an array.
pub struct CommitSiteHandle<'l, 'a> {
    queue: &'l RefCell<&'a mut CommitQueueSink<'a>>,
    site: u32,
    target: Option<CommitSiteTarget>,
    element: Option<u64>,
}

impl<'l, 'a> CommitSiteHandle<'l, 'a> {
    /// The same site, committing to the element `element` of its array target.
    pub fn element(self, element: u64) -> Self {
        Self { element: Some(element), ..self }
    }

    /// Commits a copy of `value`, due `after` seconds later: to the single value of the target, or to the element
    /// named. An element for a single value, none or one past the count for an array, or an event target, is a
    /// fault.
    pub fn commit<T: PlainOldData>(&self, value: &T, after: f64) -> Result<(), Fault> {
        self.commit_bytes_at(0, value.as_bytes(), after)
    }

    /// Commits `bytes` at `offset` inside the site's byte range, due `after` seconds later: for a value whose layout
    /// no Rust type has (a carrier's pin, a record), or one level of a composite. Routed as [`commit`](Self::commit).
    pub fn commit_bytes_at(&self, offset: u32, bytes: &[u8], after: f64) -> Result<(), Fault> {
        let target = self.target()?;
        if target.event {
            return Err(self.refused("targets an event pin, which is fired, not committed to"));
        }
        let element = match (target.element_count, self.element) {
            (0, None) => 0,
            (0, Some(element)) => return Err(self.refused(&format!("targets a single value, and element {element} was given"))),
            (count, Some(element)) if element < count => element,
            (count, Some(element)) => return Err(self.refused(&format!("targets an array of {count} elements, and element {element} was given"))),
            (count, None) => return Err(self.refused(&format!("targets an array of {count} elements, and no element was given"))),
        };
        self.send(element, offset, bytes, after)
    }

    /// Fires the event pin the site targets, due `after` seconds later. A site of a discrete target, or an element
    /// given, is a fault.
    pub fn fire(&self, after: f64) -> Result<(), Fault> {
        let target = self.target()?;
        if !target.event {
            return Err(self.refused("targets a discrete pin, which is committed to, not fired"));
        }
        if let Some(element) = self.element {
            return Err(self.refused(&format!("fires an event pin, and element {element} was given")));
        }
        self.send(0, 0, &[], after)
    }

    /// Hands one commit to the queue; a refusal is a `Fault` carrying the status as its code.
    fn send(&self, element: u64, offset: u32, bytes: &[u8], after: f64) -> Result<(), Fault> {
        let mut queue = self.queue.try_borrow_mut().map_err(|_| Fault::new(status::FAULT, "a commit was made while another was running".to_string()))?;
        let returned = (*queue)(self.site, element, offset, bytes, after);
        match (returned, self.element) {
            (status::OK, _) => Ok(()),
            (refused, None) => Err(Fault::new(refused, format!("commit of statement {} refused with status {refused}", self.site))),
            (refused, Some(element)) => Err(Fault::new(refused, format!("commit of element {element} by statement {} refused with status {refused}", self.site))),
        }
    }

    /// The target of the site; a fault for a site the reaction does not have.
    fn target(&self) -> Result<CommitSiteTarget, Fault> {
        self.target.ok_or_else(|| self.refused("does not exist"))
    }

    /// The fault of a commit the site refuses.
    fn refused(&self, why: &str) -> Fault {
        Fault::new(status::FAULT, format!("commit site {} {why}", self.site))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A buffer of `bytes` shifted one byte from an aligned start, so that it is at an odd address.
    #[repr(C, align(8))]
    struct OddAddressBuffer([u8; 17]);

    #[test]
    fn a_value_is_read_and_written_through_an_unaligned_pointer() {
        let mut buffer = OddAddressBuffer([0; 17]);
        buffer.0[1..9].copy_from_slice(&2.5f64.to_le_bytes());
        assert_eq!(buffer.0[1..].as_ptr() as usize % 8, 1);
        let mut output = OddAddressBuffer([0; 17]);
        let mut partials = [];
        let mut lens = FunctionFrameLens::new(vec![&buffer.0[1..9]], vec![&mut output.0[1..9]], &[], &mut partials);
        assert_eq!(lens.read::<f64>(ReadPosition::at(0)), Ok(2.5));
        lens.write(WritePosition::at(0), &4.0f64).expect("the write fits");
        drop(lens);
        assert_eq!(f64::from_le_bytes(output.0[1..9].try_into().expect("8 bytes")), 4.0);
    }

    #[test]
    fn reads_and_writes_through_the_function_lens() {
        let v = 2.5f64.to_le_bytes();
        let flag = [1u8];
        let tick = (-7i64).to_le_bytes();
        let bit = [1u8, 1];
        let mut out0 = [0u8; 8];
        let mut out1 = [0u8; 8];
        let wanted = [1u8, 0];
        let mut partials = [0.0; 2];
        let mut lens = FunctionFrameLens::new(vec![&v, &flag, &tick, &bit], vec![&mut out0, &mut out1], &wanted, &mut partials);
        assert_eq!(lens.read::<f64>(ReadPosition::at(0)), Ok(2.5));
        assert_eq!(lens.read::<u8>(ReadPosition::at(1)), Ok(1));
        assert_eq!(lens.read::<i64>(ReadPosition::at(2)), Ok(-7));
        assert_eq!(lens.with_bytes(ReadPosition::at(3), <[u8]>::to_vec), Ok(vec![1, 1]));
        lens.write(WritePosition::at(0), &4.0f64).expect("an F64 fits");
        lens.write(WritePosition::at(1), &9u64).expect("a U64 fits");
        assert!(lens.wanted(0) && !lens.wanted(1) && !lens.wanted(2));
        lens.partials(&[1.5, -1.5]).expect("two partials");
        drop(lens);
        assert_eq!(f64::from_le_bytes(out0), 4.0);
        assert_eq!(u64::from_le_bytes(out1), 9);
        assert_eq!(partials, [1.5, -1.5]);
    }

    #[test]
    fn typed_access_that_does_not_fit_is_a_fault() {
        let small = [0u8; 4];
        let mut out = [0u8; 2];
        let mut partials = [];
        let mut lens = FunctionFrameLens::new(vec![&small], vec![&mut out], &[], &mut partials);
        assert!(lens.read::<f64>(ReadPosition::at(0)).is_err(), "8 bytes do not fit a 4-byte read");
        assert!(lens.read::<[u8; 5]>(ReadPosition::at(0)).is_err());
        assert_eq!(lens.read::<[u8; 4]>(ReadPosition::at(0)), Ok([0u8; 4]), "a type of the read's size fits");
        assert_eq!(lens.read::<u8>(ReadPosition::at(0)), Ok(0u8));
        assert!(lens.read::<u8>(ReadPosition::at(9)).is_err(), "a read that does not exist");
        assert!(lens.write(WritePosition::at(0), &0u32).is_err(), "4 bytes do not fit a 2-byte write");
        assert!(lens.write(WritePosition::at(3), &0u16).is_err(), "a write that does not exist");
        assert!(lens.write(WritePosition::at(0), &[0u8; 2]).is_ok());
    }

    #[test]
    fn a_read_that_does_not_exist_or_does_not_fit_is_a_fault() {
        let small = [0u8; 4];
        let mut partials = [];
        let lens = FunctionFrameLens::new(vec![&small], vec![], &[], &mut partials);
        assert!(lens.read::<f64>(ReadPosition::at(0)).is_err());
        assert!(lens.read::<u8>(ReadPosition::at(1)).is_err());
        assert_eq!(lens.read::<u32>(ReadPosition::at(0)), Ok(0));
    }

    #[test]
    fn a_stimulus_strength_is_one_write_of_two_reals() {
        let mut strength = [0u8; 16];
        let mut after = [0u8; 8];
        let mut partials = [];
        let mut lens = FunctionFrameLens::new(vec![], vec![&mut strength, &mut after], &[], &mut partials);
        lens.write(WritePosition::at(0), &[1.0f64, 2.0f64]).expect("the strength is one write of sixteen bytes");
        lens.write(WritePosition::at(1), &3.0f64).expect("the next write is the next buffer");
        assert!(lens.write(WritePosition::at(1), &[1.0f64, 2.0f64]).is_err(), "sixteen bytes do not fit eight");
        assert!(lens.write(WritePosition::at(2), &1.0f64).is_err(), "a write that does not exist");
        drop(lens);
        let real = f64::from_le_bytes(strength[..8].try_into().expect("8 bytes"));
        let imaginary = f64::from_le_bytes(strength[8..].try_into().expect("8 bytes"));
        assert_eq!((real, imaginary, f64::from_le_bytes(after)), (1.0, 2.0, 3.0));
    }

    #[test]
    fn partials_are_given_in_declared_order_and_wanted_by_flag() {
        let wanted = [1u8, 0];
        let mut partials = [0.0; 2];
        let mut lens = FunctionFrameLens::new(vec![], vec![], &wanted, &mut partials);
        assert!(lens.wanted(0) && !lens.wanted(1) && !lens.wanted(2));
        assert!(lens.partials(&[1.0]).is_err(), "one value for two partials");
        lens.partials(&[1.5, -1.5]).expect("two values for two partials");
        drop(lens);
        assert_eq!(partials, [1.5, -1.5]);
    }

    #[test]
    fn a_partial_is_given_alone_and_one_not_declared_is_a_fault() {
        let wanted = [0u8, 1];
        let mut partials = [0.0; 2];
        let mut lens = FunctionFrameLens::new(vec![], vec![], &wanted, &mut partials);
        lens.partial(1, 2.5).expect("partial 1 is declared");
        assert!(lens.partial(2, 1.0).is_err(), "two partials are declared");
        drop(lens);
        assert_eq!(partials, [0.0, 2.5], "partial 0 is left as it was");
    }

    #[test]
    fn bytes_are_lent_to_a_decoder_and_an_encoder_of_one_write() {
        let pin = [7u8, 1];
        let mut record = [0u8; 2];
        let mut strength = [0u8; 16];
        let mut partials = [];
        let mut lens = FunctionFrameLens::new(vec![&pin], vec![&mut record, &mut strength], &[], &mut partials);
        assert_eq!(lens.with_bytes(ReadPosition::at(0), |bytes| bytes.to_vec()), Ok(vec![7, 1]));
        assert!(lens.with_bytes(ReadPosition::at(1), |bytes| bytes.len()).is_err(), "a read that does not exist");
        lens.with_write_bytes(WritePosition::at(0), |out| out.copy_from_slice(&[3, 4])).expect("one write");
        assert_eq!(lens.with_write_bytes(WritePosition::at(1), |out| out.len()), Ok(16), "a strength is one write of sixteen bytes");
        assert!(lens.with_write_bytes(WritePosition::at(2), |out| out.len()).is_err(), "a write that does not exist");
        drop(lens);
        assert_eq!(record, [3, 4]);
    }

    #[test]
    fn a_whole_array_read_gives_an_array_view_or_a_fault() {
        let short = [0u8; 4];
        let mut partials = [];
        let lens = FunctionFrameLens::new(vec![&short], vec![], &[], &mut partials);
        assert!(lens.array(ReadPosition::at(0)).is_err(), "four bytes hold no view");
        assert!(lens.array(ReadPosition::at(1)).is_err(), "a read that does not exist");
    }

    /// The commits a reaction frame saw, and the targets of the sites the tests commit through.
    struct CommitLog {
        seen: Vec<(u32, u64, Vec<u8>, f64)>,
    }

    impl CommitLog {
        /// Site 0 fires an event pin, site 1 commits a single value, site 2 an element of an array of 4.
        fn targets() -> CommitTargets {
            let targets = vec![
                CommitSiteTarget { event: true, element_count: 0 },
                CommitSiteTarget { event: false, element_count: 0 },
                CommitSiteTarget { event: false, element_count: 4 },
            ];
            CommitTargets { targets }
        }
    }

    #[test]
    fn every_commit_goes_to_the_one_commit_entry_with_its_element() {
        let log = RefCell::new(CommitLog { seen: Vec::new() });
        let data = [7u8];
        let mut queue = |site: u32, element: u64, _: u32, bytes: &[u8], after: f64| {
            log.borrow_mut().seen.push((site, element, bytes.to_vec(), after));
            status::OK
        };
        let targets = CommitLog::targets();
        let lens = ReactionFrameLens::new(vec![&data], &mut queue, &targets);
        assert_eq!(lens.read::<u8>(ReadPosition::at(0)), Ok(7));
        assert!(lens.read::<u8>(ReadPosition::at(1)).is_err());
        lens.commit_site(CommitSiteIndex::at(1)).commit(&0x0102u16, 0.5).expect("the single value is committed");
        lens.commit_site(CommitSiteIndex::at(2)).element(3).commit(&9u8, 0.25).expect("the element is committed");
        lens.commit_site(CommitSiteIndex::at(0)).fire(1e-9).expect("the event fires");
        drop(lens);
        assert_eq!(log.into_inner().seen, vec![(1, 0, vec![2, 1], 0.5), (2, 3, vec![9], 0.25), (0, 0, vec![], 1e-9)]);
    }

    #[test]
    fn a_commit_that_does_not_fit_its_target_is_refused_by_name() {
        let mut queue = |_: u32, _: u64, _: u32, _: &[u8], _: f64| status::OK;
        let targets = CommitLog::targets();
        let lens = ReactionFrameLens::new(vec![], &mut queue, &targets);
        let refusal = |result: Result<(), Fault>| result.expect_err("refused").message;
        assert_eq!(refusal(lens.commit_site(CommitSiteIndex::at(1)).element(2).commit(&1u8, 0.0)), "commit site 1 targets a single value, and element 2 was given");
        assert_eq!(refusal(lens.commit_site(CommitSiteIndex::at(2)).commit(&1u8, 0.0)), "commit site 2 targets an array of 4 elements, and no element was given");
        assert_eq!(refusal(lens.commit_site(CommitSiteIndex::at(2)).element(4).commit(&1u8, 0.0)), "commit site 2 targets an array of 4 elements, and element 4 was given");
        assert_eq!(refusal(lens.commit_site(CommitSiteIndex::at(0)).commit(&1u8, 0.0)), "commit site 0 targets an event pin, which is fired, not committed to");
        assert_eq!(refusal(lens.commit_site(CommitSiteIndex::at(1)).fire(0.0)), "commit site 1 targets a discrete pin, which is committed to, not fired");
        assert_eq!(refusal(lens.commit_site(CommitSiteIndex::at(0)).element(1).fire(0.0)), "commit site 0 fires an event pin, and element 1 was given");
        assert_eq!(refusal(lens.commit_site(CommitSiteIndex::at(3)).fire(0.0)), "commit site 3 does not exist");
    }

    #[test]
    fn a_refused_commit_is_a_fault_with_the_status() {
        let mut queue = |_: u32, _: u64, _: u32, _: &[u8], _: f64| status::FAULT;
        let targets = CommitLog::targets();
        let lens = ReactionFrameLens::new(vec![], &mut queue, &targets);
        assert_eq!(lens.commit_site(CommitSiteIndex::at(0)).fire(0.0).expect_err("refused").code, status::FAULT);
    }

    #[test]
    fn no_method_of_a_lens_returns_a_reference_to_a_typed_value() {
        let source = include_str!("lens.rs");
        let production = &source[..source.find("#[cfg(test)]").expect("the tests follow")];
        let returning_references: Vec<&str> =
            production.lines().filter(|line| line.contains("pub fn") && (line.contains("-> &") || line.contains("<&"))).collect();
        assert!(returning_references.is_empty(), "{returning_references:?}");
    }
}
