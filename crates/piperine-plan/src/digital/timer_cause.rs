//! What re-arms a timer (Part IV §13 rule 4): each carrier, element of an array carrier and param the time of an `at` event
//! reads. A change of one runs the arming reaction again, whoever made it, a host's `set` of a param included.

use std::collections::BTreeSet;

use piperine_abi::raw::aspect;
use piperine_ir::{Body, DependencyTarget as Query, EventSource};

use crate::digital::PlanDigital;
use crate::plan::{PlanSource, ReadSet};

/// One thing whose change re-arms an `at` event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimerCause {
    /// A carrier of the body; of an array carrier read at an index only the run knows, any of its elements.
    Carrier(u32),
    /// One element of an array carrier.
    Element {
        /// The array carrier.
        carrier: u32,
        /// The element.
        element: u64,
    },
    /// A param of the body.
    Param(u32),
}

impl TimerCause {
    /// What re-arms event `k` of `body`: the carriers, then the elements, then the params its time reads; nothing for an event
    /// that is no `at`.
    pub(crate) fn of_event(body: Body<'_>, k: u32) -> Vec<TimerCause> {
        if !body.events().get(k as usize).is_some_and(|event| matches!(event.source, EventSource::At(_))) {
            return Vec::new();
        }
        let time = Query::At(k);
        let whole: BTreeSet<u32> = body.carrier_reads(time).into_iter().collect();
        let elements = body.element_reads(time).into_iter().filter(|(carrier, _)| !whole.contains(carrier));
        let params = body.dependencies(time).params.iter().copied().map(TimerCause::Param).collect::<Vec<_>>();
        whole.iter().copied().map(TimerCause::Carrier).chain(elements.map(|(carrier, element)| TimerCause::Element { carrier, element })).chain(params).collect()
    }

    /// The `CHANGED` reads that say it changed: one, or one for each element of an array carrier.
    pub fn changes(self, body: Body<'_>) -> Vec<PlanSource> {
        match self {
            TimerCause::Carrier(carrier) => match body.carriers().get(carrier as usize).and_then(|held| held.count) {
                Some(count) => (0..count).map(|element| PlanSource::Element(carrier, element, aspect::DISCRETE_PIN_CHANGED)).collect(),
                None => vec![PlanSource::CarrierChanged(carrier)],
            },
            TimerCause::Element { carrier, element } => vec![PlanSource::Element(carrier, element, aspect::DISCRETE_PIN_CHANGED)],
            TimerCause::Param(param) => vec![PlanSource::ParamChanged(param)],
        }
    }

    /// The reads of the function that fires its event pin.
    pub(crate) fn reads(self, body: Body<'_>) -> ReadSet {
        ReadSet(self.changes(body).into_iter().collect())
    }

    /// Its name in the source: `t0`, `times[1]`.
    pub fn name(self, body: Body<'_>) -> String {
        match self {
            TimerCause::Carrier(carrier) => PlanDigital::carrier_name(body, carrier),
            TimerCause::Element { carrier, element } => format!("{}[{element}]", PlanDigital::carrier_name(body, carrier)),
            TimerCause::Param(param) => body.params().get(param as usize).map_or_else(|| format!("param{param}"), |held| held.name.clone()),
        }
    }
}
