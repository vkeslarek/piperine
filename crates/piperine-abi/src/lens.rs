//! The lenses over a call's frame (ABI §8): what a device sees when it runs a function or a reaction. A lens
//! hands out copies only: a typed value is read by copy through a pointer of any alignment (ABI §8.1.3) and
//! written by copy, so no method returns a reference to a typed value. A lens speaks in the positions the author
//! was given by the specification, and translates them to the cells of the present frame.

use std::cell::RefCell;

use crate::device::{DeviceEval, DeviceReact, DeviceReads, Fault};
use crate::raw::{ArrayView, PlainOldData, RawReaction, RawShape, aspect, status};
use crate::shape::index::{CommitSiteIndex, ReadPosition, WritePosition};

/// Where each authored write of one function starts among the cells of the present frame. A stimulus strength is
/// the two cells `RE` and `IM`, so every write after it is one cell later than its position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WriteStarts {
    starts: Vec<u32>,
}

impl WriteStarts {
    /// The starts of the writes of a function, as the present frame map gives them.
    pub fn of(starts: Vec<u32>) -> Self {
        Self { starts }
    }

    /// The present cells of an authored write, among `total` cells; `None` for a write that does not exist.
    fn cells(&self, position: WritePosition, total: usize) -> Option<std::ops::Range<usize>> {
        let first = *self.starts.get(position.position() as usize)? as usize;
        let end = self.starts.get(position.position() as usize + 1).map_or(total, |next| *next as usize);
        Some(first..end)
    }

    /// The number of authored writes.
    pub fn len(&self) -> usize {
        self.starts.len()
    }

    /// Whether the function writes nothing.
    pub fn is_empty(&self) -> bool {
        self.starts.is_empty()
    }
}

/// Copies of typed values out of the cells of a frame.
struct FrameReading;

impl FrameReading {
    /// A copy of the type `T` from the read at `position`.
    fn value<T: PlainOldData>(reads: &DeviceReads<'_>, position: ReadPosition) -> Result<T, Fault> {
        let bytes = Self::cell(reads, position)?;
        T::copy_from_bytes(bytes)
            .ok_or_else(|| Fault::new(status::FAULT, format!("read {} holds {} bytes, too few for {} bytes", position.position(), bytes.len(), size_of::<T>())))
    }

    /// What `read` makes of the bytes of the read at `position`, for a value whose layout no Rust type has (a
    /// carrier's pin, a record); the bytes are lent for the call of `read` alone.
    fn with_bytes<R>(reads: &DeviceReads<'_>, position: ReadPosition, read: impl FnOnce(&[u8]) -> R) -> Result<R, Fault> {
        Ok(read(Self::cell(reads, position)?))
    }

    /// The array a whole-array read holds, as the view the call lends (ABI §8.6).
    fn array(reads: &DeviceReads<'_>, position: ReadPosition) -> Result<ArrayView, Fault> {
        let bytes = Self::cell(reads, position)?;
        ArrayView::from_bytes(bytes)
            .ok_or_else(|| Fault::new(status::FAULT, format!("read {} holds {} bytes, too few for an array view", position.position(), bytes.len())))
    }

    /// The bytes of the read at `position`.
    fn cell<'a>(reads: &DeviceReads<'a>, position: ReadPosition) -> Result<&'a [u8], Fault> {
        let at = position.position() as usize;
        if at >= reads.reads() {
            return Err(Fault::new(status::FAULT, format!("read {at} does not exist: the call has {} reads", reads.reads())));
        }
        Ok(reads.bytes(at))
    }
}

/// The lens of a function: its reads, its writes, its partials.
#[derive(Debug)]
pub struct FunctionFrameLens<'a> {
    frame: DeviceEval<'a>,
    starts: &'a WriteStarts,
}

impl<'a> FunctionFrameLens<'a> {
    /// A lens over a frame already cut to the cells of the function, with the starts of its writes.
    pub fn new(frame: DeviceEval<'a>, starts: &'a WriteStarts) -> Self {
        Self { frame, starts }
    }

    /// A copy of the type `T` from the read at `position`.
    pub fn read<T: PlainOldData>(&self, position: ReadPosition) -> Result<T, Fault> {
        FrameReading::value(&self.frame, position)
    }

