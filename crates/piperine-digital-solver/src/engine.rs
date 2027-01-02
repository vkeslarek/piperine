//! The facade of the ABI engine: one value, `Digital`, owning the store, the
//! queue and the observation buffer of a bound plan. Its methods mirror the
//! discrete side of the owner protocol one to one (ABI §8.5, Annex D).

pub mod advance;
pub mod aside;
pub mod crossing_gate;
pub mod instant;
pub mod observed;
mod tangent;
mod host_watch;

use std::collections::BTreeSet;
use std::borrow::Cow;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::change_measure::ChangeMeasures;
use crate::engine::instant::{ReachedNets, SettleSlots, SettledNets};
use crate::engine::observed::ObservedNets;
use crate::fused::FusedPasses;
use crate::host_watch::{EngineHostStop, HostWaits};
use crate::net::{DigitalNetId, DigitalNetKind};
use crate::observe::{ObservationBuffer, ObservedEvent, ObserveObservation, WatchSet};
use crate::passing::PassingValues;

use crate::plan::{DigitalBinding, DigitalPlan, NetWriter};
use crate::queue::{Instant, Pending, PendingKind, Queue, QueueMark, QueueWriter};
use crate::run::{InstantEnvironment, DirtyContent, DirtyOrder, FunctionRun};
use crate::settle::SettleCommits;
use crate::shared_bytes::SharedBytes;
use crate::store::{Store, StoreMark};
use crate::tangent::CarrierTangents;
use crate::tangent::commit::CommitTangents;
use crate::tangent::held::WrittenPlace;
use crate::tangent::position::TangentPosition;
use crate::tick::DigitalTick;
use crate::error::DigitalError;
use crate::landing::TimePointRule;
use crate::limits::DigitalLimits;

/// The latest ticks a reaction's `HORIZON` may reach at an instant (ABI §7.1, Annex D).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineHorizon {
    /// The stop time: the bound when nothing queued reaches the reaction.
    pub stop: DigitalTick,
    /// The bound for a reaction a `CROSS` watch can reach: the current instant while the analog side
    /// has unknowns, the stop time when it has none.
    pub crossing: DigitalTick,
}

impl EngineHorizon {
    /// The same bound for every reaction.
    pub fn uniform(t: DigitalTick) -> EngineHorizon {
        EngineHorizon { stop: t, crossing: t }
    }
}

/// How an instant runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EngineMode {
    /// An instant of an equilibrium (`STATIC` reads 1).
    pub is_static: bool,
    /// Fire `SETTLE` once the microstep loop is quiet, unless an analog-read net passed through
    /// a value in a transient instant (`EngineOutcome::passing`): the owner then runs the phase after
    /// it has read them (a zero-width solve).
    pub settle: bool,
}

/// The answer to a host write checked on a shadow of the store (ABI §9.3, §9.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineShadow {
    /// Commit it (also the answer for a net outside the parameter cone).
    Accept,
    /// A `check` pin of the written param came out false: its path.
    Refused {
        /// The path of the check pin that returned false.
        check: String,
    },
    /// A function of the cone returned `RESHAPE`: the instance's path.
    Reshape {
        /// The path of the instance that returned `RESHAPE`.
        instance: String,
    },
}

/// What running an instant did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EngineOutcome {
    /// The nets the analog side reads that the instant changed, with their bytes after it.
    pub boundary: Vec<(DigitalNetId, Vec<u8>)>,
    /// The event nets that fired in the instant.
    pub fired: Vec<DigitalNetId>,
    /// A host write to a `PARAM` or `GLOBAL` net applied.
    pub host_param_write: bool,
    /// A reaction returned `FINISH`.
    pub finish: bool,
    /// How many microsteps ran.
    pub microsteps: u32,
    /// The nets the analog side reads and the bytes the held settle commits will give them: the
    /// solve that arrives at the next time point reads these (§15 S2).
    pub settle_boundary: Vec<(DigitalNetId, Vec<u8>)>,
    /// Those commits continue the motion of the time points before (§15 S3): the step that reads them reads no jump.
    pub settle_continues: bool,
    /// When an analog-read net held a value at the end of one microstep of a transient instant and
    /// lost it at a later one (a pulse, docs/spec §15.2 rule 4), in any part of the instant up to
    /// this one (a suspension for the host's waits keeps the record): the state the owner's
    /// zero-width solve at the instant reads, each analog-read net the instant changed at the first value it
    /// passed through, or at its value after the instant. The settle phase has not run then, even
    /// under `EngineMode::settle`: it follows that solve. Empty otherwise, and always in an equilibrium.
    pub passing: Vec<(DigitalNetId, Vec<u8>)>,
    /// The instant suspended for a wait of the host's (`EngineDigital::watch_host`): host commits made now are due at its
    /// next microstep, and the next `run_instant` at the same tick continues it (ABI Annex D).
    pub host_stop: Option<EngineHostStop>,
}

/// What a checkpoint and a mark both keep beside the store and the queue: the dirty steps, the count of observations,
/// the clock and the bookkeeping of the instant being run. Small, so it is copied whichever way the nets are saved.
#[derive(Clone, Debug, PartialEq)]
struct EnginePosition {
    /// The dirty steps of the order.
    dirty: DirtyContent,
    observed: usize,
    now: DigitalTick,
    call: u32,
    running: bool,
    suspended: Option<(DigitalTick, u32)>,
    /// What the analog-read nets passed through in the instant it was taken in.
    passing: PassingValues,
    /// The instant suspended by a wait of the host's that fired in its settle phase.
    settle_ran: Option<DigitalTick>,
    /// The settle commits held when it was taken: a restore brings them back, so a rejected step
    /// keeps them for the retried time point and a landing it made is taken back (§15 S5).
    settle_commits: SettleCommits,
    /// What the fused units' calls left for later microsteps of the instant it was taken in.
    passes: FusedPasses,
    /// The derivatives of a run with gradients; `None` in any other.
    tangents: Option<TangentPosition>,
}

