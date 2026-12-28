//! Lowering of analog code (§14): [`AnalogLowering`] and the state it keeps.

mod analysis_constants;
mod blocks;
pub(super) mod branches;
mod branch_flows;
mod flow_order;
mod contribute;
pub(super) mod contributed_signals;
pub(super) mod core_sites;
mod convolutions;
mod delays;
mod derivatives;
pub(super) mod explicit_elements;
pub(super) mod explicit_nodes;
pub(in crate::elaboration) mod explicit_readers;
pub(super) mod expansion;
pub(super) mod histories;
pub(super) mod host_sources;
mod idle_sites;
mod inflow;
mod instance_results;
pub(super) mod intrinsic_reach;
mod last_accepted;
mod local_versions;
pub(in crate::elaboration) mod loop_passes;
mod loop_rule;
mod looped_steps;
mod multiplicity;
mod nature;
mod nested_versions;
pub(super) mod node_choice;
pub(crate) mod probe_choices;
pub(super) mod observables;
mod record_order;
pub(super) mod optional_nodes;
mod statement_parts;
mod noise;
mod partial;
mod placement_inputs;
mod probe_flow;
pub(super) mod selectors;
mod session;
pub(super) mod signal_flow;
mod signal_values;
pub(in crate::elaboration) mod site_inputs;
pub(super) mod site_shadow;
pub(super) mod site_uses;
pub(super) mod state;
pub(super) mod symbolic;
pub(super) mod unroll;
mod published_lets;

use std::ops::{Deref, DerefMut};

use super::elaborator::Elaboration;

/// Lowers analog code (§14): the owner of the methods of `elaboration/analog/`. It borrows the whole run: analog code is value code with branches, sites and operators around it.
pub(in crate::elaboration) struct AnalogLowering<'e, 'd, 't> {
    /// The run this view lowers through.
    elaboration: &'e mut Elaboration<'d, 't>,
}

impl<'e, 'd, 't> AnalogLowering<'e, 'd, 't> {
    /// The analog lowering of `elaboration`.
    pub(in crate::elaboration) fn new(elaboration: &'e mut Elaboration<'d, 't>) -> Self {
        AnalogLowering { elaboration }
    }
}

impl<'d, 't> Deref for AnalogLowering<'_, 'd, 't> {
    type Target = Elaboration<'d, 't>;

    /// The run the view lowers through: what is no concern of its own (reporting, emitting, the other concerns) is asked of it.
    fn deref(&self) -> &Elaboration<'d, 't> {
        self.elaboration
    }
}

impl<'d, 't> DerefMut for AnalogLowering<'_, 'd, 't> {
    /// The run the view lowers through, for writing.
    fn deref_mut(&mut self) -> &mut Elaboration<'d, 't> {
        self.elaboration
    }
}
