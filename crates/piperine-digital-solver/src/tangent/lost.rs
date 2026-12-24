//! What a call that may happen, or may give something else, after any move of a param leaves in doubt: the nets it could have
//! written and did not, and what follows from those through the reactions their events call and the definitions that read them.
//! It is read from the plan, not run, so it can hold a net the values of the moment do not reach; the next commit to a net, or
//! the next difference of its definition, ends the doubt.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::net::{DigitalNetId, DigitalNetKind};
use crate::plan::DigitalPlan;

use super::{CarrierTangents, TangentCause};

/// The nets a call that did not happen reaches.
pub(crate) struct LostReach<'p> {
    /// The plan.
    plan: &'p DigitalPlan,
    /// The nets reached and not yet followed.
    ahead: Vec<DigitalNetId>,
}

impl<'p> LostReach<'p> {
    /// Reaches nothing yet.
    pub(crate) fn of(plan: &'p DigitalPlan) -> LostReach<'p> {
        LostReach { plan, ahead: Vec::new() }
    }

    /// Reaches `net`: an event that may have fired, or a carrier that may have been written.
    pub(crate) fn net(&mut self, net: DigitalNetId) {
        self.ahead.push(net);
    }

    /// Reaches what the reaction at `place`, an instance and an index in its shape, writes, but for the nets `made`.
    pub(crate) fn reaction(&mut self, (instance, reaction): (usize, usize), made: &[DigitalNetId]) {
        let pins = &self.plan.instances[instance].pins;
        let statements = &self.plan.readings[instance].reactions[reaction].statements;
        self.ahead.extend(statements.iter().filter_map(|statement| pins[statement.pin].net()).filter(|net| !made.contains(net)));
    }

    /// Reaches what function `function` of the order writes.
    pub(crate) fn function(&mut self, function: usize) {
        self.ahead.extend(&self.plan.dag().function(function).writes);
    }

    /// Every carrier reached, each once.
    fn carriers(mut self) -> Vec<DigitalNetId> {
        let plan = self.plan;
        let (mut met, mut carriers) = (BTreeSet::new(), Vec::new());
        while let Some(net) = self.ahead.pop() {
            let spec = &plan.nets[net.0 as usize];
            if spec.record || !met.insert(net) {
                continue;
            }
            if spec.kind == DigitalNetKind::Discrete {
                carriers.push(net);
            }
            for &(instance, reaction) in plan.analysis().event_readers().of_net(net) {
                self.reaction((instance as usize, reaction as usize), &[]);
            }
            for function in plan.dag().readers(net) {
                self.function(*function);
            }
        }
        carriers
    }
}

impl CarrierTangents {
    /// No carrier of `lost` has a derivative with respect to param `param`, for `cause`, until it is written again.
    pub(crate) fn lose(&mut self, param: usize, cause: TangentCause, lost: LostReach<'_>) {
        let plan = lost.plan;
        for net in lost.carriers() {
            if Arc::make_mut(&mut self.state.held)[param].now.doubt(net, cause) {
                self.mark_readers(plan, net);
            }
        }
    }
}
