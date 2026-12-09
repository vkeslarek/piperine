//! `InputStability` (design.md §8.4, "Closed"): whether each boundary input of a domain changes only at an instant's
//! first microstep. A domain whose inputs are all stable is closed: its later passes run inside one call.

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
}

impl InputStability {
    /// The stability of each input of `boundary`. A param changes only by a host write; a net is stable when every
    /// writer outside the domain lands at an instant's first microstep: a commit whose `after` is a literal greater
    /// than 0 (`LATER`), a `cross` watch of the analog boundary; or it has no writer (a host write). Any other writer,
    /// and any doubt (a definition, a delay that is an expression), is unstable.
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
        InputStability { unstable }
    }

    /// Whether the domain is closed: every input stable.
    pub fn is_closed(&self) -> bool {
        self.unstable.is_empty()
    }

    /// Whether every writer of `net` outside `domain` lands at an instant's first microstep.
    fn net_is_stable(inputs: &FusionInputs<'_>, domain: &FusedDomain, net: &FusedNet) -> bool {
        inputs.ir.instances().filter(|i| !domain.holds(i.id())).all(|instance| Self::writer_is_stable(inputs, instance.id(), net))
    }

    /// Whether `instance` writes `net` only at an instant's first microstep (or not at all).
    fn writer_is_stable(inputs: &FusionInputs<'_>, instance: InstanceId, net: &FusedNet) -> bool {
        let usage = inputs.usage.instance(instance);
        let held = inputs.ir.instance(instance);
        let Some(plan) = inputs.plans.get(held.body().id().index()).and_then(Option::as_ref) else { return true };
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
