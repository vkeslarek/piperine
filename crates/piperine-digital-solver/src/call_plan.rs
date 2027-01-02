//! The plan of a function call, taken once at bind (design §6.4): where each read of a function comes from and where
//! each write goes, with the place of every buffer in one scratch the engine reuses. A read of a net's own bytes is
//! handed to the device as the store's own slice; the rest (an ambient value, `CHANGED`, an element of an array, a
//! whole array, a cell longer than the net) is filled into the scratch. Each write is a place in the scratch,
//! holding the net's bytes before the call.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use piperine_abi::caller::{BoundFrameId, BoundFrames, CallError, DeviceHandle};
use piperine_abi::raw::WHOLE_ARRAY;

use crate::pin_tables::PinPlace;
use crate::reading::{CellReading, CellSource, InstanceReading, PinAspect};

/// The alignment of every buffer of the scratch (the largest leaf is 8 bytes; the store aligns to 16 as well).
const ALIGN: usize = 16;

/// Where a read of a function comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReadPlace {
    /// The value, or the previous value, of the net a pin is bound to: the store's own bytes when the pin is bound to
    /// a net of one carrier at least as long as the cell, else filled into the scratch.
    Store {
        /// The pin.
        pin: PinPlace,
        /// Whether the read is `PREVIOUS` rather than `VALUE`.
        previous: bool,
    },
    /// The whole of an array pin, copied from its view into the scratch.
    Whole,
    /// Anything else, filled into the scratch.
    Filled,
}

/// Where a write of a function goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WritePlace {
    /// The net a pin is bound to.
    Pin(PinPlace),
    /// No net: a cell that names no pin.
    Ignored,
}

/// One buffer of a call: its place, where its bytes sit in the scratch, and what its cell names.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CallCell<P> {
    /// Where its bytes come from or go.
    pub place: P,
    /// The first byte of its buffer in the scratch, a multiple of 16.
    pub offset: usize,
    /// Its length in bytes, the length of its cell.
    pub length: usize,
    /// What the cell names, as the instance's reading gives it: kept beside the place, so a call reads one table.
    pub reading: CellReading,
}

impl<P> CallCell<P> {
    /// The bytes of the cell's buffer in the scratch.
    pub fn range(&self) -> std::ops::Range<usize> {
        self.offset..self.offset + self.length
    }
}

/// The plan of one function's or reaction's call, as the plans of a design keep it: what the shape says of it, once
/// for every instance of the shape. Its cells are a run of the design's tables of read cells and write cells.
#[derive(Clone, Copy, Debug)]
struct PlanEntry {
    /// The first of its reads in the table of read cells, and how many.
    reads: (u32, u32),
    /// The first of its writes in the table of write cells, and how many.
    writes: (u32, u32),
    /// The bytes the reads take in the scratch.
    read_bytes: usize,
    /// The bytes the writes take in the scratch.
    write_bytes: usize,
    /// Whether any read is the whole of an array pin.
    whole: bool,
    /// The partials the function declares.
    partials: usize,
}

/// Where one shape's plans start in the table of plans: its functions', then its reactions'.
#[derive(Clone, Copy, Debug)]
struct ShapePlans {
    /// The plan of the first function.
    functions: u32,
    /// The plan of the first reaction.
    reactions: u32,
}

/// What a design keeps of one instance's calls: its shape's plans, and where its own frames start.
#[derive(Clone, Copy, Debug)]
struct InstanceCalls {
    /// The plans of its shape.
    plans: ShapePlans,
    /// The first of its frames: its functions', then its reactions'.
    frames: u32,
}

/// The plan of one function's call: its cells, lent from the design's tables.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CallPlan<'p> {
    /// Its frame, bound once on the instance's handle.
    pub frame: BoundFrameId,
    /// The reads, in frame order.
    pub reads: &'p [CallCell<ReadPlace>],
    /// The writes, in frame order.
    pub writes: &'p [CallCell<WritePlace>],
    /// The bytes the reads take in the scratch.
    pub read_bytes: usize,
    /// The bytes the writes take in the scratch.
    pub write_bytes: usize,
    /// Whether any read is the whole of an array pin.
    pub whole: bool,
    /// The partials the function declares.
    pub partials: usize,
}

/// The place of a read.
struct ReadPlacing;

impl ReadPlacing {
    /// The place of a read.
    fn of(cell: &CellReading) -> ReadPlace {
        match cell.source {
            _ if cell.element == WHOLE_ARRAY => ReadPlace::Whole,
            CellSource::Pin { pin, aspect: PinAspect::Value } => ReadPlace::Store { pin, previous: false },
            CellSource::Pin { pin, aspect: PinAspect::Previous } => ReadPlace::Store { pin, previous: true },
            _ => ReadPlace::Filled,
        }
    }
}

