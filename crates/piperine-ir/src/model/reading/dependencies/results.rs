//! The memo of a body's dependency walk and the result the walk gives.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use super::Sources;
use crate::model::{HistoryRole, HistorySiteId};

/// The memo of a body's dependency walk. It is derived data: it never takes part in equality,
/// cloning or serialization, so an IR compares, clones and round-trips the same whether or not
/// it has been asked.
#[derive(Debug, Default)]
pub(crate) struct DependenciesMemo(pub(super) OnceLock<BodyDependencies>);

impl Clone for DependenciesMemo {
    fn clone(&self) -> Self {
        DependenciesMemo::default()
    }
}

impl PartialEq for DependenciesMemo {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The result of one body walk, one entry per branch, site and param.
#[derive(Debug)]
pub(crate) struct BodyDependencies {
    pub(super) flow: Vec<Sources>,
    pub(super) charge: Vec<Sources>,
    /// Per branch: what flows into its direct sum, without the reads of the statements that only run with it: the reads its
    /// partials are taken against.
    pub(super) flow_partials: Vec<Sources>,
    /// Per branch: what flows into its charge sum, the same way.
    pub(super) charge_partials: Vec<Sources>,
    /// Per `limit` site: what flows into its input, the same way.
    pub(super) limit_partials: Vec<Sources>,
    /// Per history site: what flows into its input, the same way.
    pub(super) history_partials: BTreeMap<HistorySiteId, Sources>,
    pub(super) affine: Vec<bool>,
    pub(super) limits: Vec<Sources>,
    pub(super) stimuli: Vec<Sources>,
    pub(super) checks: Vec<Sources>,
    pub(super) drives: Vec<Sources>,
    pub(super) drive_afters: Vec<Sources>,
    pub(super) guards: Vec<Sources>,
    pub(super) crosses: Vec<Sources>,
    pub(super) times: Vec<Sources>,
    pub(super) reactions: Vec<Sources>,
    pub(super) caps: Vec<Sources>,
    pub(super) ttols: Vec<Sources>,
    pub(super) etols: Vec<Sources>,
    /// Per history site and role of its operator: what the argument reads; nothing for a role the site gives no argument.
    pub(super) histories: BTreeMap<(HistorySiteId, HistoryRole), Sources>,
    pub(super) noise_densities: Vec<Sources>,
    pub(super) traces: Vec<Sources>,
    /// What the statements that hold a `panic` read.
    pub(super) faults: Sources,
    /// Per observable `let` (`Body::observables`): what its value reads.
    pub(super) observables: Vec<Sources>,
}
