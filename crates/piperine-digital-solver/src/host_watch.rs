//! What the host watches and forces while a run pauses for it: the watches on nets and the stop at a time that suspend
//! an instant, and the forces that lie over a net.

use std::ops::Range;

use crate::net::{DigitalNetId, DigitalNetKind};
use crate::plan::DigitalPlan;
use crate::queue::{Instant, Queue};
use crate::store::Store;
use crate::tick::DigitalTick;

/// When a watch on a net fires, judged at the end of each microstep, after its functions and its reactions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WatchCondition {
    /// The net changed; the initial value at the start counts.
    Change,
    /// The net went from false to true; the first value it holds is no edge.
    Rise,
    /// The net went from true to false; the first value it holds is no edge.
    Fall,
    /// The net changed to these bytes.
    Equals(Vec<u8>),
    /// A reaction of the microstep emitted to the record net.
    Record,
}

/// One watch of the host's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostWatch {
    /// The net watched, and the element of an array net.
    pub place: (DigitalNetId, Option<u64>),
    /// When it fires.
    pub condition: WatchCondition,
}

/// Where an instant suspended for a wait of the host's (`EngineOutcome::host_stop`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EngineHostStop {
    /// The index of each wait whose watch fired in the microstep; empty at a stop asked for by its time.
    pub fired: Vec<u32>,
    /// The microstep it suspended after.
    pub microstep: u32,
}

/// A watch the engine tests at the end of each microstep.
#[derive(Clone, Debug)]
pub(crate) struct ArmedWatch {
    /// The index of the wait it belongs to.
    pub(crate) wait: u32,
    /// What it watches, and when it fires.
    pub(crate) watch: HostWatch,
    /// The net is a `QUIET` one of one carrier: the store keeps neither its stamp nor its previous bytes, so `before`
    /// does.
    pub(crate) untracked: bool,
    /// The bytes an untracked net, or a param in a param net, held as the microstep opened; `None` while it holds no
    /// value.
    pub(crate) before: Option<Vec<u8>>,
    /// The param net and the bytes of it, for a watch of a param in a param net.
    pub(crate) field: Option<(DigitalNetId, Range<usize>)>,
}

impl ArmedWatch {
    /// `watch` of the wait `wait`, over the nets of `plan` as `store` holds them.
    pub(crate) fn new(plan: &DigitalPlan, store: &Store, wait: u32, watch: HostWatch) -> ArmedWatch {
        let field = plan.param_blocks().param(watch.place.0).map(|place| (place.block.net, place.field.range()));
        let untracked = plan.nets.get(watch.place.0.0 as usize).is_some_and(|spec| {
            spec.is_quiet() && spec.count == 0 && spec.kind == DigitalNetKind::Discrete && watch.condition != WatchCondition::Record
        });
        let mut armed = ArmedWatch { wait, watch, untracked, before: None, field };
        armed.open(store);
        armed
    }

    /// A microstep opens: notes what an untracked net holds.
    pub(crate) fn open(&mut self, store: &Store) {
        let net = self.watch.place.0;
        if let Some((block, range)) = &self.field {
            self.before = Some(store.value(*block)[range.clone()].to_vec());
        } else if self.untracked {
            self.before = (!store.is_first(net)).then(|| store.value(net).to_vec());
        }
    }