    /// The array a whole-array read holds, as the view the call lends (ABI §8.6).
    pub fn array(&self, position: ReadPosition) -> Result<ArrayView, Fault> {
        FrameReading::array(&self.frame, position)
    }

    /// What `read` makes of the bytes of the read at `position`: for a value whose layout no Rust type has (a
    /// carrier's pin, a composite, a session parameter), decoded by the code that knows the layout. The bytes are
    /// lent for the call of `read` alone.
    pub fn with_bytes<R>(&self, position: ReadPosition, read: impl FnOnce(&[u8]) -> R) -> Result<R, Fault> {
        FrameReading::with_bytes(&self.frame, position, read)
    }

    /// Lends the bytes of the write at `position` to `write`, to encode a value whose layout no Rust type has (a
    /// carrier's pin, a trace record). A write of more than one cell (a stimulus strength) is written with
    /// [`write`](Self::write).
    pub fn with_write_bytes<R>(&mut self, position: WritePosition, write: impl FnOnce(&mut [u8]) -> R) -> Result<R, Fault> {
        let cells = self.cells(position)?;
        if cells.len() != 1 {
            return Err(Fault::new(status::FAULT, format!("write {} spans {} cells, not one", position.position(), cells.len())));
        }
        Ok(write(self.frame.out_bytes(cells.start)))
    }

    /// The present cells of the write at `position`.
    fn cells(&self, position: WritePosition) -> Result<std::ops::Range<usize>, Fault> {
        self.starts
            .cells(position, self.frame.writes())
            .ok_or_else(|| Fault::new(status::FAULT, format!("write {} does not exist: the function has {}", position.position(), self.starts.len())))
    }

    /// Writes a copy of `value` to the write at `position`. A strength of two cells is written across both.
    pub fn write<T: PlainOldData>(&mut self, position: WritePosition, value: &T) -> Result<(), Fault> {
        let bytes = value.as_bytes();
        let cells = self.cells(position)?;
        let held: usize = cells.clone().map(|cell| self.frame.out_bytes(cell).len()).sum();
        if held != bytes.len() {
            return Err(Fault::new(status::FAULT, format!("write {} holds {held} bytes, not {}", position.position(), bytes.len())));
        }
        let mut copied = 0;
        for cell in cells {
            let target = self.frame.out_bytes(cell);
            let length = target.len();
            target.copy_from_slice(&bytes[copied..copied + length]);
            copied += length;
        }
        Ok(())
    }

    /// Gives the values of the partials, one per declared partial, in the order they were declared.
    pub fn partials(&mut self, values: &[f64]) -> Result<(), Fault> {
        let jacobian = self.frame.jacobian();
        if jacobian.len() != values.len() {
            return Err(Fault::new(status::FAULT, format!("{} partials given, {} declared", values.len(), jacobian.len())));
        }
        jacobian.copy_from_slice(values);
        Ok(())
    }

    /// Gives the value of the partial declared `partial`th alone, so a function computes only the partials the caller
    /// wants ([`wanted`](Self::wanted)).
    pub fn partial(&mut self, partial: usize, value: f64) -> Result<(), Fault> {
        let jacobian = self.frame.jacobian();
        let declared = jacobian.len();
        let Some(slot) = jacobian.get_mut(partial) else {
            return Err(Fault::new(status::FAULT, format!("partial {partial} does not exist: {declared} are declared")));
        };
        *slot = value;
        Ok(())
    }

    /// Whether the caller wants the partial declared `partial`th.
    pub fn wanted(&self, partial: usize) -> bool {
        self.frame.wanted(partial)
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

/// The lens of a reaction: its reads and its commit sites.
pub struct ReactionFrameLens<'a> {
    frame: RefCell<DeviceReact<'a>>,
    targets: &'a CommitTargets,
}

impl<'a> ReactionFrameLens<'a> {
    /// A lens over a frame already cut to the cells of the reaction, with the targets of its commit sites.
    pub fn new(frame: DeviceReact<'a>, targets: &'a CommitTargets) -> Self {
        Self { frame: RefCell::new(frame), targets }
    }

