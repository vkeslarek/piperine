//! The fusion plan of a design (`digital-performance` DP-P5, design.md §8.1): which placed instances run as
//! one fused unit instead of one device each, grouped into domains. It reads the `Ir` and the body plans and
//! writes neither: the POM and the IR keep what the author wrote, and every fused, flattened or ordered
//! structure lives in the side table this module builds.
//!
//! - `exclusion`: which instances may be fused, and why each one left out is left out;
//! - `nets`: what each instance reads, defines, commits and watches; `grouping`: the candidates grouped into domains;
//! - `state`: the edge of a domain and the flat layout of its own nets; `order`: the static order of its definitions,
//!   its schedule as runs of one kernel, and the sites of its records; `stability`: whether a domain is closed;
//! - `mode`: whether a domain runs every definition at every evaluation or only those whose reads moved (DP-P6);
//! - `unit`: a domain as one device shape and the net of each of its ports;
//! - `frames`: the unit the code of each operator is merged into;
//! - here: `FusionPlan`, the steps assembled per domain, and `FusionReport`, what a run prints of it.

mod exclusion;
mod frames;
mod grouping;
mod mode;
mod nets;
mod order;
mod stability;
mod state;
mod unit;

pub use exclusion::{FusionCandidates, FusionExclusion, InstanceStanding};
pub use frames::{FrameUnit, MergedFrame, MergedFrames};
pub use grouping::{DomainGrouping, FusedDomain};
pub use mode::{DomainMode, FusionMode, FusionModeRequest, ModeRule};
pub use order::{FusedCommitSite, FusedOrder, FusedSchedule, FusedSite, FusedSites, ScheduleRun};
pub use nets::{DesignNets, FunctionNets, FusedNet, FusionInputs, InstanceNets, NetUsage};
pub use stability::{InputStability, LiteralDelay};
pub use unit::{FusedUnitPins, FusedUnitPlan, GlobalPin, UnitPinBinding, ValuePin};
pub use state::{BoundaryInput, BoundaryOutput, BoundarySource, FusedBoundary, FusedSlot, FusedState, MemberReaction, ReadAspects, SlotWriter, StateByte};

use std::collections::BTreeSet;

use piperine_ir::{InstanceId, Ir};

use crate::plan::BodyPlan;

/// One fused domain and every table built for it (design.md §8.1 step 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusedDomainPlan {
    /// Its members and outside triggers.
    pub domain: FusedDomain,
    /// Its internal nets and what crosses its edge.
    pub boundary: FusedBoundary,
    /// The layout of its own nets.
    pub state: FusedState,
    /// Its definitions in static order.
    pub order: FusedOrder,
    /// Its kernels as runs over consecutive members.
    pub schedule: FusedSchedule,
    /// The sites of its records.
    pub sites: FusedSites,
    /// Whether it is closed, and the inputs that keep it from being.
    pub stability: InputStability,
    /// The mode its rule chose, with the figures it chose it by.
    pub mode: DomainMode,
}

impl FusedDomainPlan {
    /// The tables of `domain`.
    fn of(inputs: &FusionInputs<'_>, domain: FusedDomain) -> FusedDomainPlan {
        let boundary = FusedBoundary::of(inputs, &domain);
        let order = FusedOrder::of(inputs.usage, &domain);
        let state = FusedState::of(inputs, &domain, &boundary, &order.definitions);
        let schedule = FusedSchedule::of(inputs, &domain, &order);
        let sites = FusedSites::of(inputs, &domain, &boundary);
        let stability = InputStability::of(inputs, &boundary);
        let mode = ModeRule::of(inputs.ir, &domain, &state);
        FusedDomainPlan { domain, boundary, state, order, schedule, sites, stability, mode }
    }
}

/// The fusion plan of a design: its domains, and the standing of every instance. A side table: it reads the IR and the
/// body plans and writes neither.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusionPlan {
    /// The domains, in the order of their smallest member.
    pub domains: Vec<FusedDomainPlan>,
    /// Where each instance stands: fused, left out and why, or inert.
    pub standings: FusionCandidates,
    /// What each instance does with the nets.
    pub usage: NetUsage,
    /// The unit the code of each operator runs in.
    pub frames: MergedFrames,
    /// What the design does with each net.
    pub nets: DesignNets,
}

impl FusionPlan {
    /// The plan of `ir`, its bodies planned by `plans` (by body index; `None` for a body with nothing to run). The same
    /// design gives the same plan.
    pub fn of(ir: &Ir, plans: &[Option<BodyPlan>]) -> FusionPlan {
        FusionPlan::leaving(ir, plans, &[])
    }

