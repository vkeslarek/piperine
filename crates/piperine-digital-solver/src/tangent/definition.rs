//! The difference of the definitions and of `resolve` (LRM §23.3 rule 4f): after a walk of the order settled the nets, every
//! function that ran, or that reads what moves otherwise than before, is differentiated where it settled, in the order of the
//! walk. The functions of a relaxing cycle are gone over again until their derivatives repeat, as their values were. The
//! calls land nowhere: no net, no observation and no dirty mark comes of them.

use std::sync::Arc;

use crate::call_plan::{CallCell, WritePlace};
use crate::dag::DagStep;
use crate::error::DigitalError;
use crate::net::{DigitalNetId, DigitalNetKind};
use crate::pin_tables::PinTables;
use crate::plan::{DigitalBinding, DigitalPlan};
use crate::run::{FunctionRun, InstantEnvironment, RelaxGroup, WalkLog};
use crate::store::Store;
use crate::tick::DigitalTick;

use super::difference::{CallDifference, CallOutput, CallPoint, CallTangents, MovedSource, OutputTangent, ReadScope};
use super::doubt::{Doubt, DoubtSpan, MissedChange};
use super::held::WrittenPlace;
use super::leaves::{RealBytes, RealPlace};
use super::lost::LostReach;
use super::rounding::RoundedCall;
use super::{CarrierTangents, RealTangent, TangentCause};

/// The nets a walk settled, as the functions of the order read them.
pub(crate) struct SettledWalk<'w> {
    /// The plan.
    pub(crate) plan: &'w DigitalPlan,
    /// The nets, moved under a mark and put back.
    pub(crate) store: &'w mut Store,
    /// The ambient values of the microstep.
    pub(crate) ambient: &'w InstantEnvironment,
    /// What the walk ran and changed.
    pub(crate) log: WalkLog,
}

/// What a net, or an element of an array net, holds of the derivatives with respect to one param: its doubt, and the reals that
/// move.
pub(super) type HeldPlace = (Option<Doubt>, Vec<(RealPlace, RealTangent)>);

/// One function of a walk, to call again.
struct DefinitionPoint<'d, 'w> {
    /// The walk.
    walk: &'d mut SettledWalk<'w>,
    /// The function, by its position among those of the order.
    function: usize,
}

impl DefinitionPoint<'_, '_> {
    /// The nets function `function` of the order writes, each with the element of an array net and the bytes of the write.
    fn places(plan: &DigitalPlan, function: usize) -> Vec<WrittenPlace> {
        let node = plan.dag().function(function);
        let pins = &plan.instances[node.instance as usize].pins;
        let writes = plan.call_plans.plan(node.instance as usize, node.function_index as usize).writes;
        let of = |cell: &CallCell<WritePlace>| {
            let (net, element) = DefinitionPoint::target(pins, cell.place)?;
            Some(WrittenPlace { net, element, bytes: 0..cell.length as u32, whole: true })
        };
        writes.iter().filter_map(of).collect()
    }

    /// The net a write to `place` lands on, through the bindings `pins`; `None` for one that is dropped.
    fn target(pins: &PinTables<DigitalBinding>, place: WritePlace) -> Option<(DigitalNetId, Option<u64>)> {
        let WritePlace::Pin(pin) = place else { return None };
        match pins[pin] {
            DigitalBinding::Net(net) => Some((net, None)),
            DigitalBinding::ArrayElement { net, element } => Some((net, Some(element))),
            _ => None,
        }
    }

    /// What the function writes on the nets as they are, called at `ambient`; `None` when it fails.
    fn call(&self, ambient: &InstantEnvironment) -> Option<Vec<CallOutput>> {
        let plan = self.walk.plan;
        let node = plan.dag().function(self.function);
        let pins = &plan.instances[node.instance as usize].pins;
        let call_plan = plan.call_plans.plan(node.instance as usize, node.function_index as usize);
        let mut scratch = plan.call_scratch.borrow();
        FunctionRun::invoke(plan, &*self.walk.store, &mut scratch, ambient, self.function).ok()?;
        let written = scratch.writes.region(call_plan.write_bytes);
        let output = |(position, cell): (usize, &CallCell<WritePlace>)| {
            let (net, element) = DefinitionPoint::target(pins, cell.place)?;
            Some(CallOutput { statement: position as u32, net: Some(net), element, offset: 0, bytes: written[cell.range()].to_vec(), after: 0.0 })
        };
        Some(call_plan.writes.iter().enumerate().filter_map(output).collect())
    }
}

