//! What becomes of the tangents when commits land (LRM §23.3 rules 4b to 4e): a commit gives the reals it writes their
//! derivatives, takes away those of what it writes over, and must move in time as the instant it lands in does.

use std::sync::Arc;

use crate::net::{DigitalNetId, DigitalNetKind};
use crate::plan::DigitalPlan;
use crate::queue::{Instant, Pending, PendingKind, Queue, QueueWriter};
use crate::settle::SettleCommits;
use crate::store::Store;

use super::commit::CommitTangents;
use super::definition::HeldPlace;
use super::doubt::{Doubt, DoubtSpan};
use super::held::{DifferenceRounding, HeldReals, ParamTangents, WrittenPlace};
use super::{CarrierTangents, RealTangent, TangentCause};

/// The commits that landed in one microstep.
pub(crate) struct LandedCommits<'c> {
    /// The microstep.
    pub(crate) at: Instant,
    /// The commits, in the order they were applied.
    pub(crate) commits: &'c [Pending],
    /// The nets, or the elements of an array net, whose bytes they changed.
    pub(crate) changed: &'c [(DigitalNetId, Option<u64>)],
}

impl LandedCommits<'_> {
    /// How the due time of `commit` moves with param `param`; `None` for one that moves with the instant it lands in: the host's,
    /// and a settle commit.
    fn own_time(commit: &Pending, param: usize) -> Option<RealTangent> {
        if commit.writer == QueueWriter::Host || commit.kind != PendingKind::Commit {
            return None;
        }
        commit.tangent.as_ref().map_or(Some(RealTangent::Known(0.0)), |tangents| tangents.time(param))
    }

    /// `time` when `commit`, due at the same instant, moves alike; else why the instant has no derivative.
    fn meet(time: RealTangent, commit: &Pending, param: usize, rounding: DifferenceRounding) -> RealTangent {
        let (RealTangent::Known(_), Some(own)) = (time, LandedCommits::own_time(commit, param)) else { return time };
        match (own, commit.writer) {
            (RealTangent::Missing(_), _) => own,
            (RealTangent::Known(_), QueueWriter::Reaction { instance, reaction }) if !rounding.same(time, own) => {
                RealTangent::Missing(TangentCause::OrderChanges { instance, reaction })
            }
            (RealTangent::Known(_), _) => time,
        }
    }

    /// Whether some commit of the microstep to the event net of `commit` is there whatever param `param` does.
    fn fires_for_certain(&self, commit: &Pending, param: usize) -> bool {
        self.commits.iter().any(|other| other.net == commit.net && other.tangent.as_ref().and_then(|tangents| tangents.cause(param)).is_none())
    }

    /// The bytes `commit` writes.
    fn written(plan: &DigitalPlan, commit: &Pending) -> WrittenPlace {
        let end = commit.offset + commit.bytes.len() as u32;
        let whole = commit.offset == 0 && end >= plan.nets[commit.net.0 as usize].size;
        WrittenPlace { net: commit.net, element: commit.element, bytes: commit.offset..end, whole }
    }
}

impl CarrierTangents {
    /// The rounding of a difference of something of size `magnitude` with respect to param `param`. With no scale given yet nothing
    /// was differentiated, and only equal derivatives are one.
    pub(super) fn rounding(&self, param: usize, magnitude: f64) -> DifferenceRounding {
        match self.state.samples.scales.get(param) {
            Some(scale) => DifferenceRounding { change: DifferenceRounding::SHORTEST * scale, magnitude },
            None => DifferenceRounding { change: 1.0, magnitude: 0.0 },
        }
    }

    /// Gives the nets the derivatives of the commits that landed.
    pub(crate) fn land(&mut self, plan: &DigitalPlan, store: &Store, landed: &LandedCommits<'_>) {
        self.meet_instant(plan, landed);
        for &(net, element) in landed.changed {
            self.keep_previous(net, element);
        }
        let unchanged = self.unchanged(plan, landed);
        for commit in landed.commits.iter().filter(|commit| commit.kind == PendingKind::Commit) {
            self.land_commit(plan, landed, commit);
        }
        for (param, place, before) in &unchanged {
            if self.differs(*param, store, place, before) {
                self.miss_change(*param, (place.net, place.element), landed.at.0);
                self.mark_readers(plan, place.net);
            }
        }
        for &(net, element) in landed.changed {
            self.begin_previous(store, net, element);
        }
    }

    /// The carriers the commits `landed` gave the bytes they had, and what each held of the derivatives with respect to each param.
    fn unchanged(&self, plan: &DigitalPlan, landed: &LandedCommits<'_>) -> Vec<(usize, WrittenPlace, HeldPlace)> {
        let mut unchanged = Vec::new();
        for commit in landed.commits.iter().filter(|commit| !landed.changed.contains(&(commit.net, commit.element))) {
            let spec = &plan.nets[commit.net.0 as usize];
            if commit.kind != PendingKind::Commit || spec.kind == DigitalNetKind::Event || spec.record {
                continue;
            }
            let place = LandedCommits::written(plan, commit);
            unchanged.extend((0..self.params()).map(|param| (param, place.clone(), self.held_at(param, &place))));
        }
        unchanged
    }

    /// The instant has no derivative when a commit due at it moves otherwise than it does.
    fn meet_instant(&mut self, plan: &DigitalPlan, landed: &LandedCommits<'_>) {
        let seconds = landed.at.0.0 as f64 * plan.resolution.seconds_per_tick;
        for param in 0..self.params() {
            let rounding = self.rounding(param, seconds);
            let time = self.state.instant[param];
            self.state.instant[param] = landed.commits.iter().fold(time, |time, commit| LandedCommits::meet(time, commit, param, rounding));
        }
    }