impl EnginePosition {
    /// The bookkeeping of `engine` now.
    fn of(engine: &EngineDigital) -> EnginePosition {
        EnginePosition {
            dirty: engine.dirty.content(),
            observed: engine.observation.mark(),
            now: engine.now,
            call: engine.call,
            running: engine.running,
            suspended: engine.suspended,
            passing: engine.passing.clone(),
            settle_ran: engine.settle_ran,
            settle_commits: engine.settle_commits.clone(),
            passes: engine.plan.passes.clone(),
            tangents: engine.tangents.as_ref().map(TangentPosition::of),
        }
    }

    /// Puts the bookkeeping of `engine` back as it was taken; the observations made since are forgotten.
    fn restore(&self, engine: &mut EngineDigital) {
        engine.dirty.restore(&self.dirty);
        engine.observation.truncate(self.observed);
        engine.now = self.now;
        engine.call = self.call;
        engine.running = self.running;
        engine.suspended = self.suspended;
        engine.passing = self.passing.clone();
        engine.settle_ran = self.settle_ran;
        engine.settle_commits = self.settle_commits.clone();
        engine.plan.passes = self.passes.clone();
        let current = engine.tangents.take();
        engine.tangents = self.tangents.as_ref().map(|position| position.restore(current));
    }
}

/// The engine's state at one point: the store, the queue, how many observations existed, and the
/// bookkeeping that follows them. Taking and restoring one calls no device (ABI §8.5, Annex D, §8.2, §8.3).
#[derive(Clone, Debug, PartialEq)]
pub struct EngineCheckpoint {
    store: Store,
    queue: Queue,
    /// The dirty steps, the clock and the bookkeeping of the instant.
    position: EnginePosition,
}

/// A place of the engine to rewind to without a copy of its state: the journal
/// positions of the store and the queue, and the small bookkeeping. Taking one opens a journal
/// that `Digital::release` closes; marks nest and are released newest first.
#[derive(Clone, Debug)]
pub struct Mark {
    store: StoreMark,
    queue: QueueMark,
    /// The dirty steps (in the size of what is dirty), the clock and the bookkeeping of the instant.
    position: EnginePosition,
}

impl Mark {
    /// How many dirty steps of the order the mark saved (a diagnostic): a mark costs what is dirty.
    pub fn dirty_steps(&self) -> usize {
        self.position.dirty.len()
    }
}

impl EngineCheckpoint {
    /// The tick of the last instant entered when it was taken.
    pub fn now(&self) -> DigitalTick {
        self.position.now
    }

    /// Each commit pending when it was taken, with the ticks left from that instant to the one it is due at.
    pub fn pending(&self) -> Vec<(&Pending, i64)> {
        self.queue.all().map(|pending| (pending, pending.due.0.0 - self.position.now.0)).collect()
    }

    /// The bytes of every element of array net `net`, one after another, an element never committed at its initial value; `None`
    /// for a net that is no array.
    pub fn array_value(&self, net: DigitalNetId) -> Option<Vec<u8>> {
        let array = self.store.array(net)?;
        Some((0..array.count()).flat_map(|element| array.value(element).iter().copied()).collect())
    }
}

/// What the host asks of a net: a commit, a force or a release.
pub(crate) struct HostEntry<'b> {
    /// Which of them.
    pub(crate) kind: PendingKind,
    /// The net.
    pub(crate) net: DigitalNetId,
    /// The element of an array net; `None` for a net of one carrier.
    pub(crate) element: Option<u64>,
    /// The first byte written.
    pub(crate) offset: u32,
    /// The bytes; none for a release and for a firing.
    pub(crate) bytes: &'b [u8],
}

