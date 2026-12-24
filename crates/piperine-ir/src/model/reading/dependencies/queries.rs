//! The dependency queries of a [`Body`]: what a target reads, and whether a branch is affine.

use std::collections::BTreeSet;

use crate::reading::Body;
use crate::model::EventSource;

use super::walk::DependencyWalk;
use super::{BodyDependencies, BranchIndex, Dependencies, Sources, DependencyTarget};

impl<'a> Body<'a> {
    /// What `target` reads, through locals and function calls. A target out of range of the
    /// body panics, as a handle given an id out of range does.
    pub fn dependencies(&self, target: DependencyTarget) -> Dependencies {
        self.sources_of(target).to_dependencies()
    }

    /// The carriers `target` reads, by index (`Body::carriers`), sorted, through locals and
    /// function calls: the discrete part of its dependency set.
    pub fn carrier_reads(&self, target: DependencyTarget) -> Vec<u32> {
        self.sources_of(target).carriers.iter().copied().collect()
    }

    /// The branches whose flow `target` reads (`Expression::Flow`), by index (`Body::branches`),
    /// sorted, through locals and function calls: the flow part of its dependency set.
    pub fn flow_reads(&self, target: DependencyTarget) -> Vec<u32> {
        self.sources_of(target).flows.iter().copied().collect()
    }

    /// The constant elements of array carriers whose value `target` reads (`mem[3]`), as
    /// `(carrier, element)`, sorted: a run-time index reads the whole carrier (`carrier_reads`).
    pub fn element_reads(&self, target: DependencyTarget) -> Vec<(u32, u64)> {
        self.sources_of(target).elements.iter().copied().collect()
    }

    /// The constant elements whose previous value `target` reads (`mem[3].prev()`), sorted.
    pub fn element_previous_reads(&self, target: DependencyTarget) -> Vec<(u32, u64)> {
        self.sources_of(target).element_previous.iter().copied().collect()
    }

    /// The constant elements whose `changed` byte `target` reads (`mem[3].changed()`), sorted.
    pub fn element_changed_reads(&self, target: DependencyTarget) -> Vec<(u32, u64)> {
        self.sources_of(target).element_changed.iter().copied().collect()
    }

    /// The array carriers whose `changed` byte `target` reads at a run-time element, sorted.
    pub fn whole_changed_reads(&self, target: DependencyTarget) -> Vec<u32> {
        self.sources_of(target).whole_changed.iter().copied().collect()
    }

    /// The carriers whose previous value (`Expression::Previous`) `target` reads, by index
    /// (`Body::carriers`), sorted, through locals and function calls. A read of a previous value
    /// is not in `carrier_reads`: it reads the carrier's `PREVIOUS` and not its value.
    pub fn previous_reads(&self, target: DependencyTarget) -> Vec<u32> {
        self.sources_of(target).previous.iter().copied().collect()
    }

    /// The resolved carriers whose `others()` (`Expression::Others`) `target` reads, by index (`Body::carriers`), sorted,
    /// through locals and function calls.
    pub fn others_reads(&self, target: DependencyTarget) -> Vec<u32> {
        self.sources_of(target).others.iter().copied().collect()
    }

    /// The carriers `target` reads as the drives of an `Expression::Resolve`, by index (`Body::carriers`), sorted: a resolver
    /// body's drive carriers, whose pins hold the driven type followed by the `driving` byte.
    pub fn resolve_drive_reads(&self, target: DependencyTarget) -> Vec<u32> {
        self.sources_of(target).resolve_drives.iter().copied().collect()
    }