/// The call plans of every function and reaction of a design. The plans and their cells are made once for each shape,
/// shape after shape in the order its first instance is met; each instance keeps its frames and which shape's plans are
/// its own.
#[derive(Debug, Default)]
pub(crate) struct CallPlans {
    /// Every plan.
    entries: Vec<PlanEntry>,
    /// Of each instance, its shape's plans and its frames.
    instances: Vec<InstanceCalls>,
    /// The frame of every function's and reaction's call, instance after instance.
    frames: Vec<BoundFrameId>,
    /// The read cells of every plan.
    reads: Vec<CallCell<ReadPlace>>,
    /// The write cells of every plan.
    writes: Vec<CallCell<WritePlace>>,
    /// How many function readings were taken into a plan (a diagnostic): one per function of each shape, at bind.
    readings_taken: usize,
}

impl CallPlans {
    /// The plans of the functions and reactions of `readings`, one reading per instance (instances of one shape share
    /// it), and their frames, bound on the `handles` of the instances in the same order; the refusal is the instance's
    /// position and the handle's.
    pub fn of<'h>(readings: &[Arc<InstanceReading>], handles: impl Iterator<Item = &'h DeviceHandle>) -> Result<(CallPlans, BoundFrames), (usize, CallError)> {
        let mut plans = CallPlans::default();
        let mut frames = BoundFrames::new();
        let mut shapes: HashMap<*const InstanceReading, ShapePlans> = HashMap::new();
        for (instance, (reading, handle)) in readings.iter().zip(handles).enumerate() {
            let shape = *shapes.entry(Arc::as_ptr(reading)).or_insert_with(|| plans.add_shape(reading));
            plans.instances.push(InstanceCalls { plans: shape, frames: plans.frames.len() as u32 });
            for index in 0..reading.functions.len() {
                plans.frames.push(frames.bind_function(handle, index as u32).map_err(|refusal| (instance, refusal))?);
            }
            for index in 0..reading.reactions.len() {
                plans.frames.push(frames.bind_reaction(handle, index as u32).map_err(|refusal| (instance, refusal))?);
            }
        }
        Ok((plans, frames))
    }

    /// The plans of the shape `reading` reads, appended to the table.
    fn add_shape(&mut self, reading: &InstanceReading) -> ShapePlans {
        let functions = self.entries.len() as u32;
        for function in &reading.functions {
            self.push(&function.reads, &function.read_lengths, &function.writes, &function.write_lengths, function.partials);
            self.readings_taken += 1;
        }
        let reactions = self.entries.len() as u32;
        for reaction in &reading.reactions {
            self.push(&reaction.reads, &reaction.read_lengths, &[], &[], 0);
        }
        ShapePlans { functions, reactions }
    }

    /// Appends the plan of a call with `reads` and `writes` of the given lengths and `partials` partials.
    fn push(&mut self, reads: &[CellReading], read_lengths: &[usize], writes: &[CellReading], write_lengths: &[usize], partials: usize) {
        let (first_read, first_write) = (self.reads.len() as u32, self.writes.len() as u32);
        let whole = reads.iter().any(CellReading::is_whole);
        let mut read_bytes = 0;
        for (cell, length) in reads.iter().zip(read_lengths) {
            self.reads.push(Self::cell(&mut read_bytes, ReadPlacing::of(cell), *length, *cell));
        }
        let mut write_bytes = 0;
        for (cell, length) in writes.iter().zip(write_lengths) {
            self.writes.push(Self::cell(&mut write_bytes, cell.pin().map_or(WritePlace::Ignored, WritePlace::Pin), *length, *cell));
        }
        let reads = (first_read, self.reads.len() as u32 - first_read);
        let writes = (first_write, self.writes.len() as u32 - first_write);
        self.entries.push(PlanEntry { reads, writes, read_bytes, write_bytes, whole, partials });
    }

    /// A cell of `length` bytes placed at `end` of the scratch, which it moves past it, to the next multiple of 16.
    fn cell<P>(end: &mut usize, place: P, length: usize, reading: CellReading) -> CallCell<P> {
        let offset = *end;
        *end = (offset + length).next_multiple_of(ALIGN);
        CallCell { place, offset, length, reading }
    }

    /// The plan of entry `at` through the frame `frame`, its cells lent from the tables.
    fn entry(&self, at: usize, frame: usize) -> CallPlan<'_> {
        let entry = &self.entries[at];
        let (read, reads) = (entry.reads.0 as usize, entry.reads.1 as usize);
        let (write, writes) = (entry.writes.0 as usize, entry.writes.1 as usize);
        CallPlan {
            frame: self.frames[frame],
            reads: &self.reads[read..read + reads],
            writes: &self.writes[write..write + writes],
            read_bytes: entry.read_bytes,
            write_bytes: entry.write_bytes,
            whole: entry.whole,
            partials: entry.partials,
        }
    }

    /// The plan of reaction `reaction` of instance `instance`.
    pub fn reaction_plan(&self, instance: usize, reaction: usize) -> CallPlan<'_> {
        let calls = &self.instances[instance];
        let functions = (calls.plans.reactions - calls.plans.functions) as usize;
        self.entry(calls.plans.reactions as usize + reaction, calls.frames as usize + functions + reaction)
    }

    /// The plan of function `function` of instance `instance`.
    pub fn plan(&self, instance: usize, function: usize) -> CallPlan<'_> {
        let calls = &self.instances[instance];
        self.entry(calls.plans.functions as usize + function, calls.frames as usize + function)
    }

    /// How many function readings were taken into a plan: one per function of each shape, at bind, and none after.
    pub fn readings_taken(&self) -> usize {
        self.readings_taken
    }

    /// A scratch every call of these plans fits in, calling the instances through `devices`.
    pub fn scratch(&self, devices: DeviceCalls) -> CallScratch {
        let partials = self.entries.iter().map(|plan| plan.partials).max().unwrap_or(0);
        CallScratch {
            reads: ScratchBytes::of(self.entries.iter().map(|plan| plan.read_bytes).max().unwrap_or(0)),
            writes: ScratchBytes::of(self.entries.iter().map(|plan| plan.write_bytes).max().unwrap_or(0)),
            wanted: vec![0; partials],
            partials: vec![0.0; partials],
            devices,
        }
    }
}

