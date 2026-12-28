//! What an analysis at the last instant of a transient must leave of the assembly: everything (`docs/spec` part V §16.4
//! rule 2). A snapshot undoes a rejected step, which is solved again; this mark undoes solves that never belonged to the
//! run, so it also keeps the discrete slots, the last evaluation of every function (the flow of a term is read from it),
//! the stage those evaluations belong to and the trace records and warnings not yet drained.
//!
//! Both sides of the exchange name every field of the assembly: a field added to it does not compile until it is placed
//! here.

use std::sync::Arc;

use super::assembly::{Assembly, InstanceState};
use super::convolution::CompactionTolerances;
use super::ddt::DdtStage;
use super::watch::{RunWarning, TraceRecord};

/// The whole mutable state of an assembly, taken by `Assembly::set_aside` for `Assembly::put_back`.
#[derive(Debug)]
pub struct AnalysisMark {
    /// The bytes of each discrete slot.
    slots: Vec<Arc<[u8]>>,
    /// Whether the discrete side has written each slot.
    written: Vec<bool>,
    /// The bytes each slot held before its last change.
    previous: Vec<Arc<[u8]>>,
    /// Per instance: the last call of every function, the limits, the histories of the terms and the watches.
    state: Vec<InstanceState>,
    /// The revision of the slots, which the functions of `state` hold theirs against.
    discrete_revision: u64,
    /// The trace records not yet drained.
    traces: Vec<TraceRecord>,
    /// The warnings not yet drained.
    warnings: Vec<RunWarning>,
    /// The Newton iterations since the last converged solve.
    iteration: u64,
    /// The transient stage of the last assembly.
    stage: Option<DdtStage>,
    /// The run's compaction tolerances.
    compaction: CompactionTolerances,
    /// The absolute tolerance of each unknown.
    tolerances: Vec<f64>,
    /// Whether the last assembly read a jump.
    jump_read: bool,
}

impl Assembly {
    /// Keeps the whole state and leaves the assembly as it is for an analysis, which starts from the limits, the
    /// histories and the watches of the last accepted solution; its trace records and warnings are its own. Taken before the
    /// analysis builds a solver: reading the pattern of a matrix calls the devices.
    pub fn set_aside(&mut self) -> AnalysisMark {
        let Assembly { plan: _, table_key: _, slots, param_slots: _, equal: _, written, previous, state, discrete_revision, traces, warnings, iteration, stage, compaction, tolerances, jump_read, noise_analysis: _, workers: _, pass: _, parts: _, forks: _ } = self;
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
            tolerances: tolerances.clone(),
            jump_read: *jump_read,
        }
    }

    /// Puts back what `set_aside` kept, byte for byte; no device is called.
    pub fn put_back(&mut self, mark: AnalysisMark) {
        let AnalysisMark { slots, written, previous, state, discrete_revision, traces, warnings, iteration, stage, compaction, tolerances, jump_read } = mark;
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
