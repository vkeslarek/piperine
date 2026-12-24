//! What a call that may happen, or may give something else, after any move of a param leaves in doubt: the nets it could have
//! written and did not, and what follows from those through the reactions their events call and the definitions that read them.
//! It is read from the plan, not run, so it can hold a net the values of the moment do not reach. The doubt ends as
//! [`doubt`](super::doubt) says.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::net::{DigitalNetId, DigitalNetKind};
use crate::plan::DigitalPlan;
use crate::tick::DigitalTick;

use super::doubt::{Doubt, DoubtSpan, ImmediateStatement, MissedChange};
use super::{CarrierTangents, TangentCause};

/// The nets a call that did not happen reaches, each with how long what may have been written may still land.
pub(crate) struct LostReach<'p> {
    /// The plan.
    plan: &'p DigitalPlan,
    /// How the statements of the plan delay their commits.
    tangents: &'p CarrierTangents,
    /// The tick the call may have happened at.
    at: DigitalTick,
    /// The nets reached and not yet followed.
    ahead: Vec<(DigitalNetId, DoubtSpan)>,
}

impl<'p> LostReach<'p> {
    /// Reaches nothing yet, for a call at tick `at` in a run with the tangents `tangents`.
    pub(crate) fn of(plan: &'p DigitalPlan, tangents: &'p CarrierTangents, at: DigitalTick) -> LostReach<'p> {
        LostReach { plan, tangents, at, ahead: Vec::new() }
    }

    /// Reaches `net`, an event that may have fired or a carrier that may have been written, for `span`.
    pub(crate) fn net(&mut self, net: DigitalNetId, span: DoubtSpan) {
        self.ahead.push((net, span));
    }

    /// Reaches what the reaction at `place`, an instance and an index in its shape, may write when it may run for `span`; not a net of
    /// `made`, which it did write, unless the commit may have been due before.
    pub(crate) fn reaction(&mut self, (instance, reaction): (usize, usize), span: DoubtSpan, made: &[DigitalNetId]) {
        let pins = &self.plan.instances[instance].pins;
        for (statement, reading) in self.plan.readings[instance].reactions[reaction].statements.iter().enumerate() {
            let place = ImmediateStatement { instance: instance as u32, reaction: reaction as u32, statement: statement as u32 };
            let span = span.max(self.tangents.span_of(place, self.at));
            let Some(net) = pins[reading.pin].net() else { continue };
            if span == DoubtSpan::Unknown || !made.contains(&net) {
                self.net(net, span);
            }
        }
    }

    /// Reaches what function `function` of the order writes, for `span`.
    pub(crate) fn function(&mut self, function: usize, span: DoubtSpan) {
        self.ahead.extend(self.plan.dag().function(function).writes.iter().map(|net| (*net, span)));
    }

    /// Every net reached but the record streams, with the longest span it is reached for.
    pub(crate) fn nets(mut self) -> BTreeMap<DigitalNetId, DoubtSpan> {
        let plan = self.plan;
        let mut met = BTreeMap::new();
        while let Some((net, span)) = self.ahead.pop() {
            if plan.nets[net.0 as usize].record || met.get(&net).is_some_and(|before| *before >= span) {
                continue;
            }
            met.insert(net, span);
            for &(instance, reaction) in plan.analysis().event_readers().of_net(net) {
                self.reaction((instance as usize, reaction as usize), span, &[]);
            }
            for function in plan.dag().readers(net) {
                self.function(*function, span);
            }
        }
        met
    }
}

impl CarrierTangents {
    /// No carrier of `lost` has a derivative with respect to param `param`, for `cause`, until its doubt ends; an event of it may fire
    /// for as long.
    pub(crate) fn lose(&mut self, plan: &DigitalPlan, param: usize, cause: TangentCause, lost: &BTreeMap<DigitalNetId, DoubtSpan>) {
        for (&net, &span) in lost {
            let held = &mut Arc::make_mut(&mut self.state.held)[param];
            if plan.nets[net.0 as usize].kind == DigitalNetKind::Event {
                held.miss((net, None), MissedChange { cause: Some(cause), span });
            } else if held.now.doubt(net, Doubt { cause, span }) {
                self.mark_readers(plan, net);
            }
        }
    }
}
