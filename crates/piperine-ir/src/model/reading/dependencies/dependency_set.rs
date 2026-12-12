//! The answer of a dependency query: the sorted sources a target reads.

use super::SiteIndex;
use crate::model::ValueEnvironment;

/// A dependency set. Fields come in the fixed order nodes, params, environment reads, `limit`
/// sites, `ac_stim` sites; each is sorted by index (environment reads in `ValueEnvironment` order) and holds
/// no duplicate.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dependencies {
    /// Body nodes probed, by index (`Body::nodes`); ground is not a node.
    pub nodes: Vec<u32>,
    /// Params read, by index (`Body::params`).
    pub params: Vec<u32>,
    /// Environment values read by the target.
    pub environment: Vec<ValueEnvironment>,
    /// Limit sites whose outputs the target reads, by body index.
    pub limits: Vec<SiteIndex>,
    /// Stimulus sites the target reads, by body index.
    pub stimuli: Vec<SiteIndex>,
    /// Delay sites whose output (`Expression::Delay`) is read, by index (`Body::delays`).
    pub delays: Vec<u32>,
    /// Convolution sites whose output (`Expression::Convolution`) is read, by index (`Body::convolutions`).
    pub convolutions: Vec<u32>,
    /// Last-accepted sites whose output (`Expression::LastAccepted`) is read, by index (`Body::last_accepted`).
    pub last_accepted: Vec<u32>,
    /// Noise sources whose value (`Expression::Noise`) is read, by index (`Body::noise_sources`).
    pub noise_sources: Vec<u32>,
    /// Session parameters read (`Expression::SessionParameter`), by index (`Body::session_parameters`).
    pub session_parameters: Vec<u32>,
}