/// The discrete engine over a bound plan.
#[derive(Debug)]
pub struct EngineDigital {
    pub(crate) plan: DigitalPlan,
    pub(crate) limits: DigitalLimits,
    /// Which scheduled instants a look-ahead lands on.
    pub(crate) rule: TimePointRule,
    pub(crate) store: Store,
    pub(crate) queue: Queue,
    pub(crate) observation: ObservationBuffer,
    pub(crate) dirty: DirtyOrder,
    /// The tick of the last instant entered.
    pub(crate) now: DigitalTick,
    /// The tick whose microstep 0 `settle_definitions` already opened, and whether a host write to a param applied
    /// there: `run_instant` at that tick goes on with that microstep.
    pub(crate) opened_by_settle: Option<(DigitalTick, bool)>,
    /// The commits of the settle phase held for the next time point (§15 S1).
    pub(crate) settle_commits: SettleCommits,
    /// How a change of each net those commits write is measured.
    pub(crate) change_measures: ChangeMeasures,
    /// Numbers the commits of a microstep (ABI §9.2).
    pub(crate) call: u32,
    pub(crate) running: bool,
    /// An instant suspended for the host's waits: its tick and the microstep it continues at.
    pub(crate) suspended: Option<(DigitalTick, u32)>,
    /// What a host that pauses the run waits for: nothing in a run no host pauses.
    pub(crate) host_waits: HostWaits,
    /// The flags a look-ahead reads before each instant; `None` reads nothing (`heed_cancel`).
    pub(crate) cancel: Option<Arc<[Arc<AtomicBool>]>>,
    /// The instant whose settle phase ran before a wait of the host's suspended it: resumed, it does not run it again.
    pub(crate) settle_ran: Option<DigitalTick>,
    /// What the analog-read nets have passed through in the instant being run, over all its parts:
    /// a suspension for the host's waits keeps it, a new instant starts it again, and a `reopen`
    /// starts it again from the values the nets hold (the owner has read the instant so far).
    pub(crate) passing: PassingValues,
    /// The instant the last `run_instant` ran to its end and the last microstep it ran, for `reopen`.
    pub(crate) last_run: Option<(DigitalTick, u32)>,
    /// `GMIN` and `SOURCE_SCALE` as reactions and discrete functions read them.
    pub(crate) continuation: (f64, f64),
    /// The engine is lent to an analysis at the instant it is at (`set_aside`): `STATIC` reads false in every instant.
    pub(crate) at_instant: bool,
    /// The full copies of the state `checkpoint` has taken (a diagnostic).
    pub(crate) checkpoints_taken: std::sync::atomic::AtomicU64,
    /// Where each net's settled value sits among the commits due at the microstep being applied.
    pub(crate) settle_slots: SettleSlots,
    /// The nets that changed or fired in a microstep, as the store lists them: reused from microstep to microstep.
    pub(crate) changed_nets: Vec<DigitalNetId>,
    /// The commits due at a microstep, as the queue gives them: reused from microstep to microstep.
    pub(crate) due_commits: Vec<Pending>,
    /// The nets the commits due at a microstep wrote: reused from microstep to microstep.
    pub(crate) settled: SettledNets,
    /// The nets an instant fired and the analog-read nets it changed: reused from instant to instant.
    pub(crate) reached: ReachedNets,
    /// The derivatives the nets hold; `None` in a run with no gradient.
    pub(crate) tangents: Option<CarrierTangents>,
    /// What changed of the nets only a variable of the host reads.
    pub(crate) observed: ObservedNets,
}

impl EngineDigital {
    /// An engine over `plan`; `rule` decides which scheduled instants a look-ahead lands on.
    pub fn new(plan: DigitalPlan, limits: DigitalLimits, rule: TimePointRule) -> EngineDigital {
        let mut store = Store::new(&plan.nets);
        // A param holds its initial value from the start, before any run (§5.3.1): a host `set`
        // checks its `where` against the other params' values, which a zeroed store would not give.
        for (index, net) in plan.nets.iter().enumerate() {
            if net.param && !net.initial_value.is_empty() {
                store.seed(DigitalNetId(index as u32), &net.initial_value);
            }
        }
        let dirty = DirtyOrder::all(&plan);
        EngineDigital {
            plan,
            limits,
            rule,
            store,
            queue: Queue::new(),
            observation: ObservationBuffer::new(),
            dirty,
            now: DigitalTick(0),
            opened_by_settle: None,
            settle_commits: SettleCommits::default(),
            change_measures: ChangeMeasures::default(),
            call: 0,
            running: false,
            suspended: None,
            host_waits: HostWaits::default(),
            cancel: None,
            settle_ran: None,
            passing: PassingValues::default(),
            last_run: None,
            continuation: (0.0, 1.0),
            at_instant: false,
            checkpoints_taken: std::sync::atomic::AtomicU64::new(0),
            settle_slots: SettleSlots::default(),
            changed_nets: Vec::new(),
            due_commits: Vec::new(),
            settled: SettledNets::default(),
            reached: ReachedNets::default(),
            tangents: None,
            observed: ObservedNets::default(),
        }
    }

    /// The last microstep of the last instant entered: 0 for one passed over, and for one a look-ahead ran. In an instant
    /// suspended for the host it is the one before the microstep it goes on at.
    pub fn last_microstep(&self) -> u32 {
        let last = self.last_run.filter(|(tick, _)| *tick == self.now).map(|(_, last)| last);
        match self.suspended {
            // reopened for its settle phase, an instant goes on at the last microstep itself
            Some((tick, next)) if tick == self.now && last != Some(next) => next.saturating_sub(1),
            _ => last.unwrap_or(0),
        }
    }

    /// The rule that decides which scheduled instants a look-ahead lands on.
    pub fn time_point_rule(&self) -> TimePointRule {
        self.rule
    }

    /// Sets the values reactions and discrete functions read as `GMIN` and `SOURCE_SCALE`
    /// (ABI §7.1): the owner's continuation values at rest, given before `start`, where every
    /// function is evaluated. 0 and 1 until set.
    pub fn set_continuation(&mut self, gmin: f64, source_scale: f64) {
        self.continuation = (gmin, source_scale);
    }

    /// The ambient of an instant at `tick` (see `InstantEnvironment::at`), with the continuation values.
    pub(crate) fn ambient(&self, tick: DigitalTick) -> InstantEnvironment {
        let (gmin, source_scale) = self.continuation;
        InstantEnvironment { gmin, source_scale, time: self.plan.time_of(tick.0), ..InstantEnvironment::at(tick, self.plan.resolution.seconds_per_tick) }
    }

    /// An analysis from initial values (ABI §8.2, §8.3): zero the store, drop the queue, commit every
    /// `init` at (0, 0) and fire `START`. No device is called; the first instant applies them. The
    /// held settle commits stay: those of the previous sweep point land at this point (§15 S6),
    /// and the owner drops them at a sweep's end (`drop_settle_commits`).
    pub fn start(&mut self) -> Result<(), DigitalError> {
        self.start_at(DigitalTick(0))
    }