    /// A copy of the type `T` from the read at `position`.
    pub fn read<T: PlainOldData>(&self, position: ReadPosition) -> Result<T, Fault> {
        let frame = self.frame.borrow();
        FrameReading::value(&frame, position)
    }

    /// The array a whole-array read holds, as the view the call lends (ABI §8.6).
    pub fn array(&self, position: ReadPosition) -> Result<ArrayView, Fault> {
        let frame = self.frame.borrow();
        FrameReading::array(&frame, position)
    }

    /// What `read` makes of the bytes of the read at `position`, for a value whose layout no Rust type has; the
    /// bytes are lent for the call of `read` alone.
    pub fn with_bytes<R>(&self, position: ReadPosition, read: impl FnOnce(&[u8]) -> R) -> Result<R, Fault> {
        let frame = self.frame.borrow();
        FrameReading::with_bytes(&frame, position, read)
    }

    /// The commit site `site` of the reaction, to commit through.
    pub fn commit_site(&self, site: CommitSiteIndex) -> CommitSiteHandle<'_, 'a> {
        let target = self.targets.targets.get(site.position() as usize).copied();
        CommitSiteHandle { frame: &self.frame, statement: site.position(), target, element: None }
    }
}

/// A commit site of the running reaction: the one place a reaction commits through. Its one commit is routed by
/// the target (ABI §8.6): to the host's `commit` for a single value, to `commit_element` for an element of an
/// array, named with [`element`](Self::element).
pub struct CommitSiteHandle<'l, 'a> {
    frame: &'l RefCell<DeviceReact<'a>>,
    statement: u32,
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
        match (target.element_count, self.element) {
            (0, None) => self.frame_for_commit()?.commit_at(self.statement, offset, bytes, after),
            (0, Some(element)) => Err(self.refused(&format!("targets a single value, and element {element} was given"))),
            (count, Some(element)) if element < count => {
                self.frame_for_commit()?.commit_element_at(self.statement, element, offset, bytes, after)
            }
            (count, Some(element)) => Err(self.refused(&format!("targets an array of {count} elements, and element {element} was given"))),
            (count, None) => Err(self.refused(&format!("targets an array of {count} elements, and no element was given"))),
        }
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
        self.frame_for_commit()?.commit(self.statement, &[], after)
    }

    /// The target of the site; a fault for a site the reaction does not have.
    fn target(&self) -> Result<CommitSiteTarget, Fault> {
        self.target.ok_or_else(|| self.refused("does not exist"))
    }

    /// The fault of a commit the site refuses.
    fn refused(&self, why: &str) -> Fault {
        Fault::new(status::FAULT, format!("commit site {} {why}", self.statement))
    }

