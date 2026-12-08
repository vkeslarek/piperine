//! The plan of a function call, taken once at bind (design §6.4): where each read of a function comes from and where
//! each write goes, with the place of every buffer in one scratch the engine reuses. A read of a net's own bytes is
//! handed to the device as the store's own slice; the rest (an ambient value, `CHANGED`, an element of an array, a
//! whole array, a cell longer than the net) is filled into the scratch. Each write is a place in the scratch,
//! holding the net's bytes before the call.

use std::sync::{Mutex, PoisonError};

use piperine_abi::raw::WHOLE_ARRAY;

use crate::pin_tables::PinPlace;
use crate::reading::{CellReading, CellSource, FunctionReading, InstanceReading, PinAspect, ReactionReading};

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

/// One buffer of a call: its place, and where its bytes sit in the scratch.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CallCell<P> {
    /// Where its bytes come from or go.
    pub place: P,
    /// The first byte of its buffer in the scratch, a multiple of 16.
    pub offset: usize,
    /// Its length in bytes, the length of its cell.
    pub length: usize,
}

impl<P> CallCell<P> {
    /// The bytes of the cell's buffer in the scratch.
    pub fn range(&self) -> std::ops::Range<usize> {
        self.offset..self.offset + self.length
    }
}

/// The plan of one function's call.
#[derive(Clone, Debug)]
pub(crate) struct CallPlan {
    /// The reads, in frame order.
    pub reads: Vec<CallCell<ReadPlace>>,
    /// The writes, in frame order.
    pub writes: Vec<CallCell<WritePlace>>,
    /// The bytes the reads take in the scratch.
    pub read_bytes: usize,
    /// The bytes the writes take in the scratch.
    pub write_bytes: usize,
    /// Whether any read is the whole of an array pin.
    pub whole: bool,
    /// The partials the function declares.
    pub partials: usize,
}

impl CallPlan {
    /// The plan of `function`'s call.
    fn of(function: &FunctionReading) -> CallPlan {
        let mut read_bytes = 0;
        let reads = function.reads.iter().zip(&function.read_lengths).map(|(cell, length)| CallPlan::cell(&mut read_bytes, Self::read_place(cell), *length)).collect();
        let mut write_bytes = 0;
        let writes = function
            .writes
            .iter()
            .zip(&function.write_lengths)
            .map(|(cell, length)| CallPlan::cell(&mut write_bytes, cell.pin().map_or(WritePlace::Ignored, WritePlace::Pin), *length))
            .collect();
        CallPlan { reads, writes, read_bytes, write_bytes, whole: function.reads.iter().any(CellReading::is_whole), partials: function.partials }
    }

    /// The plan of `reaction`'s call: its reads (a reaction writes through its commits, not through buffers).
    fn of_reaction(reaction: &ReactionReading) -> CallPlan {
        let mut read_bytes = 0;
        let reads = reaction.reads.iter().zip(&reaction.read_lengths).map(|(cell, length)| CallPlan::cell(&mut read_bytes, Self::read_place(cell), *length)).collect();
        CallPlan { reads, writes: Vec::new(), read_bytes, write_bytes: 0, whole: reaction.reads.iter().any(CellReading::is_whole), partials: 0 }
    }

    /// The place of a read.
    fn read_place(cell: &CellReading) -> ReadPlace {
        match cell.source {
            _ if cell.element == WHOLE_ARRAY => ReadPlace::Whole,
            CellSource::Pin { pin, aspect: PinAspect::Value } => ReadPlace::Store { pin, previous: false },
            CellSource::Pin { pin, aspect: PinAspect::Previous } => ReadPlace::Store { pin, previous: true },
            _ => ReadPlace::Filled,
        }
    }

    /// A cell of `length` bytes placed at `end` of the scratch, which it moves past it, to the next multiple of 16.
    fn cell<P>(end: &mut usize, place: P, length: usize) -> CallCell<P> {
        let offset = *end;
        *end = (offset + length).next_multiple_of(ALIGN);
        CallCell { place, offset, length }
    }
}

/// The call plans of every function and reaction of a design, by instance, then in shape order.
#[derive(Debug, Default)]
pub(crate) struct CallPlans {
    /// The plans of the functions, by instance, then by function.
    plans: Vec<Vec<CallPlan>>,
    /// The plans of the reactions, by instance, then by reaction.
    reactions: Vec<Vec<CallPlan>>,
    /// How many function readings were taken into a plan (a diagnostic): one per function, at bind.
    readings_taken: usize,
}

impl CallPlans {
    /// The plans of the functions of `readings`, one reading per instance.
    pub fn of(readings: &[InstanceReading]) -> CallPlans {
        let plans: Vec<Vec<CallPlan>> = readings.iter().map(|reading| reading.functions.iter().map(CallPlan::of).collect()).collect();
        let reactions = readings.iter().map(|reading| reading.reactions.iter().map(CallPlan::of_reaction).collect()).collect();
        let readings_taken = plans.iter().map(Vec::len).sum();
        CallPlans { plans, reactions, readings_taken }
    }

    /// The plan of reaction `reaction` of instance `instance`.
    pub fn reaction_plan(&self, instance: usize, reaction: usize) -> &CallPlan {
        &self.reactions[instance][reaction]
    }

    /// The plan of function `function` of instance `instance`.
    pub fn plan(&self, instance: usize, function: usize) -> &CallPlan {
        &self.plans[instance][function]
    }

    /// How many function readings were taken into a plan: one per function, at bind, and none after.
    pub fn readings_taken(&self) -> usize {
        self.readings_taken
    }

    /// A scratch every call of these plans fits in.
    pub fn scratch(&self) -> CallScratch {
        let all = || self.plans.iter().chain(&self.reactions).flatten();
        let partials = all().map(|plan| plan.partials).max().unwrap_or(0);
        CallScratch {
            reads: ScratchBytes::of(all().map(|plan| plan.read_bytes).max().unwrap_or(0)),
            writes: ScratchBytes::of(all().map(|plan| plan.write_bytes).max().unwrap_or(0)),
            wanted: vec![0; partials],
            partials: vec![0.0; partials],
        }
    }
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

    /// Lends the scratch to a call, leaving an empty one behind.
    pub fn take(&self) -> CallScratch {
        std::mem::take(&mut *self.scratch.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Takes the scratch back from a call.
    pub fn give_back(&self, scratch: CallScratch) {
        *self.scratch.lock().unwrap_or_else(PoisonError::into_inner) = scratch;
    }

    /// The scratch's [`capacity`](CallScratch::capacity) between calls.
    pub fn capacity(&self) -> usize {
        self.scratch.lock().unwrap_or_else(PoisonError::into_inner).capacity()
    }
}
