//! The memo of a body's dependency walk and the result the walk gives.

use std::sync::OnceLock;

use super::Sources;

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
    pub(super) derivative_states: Vec<Sources>,
    pub(super) derivative_abstols: Vec<Sources>,
    pub(super) delay_inputs: Vec<Sources>,
    pub(super) delay_times: Vec<Sources>,
    pub(super) delay_maxima: Vec<Sources>,
    /// Per convolution site: its input, second integral, steady gain, response and two tolerances.
    pub(super) convolutions: Vec<[Sources; 6]>,
    /// Per last-accepted site: what its input reads.
    pub(super) last_accepted_inputs: Vec<Sources>,
    pub(super) noise_densities: Vec<Sources>,
    pub(super) traces: Vec<Sources>,
    /// Per observable `let` (`Body::observables`): what its value reads.
    pub(super) observables: Vec<Sources>,
}