    /// `start`, with the inits committed and `START` fired at `(tick, 0)`: a run that begins later
    /// than time zero (a transient whose start time is not 0).
    pub fn start_at(&mut self, tick: DigitalTick) -> Result<(), DigitalError> {
        self.store = Store::new(&self.plan.nets);
        self.queue = Queue::new();
        self.observation.clear();
        self.dirty = DirtyOrder::all(&self.plan);
        self.now = tick;
        self.call = 0;
        self.running = true;
        self.suspended = None;
        self.settle_ran = None;
        self.opened_by_settle = None;
        if let Some(tangents) = &mut self.tangents {
            tangents.begin_on(&self.plan);
        }
        self.schedule_initial_values(tick);
        // A carrier with no initial value that an undelayed definition drives holds the definition's value from the
        // start (part III 8.2.21): its first write is its initial value, so it is no change from a value it never held
        for (i, net) in self.plan.nets.iter().enumerate() {
            let defined = matches!(self.plan.analysis().writer(DigitalNetId(i as u32)), NetWriter::Function { .. });
            if net.initial_value.is_empty() && !net.param && defined && net.kind == DigitalNetKind::Discrete {
                self.store.expect_initial(DigitalNetId(i as u32));
            }
        }
        for net in self.plan.analysis().start_nets().to_vec() {
            self.fire(net, tick)?;
        }
        self.follow_delays();
        self.refresh_tangents();
        Ok(())
    }

    /// Gives each net its value of the start: stamped, seeded or queued as a commit of the instant `tick`, and marks
    /// those a definition is to write.
    fn schedule_initial_values(&mut self, tick: DigitalTick) {
        for (i, net) in self.plan.nets.iter().enumerate() {
            // An array net's initial commit changes every element in its microstep without writing one (part IV
            // §13 rule 6, §5.1.8): the store stamps it, and no element is materialized.
            if net.count > 0 {
                self.store.stamp_initial_array(DigitalNetId(i as u32));
                continue;
            }
            if net.initial_value.is_empty() {
                continue;
            }
            // A param's initial value is its value from the start, not a change (§5.3.1).
            if net.param {
                self.store.seed(DigitalNetId(i as u32), &net.initial_value);
                continue;
            }
            // the store holds a constant least delay from the start
            if net.bounds_delay {
                continue;
            }
            self.call += 1;
            self.store.expect_initial(DigitalNetId(i as u32));
            let pending = Pending {
                kind: PendingKind::Commit,
                net: DigitalNetId(i as u32),
                element: None,
                offset: 0,
                bytes: self.queue.spare_bytes().copy(&net.initial_value),
                writer: QueueWriter::Host,
                statement: 0,
                made: (tick, 0),
                call: self.call,
                due: (tick, 0),
                tangent: self.tangents.as_ref().map(|tangents| tangents.of_host(&WrittenPlace { net: DigitalNetId(i as u32), element: None, bytes: 0..net.size, whole: true }, true)),
            };
            self.queue.push(pending, false);
        }
    }

    /// The tick of the next thing to run: the earliest queued commit or the time the host waits for, or the current tick
    /// while functions still wait for their first evaluation.
    pub fn next_due(&self) -> Option<DigitalTick> {
        let queued = self.queue.next_due().map(|(t, _)| t);
        let queued = match self.host_waits.stop_after(self.now) {
            Some(stop) => Some(queued.map_or(stop, |t| t.min(stop))),
            None => queued,
        };
        match (queued, !self.dirty.is_empty()) {
            (Some(t), true) => Some(t.min(self.now)),
            (Some(t), false) => Some(t),
            (None, true) => Some(self.now),
            (None, false) => None,
        }
    }

    /// Whether the instant `at` would do nothing: no commit is due at or before `at`, no instant
    /// is suspended for the host, no function waits to run and no pin is bound to `SETTLE`, whose
    /// phase would run reactions at a time point; and the host does not wait for `at`. A step that ends at such a tick may skip the
    /// instant and [`pass_instant`](Self::pass_instant) instead.
    pub fn is_idle_at(&self, at: DigitalTick) -> bool {
        self.suspended.is_none()
            && self.dirty.is_empty()
            && !self.host_waits.stops_at(at)
            && self.plan.analysis().settle_nets().is_empty()
            && self.queue.next_due().is_none_or(|(due, _)| due > at)
    }

    /// Moves the engine's clock to `at` as an instant that ran nothing leaves it: the tick a host
    /// commit or a shadow made next reads as `now`. For a tick [`is_idle_at`](Self::is_idle_at) holds.
    /// Its microstep 0, which had nothing to do, counts as run: what the host does there afterwards
    /// ([`reopen`](Self::reopen)) is due at microstep 1.
    pub fn pass_instant(&mut self, at: DigitalTick) {
        self.now = at;
        self.last_run = Some((at, 0));
        self.plan.passes.begin_instant();
    }

    /// Whether an analysis has started this engine: its store holds the state its instants left.
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Gives the param pin `net` the value `bytes` as the value it holds from the start of the run,
    /// which a `set` before the run is (§5.3.1): no change, `PREVIOUS` the same bytes. Only for a
    /// param net, before the first instant.
    pub fn seed_param(&mut self, net: DigitalNetId, bytes: &[u8]) {
        let (net, offset, _) = self.plan.place_of(net);
        self.store.seed_at(net, offset, bytes);
    }

    /// Marks the carrier `net` as holding no value yet, so the host's write that starts the run is
    /// its initial value (§5.3, D8): a change whatever the bytes, `PREVIOUS` the same bytes. Only
    /// before the first instant.
    pub fn expect_initial(&mut self, net: DigitalNetId) {
        self.store.expect_initial(net);
    }

