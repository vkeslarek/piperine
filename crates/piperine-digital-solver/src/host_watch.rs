//! What the host watches and forces while a run pauses for it: the watches on nets and the stop at a time that suspend
//! an instant, and the forces that lie over a net.

use std::ops::Range;

use crate::engine::{EngineDigital, HostEntry};
use crate::error::DigitalError;
use crate::net::{DigitalNetId, DigitalNetKind};
use crate::plan::DigitalPlan;
use crate::queue::{Instant, PendingKind, Queue};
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
struct ArmedWatch {
    /// The index of the wait it belongs to.
    wait: u32,
    /// What it watches, and when it fires.
    watch: HostWatch,
    /// The net is a `QUIET` one of one carrier: the store keeps neither its stamp nor its previous bytes, so `before`
    /// does.
    untracked: bool,
    /// The bytes an untracked net, or a param in a param net, held as the microstep opened; `None` while it holds no
    /// value.
    before: Option<Vec<u8>>,
    /// The param net and the bytes of it, for a watch of a param in a param net.
    field: Option<(DigitalNetId, Range<usize>)>,
}

impl ArmedWatch {
    /// `watch` of the wait `wait`, over the nets of `plan` as `store` holds them.
    fn new(plan: &DigitalPlan, store: &Store, wait: u32, watch: HostWatch) -> ArmedWatch {
        let field = plan.param_blocks().param(watch.place.0).map(|place| (place.block.net, place.field.range()));
        let untracked = plan.nets.get(watch.place.0.0 as usize).is_some_and(|spec| {
            spec.is_quiet() && spec.count == 0 && spec.kind == DigitalNetKind::Discrete && watch.condition != WatchCondition::Record
        });
        let mut armed = ArmedWatch { wait, watch, untracked, before: None, field };
        armed.open(store);
        armed
    }

    /// A microstep opens: notes what an untracked net holds.
    fn open(&mut self, store: &Store) {
        let net = self.watch.place.0;
        if let Some((block, range)) = &self.field {
            self.before = Some(store.value(*block)[range.clone()].to_vec());
        } else if self.untracked {
            self.before = (!store.is_first(net)).then(|| store.value(net).to_vec());
        }
    }