impl CallPoint for DefinitionPoint<'_, '_> {
    fn value(&self, source: MovedSource) -> f64 {
        match source {
            MovedSource::Net { place, previous } => self.walk.store.real(place, previous),
            MovedSource::Sample(_) => 0.0,
            MovedSource::Time => self.walk.ambient.time,
        }
    }

    fn tolerance(&self, _source: MovedSource) -> f64 {
        0.0
    }

    fn outputs(&mut self, moves: &[(MovedSource, f64)]) -> Option<Vec<CallOutput>> {
        let mut ambient = *self.walk.ambient;
        let mark = self.walk.store.mark();
        for &(source, change) in moves {
            match source {
                MovedSource::Net { place, previous } => self.walk.store.displace(place, previous, change),
                MovedSource::Sample(_) => {}
                MovedSource::Time => ambient.time += change,
            }
        }
        let given = self.call(&ambient);
        self.walk.store.rewind(&mark);
        self.walk.store.release(mark);
        given
    }
}

impl CarrierTangents {
    /// Gives the nets the definitions write their derivatives, after `walk` settled them.
    pub(crate) fn follow_definitions(&mut self, mut walk: SettledWalk<'_>) -> Result<(), DigitalError> {
        for &(net, element) in &walk.log.changed {
            self.keep_previous(net, element);
        }
        for net in std::mem::take(&mut self.state.reseeded) {
            self.mark_readers(walk.plan, net);
        }
        self.state.stale.extend(&walk.log.ran);
        while let Some(position) = self.state.stale.pop_first() {
            self.follow_step(&mut walk, position)?;
        }
        Ok(())
    }

    /// Differentiates the step at `position` of the order, and has the readers of what moves otherwise than before differentiated
    /// again.
    fn follow_step(&mut self, walk: &mut SettledWalk<'_>, position: u32) -> Result<(), DigitalError> {
        let plan = walk.plan;
        let step = &plan.dag().order()[position as usize];
        let functions = match step {
            DagStep::Run(function) => std::slice::from_ref(function),
            DagStep::Relax { functions, .. } => functions.as_slice(),
        };
        let places: Vec<WrittenPlace> = functions.iter().flat_map(|function| DefinitionPoint::places(plan, *function)).collect();
        let before: Vec<Vec<HeldPlace>> = (0..self.params()).map(|param| places.iter().map(|place| self.held_at(param, place)).collect()).collect();
        match step {
            DagStep::Run(function) => {
                self.follow_function(walk, *function)?;
            }
            DagStep::Relax { functions, nets } => self.follow_cycle(walk, &RelaxGroup::new(plan, functions, nets))?,
        }
        for (param, before) in before.iter().enumerate() {
            for (place, before) in places.iter().zip(before).filter(|(place, _)| plan.nets[place.net.0 as usize].kind == DigitalNetKind::Discrete) {
                self.follow_readers(walk, param, place, before);
            }
        }
        if matches!(step, DagStep::Relax { .. }) {
            self.state.stale.remove(&position);
        }
        Ok(())
    }

    /// When `place` moves with param `param` otherwise than `before`: what reads it is to be differentiated again, and what sees
    /// it change, had `walk` not given it the bytes it had, has no derivative.
    fn follow_readers(&mut self, walk: &SettledWalk<'_>, param: usize, place: &WrittenPlace, before: &HeldPlace) {
        if !self.differs(param, walk.store, place, before) {
            return;
        }
        self.mark_readers(walk.plan, place.net);
        if !walk.log.changed.contains(&(place.net, place.element)) {
            self.miss_change(param, (place.net, place.element), walk.ambient.tick);
        }
    }