    /// A commit by the host to `element` of array net `net`, due at microstep 0 of `at` (as `host_commit`). The element
    /// is checked against the net's `count`.
    /// Kept for a host that commits one element of an array net (`tests/array_nets.rs`).
    pub fn host_commit_element(&mut self, net: DigitalNetId, element: u64, offset: u32, bytes: &[u8], at: DigitalTick) -> Result<(), DigitalError> {
        let Some(spec) = self.plan.nets.get(net.0 as usize).filter(|spec| spec.count > 0) else {
            return Err(DigitalError::HostWrite { net: format!("#{}", net.0), reason: "no such array net" });
        };
        if element >= spec.count || offset as u64 + bytes.len() as u64 > spec.size as u64 {
            return Err(DigitalError::HostWrite {
                net: spec.name.clone(),
                reason: "the element or its bytes lie outside the array net",
            });
        }
        self.push_host(HostEntry { kind: PendingKind::Commit, net, element: Some(element), offset, bytes }, at)
    }

    /// Queues `entry` of the host's, due at microstep 0 of `at`, or, while the instant `at` is suspended, at the
    /// microstep it continues at. Entries due at one instant apply in the order the host made them, whichever
    /// suspension it made them in.
    /// Refused inside a microstep a fused unit already ran ahead of, in an instant suspended before its end: the unit
    /// would not see it.
    /// In a run with gradients a force is refused: it cuts what it holds from the params.
    pub(crate) fn push_host(&mut self, entry: HostEntry<'_>, at: DigitalTick) -> Result<(), DigitalError> {
        if entry.kind != PendingKind::Commit && self.tangents.is_some() {
            return Err(DigitalError::HostWrite { net: self.plan.nets[entry.net.0 as usize].name.clone(), reason: "a force has no place in a run with gradients: it cuts what it holds from the params" });
        }
        let due = self.host_due(at);
        let ended = self.last_run.is_some_and(|(tick, _)| tick == at);
        if due.1 > 0 && !ended && self.plan.passes.reaches(due.1) {
            return Err(DigitalError::HostWrite {
                net: self.plan.nets[entry.net.0 as usize].name.clone(),
                reason: "a fused unit already ran past the microstep the instant is suspended at; to act there, run the design unfused (the host's `RequestOptions::fusion` set to members)",
            });
        }
        self.call += 1;
        let pending = Pending {
            kind: entry.kind,
            net: entry.net,
            element: entry.element,
            offset: entry.offset,
            bytes: self.queue.spare_bytes().copy(entry.bytes),
            writer: QueueWriter::Host,
            statement: 0,
            made: self.host_due(self.now),
            call: self.call,
            due,
            tangent: self.host_tangents(&entry),
        };
        self.queue.push(pending, false);
        self.refresh_tangents();
        Ok(())
    }

    /// How the commit `entry` of the host's moves, in a run with gradients: as the seeds say of a param and of the first value of a
    /// carrier, and not at all otherwise.
    fn host_tangents(&self, entry: &HostEntry<'_>) -> Option<Box<CommitTangents>> {
        let tangents = self.tangents.as_ref()?;
        let seeded = self.plan.nets[entry.net.0 as usize].param || self.store.is_first(entry.net);
        let end = entry.offset + entry.bytes.len() as u32;
        let place = WrittenPlace { net: entry.net, element: entry.element, bytes: entry.offset..end, whole: false };
        Some(tangents.of_host(&place, seeded))
    }

    /// The instant what the host does at tick `at` is due at: microstep 0, or the microstep a suspended instant
    /// continues at.
    pub(crate) fn host_due(&self, at: DigitalTick) -> Instant {
        match self.suspended {
            Some((tick, microstep)) if tick == at => (at, microstep),
            _ => (at, 0),
        }
    }

    /// The bytes of `element` of array net `net` now.
    pub fn read_element(&self, net: DigitalNetId, element: u64) -> &[u8] {
        self.store.element_value(net, element)
    }