    /// What the watched place holds now.
    fn value<'s>(&self, store: &'s Store) -> &'s [u8] {
        match &self.field {
            Some((block, range)) => &store.value(*block)[range.clone()],
            None => store.value_at(self.watch.place.0, self.watch.place.1),
        }
    }

    /// Whether the place changed in the microstep; the initial value is a change.
    fn changed(&self, store: &Store) -> bool {
        let (net, element) = self.watch.place;
        match &self.before {
            Some(before) => self.value(store) != before.as_slice(),
            None if self.untracked => !store.is_first(net),
            None => store.changed_at(net, element),
        }
    }

    /// Whether the place went from `!level` to `level` in the microstep. The initial value has no value before it, or is
    /// its own, so it is no edge; an array net as a whole has no level.
    fn went(&self, store: &Store, level: bool) -> bool {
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
    fn fires(&self, store: &Store, queue: &Queue, here: Instant) -> bool {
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
    watches: Vec<ArmedWatch>,
    /// The tick the host waits for.
    stop: Option<DigitalTick>,
    /// The tick, about to run, that suspends after its microstep 0 (`EngineDigital::stop_first_microstep`).
    first: Option<DigitalTick>,
    /// A watch fired in the instant the look-ahead runs.
    fired_ahead: bool,
    /// The waits for what the host itself does: a force or a release that takes effect.
    forces: Vec<u32>,
    /// A force or a release took effect in the microstep.
    forced: bool,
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

impl EngineDigital {
    /// What the host waits for from now on, in place of the last call's: each watch with the index of its wait, and the
    /// tick whose instant suspends after its microstep 0. Every net named is one of the plan's.
    pub fn watch_host(&mut self, watches: Vec<(u32, HostWatch)>, stop: Option<DigitalTick>) {
        let watches = watches.into_iter().map(|(wait, watch)| ArmedWatch::new(&self.plan, &self.store, wait, watch)).collect();
        self.host_waits = HostWaits { watches, stop, first: None, ..HostWaits::default() };
    }

    /// The waits, by index, a force or a release of the host's fires from now on, in the microstep it takes effect in:
    /// said after `watch_host`, whose next call forgets them.
    pub fn watch_forces(&mut self, waits: Vec<u32>) {
        self.host_waits.forces = waits;
    }

    /// What suspends the instant after the microstep `here`, whose reactions ran: the watches that fired, and, after
    /// the microstep 0 of an instant that `opens` there, the time the host waits for.
    pub(crate) fn host_stop_after(&mut self, here: Instant, opens: bool) -> Option<EngineHostStop> {
        let fired = self.host_waits.fired(&self.store, &self.queue, here);
        let (at, microstep) = here;
        let timed = opens && microstep == 0 && self.host_waits.stops_at(at);
        if timed {
            self.host_waits.first = None;
        }
        (timed || !fired.is_empty()).then_some(EngineHostStop { fired, microstep })
    }

    /// The instant `tick`, about to run, suspends after its microstep 0.
    pub fn stop_first_microstep(&mut self, tick: DigitalTick) {
        self.host_waits.first = Some(tick);
    }

    /// Forces `net`, or its `element`, to `bytes` from `at` on: due as a host commit is (`EngineDigital::host_commit`).
    /// The net keeps the bytes whatever its writers give it, until a release; a second force replaces the bytes.
    ///
    /// Refused by name, and nothing changes: a place that is no discrete net or element of an array net, bytes that are
    /// not the whole of it, a param, a record stream, and, in a plan that holds a fused unit, any net on a pin of an instance.
    pub fn host_force(&mut self, net: DigitalNetId, element: Option<u64>, bytes: &[u8], at: DigitalTick) -> Result<(), DigitalError> {
        self.check_force(net, element, bytes.len())?;
        self.push_host(HostEntry { kind: PendingKind::Force, net, element, offset: 0, bytes }, at)
    }

    /// What `host_force` refuses a force of `net`, or of its `element`, to a value of `length` bytes for. Nothing changes.
    pub fn check_force(&self, net: DigitalNetId, element: Option<u64>, length: usize) -> Result<(), DigitalError> {
        if length != self.forceable_size(net, element)? as usize {
            return Err(self.host_refusal(net, "a force gives the whole value of the net"));
        }
        Ok(())
    }

    /// Releases `net`, or its `element`, from its force at `at`: it takes the value its writers last gave.
    /// Refused by name, and nothing changes, when the place is not forced by then.
    pub fn host_release(&mut self, net: DigitalNetId, element: Option<u64>, at: DigitalTick) -> Result<(), DigitalError> {
        self.check_release(net, element, at)?;
        self.push_host(HostEntry { kind: PendingKind::Release, net, element, offset: 0, bytes: &[] }, at)
    }

    /// What `host_release` refuses a release of `net`, or of its `element`, at `at` for. Nothing changes.
    pub fn check_release(&self, net: DigitalNetId, element: Option<u64>, at: DigitalTick) -> Result<(), DigitalError> {
        self.forceable_size(net, element)?;
        let forced = match self.queue.last_force(net, element, self.host_due(at)) {
            Some(asked) => asked == PendingKind::Force,
            None => self.store.under_force(net, element).is_some(),
        };
        if !forced {
            return Err(self.host_refusal(net, "it is not forced and no force of it is due by then"));
        }
        Ok(())
    }

    /// The size of the value of `net`, or of its `element`, when the host may force it; the refusal when it may not.
    fn forceable_size(&self, net: DigitalNetId, element: Option<u64>) -> Result<u32, DigitalError> {
        if net.is_param_field() {
            return Err(self.host_refusal(net, "a param is set, not forced"));
        }
        let Some(spec) = self.plan.nets.get(net.0 as usize) else {
            return Err(DigitalError::HostWrite { net: format!("#{}", net.0), reason: "no such net" });
        };
        let refused = if self.plan.holds_units() && self.plan.is_on_a_pin(net) {
            "a net cannot be forced beside fused units; to force it, run the design unfused (the host's `RequestOptions::fusion` set to members)"
        } else if spec.kind == DigitalNetKind::Event {
            "an event net holds no value to force"
        } else if spec.record {
            "a record stream holds no value to force"
        } else if self.plan.analysis().is_param_net(net) {
            "a param is set, not forced"
        } else {
            match element {
                None if spec.count > 0 => "an array net is forced one element at a time",
                Some(element) if element >= spec.count => "the net has no such element",
                _ => return Ok(spec.size),
            }
        };
        Err(self.host_refusal(net, refused))
    }

    /// The refusal of what the host asks of `net`.
    fn host_refusal(&self, net: DigitalNetId, reason: &'static str) -> DigitalError {
        DigitalError::HostWrite { net: self.plan.net_name(net), reason }
    }
}
