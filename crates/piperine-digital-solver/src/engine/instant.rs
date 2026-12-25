//! One instant: the microstep loop (ABI §8.5, Annex D, §8.6; `docs/spec/part_v_execution.md`
//! §15). Each microstep applies the commits due at it (C2 order), runs the
//! functions to a fixed point (D), runs the reactions of the events that fired
//! (R) and goes on while a commit to a non-`QUIET` net is due at the next
//! microstep, up to the session's bound.

use std::collections::HashMap;
use std::sync::Arc;

use crate::engine::{EngineDigital, EngineHorizon, EngineMode, EngineOutcome};
use crate::host_watch::EngineHostStop;
use crate::landing::{DigitalLandingCause, LandingTest};
use crate::net::{DigitalNetId, DigitalNetKind};
use crate::passing::PassingValues;
use crate::queue::{Instant, Pending, PendingKind, QueueWriter};
use crate::run::{Fired, InstantEnvironment, FunctionRun, Phase, ReactionRun};
use crate::tangent::definition::SettledWalk;
use crate::tangent::landing::LandedCommits;
use crate::tangent::reaction::ReactionReads;
use crate::tick::DigitalTick;
use crate::error::DigitalError;

/// How a pass over an instant ended.
pub(crate) enum Stepped {
    Done(EngineOutcome),
    /// A look-ahead stopped: the instant is a landing, for `cause`.
    Landing { cause: DigitalLandingCause },
}

/// One discrete net as the commits due at a microstep left it.
#[derive(Debug)]
pub(crate) struct Settled {
    net: DigitalNetId,
    /// The element of an array net the commits are to.
    element: Option<u64>,
    /// The whole net: its value before the microstep, each commit's bytes laid over it in order.
    bytes: Vec<u8>,
    /// A commit came from the host.
    host: bool,
    /// The settled bytes differ from the value before the microstep.
    changed: bool,
}

/// The nets the commits due at one microstep wrote, in the order of their first commit: the list `apply_due` fills.
/// The entries and their byte vectors stay from microstep to microstep, so once they have grown a microstep's settle
/// allocates nothing.
#[derive(Debug, Default)]
pub(crate) struct SettledNets {
    /// The entries, the first `len` of them this microstep's.
    entries: Vec<Settled>,
    /// How many entries this microstep wrote.
    len: usize,
}

impl SettledNets {
    /// Forgets the nets of the last microstep, keeping the room.
    fn clear(&mut self) {
        self.len = 0;
    }

    /// Adds `net` (its `element`, for an array net) with its value before the microstep, `value`; its position.
    fn open(&mut self, net: DigitalNetId, element: Option<u64>, value: &[u8]) -> usize {
        if self.len == self.entries.len() {
            self.entries.push(Settled { net, element, bytes: Vec::new(), host: false, changed: false });
        }
        let settled = &mut self.entries[self.len];
        settled.net = net;
        settled.element = element;
        settled.bytes.clear();
        settled.bytes.extend_from_slice(value);
        settled.host = false;
        settled.changed = false;
        self.len += 1;
        self.len - 1
    }

    /// The nets of this microstep.
    fn as_slice(&self) -> &[Settled] {
        &self.entries[..self.len]
    }

    /// The nets of this microstep, to settle in place.
    fn as_mut_slice(&mut self) -> &mut [Settled] {
        &mut self.entries[..self.len]
    }
}

/// A set of net ids that keeps the order nets join it and answers membership with a stamp per net id: emptied in O(1),
/// it allocates nothing once its vectors have grown to the design's nets.
#[derive(Debug, Default)]
pub(crate) struct ReachedSet {
    /// Per net id, the stamp of the set's contents that holds it.
    stamps: Vec<u64>,
    /// The stamp of the current contents; 0 is no contents'.
    stamp: u64,
    /// The members, in the order they joined.
    nets: Vec<DigitalNetId>,
}

impl ReachedSet {
    /// Empties the set, over `count` net ids.
    fn begin(&mut self, count: usize) {
        self.stamp += 1;
        self.nets.clear();
        if self.stamps.len() < count {
            self.stamps.resize(count, 0);
        }
    }

    /// Adds `net` unless it is a member.
    fn insert(&mut self, net: DigitalNetId) {
        let stamp = &mut self.stamps[net.0 as usize];
        if *stamp != self.stamp {
            *stamp = self.stamp;
            self.nets.push(net);
        }
    }

