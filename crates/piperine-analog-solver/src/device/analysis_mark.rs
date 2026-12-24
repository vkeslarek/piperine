//! What an analysis at the last instant of a transient must leave of the assembly: everything (`docs/spec` part V §16.4
//! rule 2). A snapshot undoes a rejected step, which is solved again; this mark undoes solves that never belonged to the
//! run, so it also keeps the discrete slots, the last evaluation of every function (the flow of a term is read from it),
//! the stage those evaluations belong to and the trace records and warnings not yet drained.
//!
//! Both sides of the exchange name every field of the assembly: a field added to it does not compile until it is placed
//! here.

use super::assembly::InstanceState;
use super::convolution::CompactionTolerances;
use super::ddt::DdtStage;
use super::watch::{RunWarning, TraceRecord};

/// The whole mutable state of an assembly, taken by `Assembly::set_aside` for `Assembly::put_back`.
#[derive(Debug)]
pub struct AnalysisMark {
    /// The bytes of each discrete slot.
    pub(crate) slots: Vec<Vec<u8>>,
    /// Whether the discrete side has written each slot.
    pub(crate) written: Vec<bool>,
    /// The bytes each slot held before its last change.
    pub(crate) previous: Vec<Vec<u8>>,
    /// Per instance: the last call of every function, the limits, the histories of the terms and the watches.
    pub(crate) state: Vec<InstanceState>,
    /// The reads of the last function called.
    pub(crate) scratch: Vec<u8>,
    /// The trace records not yet drained.
    pub(crate) traces: Vec<TraceRecord>,
    /// The warnings not yet drained.
    pub(crate) warnings: Vec<RunWarning>,
    /// The Newton iterations since the last converged solve.
    pub(crate) iteration: u64,
    /// The transient stage of the last assembly.
    pub(crate) stage: Option<DdtStage>,
    /// The run's compaction tolerances.
    pub(crate) compaction: CompactionTolerances,
    /// Whether the last assembly read a jump.
    pub(crate) jump_read: bool,
}