/// The shares the engine calls its instances through, in instance order, and the frames of their calls, bound once:
/// a call reaches its instance through these alone.
#[derive(Debug, Default)]
pub(crate) struct DeviceCalls {
    /// The frame of every function's and reaction's call, in the order of the plans.
    pub frames: BoundFrames,
    /// The calling share of each instance.
    pub handles: Vec<DeviceHandle>,
}

/// Bytes on a 16-byte boundary, reused from call to call.
#[derive(Debug, Default)]
pub(crate) struct ScratchBytes {
    /// The bytes, `ALIGN` more than the most a call takes.
    buffer: Vec<u8>,
}

impl ScratchBytes {
    /// Room for `length` bytes on a 16-byte boundary.
    fn of(length: usize) -> ScratchBytes {
        ScratchBytes { buffer: vec![0; length + ALIGN] }
    }

    /// The first byte on a 16-byte boundary, the room growing to `length` bytes past it (it grows only when a call
    /// takes more than the plans did at bind).
    fn start(&mut self, length: usize) -> usize {
        if self.buffer.len() < length + ALIGN {
            self.buffer.resize(length + ALIGN, 0);
        }
        self.buffer.as_ptr().align_offset(ALIGN)
    }

    /// `length` bytes on a 16-byte boundary, to fill.
    pub fn region_mut(&mut self, length: usize) -> &mut [u8] {
        let start = self.start(length);
        &mut self.buffer[start..start + length]
    }

    /// The `length` bytes [`region_mut`](Self::region_mut) gave.
    pub fn region(&self, length: usize) -> &[u8] {
        let start = self.buffer.as_ptr().align_offset(ALIGN);
        &self.buffer[start..start + length]
    }

    /// The bytes held.
    fn capacity(&self) -> usize {
        self.buffer.capacity()
    }
}

/// The buffers of a function call, one per engine, reused from call to call.
#[derive(Debug, Default)]
pub(crate) struct CallScratch {
    /// The reads that are not the store's own bytes.
    pub reads: ScratchBytes,
    /// The writes.
    pub writes: ScratchBytes,
    /// The partials wanted, none.
    pub wanted: Vec<u8>,
    /// The partials' values.
    pub partials: Vec<f64>,
    /// The shares the calls go through.
    pub devices: DeviceCalls,
}

impl CallScratch {
    /// The bytes and values the scratch holds (a diagnostic): unchanged from call to call once bound.
    pub fn capacity(&self) -> usize {
        self.reads.capacity() + self.writes.capacity() + self.wanted.capacity() + self.partials.capacity()
    }
}

/// The scratch of an engine, lent to one call at a time.
#[derive(Debug, Default)]
pub(crate) struct SharedScratch {
    /// The scratch, left empty while a call holds it.
    scratch: Mutex<CallScratch>,
}

impl SharedScratch {
    /// The engine's scratch.
    pub fn new(scratch: CallScratch) -> SharedScratch {
        SharedScratch { scratch: Mutex::new(scratch) }
    }

    /// The scratch, for a call that holds the engine exclusively (a reaction's).
    pub fn get_mut(&mut self) -> &mut CallScratch {
        self.scratch.get_mut().unwrap_or_else(PoisonError::into_inner)
    }

    /// Lends the scratch to one call, held for as long as the guard lives: the scratch stays in place, nothing is
    /// moved.
    pub fn borrow(&self) -> MutexGuard<'_, CallScratch> {
        self.scratch.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The scratch's [`capacity`](CallScratch::capacity) between calls.
    pub fn capacity(&self) -> usize {
        self.scratch.lock().unwrap_or_else(PoisonError::into_inner).capacity()
    }
}
