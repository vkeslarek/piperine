//! What an assembly sets aside for an analysis at an instant and takes back (`analysis_mark.rs`).

use crate::device::assembly::Assembly;
use crate::device::analysis_mark::*;

impl Assembly {
    /// Keeps the whole state and leaves the assembly as it is for an analysis, which starts from the limits, the
    /// histories and the watches of the last accepted solution; its trace records and warnings are its own. Taken before the
    /// analysis builds a solver: reading the pattern of a matrix calls the devices.
    pub fn set_aside(&mut self) -> AnalysisMark {
        let Assembly { plan: _, table_key: _, slots, param_slots: _, equal: _, written, previous, state, discrete_revision, traces, warnings, iteration, stage, compaction, tolerances, jump_read, noise_analysis: _, workers: _, pass: _, parts: _, forks: _, rest } = self;
        AnalysisMark {
            slots: slots.clone(),
            written: written.clone(),
            previous: previous.clone(),
            state: state.clone(),
            discrete_revision: *discrete_revision,
            traces: std::mem::take(traces),
            warnings: std::mem::take(warnings),
            iteration: *iteration,
            stage: *stage,
            compaction: *compaction,
            rest: *rest,
            tolerances: tolerances.clone(),
            jump_read: *jump_read,
        }
    }

    /// Puts back what `set_aside` kept, byte for byte; no device is called.
    pub fn put_back(&mut self, mark: AnalysisMark) {
        let AnalysisMark { slots, written, previous, state, discrete_revision, traces, warnings, iteration, stage, compaction, rest, tolerances, jump_read } = mark;
        self.slots = slots;
        self.written = written;
        self.previous = previous;
        self.state = state;
        self.discrete_revision = discrete_revision;
        self.traces = traces;
        self.warnings = warnings;
        self.iteration = iteration;
        self.stage = stage;
        self.compaction = compaction;
        self.rest = rest;
        self.tolerances = tolerances;
        self.jump_read = jump_read;
    }

    /// Writes discrete slot `slot` as `set_discrete` does, unless it already holds `bytes`: a slot nobody wrote stays
    /// unwritten.
    pub fn align_discrete(&mut self, slot: u32, bytes: &[u8]) {
        if *self.slots[slot as usize] != *bytes {
            self.set_discrete(slot, bytes);
        }
    }
}