    /// The members in id order, as a `BTreeSet` would list them.
    fn sorted(&mut self) -> &[DigitalNetId] {
        self.nets.sort_unstable();
        &self.nets
    }
}

/// Where each net's settled value sits in the list `apply_due` builds for one microstep: a slot per net id,
/// valid while its stamp is the microstep's, and a map by element for the elements of array nets. A due
/// commit finds its slot with one lookup, so K commits settle in O(K).
#[derive(Debug, Default)]
pub(crate) struct SettleSlots {
    /// Per net id: the stamp of the microstep that gave it a slot, and the slot.
    nets: Vec<(u64, usize)>,
    /// The slot of each element of an array net given one in this microstep.
    elements: HashMap<(DigitalNetId, u64), usize>,
    /// The stamp of the microstep being applied; 0 is no microstep's.
    stamp: u64,
    /// How many lookups were made (a diagnostic).
    lookups: u64,
}

impl SettleSlots {
    /// Starts a microstep over `count` nets: every slot given before is forgotten.
    fn begin(&mut self, count: usize) {
        self.stamp += 1;
        if self.nets.len() < count {
            self.nets.resize(count, (0, 0));
        }
        if !self.elements.is_empty() {
            self.elements.clear();
        }
    }

    /// The slot this microstep gave `net` (its `element`, for an array net), if any.
    fn find(&mut self, net: DigitalNetId, element: Option<u64>) -> Option<usize> {
        self.lookups += 1;
        match element {
            None => self.nets.get(net.0 as usize).filter(|(stamp, _)| *stamp == self.stamp).map(|(_, slot)| *slot),
            Some(element) => self.elements.get(&(net, element)).copied(),
        }
    }

    /// Gives `net` (its `element`, for an array net) the slot `slot` for this microstep.
    fn give(&mut self, net: DigitalNetId, element: Option<u64>, slot: usize) {
        match element {
            None => self.nets[net.0 as usize] = (self.stamp, slot),
            Some(element) => {
                self.elements.insert((net, element), slot);
            }
        }
    }

    /// How many lookups were made since the slots were built.
    pub(crate) fn lookups(&self) -> u64 {
        self.lookups
    }
}

/// What the microsteps of an instant reached so far: the engine keeps one, emptied as each instant starts.
#[derive(Debug, Default)]
pub(crate) struct ReachedNets {
    /// The nets the analog side reads that changed.
    boundary: ReachedSet,
    /// The nets whose event fired.
    fired: ReachedSet,
}

impl ReachedNets {
    /// Empties both sets, over `count` net ids.
    fn begin(&mut self, count: usize) {
        self.boundary.begin(count);
        self.fired.begin(count);
    }
}