    /// Goes over the relaxing cycle `group`, whose drives start with no derivative, until the derivatives repeat. One that never
    /// does leaves everything it writes with none.
    fn follow_cycle(&mut self, walk: &mut SettledWalk<'_>, group: &RelaxGroup<'_>) -> Result<(), DigitalError> {
        let plan = walk.plan;
        for net in group.nets {
            let place = WrittenPlace { net: *net, element: None, bytes: 0..plan.nets[net.0 as usize].size, whole: true };
            for held in Arc::make_mut(&mut self.state.held) {
                held.now.write(&place, std::iter::empty(), (None, None));
            }
        }
        for _ in 0..=group.functions.len() {
            let mut moved = false;
            for function in &group.functions {
                moved |= self.follow_function(walk, *function)?;
            }
            if !moved {
                return Ok(());
            }
        }
        for param in 0..self.params() {
            for function in &group.functions {
                let mut lost = LostReach::of(plan, self, walk.ambient.tick);
                lost.function(*function, DoubtSpan::Unknown);
                let lost = lost.nets();
                self.lose(plan, param, CarrierTangents::output_changes(plan, *function), &lost);
            }
        }
        Ok(())
    }

    /// Differentiates `function` where `walk` settled it and gives what it writes the derivatives. Whether one of them is another
    /// than before.
    fn follow_function(&mut self, walk: &mut SettledWalk<'_>, function: usize) -> Result<bool, DigitalError> {
        let places = DefinitionPoint::places(walk.plan, function);
        let mut point = DefinitionPoint { walk, function };
        let mut base: Option<Option<Vec<CallOutput>>> = None;
        let mut moved = false;
        for param in 0..self.params() {
            let given = self.of_definition(param, &mut point, &mut base)?;
            for (position, place) in places.iter().enumerate() {
                let given = given.as_ref().map(|(call, made)| (&call.outputs[position], made[position].bytes.first().is_some_and(|byte| *byte != 0)));
                moved |= self.define(point.walk, param, place, given);
            }
        }
        for place in places.iter().filter(|place| point.walk.log.changed.contains(&(place.net, place.element))) {
            self.begin_previous(point.walk.store, place.net, place.element);
        }
        Ok(moved)
    }