    /// Every dependency query of the body, one of each kind of [`DependencyTarget`] for each thing the body has of it: what a shape has
    /// pins for is what some query here reads, so a kind left out is a read no pin is made for.
    pub fn targets(&self) -> Vec<DependencyTarget> {
        let each = |count: usize, targets: fn(u32) -> Vec<DependencyTarget>| (0..count as u32).flat_map(targets);
        let bound_steps = self.analog().unwrap_or(&[]).iter().filter_map(|s| match self.ir().statement(*s) {
            crate::model::Statement::BoundStep { site, .. } => Some(DependencyTarget::BoundStep(*site)),
            _ => None,
        });
        each(self.branches().len(), |i| vec![DependencyTarget::Flow(i), DependencyTarget::Charge(i)])
            .chain(each(self.limits().len(), |i| vec![DependencyTarget::Limit(i)]))
            .chain(each(self.stimuli().len(), |i| vec![DependencyTarget::Stimulus(i)]))
            .chain(each(self.params().len(), |i| vec![DependencyTarget::Check(i)]))
            .chain(each(self.drives().len(), |i| vec![DependencyTarget::Drive(i), DependencyTarget::DriveAfter(i)]))
            .chain(each(self.events().len(), Self::targets_of_event))
            .chain(each(self.reactions().len(), |i| vec![DependencyTarget::Reaction(i)]))
            .chain(bound_steps)
            .chain(each(self.derivatives().len(), |i| vec![DependencyTarget::Derivative(i), DependencyTarget::DerivativeAbstol(i)]))
            .chain(each(self.delays().len(), |i| vec![DependencyTarget::DelayInput(i), DependencyTarget::DelayTime(i), DependencyTarget::DelayMaximum(i)]))
            .chain(each(self.last_accepted().len(), |i| vec![DependencyTarget::LastAcceptedInput(i)]))
            .chain(each(self.convolutions().len(), Self::targets_of_convolution))
            .chain(each(self.noise_sources().len(), |i| vec![DependencyTarget::NoiseDensity(i)]))
            .chain(each(self.traces().len(), |i| vec![DependencyTarget::Trace(i)]))
            .chain(each(self.observables().len(), |i| vec![DependencyTarget::Observable(i)]))
            .chain([DependencyTarget::Fault])
            .collect()
    }

    /// The queries of the event `event`: its guard, what it crosses and to which tolerances, and its time.
    fn targets_of_event(event: u32) -> Vec<DependencyTarget> {
        vec![DependencyTarget::Guard(event), DependencyTarget::Cross(event), DependencyTarget::At(event), DependencyTarget::Ttol(event), DependencyTarget::Etol(event)]
    }

    /// The queries of the convolution site `site`: its input, what its closures read and its tolerances.
    fn targets_of_convolution(site: u32) -> Vec<DependencyTarget> {
        vec![
            DependencyTarget::ConvolutionInput(site),
            DependencyTarget::ConvolutionSecondIntegral(site),
            DependencyTarget::ConvolutionSteady(site),
            DependencyTarget::ConvolutionResponse(site),
            DependencyTarget::ConvolutionRelativeTolerance(site),
            DependencyTarget::ConvolutionAbsoluteTolerance(site),
        ]
    }

    /// The carriers some query of the body reads as the drives of a `resolve`, by index, sorted: the pins that hold a
    /// drive net's layout.
    pub fn resolve_drive_carriers(&self) -> Vec<u32> {
        let mut carriers: Vec<u32> = self.targets().into_iter().flat_map(|target| self.resolve_drive_reads(target)).collect();
        carriers.sort_unstable();
        carriers.dedup();
        carriers
    }

    /// The params whose previous value (`Expression::ParamPrevious`) `target` reads, by index
    /// (`Body::params`), sorted, through locals and function calls.
    pub fn param_previous_reads(&self, target: DependencyTarget) -> Vec<u32> {
        self.sources_of(target).param_previous.iter().copied().collect()
    }

    /// The params whose `changed` event (`EventSource::ParamChanged`) `target` reads through
    /// `Expression::Fired`, by index (`Body::params`), sorted and without repeats.
    /// Kept for a host that lists the param changes a body reacts to (`tests/structure.rs`).
    pub fn param_changes(&self, target: DependencyTarget) -> Vec<u32> {
        let events = self.events();
        let params: BTreeSet<u32> = self
            .fired_reads(target)
            .into_iter()
            .filter_map(|e| match events.get(e as usize).map(|event| &event.source) {
                Some(EventSource::ParamChanged(p)) => Some(*p),
                _ => None,
            })
            .collect();
        params.into_iter().collect()
    }

    /// The derivative sites whose rate (`Expression::Derivative`) `target` reads, by index
    /// (`Body::derivatives`), sorted, through locals and function calls.
    pub fn derivative_reads(&self, target: DependencyTarget) -> Vec<u32> {
        self.sources_of(target).derivatives.iter().copied().collect()
    }

