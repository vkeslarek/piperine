//! The `Assembly` methods of `device::analysis_mark`.

use crate::device::assembly::Assembly;
use crate::device::analysis_mark::*;

impl Assembly {
    /// Keeps the whole state and leaves the assembly as it is for an analysis, which starts from the limits, the
    /// histories and the watches of the last accepted solution; its trace records and warnings are its own. Taken before the
    /// analysis builds a solver: reading the pattern of a matrix calls the devices.
    pub fn set_aside(&mut self) -> AnalysisMark {
        let Assembly { plan: _, slots, written, previous, state, scratch, traces, warnings, iteration, stage, compaction, jump_read } = self;
        AnalysisMark {
            slots: slots.clone(),
            written: written.clone(),
            previous: previous.clone(),
            state: state.clone(),
            scratch: scratch.clone(),
            traces: std::mem::take(traces),
            warnings: std::mem::take(warnings),
            iteration: *iteration,
            stage: *stage,
            compaction: *compaction,
            jump_read: *jump_read,
        }
    }

    /// Puts back what `set_aside` kept, byte for byte; no device is called.
    pub fn put_back(&mut self, mark: AnalysisMark) {
        let AnalysisMark { slots, written, previous, state, scratch, traces, warnings, iteration, stage, compaction, jump_read } = mark;
        self.slots = slots;
        self.written = written;
        self.previous = previous;
        self.state = state;
        self.scratch = scratch;
        self.traces = traces;
        self.warnings = warnings;
        self.iteration = iteration;
        self.stage = stage;
        self.compaction = compaction;
        self.jump_read = jump_read;
    }

    /// Writes discrete slot `slot` as `set_discrete` does, unless it already holds `bytes`: a slot nobody wrote stays
    /// unwritten.
    pub fn align_discrete(&mut self, slot: u32, bytes: &[u8]) {
        if self.slots[slot as usize] != bytes {
            self.set_discrete(slot, bytes);
        }
    }
}
