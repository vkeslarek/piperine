//! Events: the pins and watches of `changed`, `cross`, `at` and `settle` events, delays and bound steps.

use piperine_abi::layout::F64;
use piperine_abi::shape::specification::{CrossingSpecification, DiscretePinSpecification, EventPinSpecification, Linkage, ToleranceSource};
use piperine_ir::{Body, CarrierRole, EventSource, ExpressionId, DependencyTarget as Query};

use crate::pin::PinLayout;
use crate::digital::PlanDigital;
use crate::plan::{BodyPlan, DelayedPins, PlanShape};
use crate::resolved::DriveLayout;

impl PlanDigital {
    /// Adds one event pin `event:<k>` per event of `body`; returns their indices.
    pub(crate) fn event_pins(s: &mut PlanShape, body: Body<'_>) -> Vec<u32> {
        body.events()
            .iter()
            .enumerate()
            .map(|(k, e)| s.event_pin(EventPinSpecification::new(&format!("event:{k}"), Linkage::private()).origin(&Self::at(&e.origin))))
            .collect()
    }

    /// Adds the pin each guarded `cross` event's watch fires; `None` for every other event.
    pub(crate) fn crossed_pins(s: &mut PlanShape, body: Body<'_>) -> Vec<Option<u32>> {
        body.events()
            .iter()
            .enumerate()
            .map(|(k, e)| match (&e.source, e.guard) {
                (EventSource::Cross { .. }, Some(_)) => {
                    Some(s.event_pin(EventPinSpecification::new(&format!("cross:{k}"), Linkage::private()).origin(&Self::at(&e.origin))))
                }
                _ => None,
            })
            .collect()
    }

    /// Adds one `CROSS` watch per `cross` event, firing the event's pin (or, guarded, its
    /// `cross:<k>` pin); returns each event's watch.
    pub(crate) fn watches(
        s: &mut PlanShape,
        body: Body<'_>,
        events: &[u32],
        crossed: &[Option<u32>],
        tolerances: &[(Option<u32>, Option<u32>)],
    ) -> Vec<Option<u32>> {
        body.events()
            .iter()
            .enumerate()
            .map(|(k, e)| {
                let EventSource::Cross { .. } = e.source else { return None };
                let event = crossed.get(k).copied().flatten().or_else(|| events.get(k).copied())?;
                let event = s.event(event)?;
                let time = tolerances.get(k).and_then(|t| t.0).map_or(ToleranceSource::SessionDefault, |pin| s.tolerance(pin));
                let value = tolerances.get(k).and_then(|t| t.1).map_or(ToleranceSource::SessionDefault, |pin| s.tolerance(pin));
                let (at, name) = (Self::at(&e.origin), format!("cross:{k}"));
                let crossing = CrossingSpecification::new(&name, event).origin(&at).time_tolerance(time).value_tolerance(value);
                Some(s.crossing(crossing))
            })
            .collect()
    }

    /// Adds the private `F64` pins `ttol:<k>` and `etol:<k>` of each `cross` event that gives a
    /// tolerance, written by a function of the parameter cone.
    pub(crate) fn tolerance_pins(s: &mut PlanShape, body: Body<'_>) -> Vec<(Option<u32>, Option<u32>)> {
        body.events()
            .iter()
            .enumerate()
            .map(|(k, e)| {
                let EventSource::Cross { ttol, etol, .. } = e.source else { return (None, None) };
                let mut pin = |given: Option<ExpressionId>, name: &str| {
                    given.map(|_| s.discrete_pin(DiscretePinSpecification::new(&format!("{name}:{k}"), &F64, Linkage::private()).origin(&Self::at(&e.origin))))
                };
                (pin(ttol, "ttol"), pin(etol, "etol"))
            })
            .collect()
    }

    /// Adds the private `F64` pin `d<k>.abstol` of each derivative site that gives an `abstol`,
    /// written by a function of the parameter cone and named by the site's `DDT` term.
    pub(crate) fn derivative_abstol_pins(s: &mut PlanShape, body: Body<'_>) -> Vec<Option<u32>> {
        body.derivatives()
            .iter()
            .enumerate()
            .map(|(k, site)| {
                site.abstol.map(|_| s.discrete_pin(DiscretePinSpecification::new(&format!("d{k}.abstol"), &F64, Linkage::private()).origin(&Self::at(&site.origin))))
            })
            .collect()
    }

    /// Adds the private `F64` pin `delay<k>.max` of each delay site, written by a function of the
    /// parameter cone and named by the site's `DELAY` term.
    pub(crate) fn delay_maximum_pins(s: &mut PlanShape, body: Body<'_>) -> Vec<u32> {
        body.delays()
            .iter()
            .enumerate()
            .map(|(k, site)| s.discrete_pin(DiscretePinSpecification::new(&format!("delay{k}.max"), &F64, Linkage::private()).origin(&Self::at(&site.origin))))
            .collect()
    }

    /// Counts one step-bound watch per `bound_step` site of the `analog` block, after the crossings: the lowering adds
    /// it for the step-bound write of `cap:<site>`, named `step_bound:cap:<site>:0`; returns `(site, watch)`.
    pub(crate) fn step_bound_watches(s: &mut PlanShape, body: Body<'_>) -> Vec<(u32, u32)> {
        BodyPlan::bound_steps(body).into_iter().map(|site| (site, s.step_bound_watch())).collect()
    }

