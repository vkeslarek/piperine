//! What an analysis at the last instant of a transient must leave of the assembly: everything (`docs/spec` part V §16.4
//! rule 2). A snapshot undoes a rejected step, which is solved again; this mark undoes solves that never belonged to the
//! run, so it also keeps the discrete slots, the last evaluation of every function (the flow of a term is read from it),
//! the stage those evaluations belong to and the trace records and warnings not yet drained.
//!
//! Both sides of the exchange name every field of the assembly: a field added to it does not compile until it is placed
//! here.

use std::sync::Arc;

use super::assembly::InstanceState;
use super::convolution::CompactionTolerances;
use super::ddt::DdtStage;
use super::watch::{RestTolerances, RunWarning, TraceRecord};

/// The whole mutable state of an assembly, taken by `Assembly::set_aside` for `Assembly::put_back`.
#[derive(Debug)]
pub struct AnalysisMark {
    /// The bytes of each discrete slot.
    pub(in crate::device) slots: Vec<Arc<[u8]>>,
    /// Whether the discrete side has written each slot.
    pub(in crate::device) written: Vec<bool>,
    /// The bytes each slot held before its last change.
    pub(in crate::device) previous: Vec<Arc<[u8]>>,
    /// Per instance: the last call of every function, the limits, the histories of the terms and the watches.
    pub(in crate::device) state: Vec<InstanceState>,
    /// The revision of the slots, which the functions of `state` hold theirs against.
    pub(in crate::device) discrete_revision: u64,
    /// The trace records not yet drained.
    pub(in crate::device) traces: Vec<TraceRecord>,
    /// The warnings not yet drained.
    pub(in crate::device) warnings: Vec<RunWarning>,
    /// The Newton iterations since the last converged solve.
    pub(in crate::device) iteration: u64,
    /// The transient stage of the last assembly.
    pub(in crate::device) stage: Option<DdtStage>,
    /// The run's compaction tolerances.
    pub(in crate::device) compaction: CompactionTolerances,
    /// The run's tolerances a delayed value is at rest by.
    pub(in crate::device) rest: RestTolerances,
    /// The absolute tolerance of each unknown.
    pub(in crate::device) tolerances: Vec<f64>,
    /// Whether the last assembly read a jump.
    pub(in crate::device) jump_read: bool,
}