    /// The frame, borrowed for one commit.
    fn frame_for_commit(&self) -> Result<std::cell::RefMut<'l, DeviceReact<'a>>, Fault> {
        self.frame.try_borrow_mut().map_err(|_| Fault::new(status::FAULT, "a commit was made while another was running".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::DeviceEval;
    use crate::shape::builder::ShapeBuilder;
    use crate::shape::specification::{
        FunctionSpecification, SmallSignalSourceKind, SmallSignalSourceSpecification, TermEnd, TermOperator, TermSpecification, Write,
    };

    /// A buffer of `bytes` shifted one byte from an aligned start, so that it is at an odd address.
    #[repr(C, align(8))]
    struct OddAddressBuffer([u8; 17]);

    #[test]
    fn a_value_is_read_and_written_through_an_unaligned_pointer() {
        let mut buffer = OddAddressBuffer([0; 17]);
        buffer.0[1..9].copy_from_slice(&2.5f64.to_le_bytes());
        assert_eq!(buffer.0[1..].as_ptr() as usize % 8, 1);
        let mut output = OddAddressBuffer([0; 17]);
        let starts = WriteStarts { starts: vec![0] };
        let mut jacobian = [];
        let frame = DeviceEval::new(vec![&buffer.0[1..9]], vec![&mut output.0[1..9]], &[], &mut jacobian);
        let mut lens = FunctionFrameLens::new(frame, &starts);
        assert_eq!(lens.read::<f64>(ReadPosition::at(0)), Ok(2.5));
        lens.write(WritePosition::at(0), &4.0f64).expect("the write fits");
        drop(lens);
        assert_eq!(f64::from_le_bytes(output.0[1..9].try_into().expect("8 bytes")), 4.0);
    }

    #[test]
    fn a_read_that_does_not_exist_or_does_not_fit_is_a_fault() {
        let small = [0u8; 4];
        let starts = WriteStarts { starts: vec![] };
        let mut jacobian = [];
        let lens = FunctionFrameLens::new(DeviceEval::new(vec![&small], vec![], &[], &mut jacobian), &starts);
        assert!(lens.read::<f64>(ReadPosition::at(0)).is_err());
        assert!(lens.read::<u8>(ReadPosition::at(1)).is_err());
        assert_eq!(lens.read::<u32>(ReadPosition::at(0)), Ok(0));
    }

    #[test]
    fn a_write_after_a_stimulus_strength_lands_one_cell_later() {
        let mut real = [0u8; 8];
        let mut imaginary = [0u8; 8];
        let mut after = [0u8; 8];
        let starts = WriteStarts { starts: vec![0, 2] };
        let mut jacobian = [];
        let frame = DeviceEval::new(vec![], vec![&mut real, &mut imaginary, &mut after], &[], &mut jacobian);
        let mut lens = FunctionFrameLens::new(frame, &starts);
        lens.write(WritePosition::at(0), &[1.0f64, 2.0f64]).expect("the strength spans two cells");
        lens.write(WritePosition::at(1), &3.0f64).expect("the next write is the third cell");
        assert!(lens.write(WritePosition::at(1), &[1.0f64, 2.0f64]).is_err(), "sixteen bytes do not fit one cell");
        assert!(lens.write(WritePosition::at(2), &1.0f64).is_err(), "a write that does not exist");
        drop(lens);
        assert_eq!((f64::from_le_bytes(real), f64::from_le_bytes(imaginary), f64::from_le_bytes(after)), (1.0, 2.0, 3.0));
    }

    #[test]
    fn partials_are_given_in_declared_order_and_wanted_by_seed() {
        let starts = WriteStarts { starts: vec![] };
        let seed = [1u8, 0];
        let mut jacobian = [0.0; 2];
        let mut lens = FunctionFrameLens::new(DeviceEval::new(vec![], vec![], &seed, &mut jacobian), &starts);
        assert!(lens.wanted(0) && !lens.wanted(1) && !lens.wanted(2));
        assert!(lens.partials(&[1.0]).is_err(), "one value for two partials");
        lens.partials(&[1.5, -1.5]).expect("two values for two partials");
        drop(lens);
        assert_eq!(jacobian, [1.5, -1.5]);
    }

    #[test]
    fn a_partial_is_given_alone_and_one_not_declared_is_a_fault() {
        let starts = WriteStarts { starts: vec![] };
        let seed = [0u8, 1];
        let mut jacobian = [0.0; 2];
        let mut lens = FunctionFrameLens::new(DeviceEval::new(vec![], vec![], &seed, &mut jacobian), &starts);
        lens.partial(1, 2.5).expect("partial 1 is declared");
        assert!(lens.partial(2, 1.0).is_err(), "two partials are declared");
        drop(lens);
        assert_eq!(jacobian, [0.0, 2.5], "partial 0 is left as it was");
    }

    #[test]
    fn bytes_are_lent_to_a_decoder_and_an_encoder_of_one_cell() {
        let pin = [7u8, 1];
        let mut record = [0u8; 2];
        let mut real = [0u8; 8];
        let mut imaginary = [0u8; 8];
        let starts = WriteStarts { starts: vec![0, 1] };
        let mut jacobian = [];
        let frame = DeviceEval::new(vec![&pin], vec![&mut record, &mut real, &mut imaginary], &[], &mut jacobian);
        let mut lens = FunctionFrameLens::new(frame, &starts);
        assert_eq!(lens.with_bytes(ReadPosition::at(0), |bytes| bytes.to_vec()), Ok(vec![7, 1]));
        assert!(lens.with_bytes(ReadPosition::at(1), |bytes| bytes.len()).is_err(), "a read that does not exist");
        lens.with_write_bytes(WritePosition::at(0), |out| out.copy_from_slice(&[3, 4])).expect("one cell");
        assert!(lens.with_write_bytes(WritePosition::at(1), |out| out.len()).is_err(), "a strength spans two cells");
        drop(lens);
        assert_eq!(record, [3, 4]);
    }

    #[test]
    fn a_whole_array_read_gives_an_array_view_or_a_fault() {
        let starts = WriteStarts { starts: vec![] };
        let short = [0u8; 4];
        let mut jacobian = [];
        let lens = FunctionFrameLens::new(DeviceEval::new(vec![&short], vec![], &[], &mut jacobian), &starts);
        assert!(lens.array(ReadPosition::at(0)).is_err(), "four bytes hold no view");
        assert!(lens.array(ReadPosition::at(1)).is_err(), "a read that does not exist");
    }

    #[test]
    fn write_starts_skip_the_imaginary_cell_of_a_stimulus() {
        let mut builder = ShapeBuilder::new();
        let stimulus = builder.small_signal_source(SmallSignalSourceSpecification::new("drive", SmallSignalSourceKind::Stimulus));
        let term = builder.term(TermSpecification::new("t", TermOperator::Direct, TermEnd::Ground, TermEnd::Ground));
        let mut function = FunctionSpecification::new("f");
        function.write::<[f64; 2]>(Write::small_signal_source_strength(stimulus));
        function.write::<f64>(Write::term_value(term));
        builder.function(function);
        let shared = builder.freeze().expect("the shape freezes");
        let view = crate::shape::view::ShapeView::of(shared.raw()).expect("the view reads the shape");
        let map = crate::shape::present_frames::PresentFrameMap::of(&view);
        let function = crate::shape::index::FunctionIndex::at(0);
        assert_eq!(map.write_lengths(function).map(<[usize]>::len), Some(3), "the strength is two cells");
        assert_eq!(map.write_starts(function).map(WriteStarts::of), Some(WriteStarts { starts: vec![0, 2] }));
    }

    /// The commits a reaction frame saw, and the targets of the sites the tests commit through.
    struct CommitLog {
        seen: Vec<(u32, Option<u64>, Vec<u8>, f64)>,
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
    fn a_commit_to_a_single_value_goes_to_commit_and_to_an_element_to_commit_element() {
        let log = RefCell::new(CommitLog { seen: Vec::new() });
        let data = [7u8];
        let mut sink = |statement: u32, _: u32, bytes: &[u8], after: f64| {
            log.borrow_mut().seen.push((statement, None, bytes.to_vec(), after));
            status::OK
        };
        let mut element_sink = |statement: u32, element: u64, _: u32, bytes: &[u8], after: f64| {
            log.borrow_mut().seen.push((statement, Some(element), bytes.to_vec(), after));
            status::OK
        };
        let targets = CommitLog::targets();
        let lens = ReactionFrameLens::new(DeviceReact::with_elements(vec![&data], &mut sink, &mut element_sink), &targets);
        assert_eq!(lens.read::<u8>(ReadPosition::at(0)), Ok(7));
        assert!(lens.read::<u8>(ReadPosition::at(1)).is_err());
        lens.commit_site(CommitSiteIndex::at(1)).commit(&0x0102u16, 0.5).expect("the single value is committed");
        lens.commit_site(CommitSiteIndex::at(2)).element(3).commit(&9u8, 0.25).expect("the element is committed");
        lens.commit_site(CommitSiteIndex::at(0)).fire(1e-9).expect("the event fires");
        drop(lens);
        assert_eq!(log.into_inner().seen, vec![(1, None, vec![2, 1], 0.5), (2, Some(3), vec![9], 0.25), (0, None, vec![], 1e-9)]);
    }

    #[test]
    fn a_commit_that_does_not_fit_its_target_is_refused_by_name() {
        let mut sink = |_: u32, _: u32, _: &[u8], _: f64| status::OK;
        let targets = CommitLog::targets();
        let lens = ReactionFrameLens::new(DeviceReact::new(vec![], &mut sink), &targets);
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
        let mut sink = |_: u32, _: u32, _: &[u8], _: f64| status::FAULT;
        let targets = CommitLog::targets();
        let lens = ReactionFrameLens::new(DeviceReact::new(vec![], &mut sink), &targets);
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