    /// The session parameters `target` reads (`Expression::SessionParameter`), by index
    /// (`Body::session_parameters`), sorted, through locals and function calls.
    pub fn session_parameter_reads(&self, target: DependencyTarget) -> Vec<u32> {
        self.sources_of(target).session_parameters.iter().copied().collect()
    }

    /// The noise sources whose value (`Expression::Noise`) `target` reads, by index
    /// (`Body::noise_sources`), sorted, through locals and function calls.
    pub fn noise_reads(&self, target: DependencyTarget) -> Vec<u32> {
        self.sources_of(target).noises.iter().copied().collect()
    }

    /// The convolution sites whose output (`Expression::Convolution`) `target` reads, by index
    /// (`Body::convolutions`).
    pub fn convolution_reads(&self, target: DependencyTarget) -> Vec<u32> {
        self.sources_of(target).convolutions.iter().copied().collect()
    }

    /// The last-accepted sites whose output (`Expression::LastAccepted`) `target` reads, by index
    /// (`Body::last_accepted`).
    pub fn last_accepted_reads(&self, target: DependencyTarget) -> Vec<u32> {
        self.sources_of(target).last_accepted.iter().copied().collect()
    }

    /// The delay sites whose output (`Expression::Delay`) `target` reads, by index (`Body::delays`),
    /// sorted, through locals and function calls.
    pub fn delay_reads(&self, target: DependencyTarget) -> Vec<u32> {
        self.sources_of(target).delays.iter().copied().collect()
    }

    /// The events whose `fired` byte `target` reads (`Expression::Fired`), by index (`Body::events`),
    /// sorted, through locals and function calls.
    pub fn fired_reads(&self, target: DependencyTarget) -> Vec<u32> {
        self.sources_of(target).fired.iter().copied().collect()
    }

    /// What flows into `target`, the reads its partials are taken against: for a branch's flow or charge and the
    /// input of a `limit`, derivative, delay, convolution or last-accepted site, its `dependencies` without the reads of the statements of the `analog` block that only run with it (a statement
    /// kept whole for one local runs every arm, but an arm that feeds another branch moves nothing into this one); for any other
    /// target, its `dependencies`.
    pub fn partial_dependencies(&self, target: DependencyTarget) -> Dependencies {
        self.partial_sources_of(target).to_dependencies()
    }

    /// The branches whose flow flows into `target` (`partial_dependencies`), sorted.
    pub fn partial_flow_reads(&self, target: DependencyTarget) -> Vec<u32> {
        self.partial_sources_of(target).flows.iter().copied().collect()
    }

    /// The derivative sites whose rate flows into `target` (`partial_dependencies`), sorted.
    pub fn partial_derivative_reads(&self, target: DependencyTarget) -> Vec<u32> {
        self.partial_sources_of(target).derivatives.iter().copied().collect()
    }

