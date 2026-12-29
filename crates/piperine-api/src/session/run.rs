//! What one analysis run holds: the session it runs for, the circuit to run it on and where the
//! solver's observations go. Each family of analyses has its own runner over this state
//! (`operating_point`, `sweep`, `frequency`, `small_signal`, `periodic`, `sensitivity`,
//! `scattering`). A transient lives between two calls of its host, and has a state of its own
//! (`transient`).

use std::sync::Arc;

use piperine_ir::Ir;
use piperine_solver::prelude::CircuitInstance;

use super::Session;
use super::row_feed::RowFeed;
use crate::held::Held;
use crate::record::RecordDelivery;

/// The state every runner takes: one analysis of one session.
pub(super) struct AnalysisRun<'s> {
    /// The session whose request this run answers.
    pub(super) session: &'s mut Session,
    /// The circuit the analysis runs on.
    pub(super) circuit: CircuitInstance,
    /// Where the solver's observations go.
    pub(super) delivery: Box<RecordDelivery<'s>>,
    /// The design, which a fault names its model by.
    pub(super) design: Arc<Ir>,
    /// The params `print` names that no net holds, with their values.
    pub(super) held: Vec<Held>,
    /// Where the rows go as they are made.
    pub(super) rows: RowFeed<'s>,
}