    /// What the watched place holds now.
    pub(crate) fn value<'s>(&self, store: &'s Store) -> &'s [u8] {
        match &self.field {
            Some((block, range)) => &store.value(*block)[range.clone()],
            None => store.value_at(self.watch.place.0, self.watch.place.1),
        }
    }

    /// Whether the place changed in the microstep; the initial value is a change.
    pub(crate) fn changed(&self, store: &Store) -> bool {
        let (net, element) = self.watch.place;
        match &self.before {
            Some(before) => self.value(store) != before.as_slice(),
            None if self.untracked => !store.is_first(net),
            None => store.changed_at(net, element),
        }
    }

    /// Whether the place went from `!level` to `level` in the microstep. The initial value has no value before it, or is
    /// its own, so it is no edge; an array net as a whole has no level.
    pub(crate) fn went(&self, store: &Store, level: bool) -> bool {
        let (net, element) = self.watch.place;
        let before = match (&self.before, element) {
            (Some(before), _) => before.as_slice(),
            (None, _) if self.untracked => return false,
            (None, Some(element)) => store.element_previous(net, element),
            (None, None) if store.array(net).is_some() => return false,
            (None, None) => store.previous(net),
        };
        let is_true = |bytes: &[u8]| bytes.iter().any(|byte| *byte != 0);
        self.changed(store) && is_true(before) != level && is_true(self.value(store)) == level
    }

    /// Whether the watch fires in the microstep `here`, whose functions and reactions ran.
    pub(crate) fn fires(&self, store: &Store, queue: &Queue, here: Instant) -> bool {
        let (net, element) = self.watch.place;
        match &self.watch.condition {
            WatchCondition::Change => self.changed(store),
            WatchCondition::Rise => self.went(store, true),
            WatchCondition::Fall => self.went(store, false),
            WatchCondition::Equals(bytes) if self.field.is_some() => self.changed(store) && self.value(store) == bytes.as_slice(),
            WatchCondition::Equals(bytes) => self.changed(store) && store.holds(net, element, bytes),
            WatchCondition::Record => queue.holds_made_at(net, element, here),
        }
    }
}

/// What a host that pauses the run waits for. Empty in a run no host pauses: a microstep then tests one empty list.
#[derive(Debug, Default)]
pub(crate) struct HostWaits {
    /// The watches, in the order the host gave them.
    pub(crate) watches: Vec<ArmedWatch>,
    /// The tick the host waits for.
    pub(crate) stop: Option<DigitalTick>,
    /// The tick, about to run, that suspends after its microstep 0 (`EngineDigital::stop_first_microstep`).
    pub(crate) first: Option<DigitalTick>,
    /// A watch fired in the instant the look-ahead runs.
    pub(crate) fired_ahead: bool,
    /// The waits for what the host itself does: a force or a release that takes effect.
    pub(crate) forces: Vec<u32>,
    /// A force or a release took effect in the microstep.
    pub(crate) forced: bool,
}

impl HostWaits {
    /// Notes that a force or a release took effect in the microstep.
    pub(crate) fn note_force(&mut self) {
        self.forced = true;
    }

    /// A microstep opens: the watches of untracked nets note what those hold.
    pub(crate) fn open_microstep(&mut self, store: &Store) {
        self.forced = false;
        for armed in &mut self.watches {
            armed.open(store);
        }
    }

    /// The index of each wait that fires in the microstep `here`, once each: those for a force first, then those with a watch,
    /// in the order of the watches.
    pub(crate) fn fired(&self, store: &Store, queue: &Queue, here: Instant) -> Vec<u32> {
        let mut fired = if self.forced { self.forces.clone() } else { Vec::new() };
        for armed in &self.watches {
            if !fired.contains(&armed.wait) && armed.fires(store, queue, here) {
                fired.push(armed.wait);
            }
        }
        fired
    }

    /// Whether a watch reads `net`, a `QUIET` one: a commit to it keeps the instant running, so that the watch sees it.
    /// A watch on a record's emissions reads the reactions, not the net.
    pub(crate) fn reads(&self, net: DigitalNetId) -> bool {
        self.watches.iter().any(|armed| armed.watch.place.0 == net && armed.watch.condition != WatchCondition::Record)
    }

    /// The nets watched.
    pub(crate) fn nets(&self) -> impl Iterator<Item = DigitalNetId> + '_ {
        self.watches.iter().map(|armed| armed.watch.place.0)
    }

    /// The tick the host waits for, when it lies after `now`.
    pub(crate) fn stop_after(&self, now: DigitalTick) -> Option<DigitalTick> {
        self.stop.filter(|stop| *stop > now)
    }

    /// Whether the instant `at` suspends after its microstep 0.
    pub(crate) fn stops_at(&self, at: DigitalTick) -> bool {
        self.stop == Some(at) || self.first == Some(at)
    }

    /// Notes whether a watch fired in the instant a look-ahead runs.
    pub(crate) fn note_ahead(&mut self, fired: bool) {
        self.fired_ahead = fired;
    }

    /// Whether a watch fired in the instant the look-ahead ran last.
    pub(crate) fn fired_ahead(&self) -> bool {
        self.fired_ahead
    }
}