    /// The derivatives of what the function of `point` writes with respect to param `param`, and what it writes, taken into `base` the
    /// first time a param needs it; `None` when nothing it reads moves with the param.
    fn of_definition<'b>(&self, param: usize, point: &mut DefinitionPoint<'_, '_>, base: &'b mut Option<Option<Vec<CallOutput>>>) -> Result<Option<(CallTangents, &'b [CallOutput])>, DigitalError> {
        let plan = point.walk.plan;
        let node = plan.dag().function(point.function);
        let scope = ReadScope {
            plan,
            store: &*point.walk.store,
            reals: &self.state.reals,
            held: &self.state.held[param],
            samples: &[],
            time: self.state.instant[param],
            at: point.walk.ambient.tick,
            changes: CarrierTangents::output_changes(plan, point.function),
        };
        let reads = scope.of(node.instance as usize, &plan.readings[node.instance as usize].functions[node.function_index as usize].reads)?;
        if reads.is_still() {
            return Ok(None);
        }
        let ambient = *point.walk.ambient;
        let made = base.get_or_insert_with(|| point.call(&ambient));
        let Some(made) = made.as_deref() else {
            let path = &plan.instances[node.instance as usize].path;
            return Err(DigitalError::broken_gradients(format!("function `{}` of `{path}` gave its value and then failed on the same reads", node.name)));
        };
        let call = (node.instance as usize, RoundedCall::Function(node.function_index));
        let rounded = self.rounded_writes(call, made, &reads);
        let difference = CallDifference { reals: &self.state.reals, base: made, scale: self.state.samples.scales[param], call, rounded: &rounded, tick: plan.resolution.seconds_per_tick };
        Ok(Some((difference.take(&reads, point)?, made)))
    }

    /// Gives what a function writes to `place` its derivatives with respect to param `param`: those of `given`, beside whether an event
    /// fires, or none that moves. Whether one of them is another than before.
    fn define(&mut self, walk: &SettledWalk<'_>, param: usize, place: &WrittenPlace, given: Option<(&OutputTangent, bool)>) -> bool {
        let doubt = given.and_then(|(output, _)| output.doubt);
        if walk.plan.nets[place.net.0 as usize].kind == DigitalNetKind::Event {
            let fires = given.is_some_and(|(_, fires)| fires);
            self.define_event(walk, param, place.net, (fires, doubt));
            return false;
        }
        let before = self.held_at(param, place);
        let leaves = given.into_iter().flat_map(|(output, _)| output.leaves.iter().copied());
        // what may be another value may change at another moment too
        let span = if given.is_some_and(|(output, _)| !output.certain) { DoubtSpan::Unknown } else { DoubtSpan::Replaced };
        let doubt = doubt.map(|cause| Doubt { cause, span });
        let written = Arc::make_mut(&mut self.state.held)[param].now.write(place, leaves, (doubt, None));
        written && self.differs(param, walk.store, place, &before)
    }

    /// Gives the event `event`, which `fires` or not, its doubt with respect to param `param`. What one that did not fire, and may, would
    /// have caused has no derivative.
    fn define_event(&mut self, walk: &SettledWalk<'_>, param: usize, event: DigitalNetId, (fires, doubt): (bool, Option<TangentCause>)) {
        let fired = doubt.filter(|_| fires).map(|cause| Doubt { cause, span: DoubtSpan::Replaced });
        Arc::make_mut(&mut self.state.held)[param].now.put_doubt((event, None), fired);
        if let Some(cause) = doubt.filter(|_| !fires) {
            self.lose_event(walk.plan, param, (event, cause), walk.ambient.tick);
        }
    }

    /// The event `event` may fire at tick `at` after a move of param `param`, for the cause given with it, and does not.
    pub(super) fn lose_event(&mut self, plan: &DigitalPlan, param: usize, (event, cause): (DigitalNetId, TangentCause), at: DigitalTick) {
        let mut lost = LostReach::of(plan, self, at);
        lost.net(event, DoubtSpan::Through(at));
        let lost = lost.nets();
        self.lose(plan, param, cause, &lost);
    }

    /// What `place` holds of the derivatives with respect to param `param`: its doubt, and the reals that move.
    pub(super) fn held_at(&self, param: usize, place: &WrittenPlace) -> HeldPlace {
        let (held, element) = (&self.state.held[param].now, place.element.unwrap_or(0));
        (held.doubt_of(place.net, place.element), held.moving(place.net, element..element + 1).collect())
    }

    /// Whether what `place` holds of the derivatives with respect to param `param` is not what it held `before`, beyond the rounding
    /// of the reals.
    pub(super) fn differs(&self, param: usize, store: &Store, place: &WrittenPlace, before: &HeldPlace) -> bool {
        let (doubt, now) = self.held_at(param, place);
        if doubt != before.0 {
            return true;
        }
        let of = |list: &[(RealPlace, RealTangent)], real: RealPlace| list.iter().find(|(place, _)| *place == real).map_or(RealTangent::Known(0.0), |(_, tangent)| *tangent);
        let bytes = store.value_at(place.net, place.element);
        let same = |real: RealPlace| self.rounding(param, RealBytes::at(bytes, real.leaf).unwrap_or(0.0)).same(of(&before.1, real), of(&now, real));
        !before.1.iter().chain(&now).all(|(real, _)| same(*real))
    }

    /// `net`, or its `element`, was given at tick `at` the bytes it had, and moves otherwise than before: after a move of param `param` they
    /// would have been others, so what `changed()` and `prev()` give of it is in doubt.
    pub(super) fn miss_change(&mut self, param: usize, (net, element): (DigitalNetId, Option<u64>), at: DigitalTick) {
        let change = MissedChange { cause: None, span: DoubtSpan::Through(at) };
        Arc::make_mut(&mut self.state.held)[param].miss((net, element), change);
    }

    /// The cause of what `function` of the order gives when it is another thing for a move of a param.
    fn output_changes(plan: &DigitalPlan, function: usize) -> TangentCause {
        let node = plan.dag().function(function);
        TangentCause::OutputChanges { instance: node.instance, function: node.function_index }
    }
}