    /// The plan of `ir` with each instance of `left` left out for its reason before the domains are grouped: a member
    /// whose unit the printer refused stays on the event engine, and the domains are grouped again without it.
    pub fn leaving(ir: &Ir, plans: &[Option<BodyPlan>], left: &[(InstanceId, FusionExclusion)]) -> FusionPlan {
        let usage = NetUsage::of(ir, plans);
        let mut standings = FusionCandidates::of(ir, plans);
        for (instance, exclusion) in left {
            standings.leave(*instance, exclusion.clone());
        }
        let grouped = DomainGrouping::of(ir, &usage, &mut standings);
        let nets = DesignNets::of(ir, plans, &usage);
        let inputs = FusionInputs { ir, plans, usage: &usage, nets: &nets };
        let domains: Vec<FusedDomainPlan> = grouped.into_iter().map(|domain| FusedDomainPlan::of(&inputs, domain)).collect();
        let frames = MergedFrames::of(ir, &domains, &standings);
        FusionPlan { domains, standings, usage, frames, nets }
    }

    /// The unit of domain `domain` of this plan, made from the design `ir` and the body plans `plans` it was made of;
    /// refused when its shape does not freeze, or past the last domain.
    pub fn unit(&self, ir: &Ir, plans: &[Option<BodyPlan>], domain: usize) -> Result<FusedUnitPlan, crate::error::PlanError> {
        let held = self.domains.get(domain).ok_or_else(|| crate::error::PlanError::new("fusion plan", format!("domain {domain} of {}", self.domains.len())))?;
        FusedUnitPlan::of(&FusionInputs { ir, plans, usage: &self.usage, nets: &self.nets }, held)
    }

    /// Of the domains `refused` (their indices, in order) of this plan of `ir`, planned by `plans` and grouped without
    /// `left`, those that may all be left at once with the plan that leaving them one by one would give. Domains no
    /// chain of nets joins never change each other. Within a set that nets join, leaving a domain changes another only
    /// by letting back an instance a rule of the grouping had left out: a set with none lets all its refused domains go,
    /// a set with one the first.
    pub fn left_together(&self, ir: &Ir, plans: &[Option<BodyPlan>], left: &[(InstanceId, FusionExclusion)], refused: &[usize]) -> Vec<usize> {
        let asked = FusionCandidates::of(ir, plans);
        let ours: BTreeSet<InstanceId> = left.iter().map(|(instance, _)| *instance).collect();
        let held_back: BTreeSet<usize> = asked
            .candidates()
            .into_iter()
            .filter(|instance| *self.standings.standing(*instance) != InstanceStanding::Candidate && !ours.contains(instance))
            .map(|instance| self.nets.component(instance))
            .collect();
        let mut taken = BTreeSet::new();
        let together = |domain: &usize| {
            let first = self.domains.get(*domain).and_then(|held| held.domain.members.first());
            first.map(|member| self.nets.component(*member)).is_some_and(|set| taken.insert(set) || !held_back.contains(&set))
        };
        refused.iter().copied().filter(together).collect()
    }

    /// The mode each domain runs in under `request`, in plan order: its rule's choice, or the mode forced on all.
    pub fn modes(&self, request: FusionModeRequest) -> Vec<FusionMode> {
        self.domains.iter().map(|domain| request.mode(domain.mode.mode)).collect()
    }

        /// What a run prints of the plan.
    pub fn report(&self, ir: &Ir) -> FusionReport {
        let path = |id: piperine_ir::InstanceId| ir.instance(id).path().to_string();
        let domains = self.domains.iter().map(|d| DomainReport { members: d.domain.members.iter().map(|m| path(*m)).collect(), closed: d.stability.is_closed(), unstable: d.stability.unstable.clone(), mode: d.mode }).collect();
        let left = self.standings.left().into_iter().map(|(id, exclusion)| (path(id), exclusion.clone())).collect();
        FusionReport { domains, left }
    }
}

/// One domain as the report prints it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DomainReport {
    /// The members' paths.
    pub members: Vec<String>,
    /// Whether it is closed: its later passes run inside one call.
    pub closed: bool,
    /// The inputs that keep it from being closed; empty when it is closed.
    pub unstable: Vec<String>,
    /// The mode its rule chose, and why.
    pub mode: DomainMode,
}

/// What a run prints of its fusion plan: each domain, closed or the inputs that keep it open, and each instance left
/// out with its reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusionReport {
    /// The domains, in plan order.
    pub domains: Vec<DomainReport>,
    /// Each instance left out, by path, with its reason, in instance order.
    pub left: Vec<(String, FusionExclusion)>,
}

impl FusionReport {
    /// The report as lines of text.
    pub fn text(&self) -> String {
        let mut lines: Vec<String> = Vec::new();
        for (index, domain) in self.domains.iter().enumerate() {
            let standing = if domain.closed { "closed".to_string() } else { format!("not closed: {}", domain.unstable.join(", ")) };
            lines.push(format!("domain {}: {} ({standing}) {}", index + 1, domain.members.join(", "), domain.mode.text()));
        }
        lines.extend(self.left.iter().map(|(path, exclusion)| format!("left out: {path}: {}", exclusion.text())));
        lines.join("\n")
    }
}