    /// Before `net`, or its `element`, takes another value: what it holds is what it held before.
    pub(super) fn keep_previous(&mut self, net: DigitalNetId, element: Option<u64>) {
        for held in Arc::make_mut(&mut self.state.held) {
            held.keep_previous(net, element);
        }
    }

    /// After `net`, or its `element`, took its first value, which `PREVIOUS` holds too (part II 5.3, D8): so do the derivatives.
    pub(super) fn begin_previous(&mut self, store: &Store, net: DigitalNetId, element: Option<u64>) {
        let previous = match element {
            Some(element) => store.element_previous(net, element),
            None => store.previous(net),
        };
        if previous == store.value_at(net, element) {
            self.keep_previous(net, element);
        }
    }

    /// Gives the net of `commit` the derivatives of the commit.
    fn land_commit(&mut self, plan: &DigitalPlan, landed: &LandedCommits<'_>, commit: &Pending) {
        let spec = &plan.nets[commit.net.0 as usize];
        if spec.record {
            return;
        }
        let place = LandedCommits::written(plan, commit);
        let tangents = commit.tangent.as_deref();
        let mut moved = false;
        for (param, held) in Arc::make_mut(&mut self.state.held).iter_mut().enumerate() {
            let doubt = tangents.and_then(|tangents| tangents.doubt_of(param));
            if spec.kind == DigitalNetKind::Event {
                let fired = doubt.filter(|_| !landed.fires_for_certain(commit, param));
                held.now.put_doubt((commit.net, None), fired.map(|doubt| Doubt { span: DoubtSpan::Replaced, ..doubt }));
                continue;
            }
            let leaves = tangents.into_iter().flat_map(|tangents| tangents.leaves(param));
            moved |= held.now.write(&place, leaves, (doubt, Some(commit.made.0)));
        }
        if moved {
            self.mark_readers(plan, commit.net);
        }
    }

    /// The functions that read `net` are to be differentiated again.
    pub(super) fn mark_readers(&mut self, plan: &DigitalPlan, net: DigitalNetId) {
        let positions = plan.dag().readers(net).iter().map(|function| plan.dag().position(*function) as u32);
        self.state.stale.extend(positions);
    }

    /// The derivatives of a commit of the host's to `place`: the seeds of the net, for the value a param holds or the first value of
    /// a carrier (`seeded`); any other value of the host's is a constant.
    pub(crate) fn of_host(&self, place: &WrittenPlace, seeded: bool) -> Box<CommitTangents> {
        let mut tangents = CommitTangents::at(None);
        for (param, seeds) in self.state.seeds.iter().enumerate().filter(|_| seeded) {
            for seed in seeds.nets.iter().filter(|seed| seed.net == place.net) {
                let real = self.state.reals.place(seed.net, seed.leaf);
                if real.element == place.element.unwrap_or(0) && place.bytes.contains(&real.leaf) {
                    tangents.carry(param, real.leaf, RealTangent::Known(seed.value));
                }
            }
        }
        Box::new(tangents)
    }

    /// Brings up to date what the owner reads between two instants: how the earliest pending commit moves, and what the nets hold
    /// once the settle commits land.
    pub(crate) fn refresh(&mut self, plan: &DigitalPlan, queue: &Queue, settle: &SettleCommits) {
        let next = queue.next_due();
        self.state.due = (0..self.params()).map(|param| next.map(|at| self.motion_at(param, plan, queue, at))).collect();
        self.state.handed = (!settle.is_empty()).then(|| Arc::new(self.after_settle(plan, settle)));
    }

    /// By param: how the instant the commits due at `next` make one moves; one with no commit due does not.
    pub(crate) fn motions(&self, plan: &DigitalPlan, queue: &Queue, next: Option<Instant>) -> Vec<RealTangent> {
        (0..self.params()).map(|param| next.map_or(RealTangent::Known(0.0), |at| self.motion_at(param, plan, queue, at))).collect()
    }

    /// How the instant `at` moves with param `param` when nothing but the commits due at it makes it one.
    fn motion_at(&self, param: usize, plan: &DigitalPlan, queue: &Queue, at: Instant) -> RealTangent {
        let rounding = self.rounding(param, at.0.0 as f64 * plan.resolution.seconds_per_tick);
        let Some(first) = queue.due_at(at).find_map(|commit| LandedCommits::own_time(commit, param)) else { return RealTangent::Known(0.0) };
        queue.due_at(at).fold(first, |time, commit| LandedCommits::meet(time, commit, param, rounding))
    }

    /// By param: the derivatives of the nets with the commits `settle` holds laid over them.
    fn after_settle(&self, plan: &DigitalPlan, settle: &SettleCommits) -> Vec<HeldReals> {
        let laid = |(param, held): (usize, &ParamTangents)| {
            let mut now = held.now.clone();
            for commit in settle.commits() {
                let tangents = commit.tangent.as_deref();
                let leaves = tangents.into_iter().flat_map(|tangents| tangents.leaves(param));
                now.write(&LandedCommits::written(plan, commit), leaves, (tangents.and_then(|tangents| tangents.doubt_of(param)), Some(commit.made.0)));
            }
            now
        };
        self.state.held.iter().enumerate().map(laid).collect()
    }
}