    /// The sources that flow into `target` (`partial_dependencies`), by the memo of the body walk.
    fn partial_sources_of(&self, target: DependencyTarget) -> &'a Sources {
        let dependencies = self.body_dependencies();
        let (list, i, what) = match target {
            DependencyTarget::Flow(i) => (&dependencies.flow_partials, i, "branch"),
            DependencyTarget::Charge(i) => (&dependencies.charge_partials, i, "branch"),
            DependencyTarget::Limit(i) => (&dependencies.limit_partials, i, "limit site"),
            DependencyTarget::Derivative(i) => (&dependencies.derivative_partials, i, "derivative site"),
            DependencyTarget::DelayInput(i) => (&dependencies.delay_partials, i, "delay site"),
            DependencyTarget::ConvolutionInput(i) => (&dependencies.convolution_partials, i, "convolution site"),
            DependencyTarget::LastAcceptedInput(i) => (&dependencies.last_accepted_partials, i, "last-accepted site"),
            _ => return self.sources_of(target),
        };
        match list.get(i as usize) {
            Some(sources) => sources,
            None => panic!("body {}: {what} {i} out of range ({} in the body)", self.name(), list.len()),
        }
    }

    /// The sources of `target`, by the memo of the body walk.
    fn sources_of(&self, target: DependencyTarget) -> &'a Sources {
        let dependencies = self.body_dependencies();
        let convolution = |i: u32, part: usize| match dependencies.convolutions.get(i as usize) {
            Some(parts) => &parts[part],
            None => panic!("body {}: convolution site {i} out of range ({} in the body)", self.name(), dependencies.convolutions.len()),
        };
        let (list, i, what) = match target {
            DependencyTarget::ConvolutionInput(i) => return convolution(i, 0),
            DependencyTarget::ConvolutionSecondIntegral(i) => return convolution(i, 1),
            DependencyTarget::ConvolutionSteady(i) => return convolution(i, 2),
            DependencyTarget::ConvolutionResponse(i) => return convolution(i, 3),
            DependencyTarget::ConvolutionRelativeTolerance(i) => return convolution(i, 4),
            DependencyTarget::ConvolutionAbsoluteTolerance(i) => return convolution(i, 5),
            DependencyTarget::Fault => return &dependencies.faults,
            DependencyTarget::Flow(i) => (&dependencies.flow, i, "branch"),
            DependencyTarget::Charge(i) => (&dependencies.charge, i, "branch"),
            DependencyTarget::Limit(i) => (&dependencies.limits, i, "limit site"),
            DependencyTarget::Stimulus(i) => (&dependencies.stimuli, i, "ac_stim site"),
            DependencyTarget::Check(i) => (&dependencies.checks, i, "param"),
            DependencyTarget::Drive(i) => (&dependencies.drives, i, "drive"),
            DependencyTarget::DriveAfter(i) => (&dependencies.drive_afters, i, "drive"),
            DependencyTarget::Guard(i) => (&dependencies.guards, i, "event"),
            DependencyTarget::Cross(i) => (&dependencies.crosses, i, "event"),
            DependencyTarget::At(i) => (&dependencies.times, i, "event"),
            DependencyTarget::Reaction(i) => (&dependencies.reactions, i, "reaction"),
            DependencyTarget::BoundStep(i) => (&dependencies.caps, i, "bound_step site"),
            DependencyTarget::Ttol(i) => (&dependencies.ttols, i, "event"),
            DependencyTarget::Etol(i) => (&dependencies.etols, i, "event"),
            DependencyTarget::Derivative(i) => (&dependencies.derivative_states, i, "derivative site"),
            DependencyTarget::DerivativeAbstol(i) => (&dependencies.derivative_abstols, i, "derivative site"),
            DependencyTarget::DelayInput(i) => (&dependencies.delay_inputs, i, "delay site"),
            DependencyTarget::DelayTime(i) => (&dependencies.delay_times, i, "delay site"),
            DependencyTarget::DelayMaximum(i) => (&dependencies.delay_maxima, i, "delay site"),
            DependencyTarget::LastAcceptedInput(i) => (&dependencies.last_accepted_inputs, i, "last-accepted site"),
            DependencyTarget::NoiseDensity(i) => (&dependencies.noise_densities, i, "noise source"),
            DependencyTarget::Trace(i) => (&dependencies.traces, i, "trace site"),
            DependencyTarget::Observable(i) => (&dependencies.observables, i, "observable"),
        };
        match list.get(i as usize) {
            Some(sources) => sources,
            None => panic!("body {}: {what} {i} out of range ({} in the body)", self.name(), list.len()),
        }
    }

    /// Whether every direct addend contributed to `branch` is affine in the node potentials: every
    /// probe reaches the sum only through `+`, `-`, unary `-`, and `*` or `/` by an expression
    /// that reads no probe and no `limit` site. A branch with no direct addend is affine.
    pub fn is_affine(&self, branch: BranchIndex) -> bool {
        let dependencies = self.body_dependencies();
        match dependencies.affine.get(branch as usize) {
            Some(affine) => *affine,
            None => panic!("body {}: branch {branch} out of range ({} in the body)", self.name(), dependencies.affine.len()),
        }
    }

    /// The memoized dependency walk of this body: made on first use.
    fn body_dependencies(&self) -> &'a BodyDependencies {
        let ir = self.ir();
        let data = &ir.bodies[self.id().index()];
        data.dependencies.0.get_or_init(|| DependencyWalk::body(ir, data))
    }
}