    /// The `length` bytes of `net` from byte `offset` on, the elements of an array net standing one after another; `None`
    /// past its end. Of an array net only the elements the range covers are read, and one alone is not copied: an array
    /// costs what is asked of it, not what it declares (part II §5.1.8).
    pub fn read_window(&self, net: DigitalNetId, offset: u64, length: usize) -> Option<Cow<'_, [u8]>> {
        let end = offset.checked_add(u64::try_from(length).ok()?)?;
        if net.is_param_field() {
            return self.read(net).get(usize::try_from(offset).ok()?..usize::try_from(end).ok()?).map(Cow::Borrowed);
        }
        let spec = self.plan.nets.get(net.0 as usize)?;
        if spec.count == 0 {
            return self.read(net).get(usize::try_from(offset).ok()?..usize::try_from(end).ok()?).map(Cow::Borrowed);
        }
        let size = u64::from(spec.size);
        if end > spec.count.checked_mul(size)? {
            return None;
        }
        if length == 0 {
            return Some(Cow::Borrowed(&[]));
        }
        let (first, last) = (offset / size, (end - 1) / size);
        let skipped = usize::try_from(offset % size).ok()?;
        if first == last {
            return self.read_element(net, first).get(skipped..skipped.checked_add(length)?).map(Cow::Borrowed);
        }
        let mut bytes = Vec::with_capacity(skipped.checked_add(length)?);
        for element in first..=last {
            bytes.extend_from_slice(self.read_element(net, element));
        }
        bytes.drain(..skipped);
        bytes.truncate(length);
        Some(Cow::Owned(bytes))
    }

    /// A commit by the host, due at microstep 0 of `at` (ABI §4.3, §6.4); while the instant `at` is
    /// suspended for the host's waits, due at the microstep it continues at (R7).
    ///
    /// A write to a `STRUCTURAL` net while a run is in progress is refused, and nothing changes (P5).
    ///
    /// A member net of a fused unit is written in its unit's state: a register slot at its offset in `registers`; a
    /// slot of `derived`, or one whose `PREVIOUS` the unit keeps, is refused by name.
    pub fn host_commit(&mut self, net: DigitalNetId, offset: u32, bytes: &[u8], at: DigitalTick) -> Result<(), DigitalError> {
        let (net, offset) = self.commit_target(net, offset, bytes.len())?;
        self.push_host(HostEntry { kind: PendingKind::Commit, net, element: None, offset, bytes }, at)
    }

    /// Where a host commit of `length` bytes at `offset` of `net` lands (the net itself, or the state of the fused unit
    /// it is a member of), or what `host_commit` refuses it for. Nothing changes.
    pub fn commit_target(&self, net: DigitalNetId, offset: u32, length: usize) -> Result<(DigitalNetId, u32), DigitalError> {
        if let Some(place) = self.plan.param_blocks().param(net) {
            let end = offset as u64 + length as u64;
            if end > u64::from(place.field.size) {
                return Err(DigitalError::HostWrite { net: self.plan.net_name(net), reason: "the bytes lie outside the net (an event net holds none)" });
            }
            return Ok((place.block.net, place.field.offset + offset));
        }
        if net.0 as usize >= self.plan.nets.len() {
            return Err(DigitalError::HostWrite { net: format!("#{}", net.0), reason: "no such net" });
        }
        let (target, offset) = self.plan.fused.host_target(&self.plan.nets, net, offset, length)?;
        let spec = &self.plan.nets[target.0 as usize];
        let end = offset as u64 + length as u64;
        if end > spec.size as u64 || (spec.kind == DigitalNetKind::Event && length > 0) {
            return Err(DigitalError::HostWrite {
                net: spec.name.clone(),
                reason: "the bytes lie outside the net (an event net holds none)",
            });
        }
        if spec.structural && self.running {
            return Err(DigitalError::HostWrite { net: spec.name.clone(), reason: "a STRUCTURAL pin cannot change during a run" });
        }
        Ok((target, offset))
    }

    /// Makes the held settle commits due at microstep 0 of `tick`, the next time point (§15 S1, S6),
    /// where `changed()` fires for what they change. The owner calls it when it accepts that time
    /// point, before it runs the instant.
    pub fn land_settle_commits(&mut self, tick: DigitalTick) {
        self.settle_commits.land(tick, &mut self.queue);
        self.refresh_tangents();
    }

    /// Forgets the held settle commits: the stop time was reached or the last sweep point ran (§15 S6).
    pub fn drop_settle_commits(&mut self) {
        self.settle_commits.drop_all();
        self.refresh_tangents();
    }

    /// Whether a settle commit is held, waiting for the next time point.
    /// Kept for the engine's checkpoint and instant tests, and the solver that asks whether a settle holds commits.
    pub fn holds_settle_commits(&self) -> bool {
        !self.settle_commits.is_empty()
    }

    /// Reopens the instant `at` that the last `run_instant` ran to its end, so that the owner goes on
    /// with it instead of starting a fresh one at microstep 0: the next `run_instant(at)` resumes at
    /// the microstep after the last one it ran (`next_microstep`, for a crossing the owner fires there,
    /// §15.2 rule 4) or at the last one (for the settle phase, whose records are stamped `(at, last)`,
    /// §19 Resolution). A host commit or `fire` made meanwhile is due at the microstep it resumes at.
    /// With nothing due at the next microstep the instant runs none: its last one stays the last (§15 step 3.4).
    /// An instant `at` that did not just run to its end is left alone.
    pub fn reopen(&mut self, at: DigitalTick, next_microstep: bool) {
        if let Some((tick, last)) = self.last_run
            && tick == at
        {
            self.suspended = Some((at, if next_microstep { last + 1 } else { last }));
            self.passing.consume();
            if let Some(tangents) = &mut self.tangents {
                tangents.forget_passing();
            }
        }
    }

    /// Fires event net `net`: a commit due at microstep 0 of `at` (ABI §4.3, §6.4).
    pub fn fire(&mut self, net: DigitalNetId, at: DigitalTick) -> Result<(), DigitalError> {
        if self.plan.nets[net.0 as usize].kind != DigitalNetKind::Event {
            return Err(DigitalError::Bind {
                rule: "fire",
                what: vec![format!("net `{}` is not an event net", self.plan.nets[net.0 as usize].name)],
            });
        }
        self.host_commit(net, 0, &[], at)
    }

    /// The state to come back to with `restore`.
    pub fn checkpoint(&self) -> EngineCheckpoint {
        self.checkpoints_taken.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        EngineCheckpoint { store: self.store.clone(), queue: self.queue.clone(), position: EnginePosition::of(self) }
    }

    /// A mark to `rewind` to: the store and the queue journal what changes from here, so no net
    /// is copied. Release it with `release` once it is no longer needed.
    pub fn mark(&mut self) -> Mark {
        Mark { store: self.store.mark(), queue: self.queue.mark(), position: EnginePosition::of(self) }
    }

    /// Puts the engine back as `mark` found it, as `restore` does a checkpoint: store, queue and
    /// observations equal, byte for byte, and no device called. The mark stays open.
    pub fn rewind(&mut self, mark: &Mark) {
        self.store.rewind(&mark.store);
        self.queue.rewind(&mark.queue);
        mark.position.restore(self);
        self.follow_delays();
    }

    /// Ends the newest open mark; the journals empty with the outermost.
    pub fn release(&mut self, mark: Mark) {
        self.store.release(mark.store);
        self.queue.release(mark.queue);
    }

    /// How many full copies of the state `checkpoint` has taken since the engine was built (a
    /// diagnostic: a journal `mark` copies nothing and is not counted).
    pub fn checkpoints_taken(&self) -> u64 {
        self.checkpoints_taken.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// How many times a commit due at a microstep has looked up the slot of its net since the engine was
    /// built: one per commit to a discrete net, whatever else is due (a diagnostic).
    pub fn settle_lookups(&self) -> u64 {
        self.settle_slots.lookups()
    }

    /// The number of nets a `rewind` would put back: those written since the oldest open mark
    /// (a diagnostic).
    /// Kept for the checkpoint tests; a host that restores the journal reads it.
    pub fn journaled_nets(&self) -> usize {
        self.store.journal_len()
    }

    /// The number of operations the queue's journal holds: those made since the oldest open mark, none when no mark is
    /// open (a diagnostic, as `journaled_nets` is for the store).
    pub fn journaled_commits(&self) -> usize {
        self.queue.journal_len()
    }

    /// Puts the engine back as `cp` found it: store, queue and observations equal, byte for byte,
    /// and no device is called. Observations already drained stay drained.
    pub fn restore(&mut self, cp: &EngineCheckpoint) {
        self.store = cp.store.clone();
        self.store.note_replaced();
        self.queue = cp.queue.clone();
        cp.position.restore(self);
        self.follow_delays();
    }

    /// Works out again what rests on the promised least delays, when a net one is read from moved: after the functions
    /// of a microstep, a restore or a rewind. The store is the only state.
    pub(crate) fn follow_delays(&mut self) {
        if self.store.take_delay_moves() {
            self.plan.follow_delays(&self.store);
        }
    }

    /// Checks a host write to a `PARAM` or `GLOBAL` net before it is committed (ABI §9.3, §9.4): the
    /// parameter cone downstream of the net runs on a copy of the store. A false `check` pin anywhere
    /// in the design (every dependent `where` is re-checked, §8.1.23) refuses
    /// the write and names the pin; a `RESHAPE` names the instance. Nothing of the engine changes.
    /// A write of a member net of a fused unit that `host_commit` would refuse is refused here, the same way.
    pub fn shadow(&self, net: DigitalNetId, offset: u32, bytes: &[u8]) -> Result<EngineShadow, DigitalError> {
        self.shadow_together(&[(net, offset, bytes)])
    }

    /// [`EngineDigital::shadow`] of several writes that are one (§23.1 rule 6): every value is put in place on one copy
    /// of the store, the cone runs once and each `check` is read over the final values. Each write is its net, the offset
    /// in it and the bytes. A write outside the parameter cone takes no part.
    pub fn shadow_together(&self, writes: &[(DigitalNetId, u32, &[u8])]) -> Result<EngineShadow, DigitalError> {
        let analysis = self.plan.analysis();
        let mut judged = Vec::new();
        for &(net, offset, bytes) in writes {
            // a param of a param net is judged as the write of its run of that net
            let (net, offset) = match self.plan.param_blocks().param(net) {
                Some(place) => (place.block.net, place.field.offset + offset),
                None => (net, offset),
            };
            if (net.0 as usize) < self.plan.nets.len() {
                self.plan.fused.host_target(&self.plan.nets, net, offset, bytes.len())?;
            }
            if analysis.is_param_net(net) && analysis.writer(net) == NetWriter::Host {
                judged.push((net, offset, bytes));
            }
        }
        if judged.is_empty() {
            return Ok(EngineShadow::Accept);
        }
        let mut store = self.store.clone();
        // The functions still waiting for a first evaluation run too, and the cone of each written
        // net runs whether or not the value changed: a check reads the other params as they are
        // now, so a write of the value a param already holds is still checked against them.
        let mut dirty = self.dirty.clone();
        let mut obs = ObservationBuffer::with_watch(WatchSet::nothing());
        let here = (self.now, 0);
        for (net, offset, bytes) in judged {
            FunctionRun::new(&self.plan, &mut store, &mut dirty, &mut obs).write_net(net, offset, bytes, here);
            dirty.mark_net(&self.plan, net);
        }
        let ambient = self.ambient(self.now);
        let mut unjudged = BTreeSet::new();
        let walked = FunctionRun::new(&self.plan, &mut store, &mut dirty, &mut obs).run_cone(here, &ambient, &mut unjudged);
        match (walked, self.first_false_check(&store, &unjudged)) {
            (Ok(Some(instance)), _) => Ok(EngineShadow::Reshape { instance }),
            (_, Some(check)) => Ok(EngineShadow::Refused { check }),
            (walked, None) => walked.map(|_| EngineShadow::Accept),
        }
    }

    /// The path of the first `check` pin of the design that reads false in `store`, if any; a pin on a net of `unjudged`
    /// was not computed and is not read.
    fn first_false_check(&self, store: &Store, unjudged: &BTreeSet<DigitalNetId>) -> Option<String> {
        for (inst, reading) in self.plan.instances.iter().zip(&self.plan.readings) {
            for (place, pin) in reading.pins.iter().filter(|(_, pin)| pin.where_condition) {
                if let DigitalBinding::Net(c) = inst.pins[place]
                    && !unjudged.contains(&c)
                    && store.value(c).first() == Some(&0)
                {
                    return Some(format!("{}.{}", inst.path, pin.name));
                }
            }
        }
        None
    }

    /// The first `check` pin that is false for the params the run starts with (every `where` is judged once, before the first
    /// instant: a `where` a placement could not fold, over a param of its placer, is judged here, §8.1.16): its path. The
    /// parameter cone runs on a copy of the store, so nothing of the engine changes.
    pub fn failed_check_at_start(&self) -> Result<Option<String>, DigitalError> {
        let mut store = self.store.clone();
        let mut dirty = self.dirty.clone();
        let mut obs = ObservationBuffer::with_watch(WatchSet::nothing());
        let ambient = self.ambient(self.now);
        let mut unjudged = BTreeSet::new();
        let walked = FunctionRun::new(&self.plan, &mut store, &mut dirty, &mut obs).run_cone((self.now, 0), &ambient, &mut unjudged);
        match self.first_false_check(&store, &unjudged) {
            Some(check) => Ok(Some(check)),
            None => walked.map(|_| None),
        }
    }

    /// Every net whose value differs from the present one when the param on `net` holds `bytes`, with the bytes the analog
    /// side then reads: the definitions downstream of the param run on a copy of the store, no reaction does, and nothing
    /// of the engine changes. The param's own net is among them when its value differs.
    pub fn definitions_at(&self, net: DigitalNetId, bytes: &[u8]) -> Result<Vec<(DigitalNetId, Vec<u8>)>, DigitalError> {
        let mut store = self.store.clone();
        let mut dirty = self.dirty.clone();
        let mut obs = ObservationBuffer::with_watch(WatchSet::nothing());
        let here = (self.now, 0);
        let ambient = InstantEnvironment { is_static: true, ..self.ambient(self.now) };
        let (net, offset, _) = self.plan.place_of(net);
        let mut definitions = FunctionRun::new(&self.plan, &mut store, &mut dirty, &mut obs);
        definitions.write_net(net, offset, bytes, here);
        definitions.run(here, &ambient)?;
        let values = self.plan.nets.iter().enumerate().map(|(index, spec)| {
            let id = DigitalNetId(index as u32);
            (id, self.store.analog_value(id, spec), store.analog_value(id, spec))
        });
        Ok(values.filter(|(_, now, moved)| now != moved).map(|(id, _, moved)| (id, moved)).collect())
    }

    /// The bytes of the param net `net`, which shares them with the param nets that hold the same.
    pub fn read_block(&self, net: DigitalNetId) -> Option<&SharedBytes> {
        self.store.block(net)
    }

    /// How many copies of bytes the param nets hold between them.
    pub fn distinct_param_blocks(&self) -> usize {
        self.store.distinct_blocks()
    }

    /// The net of `pending` and what drives it, as the user reads them.
    pub fn describe(&self, pending: &Pending) -> (String, String) {
        let driver = match pending.writer {
            QueueWriter::Host => "the host".to_string(),
            QueueWriter::Reaction { instance, .. } => self.plan.instances.get(instance as usize).map_or_else(|| "a reaction".to_string(), |plan| format!("`{}`", plan.path)),
        };
        (self.net_name(pending.net), driver)
    }

    /// The name of `net` as the user reads it, for error reports.
    pub fn net_name(&self, net: DigitalNetId) -> String {
        self.plan.net_name(net)
    }

    /// The bytes of `net` now; of a member net of a fused unit, its slot's bytes in the unit's state.
    pub fn read(&self, net: DigitalNetId) -> &[u8] {
        if let Some(place) = self.plan.param_blocks().param(net) {
            return &self.store.value(place.block.net)[place.field.range()];
        }
        match self.plan.fused.slice(net) {
            Some(slice) => &self.store.value(slice.state)[slice.offset as usize..(slice.offset + slice.length) as usize],
            None => self.store.value(net),
        }
    }

    /// The bytes of `net` as the analog side reads them: an array net's windows the analog copy holds, one after the other;
    /// a member net of a fused unit, its slot (no analog pin is bound to one).
    pub fn read_analog(&self, net: DigitalNetId) -> Vec<u8> {
        if net.is_param_field() {
            return self.read(net).to_vec();
        }
        match self.plan.fused.slice(net) {
            Some(_) => self.read(net).to_vec(),
            None => self.store.analog_value(net, &self.plan.nets[net.0 as usize]),
        }
    }

    /// The plan this engine runs.
    pub fn plan(&self) -> &DigitalPlan {
        &self.plan
    }

    /// Narrows what the engine observes to `watch`, from now on (a sink's interest). A run starts with everything
    /// watched; the analog boundary, the host's waits and the dirty marks never read an observation, so a narrower
    /// set takes none of them away.
    pub fn watch(&mut self, watch: WatchSet) {
        self.observation.watch(watch);
    }

    /// The observations of finished microsteps not yet drained.
    /// Kept for a host that drains the observations of an advance (`tests/host.rs`).
    pub fn observations(&self) -> &[ObserveObservation] {
        self.observation.list()
    }

    /// Hands out every observation made since the last drain, named.
    pub fn drain_observations(&mut self) -> Vec<ObserveObservation> {
        self.observation.drain()
    }

    /// Hands out every observation made since the last drain by id: the owner names each with
    /// `plan().observation_names()` where it delivers it.
    pub fn drain_events(&mut self) -> Vec<ObservedEvent> {
        self.observation.drain_events()
    }

    /// As `drain_events`, each observation handed to `visit` with the plan and its bytes borrowed: a drain that
    /// allocates nothing.
    pub fn drain_each(&mut self, mut visit: impl FnMut(&DigitalPlan, ObservedEvent<&[u8]>)) {
        let plan = &self.plan;
        self.observation.drain_each(|event| visit(plan, event));
    }
}
