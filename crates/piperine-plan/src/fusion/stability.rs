//! `InputStability` (design.md §8.4, "Closed"): whether each boundary input of a domain changes only at an instant's
//! first microstep. A domain whose inputs are all stable is closed: its later passes run inside one call. A commit
//! with a literal delay lands at a first microstep only when the delay is a tick or more: a positive delay that rounds
//! to no tick is the next microstep (part V §15 T3). The tick is the session's, which the plan does not know, so the
//! stability names the shortest delay it rests on (`least_delay`) and the bind holds the unit to one pass a call when
//! that delay is no tick.

use piperine_ir::InstanceId;

use crate::fusion::grouping::FusedDomain;
use crate::fusion::nets::{FusedNet, FusionInputs};
use crate::fusion::state::{BoundarySource, FusedBoundary};
use crate::plan::{BodyPlan, PlanMode, PlanTarget};

/// The boundary inputs of a domain that may change after an instant's first microstep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputStability {
    /// The names of the unstable inputs, in input order.
    pub unstable: Vec<String>,
    /// The shortest literal delay, in seconds, of a commit to an input net from outside the domain: what "lands at an
    /// instant's first microstep" rests on. `None` when no input is committed with a delay.
    pub least_delay: Option<LiteralDelay>,
}

/// A literal delay of a commit, in seconds. Two are equal when their bits are, so a plan that holds one is `Eq`.
#[derive(Clone, Copy, Debug)]
pub struct LiteralDelay(f64);

impl LiteralDelay {
    /// The delay in seconds.
    pub fn seconds(self) -> f64 {
        self.0
    }
}

impl PartialEq for LiteralDelay {
    fn eq(&self, other: &LiteralDelay) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for LiteralDelay {}

impl InputStability {
    /// The stability of each input of `boundary`. A param changes only by a host write; a net is stable when every
    /// writer outside the domain lands at an instant's first microstep: a commit whose `after` is a literal greater
    /// than 0 (`LATER`; of a tick or more, which the bind checks against `least_delay`), a `cross` watch of the analog
    /// boundary; or it has no writer (a host write). Any other writer, and any doubt (a definition, a delay that is an
    /// expression), is unstable.
    pub fn of(inputs: &FusionInputs<'_>, domain: &FusedDomain, boundary: &FusedBoundary) -> InputStability {
        let unstable = boundary
            .inputs
            .iter()
            .filter(|input| match input.source {
                BoundarySource::Param { .. } => false,
                BoundarySource::Net(net) => !Self::net_is_stable(inputs, domain, &net),
            })
            .map(|input| input.name.clone())
            .collect();
        let delays = boundary.inputs.iter().filter_map(|input| match input.source {
            BoundarySource::Param { .. } => None,
            BoundarySource::Net(net) => Self::least_delay_to(inputs, domain, &net),
        });
        InputStability { unstable, least_delay: delays.min_by(f64::total_cmp).map(LiteralDelay) }
    }

    /// The shortest literal delay of a commit to `net` by an instance outside `domain`.
    fn least_delay_to(inputs: &FusionInputs<'_>, domain: &FusedDomain, net: &FusedNet) -> Option<f64> {
        let outside = inputs.ir.instances().filter(|instance| !domain.holds(instance.id()));
        let delays = outside.filter_map(|instance| {
            let plan = inputs.plan_of(instance.id())?;
            let statements = plan.reactions().iter().flat_map(|reaction| reaction.statements.iter());
            statements.filter(|s| matches!(s.target, PlanTarget::Carrier(c) if FusedNet::of(instance, c) == *net)).filter_map(|s| s.min_after).min_by(f64::total_cmp)
        });
        delays.min_by(f64::total_cmp)
    }

    /// Whether the domain is closed: every input stable.
    pub fn is_closed(&self) -> bool {
        self.unstable.is_empty()
    }

    /// Whether every writer of `net` outside `domain` lands at an instant's first microstep.
    fn net_is_stable(inputs: &FusionInputs<'_>, domain: &FusedDomain, net: &FusedNet) -> bool {
        inputs.ir.instances().filter(|i| !domain.holds(i.id())).all(|instance| Self::writer_is_stable(inputs, instance.id(), net))
    }

    /// Whether `instance` writes `net` only at an instant's first microstep (or not at all): no digital function of it
    /// writes the net (a `cross` watch writes its own event), and every commit of it to the net has a literal delay.
    fn writer_is_stable(inputs: &FusionInputs<'_>, instance: InstanceId, net: &FusedNet) -> bool {
        let usage = inputs.usage.instance(instance);
        let held = inputs.ir.instance(instance);
        let Some(plan) = inputs.plan_of(instance) else { return true };
        let defined_by_cross = usage.functions.iter().filter(|f| f.writes.contains(net)).all(|f| matches!(plan.functions()[f.function as usize].mode, PlanMode::Cross(_)));
        let committed_later = !usage.commits.contains(net) || Self::commits_later(plan, |carrier| FusedNet::of(held, carrier) == *net);
        defined_by_cross && committed_later
    }

    /// Whether `plan` commits the carriers `is_net` picks only through statements with a literal `after` greater than
    /// 0, and through some statement at all.
    fn commits_later(plan: &BodyPlan, is_net: impl Fn(u32) -> bool) -> bool {
        let statements: Vec<_> = plan.reactions().iter().flat_map(|r| r.statements.iter()).filter(|s| matches!(s.target, PlanTarget::Carrier(c) if is_net(c))).collect();
        !statements.is_empty() && statements.iter().all(|s| s.min_after.is_some())
    }
}