    /// Adds the two pins of each drive with `after`; `None` for a drive without one.
    pub(crate) fn delayed_pins(s: &mut PlanShape, body: Body<'_>) -> Vec<Option<DelayedPins>> {
        body.drives()
            .iter()
            .zip(0u32..)
            .map(|(d, k)| {
                d.after?;
                let name = Self::drive_name(body, k);
                let carrier = body.carriers().get(d.carrier as usize)?;
                let at = Self::at(&d.origin);
                let value = match &carrier.role {
                    // the undelayed drive of a resolved carrier is a drive net's layout: its commit copies `driving` too
                    CarrierRole::Resolved { driven, .. } => {
                        let layout = DriveLayout::of(body.ir(), driven.as_ref()?)?;
                        let fields = layout.fields();
                        let abi = layout.layout(&fields);
                        s.discrete_pin(DiscretePinSpecification::new(&format!("{name}.now"), &abi, Linkage::private()).origin(&at))
                    }
                    _ => {
                        let layout = PinLayout::in_ir(body.ir(), &carrier.value_type)?;
                        let fields = layout.fields();
                        let abi = layout.layout(&fields);
                        s.discrete_pin(DiscretePinSpecification::new(&format!("{name}.now"), &abi, Linkage::private()).origin(&at))
                    }
                };
                let event = s.event_pin(EventPinSpecification::new(&format!("{name}.changed"), Linkage::private()).origin(&at));
                Some(DelayedPins { value, event })
            })
            .collect()
    }

    /// Adds the private event pin `at:<k>` the timer of each guarded `at` event fires; `None`
    /// for every other event.
    pub(crate) fn timer_pins(s: &mut PlanShape, body: Body<'_>) -> Vec<Option<u32>> {
        body.events()
            .iter()
            .enumerate()
            .map(|(k, e)| match (&e.source, e.guard) {
                (EventSource::At(_), Some(_)) => {
                    Some(s.event_pin(EventPinSpecification::new(&format!("at:{k}"), Linkage::private()).origin(&Self::at(&e.origin))))
                }
                _ => None,
            })
            .collect()
    }

    /// Adds the `GLOBAL` `START` pin when `body` has an `at` event.
    pub(crate) fn start_pin(s: &mut PlanShape, body: Body<'_>) -> Option<u32> {
        body.events().iter().any(|e| matches!(e.source, EventSource::At(_))).then(|| {
            s.event_pin(EventPinSpecification::new("start", Linkage::start()).origin(&Self::at(body.origin())))
        })
    }

    /// Adds the `GLOBAL` `SETTLE` pin when `body` has a `settle` event (§13 rule 17): the pin the
    /// engine fires in the settle phase (§15 step 4), read by the event function of each
    /// `settle` event (`PlanSource::Settle`).
    pub(crate) fn settle_pin(s: &mut PlanShape, body: Body<'_>) -> Option<u32> {
        body.events().iter().any(|e| matches!(e.source, EventSource::Settle)).then(|| {
            s.event_pin(EventPinSpecification::new("settle", Linkage::settle()).origin(&Self::at(body.origin())))
        })
    }

    /// Whether something re-arms `at` event `k` of `body`: its time reads a carrier.
    pub(crate) fn is_rearmed(body: Body<'_>, k: u32) -> bool {
        body.events().get(k as usize).is_some_and(|e| matches!(e.source, EventSource::At(_))) && !body.carrier_reads(Query::At(k)).is_empty()
    }

    /// Adds the private pin `at:<k>:reached` of each `at` event something re-arms, before every instant until its timer fires;
    /// `None` for every other event.
    pub(crate) fn reached_pins(s: &mut PlanShape, body: Body<'_>) -> Vec<Option<u32>> {
        let never = f64::NEG_INFINITY.to_le_bytes();
        body.events()
            .iter()
            .enumerate()
            .map(|(k, e)| {
                Self::is_rearmed(body, k as u32).then(|| {
                    s.discrete_pin(DiscretePinSpecification::new(&format!("at:{k}:reached"), &F64, Linkage::private()).initial_value(&never).origin(&Self::at(&e.origin)))
                })
            })
            .collect()
    }

    /// Adds the `GLOBAL` `RESOLUTION` pin when one of `reached` is a pin: a time is told from another by its tick.
    pub(crate) fn resolution_pin(s: &mut PlanShape, body: Body<'_>, reached: &[Option<u32>]) -> Option<u32> {
        reached
            .iter()
            .any(Option::is_some)
            .then(|| s.discrete_pin(DiscretePinSpecification::new("at:resolution", &F64, Linkage::resolution()).origin(&Self::at(body.origin()))))
    }

    /// Adds, per `at` event, one event pin `at:<k>.<carrier>` per carrier its time reads.
    pub(crate) fn rearm_pins(s: &mut PlanShape, body: Body<'_>) -> Vec<Vec<(u32, u32)>> {
        body.events()
            .iter()
            .enumerate()
            .map(|(k, e)| {
                let EventSource::At(_) = e.source else { return Vec::new() };
                body.carrier_reads(Query::At(k as u32))
                    .into_iter()
                    .map(|c| {
                        let name = format!("at:{k}.{}", Self::carrier_name(body, c));
                        (c, s.event_pin(EventPinSpecification::new(&name, Linkage::private()).origin(&Self::at(&e.origin))))
                    })
                    .collect()
            })
            .collect()
    }
}