impl EngineDigital {
    /// The discrete functions of the engine as a run over its plan, store, dirty set and observations.
    pub(super) fn function_run(&mut self) -> FunctionRun<'_> {
        FunctionRun::new(&self.plan, &mut self.store, &mut self.dirty, &mut self.observation)
    }

    /// Runs the dirty functions at the microstep `here`, and in a run with gradients gives what they wrote its derivatives.
    fn run_definitions(&mut self, here: Instant, ambient: &InstantEnvironment) -> Result<(), DigitalError> {
        if self.tangents.is_some() {
            self.dirty.log_walk();
        }
        let ran = self.function_run().run(here, ambient);
        let Some(tangents) = &mut self.tangents else { return ran };
        let log = self.dirty.take_log();
        ran?;
        tangents.follow_definitions(SettledWalk { plan: &self.plan, store: &mut self.store, ambient, log })
    }

    /// The reactions of the engine's microstep `here`, reading `samples` and `ambient`.
    pub(crate) fn reaction_run<'a>(&'a mut self, samples: &'a [f64], ambient: &'a InstantEnvironment, here: Instant) -> ReactionRun<'a> {
        ReactionRun {
            plan: &mut self.plan,
            store: &self.store,
            samples,
            ambient,
            at: here,
            queue: &mut self.queue,
            observer: &mut self.observation,
            call: &mut self.call,
            settle_commits: &mut self.settle_commits,
        }
    }

    /// Runs the reactions the plan listed last, at the microstep `here`; in a run with gradients each is differentiated between its
    /// call and the queueing of what it made.
    fn react(&mut self, samples: &[f64], ambient: &InstantEnvironment, here: Instant) -> Result<Fired, DigitalError> {
        let Some(mut tangents) = self.tangents.take() else { return self.reaction_run(samples, ambient, here).run_listed() };
        let mut scratch = std::mem::take(&mut self.plan.microstep);
        let called = self.reaction_run(samples, ambient, here).call_listed(&mut scratch);
        let followed = called.and_then(|()| tangents.follow_reactions(self, &mut scratch, ReactionReads { samples, ambient, at: here }));
        let fired = followed.map(|()| self.reaction_run(samples, ambient, here).queue_listed(&mut scratch));
        self.plan.microstep = scratch;
        self.tangents = Some(tangents);
        fired
    }

    /// Applies the commits due at `here`, in C2 order. A commit to an event net fires it. The
    /// commits to one discrete net settle over its value, the later one winning each byte, and
    /// the net is written once (§12.1.1, §12.1.2): `CHANGED`, `PREVIOUS` and the one `Change`
    /// observed compare the settled value with the value before the microstep (§8.2.3, §12.1.18).
    /// A force or a release of the host's follows the commits (`apply_forces`): the commits to a forced net settle under
    /// the force.
    /// Leaves each written net in `self.settled`, in the order of its first commit; the bytes of each applied commit go
    /// back to the queue's spares.
    pub(super) fn apply_due(&mut self, here: Instant) {
        let mut settled = std::mem::take(&mut self.settled);
        settled.clear();
        self.settle_slots.begin(self.plan.nets.len());
        let mut due = std::mem::take(&mut self.due_commits);
        self.queue.take_due_into(here, &mut due);
        // empty, and allocating nothing, but in a run with gradients
        let landed = if self.tangents.is_some() { due.clone() } else { Vec::new() };
        // empty, and allocating nothing, but at an instant the host forces or releases a net
        let mut forces: Vec<Pending> = Vec::new();
        for p in due.drain(..) {
            if p.kind != PendingKind::Commit {
                forces.push(p);
                continue;
            }
            if self.plan.nets[p.net.0 as usize].kind == DigitalNetKind::Event {
                self.function_run().fire_net(p.net, here);
                self.queue.spare_bytes().give_back(p.bytes);
                continue;
            }
            let at = match self.settle_slots.find(p.net, p.element) {
                Some(i) => i,
                None => {
                    let slot = settled.open(p.net, p.element, self.store.written(p.net, p.element));
                    self.settle_slots.give(p.net, p.element, slot);
                    slot
                }
            };
            let offset = p.offset as usize;
            let s = &mut settled.as_mut_slice()[at];
            s.bytes[offset..offset + p.bytes.len()].copy_from_slice(&p.bytes);
            s.host |= p.writer == QueueWriter::Host;
            self.queue.spare_bytes().give_back(p.bytes);
        }
        self.due_commits = due;
        self.hold_forced(&forces);
        for s in settled.as_mut_slice() {
            s.changed = match s.element {
                Some(element) => self.function_run().write_element(s.net, element, 0, &s.bytes, here),
                None => self.function_run().write_net(s.net, 0, &s.bytes, here),
            };
        }
        self.settled = settled;
        self.apply_forces(forces, here);
        self.land_tangents(&landed, here);
    }

    /// Gives the nets the derivatives of the commits `landed` at the microstep `here`, in a run with gradients.
    fn land_tangents(&mut self, landed: &[Pending], here: Instant) {
        let Some(tangents) = &mut self.tangents else { return };
        let changed: Vec<(DigitalNetId, Option<u64>)> = self.settled.as_slice().iter().filter(|settled| settled.changed).map(|settled| (settled.net, settled.element)).collect();
        tangents.land(&self.plan, &self.store, &LandedCommits { at: here, commits: landed, changed: &changed });
    }

    /// Begins the instant `at` for the derivatives, in a run with gradients: how it moves, which a look-ahead reads from the commits
    /// that make it one and the owner says of any other.
    fn begin_motion(&mut self, at: DigitalTick, lookahead: bool) -> Result<(), DigitalError> {
        let Some(tangents) = &mut self.tangents else { return Ok(()) };
        let goes_on = !lookahead && (self.suspended.is_some_and(|(tick, _)| tick == at) || self.opened_by_settle.is_some_and(|(tick, _)| tick == at));
        tangents.meet_coming(&self.plan, at);
        let next = self.queue.next_due().filter(|(tick, _)| *tick == at);
        let due = lookahead.then(|| tangents.motions(&self.plan, &self.queue, next));
        tangents.begin_instant(due, goes_on)
    }

    /// Before the commits of a microstep are written: each net `forces` is about to force takes them under the force, so
    /// that the microstep changes it once, from the value it had to the forced one.
    fn hold_forced(&mut self, forces: &[Pending]) {
        for p in forces.iter().filter(|p| p.kind == PendingKind::Force) {
            if self.store.under_force(p.net, p.element).is_none() {
                let value = self.store.value_at(p.net, p.element).to_vec();
                self.store.lay_force(p.net, p.element, value);
            }
        }
    }

    /// Applies the forces and the releases of the microstep `here`, after its commits, and observes each that takes
    /// effect. Of several on one net the last the host made decides, so the net changes once.
    fn apply_forces(&mut self, forces: Vec<Pending>, here: Instant) {
        for (position, p) in forces.iter().enumerate() {
            let last = !forces[position + 1..].iter().any(|later| (later.net, later.element) == (p.net, p.element));
            let names = Arc::clone(self.plan.observation_names());
            if p.kind == PendingKind::Force {
                if last {
                    self.function_run().force(p.net, p.element, &p.bytes, here);
                }
                self.observation.observe_force(&names, p.net, p.element, here, &p.bytes);
                self.host_waits.note_force();
            } else if !last || self.function_run().release(p.net, p.element, here) {
                self.observation.observe_release(&names, p.net, p.element, here);
                self.host_waits.note_force();
            }
        }
        for p in forces {
            self.queue.spare_bytes().give_back(p.bytes);
        }
    }

    /// `HORIZON`: the last tick before the earliest pending commit, before the time the host waits for and before `limit`, never
    /// before the instant itself (ABI §7.1, Annex D). It is the instant itself while the host watches a net: the watch may
    /// fire at any instant after it, and the host then acts there. That holds in a look-ahead too, whose `limit` is its end.
    pub(crate) fn horizon(&self, at: DigitalTick, limit: DigitalTick) -> DigitalTick {
        if self.host_waits.nets().next().is_some() {
            return at;
        }
        let limit = self.host_waits.stop_after(at).map_or(limit, |stop| stop.min(limit));
        let next = self.queue.next_due().map_or(limit, |(t, _)| t.min(limit));
        DigitalTick(next.0.saturating_sub(1)).max(at)
    }

    /// Runs the instant `at`: the commits due at (at, 0), then microsteps until quiet. `samples`
    /// are the accepted continuous values reactions read; `limit` bounds each reaction's `HORIZON`:
    /// `limit.crossing` for one a `CROSS` watch can reach, `limit.stop` for the rest.
    pub fn run_instant(
        &mut self,
        at: DigitalTick,
        samples: &[f64],
        limit: EngineHorizon,
        mode: EngineMode,
    ) -> Result<EngineOutcome, DigitalError> {
        let stepped = self.microsteps(at, samples, limit, mode, false)?;
        self.refresh_tangents();
        match stepped {
            Stepped::Done(outcome) => Ok(outcome),
            Stepped::Landing { .. } => unreachable!("only a look-ahead stops at a landing"),
        }
    }

    /// The first half of microstep 0 of the instant `at` (§15 step 3.2, §16 step 2): the commits due there apply and the
    /// definitions and `resolve`s settle, with no reaction run, so that an equilibrium solve reads the settled state.
    /// Returns each analog-read net it changed, with the value the analog side reads. The `run_instant` at `at` that
    /// follows goes on with the same microstep: `changed()` fires for what settled here.
    pub fn settle_definitions(
        &mut self,
        at: DigitalTick,
        limit: EngineHorizon,
        mode: EngineMode,
    ) -> Result<Vec<(DigitalNetId, Vec<u8>)>, DigitalError> {
        self.refuse_waiters_beside_units()?;
        self.begin_motion(at, false)?;
        self.now = at;
        let mut out = EngineOutcome::default();
        self.reached.begin(self.plan.nets.len());
        let here = (at, self.resume_microstep(at, false));
        let ambient = self.begin_microstep(here, limit, mode, &mut out);
        self.run_definitions(here, &ambient)?;
        self.scan_nets(false);
        self.opened_by_settle = Some((at, out.host_param_write));
        self.refresh_tangents();
        Ok(self.analog_values())
    }

    /// The loop of `run_instant`. In a look-ahead the time-point test (ABI Annex D) runs after
    /// each microstep's functions and before its reactions: the instant stops, half done, when an
    /// analog-read net changed, or a reaction about to run touches the analog side or is
    /// `IRREVERSIBLE`; the caller restores its checkpoint.
    pub(crate) fn microsteps(
        &mut self,
        at: DigitalTick,
        samples: &[f64],
        limit: EngineHorizon,
        mode: EngineMode,
        lookahead: bool,
    ) -> Result<Stepped, DigitalError> {
        self.refuse_waiters_beside_units()?;
        self.begin_motion(at, lookahead)?;
        self.now = at;
        let mut out = EngineOutcome::default();
        self.reached.begin(self.plan.nets.len());
        // a transient instant run for the owner records the values its analog-read nets pass through
        let tracks_passing = !lookahead && !mode.is_static;
        let resumed = self.suspended.is_some_and(|(tick, _)| tick == at);
        if !lookahead && !resumed {
            self.last_run = None;
        }
        let (mut opened, mut n) = self.first_microstep(at, lookahead);
        let quiet = self.resumes_quiet((at, n));
        if quiet {
            self.leave_loop((at, n))?;
            n -= 1;
            out.microsteps = n + 1;
        }
        while !quiet {
            let here = (at, n);
            let ambient = self.enter_microstep(opened.take(), here, limit, mode, &mut out);
            self.run_definitions(here, &ambient)?;
            let analog_now = self.scan_nets(tracks_passing);
            self.plan.list_firings(Phase::Microstep, &self.store);
            if let Some(cause) = self.landing_after_functions(lookahead, analog_now) {
                return Ok(Stepped::Landing { cause });
            }
            let ran = self.react(samples, &ambient, here)?;
            out.finish |= ran.finish;
            self.plan.passes.release(n, &mut self.observation, &self.plan.names);
            self.observation.flush();
            out.microsteps = n + 1;

            // A host waiter's event fired: suspend until the host has answered (ABI Annex D).
            let host_events: Vec<DigitalNetId> = self.waited.iter().copied().filter(|w| self.store.fired(*w)).collect();
            // So does what a host that pauses the run waits for; a look-ahead notes it and runs on, so that a cause that
            // makes the instant a time point is still found.
            let host_stop = self.host_stop_after(here, !lookahead && !resumed);
            let next = (at, n + 1);
            if lookahead {
                self.host_waits.note_ahead(self.host_waits.fired_ahead() || host_stop.is_some());
            } else if !host_events.is_empty() || host_stop.is_some() {
                // a host that watches a loop of no delay meets its bound as a run that is not watched does
                if host_stop.is_some() && next.1 as usize >= self.limits.max_delta_cycles && self.live_at(next) {
                    return Err(self.not_quiet(at, next));
                }
                out.host_stop = host_stop;
                return Ok(Stepped::Done(self.suspended_for_host(next, host_events, out)));
            }

            // the next microstep runs when a commit to a net that is not QUIET is due at it
            if !self.live_at(next) {
                self.leave_loop(next)?;
                break;
            }
            if (n + 1) as usize >= self.limits.max_delta_cycles {
                return Err(self.not_quiet(at, next));
            }
            n += 1;
        }

        self.last_run = if lookahead { self.last_run } else { Some((at, n)) };
        // what the whole instant passed through, every part of it: a value passed through is read
        // by the owner after the instant, and the settle phase follows that reading
        out.passing = self.passing.read_state(&self.store, &self.plan.nets);
        if mode.settle && self.passing.is_empty() && self.settle_ran.take() != Some(at) {
            let (finish, host_stop) = self.settle_phase(at, n, samples, limit, mode)?;
            out.finish |= finish;
            if host_stop.is_some() {
                self.settle_ran = Some(at);
                out.host_stop = host_stop;
                return Ok(Stepped::Done(self.suspended_for_host((at, n + 1), Vec::new(), out)));
            }
        }
        if mode.settle && self.passing.is_empty() && !lookahead {
            self.end_settle_phase(at, mode.is_static);
        }
        Ok(self.report(lookahead, out))
    }

    /// A host waiter, or a watch of the host's, on a plan that holds a fused unit, refused by name (design.md §8.5): a
    /// waiter is an `IRREVERSIBLE` reaction of the host's, which a unit's passes cannot stop for, so a run with one binds
    /// the members instead.
    fn refuse_waiters_beside_units(&self) -> Result<(), DigitalError> {
        if !self.plan.holds_units() || (self.waited.is_empty() && self.host_waits.nets().next().is_none()) {
            return Ok(());
        }
        let waiters: Vec<&str> = self.waited.iter().copied().chain(self.host_waits.nets()).map(|net| self.plan.nets[net.0 as usize].name.as_str()).collect();
        let units: Vec<&str> = self.plan.fused.unit_paths(&self.plan.instances).collect();
        Err(DigitalError::Bind {
            rule: "wait",
            what: vec![format!("a host waiter on `{}` cannot run beside the fused units {}: a run with a host waiter binds their members", waiters.join("`, `"), units.join(", "))],
        })
    }

    /// A group or a held record of a fused unit's call still waiting past `next`, the first microstep the quiet instant
    /// `at` did not run, refused by name: the unit's groups did not keep the microsteps their passes ran at alive.
    fn refuse_passes_left_behind(&self, at: DigitalTick, next: u32) -> Result<(), DigitalError> {
        match self.plan.passes.left_behind(next) {
            Some(latest) => Err(DigitalError::Fault {
                code: 0,
                message: format!("the instant went quiet at microstep {next}, before a pass of a fused unit due at microstep {latest}"),
                tick: at.0,
                instance: self.plan.fused.unit_paths(&self.plan.instances).collect::<Vec<_>>().join(", "),
            }),
            None => Ok(()),
        }
    }

    /// Where the loop of the instant `at` begins: at the microstep 0 `settle_definitions` left open for it, which a
    /// look-ahead does not take, or else where the instant resumes.
    fn first_microstep(&mut self, at: DigitalTick, lookahead: bool) -> (Option<(DigitalTick, bool)>, u32) {
        let opened = self.opened_by_settle.take().filter(|(tick, _)| *tick == at && !lookahead);
        let n = if opened.is_some() { 0 } else { self.resume_microstep(at, lookahead) };
        (opened, n)
    }

    /// Whether the instant resumes at `next`, the microstep after the last one it ran, with nothing there that keeps it going:
    /// the loop stays left (§15 step 3.4), so `next` is no microstep and the instant's last one stays its last. A write of the
    /// host's always has its microstep, and so has the last microstep reopened for the settle phase, which did run.
    fn resumes_quiet(&self, next: (DigitalTick, u32)) -> bool {
        let follows = next.1 > 0 && self.last_run != Some(next);
        follows && self.dirty.is_empty() && !self.queue.due_at(next).any(|pending| pending.writer == QueueWriter::Host || self.keeps_alive(pending))
    }

    /// Leaves the loop before `next`, the first microstep the instant does not run: what is left for the instant applies as it
    /// exits.
    fn leave_loop(&mut self, next: (DigitalTick, u32)) -> Result<(), DigitalError> {
        self.apply_due(next);
        self.observation.flush();
        self.refuse_passes_left_behind(next.0, next.1)
    }

    /// The microstep `here` of the loop: the one `settle_definitions` left open, with what it noted of a host write to a
    /// param, or else a new one.
    fn enter_microstep(&mut self, opened: Option<(DigitalTick, bool)>, here: (DigitalTick, u32), limit: EngineHorizon, mode: EngineMode, out: &mut EngineOutcome) -> InstantEnvironment {
        match opened {
            Some((_, host_param_write)) => {
                out.host_param_write |= host_param_write;
                self.continue_microstep(here, limit, mode, out)
            }
            None => self.begin_microstep(here, limit, mode, out),
        }
    }

    /// Opens the microstep `here`: the commits due at it apply (a write to a host param is noted in `out`), the
    /// reaction counter starts again, and the ambient values (the horizons bounded by `limit`) are read.
    fn begin_microstep(&mut self, here: (DigitalTick, u32), limit: EngineHorizon, mode: EngineMode, out: &mut EngineOutcome) -> InstantEnvironment {
        self.store.begin_microstep();
        self.host_waits.open_microstep(&self.store);
        self.call = 0;
        self.continue_microstep(here, limit, mode, out)
    }

    /// Goes on with the microstep `here`, already open: the commits due at it that have not applied yet do (a crossing the
    /// owner fired, for one), and the ambient values are read. What the microstep already changed stays changed.
    fn continue_microstep(&mut self, here: (DigitalTick, u32), limit: EngineHorizon, mode: EngineMode, out: &mut EngineOutcome) -> InstantEnvironment {
        let at = here.0;
        self.apply_due(here);
        for s in self.settled.as_slice() {
            out.host_param_write |= s.changed && s.host && self.plan.analysis().is_param_net(s.net);
        }
        self.microstep_ambient(at, limit, mode)
    }

    /// The ambient values a microstep of the instant `at` reads: static or not as `mode` says (never static in an analysis
    /// at the last instant of a transient, §16.4), the horizons bounded by `limit` and by the earliest pending commit.
    pub(super) fn microstep_ambient(&self, at: DigitalTick, limit: EngineHorizon, mode: EngineMode) -> InstantEnvironment {
        let mut ambient = self.ambient(at);
        ambient.is_static = mode.is_static && !self.at_instant;
        ambient.horizon = self.horizon(at, limit.stop);
        ambient.crossing_horizon = self.horizon(at, limit.crossing);
        ambient
    }

    /// Whether a commit to a net that is not QUIET or that the host watches, a force or a release is due at `next`: the instant runs another
    /// microstep.
    fn live_at(&self, next: (DigitalTick, u32)) -> bool {
        self.queue.due_at(next).any(|p| self.keeps_alive(p))
    }

    /// Whether `pending` keeps the instant it is due in running.
    fn keeps_alive(&self, pending: &Pending) -> bool {
        !self.plan.nets[pending.net.0 as usize].is_quiet() || pending.kind != PendingKind::Commit || self.host_waits.reads(pending.net)
    }

    /// The instant suspended for the host's waiters or for what it waits for (ABI Annex D): it resumes at the microstep `resume`, and what it
    /// reached so far is reported with the `host_events` that fired.
    fn suspended_for_host(&mut self, resume: (DigitalTick, u32), host_events: Vec<DigitalNetId>, mut out: EngineOutcome) -> EngineOutcome {
        self.suspended = Some(resume);
        out.boundary = self.analog_values();
        out.fired = self.reached.fired.sorted().to_vec();
        out.host_events = host_events;
        out.passing = self.passing.read_state(&self.store, &self.plan.nets);
        out
    }

    /// Each analog-read net the instant changed, in id order, with the value the analog side reads.
    fn analog_values(&mut self) -> Vec<(DigitalNetId, Vec<u8>)> {
        let boundary = self.reached.boundary.sorted();
        boundary.iter().map(|&n| (n, self.store.analog_value(n, &self.plan.nets[n.0 as usize]))).collect()
    }

    /// The outcome of an instant that is done: the nets it reached, as the analog side reads them, and the settle commits.
    /// A look-ahead's outcome is read for `finish` alone (`advance_instant`), so it lists no net.
    fn report(&mut self, lookahead: bool, mut out: EngineOutcome) -> Stepped {
        if !lookahead {
            out.boundary = self.analog_values();
            out.fired = self.reached.fired.sorted().to_vec();
            out.settle_boundary = self.settle_commits.boundary(&self.plan.nets, &self.store);
            out.settle_continues = self.settle_commits.continues_a_motion();
        }
        Stepped::Done(out)
    }

    /// The settle phase of the instant `at` ended: records what its commits will change (§15 S3).
    fn end_settle_phase(&mut self, at: DigitalTick, is_static: bool) {
        let boundary = self.settle_commits.boundary(&self.plan.nets, &self.store);
        self.settle_commits.end_phase(at, is_static, &boundary, &self.plan, &self.store, &mut self.change_measures);
    }

    /// In a look-ahead, the landing the time-point test (ABI Annex D) finds after a microstep's functions, if any,
    /// over the reactions the microstep listed.
    fn landing_after_functions(&self, lookahead: bool, analog_now: bool) -> Option<DigitalLandingCause> {
        if !lookahead {
            return None;
        }
        LandingTest::new(self.rule, &self.plan, &self.waited).after_functions(&self.store, self.plan.microstep.firings(), analog_now)
    }

    /// The microstep an instant at `at` starts at. An instant suspended for the host's waiters (or reopened) continues
    /// where it stopped, with what its nets passed through so far; a new instant starts the record again.
    fn resume_microstep(&mut self, at: DigitalTick, lookahead: bool) -> u32 {
        let resumed = match self.suspended.take() {
            Some((tick, microstep)) if tick == at && !lookahead => Some(microstep),
            _ => None,
        };
        if resumed.is_none() {
            self.passing = PassingValues::default();
            self.settle_ran = None;
            self.plan.passes.begin_instant();
        }
        resumed.unwrap_or(0)
    }

    /// Reads the nets after a microstep's functions, from the store's list of the nets that moved, in id order: the ones that fired join `fired`, the analog-read ones that changed
    /// join `boundary` (and, when `tracks_passing`, the values they pass through), those only a variable of the host reads are noted apart. Whether an analog-read net changed.
    fn scan_nets(&mut self, tracks_passing: bool) -> bool {
        let mut analog_now = false;
        let mut nets = std::mem::take(&mut self.changed_nets);
        self.store.changed_nets_into(&mut nets);
        for &id in &nets {
            let spec = &self.plan.nets[id.0 as usize];
            if self.store.fired(id) {
                self.reached.fired.insert(id);
            }
            if spec.is_only_observed() && self.store.changed(id) {
                self.observed.note(id);
            }
            if spec.analog_reads && self.store.changed(id) {
                self.reached.boundary.insert(id);
                analog_now = true;
                // an array net is recorded as the analog side reads it, its windows (`Store::value` holds no array)
                if tracks_passing && self.store.analog_changed(id, spec) {
                    self.passing.changed(id, &self.store.analog_value(id, spec));
                    if let Some(tangents) = &mut self.tangents {
                        tangents.note_passing(id);
                    }
                }
            }
        }
        self.changed_nets = nets;
        analog_now
    }

    /// The `E0501` of an instant at `at` that is still not quiet at the microstep `next`: the nets due there.
    fn not_quiet(&self, at: DigitalTick, next: (DigitalTick, u32)) -> DigitalError {
        let mut nets: Vec<String> = Vec::new();
        for due in self.queue.due_at(next).filter(|p| self.keeps_alive(p)) {
            // a unit's `registers` commit is due to change the member nets of the mask bits it sets
            match self.plan.fused.members_due(&self.plan.nets, due.net, due.offset, &due.bytes) {
                Some(members) => nets.extend(members.into_iter().map(str::to_string)),
                None => nets.push(self.plan.nets[due.net.0 as usize].name.clone()),
            }
        }
        nets.sort();
        nets.dedup();
        DigitalError::NotQuiet { code: "E0501", tick: at.0, nets }
    }

    /// The settle phase of the instant `at` (§15 step 4, §19 rule 8), run after the microstep loop
    /// went quiet at microstep `last`: fire the `SETTLE` nets, run the discrete functions of their
    /// cone (§13 rule 1: a guard reads in the microstep, so a guarded `settle` fires here), then
    /// the reactions whose event pins fired. Every reaction that runs is `on_settle` whatever its
    /// head names (§13 rule 14), and the phase's records are stamped `(at, last)`, the last
    /// microstep the instant ran (§19 Resolution). Whether a reaction of the phase returned `FINISH`, and what the host
    /// waits for that fired in it: the instant is then suspended, and what the phase left for it applies as it resumes.
    fn settle_phase(&mut self, at: DigitalTick, last: u32, samples: &[f64], limit: EngineHorizon, mode: EngineMode) -> Result<(bool, Option<EngineHostStop>), DigitalError> {
        let here = (at, last);
        self.store.begin_microstep();
        self.host_waits.open_microstep(&self.store);
        self.call = 0;
        for net in self.plan.analysis().settle_nets().to_vec() {
            self.function_run().fire_net(net, here);
        }
        let ambient = self.microstep_ambient(at, limit, mode);
        self.run_definitions(here, &ambient)?;
        // the nets the phase fired and the analog-read nets it changed join the instant's; no value passes through here
        self.scan_nets(false);
        self.plan.list_firings(Phase::Settle, &self.store);
        let ran = self.react(samples, &ambient, here)?;
        // what the phase left for the instant, its records, applies as the instant exits, as at the
        // end of the loop: a record left queued would be a commit due at this tick forever
        let host_stop = self.host_stop_after(here, false);
        if host_stop.is_none() {
            self.apply_due((at, last + 1));
        }
        self.observation.flush();
        Ok((ran.finish, host_stop))
    }
}
