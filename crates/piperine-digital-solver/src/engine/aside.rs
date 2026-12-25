//! The state of the engine set aside while the owner runs an analysis at the instant the engine is at (`docs/spec`
//! part V §16.4 rule 2): the analysis runs on copies, and putting the state back leaves the engine as if it had never
//! run. The originals themselves come back, so what an open mark journals, how the queue numbers its commits and what
//! the observations hold are untouched.
//!
//! Both sides of the exchange name every field of the engine: a field added to it does not compile until it is placed
//! here, among what is put back or among the scratch that no instant reads from the one before.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::engine::observed::ObservedNets;
use crate::engine::{EngineDigital, EngineHorizon, EngineMode};
use crate::error::DigitalError;
use crate::fused::FusedPasses;
use crate::host_watch::HostWaits;
use crate::net::DigitalNetId;
use crate::observe::ObservationBuffer;
use crate::passing::PassingValues;
use crate::queue::Queue;
use crate::run::DirtyOrder;
use crate::settle::SettleCommits;
use crate::store::Store;
use crate::tangent::CarrierTangents;
use crate::tick::DigitalTick;

/// What `EngineDigital::set_aside` took, for `put_back`.
#[derive(Debug)]
pub struct EngineAside {
    /// The nets, with their journal.
    store: Store,
    /// The commits not yet due, with their journal.
    queue: Queue,
    /// What was observed and not drained, and what is watched.
    observation: ObservationBuffer,
    /// The functions still to run.
    dirty: DirtyOrder,
    /// The tick of the last instant entered.
    now: DigitalTick,
    /// The microstep `settle_definitions` left open.
    opened_by_settle: Option<(DigitalTick, bool)>,
    /// The settle commits held for the next time point.
    settle_commits: SettleCommits,
    /// The number of the last commit of the microstep.
    call: u32,
    /// Whether an analysis started the engine.
    running: bool,
    /// The event nets of the host's waiters.
    waited: Vec<DigitalNetId>,
    /// The instant suspended, if one is.
    suspended: Option<(DigitalTick, u32)>,
    /// What the host that pauses the run waits for: its watches and the time.
    host_waits: HostWaits,
    /// The flags the look-ahead reads before each instant.
    cancel: Option<Arc<[Arc<AtomicBool>]>>,
    /// The instant whose settle phase ran before a wait suspended it.
    settle_ran: Option<DigitalTick>,
    /// What changed of the nets only a variable of the host reads, not yet taken.
    observed: ObservedNets,
    /// What the nets passed through in the last instant.
    passing: PassingValues,
    /// The last instant run and its last microstep.
    last_run: Option<(DigitalTick, u32)>,
    /// `GMIN` and `SOURCE_SCALE`.
    continuation: (f64, f64),
    /// Whether the engine was already lent to an analysis at an instant.
    at_instant: bool,
    /// What the fused units' calls left for later microsteps.
    passes: FusedPasses,
    /// The derivatives the nets hold: an analysis at an instant carries its own.
    tangents: Option<CarrierTangents>,
}

impl EngineAside {
    /// Leaves a copy of `live` in its place and gives the original.
    fn exchange<T: Clone>(live: &mut T) -> T {
        let copy = live.clone();
        std::mem::replace(live, copy)
    }
}

impl EngineDigital {
    /// Sets the state aside and leaves the engine at the same instant for an analysis there: the same nets, the same
    /// queue and the same clock, with nothing suspended, no waiter, watch or stop of the host's, nothing observed yet, and no settle
    /// commit held (one the last instant made is due at the next time point, which the analysis is not). Until
    /// `put_back`, reactions and functions read `STATIC` as false whatever the mode of the instant (§16.4).
    pub fn set_aside(&mut self) -> EngineAside {
        let EngineDigital {
            plan,
            limits: _,
            rule: _,
            store,
            queue,
            observation,
            dirty,
            now,
            opened_by_settle,
            settle_commits,
            change_measures: _,
            call,
            running,
            waited,
            suspended,
            host_waits,
            cancel,
            settle_ran,
            passing,
            last_run,
            continuation,
            at_instant,
            checkpoints_taken: _,
            settle_slots: _,
            changed_nets: _,
            observed,
            due_commits: _,
            settled: _,
            reached: _,
            tangents,
        } = self;
        EngineAside {
            store: EngineAside::exchange(store),
            queue: EngineAside::exchange(queue),
            observation: std::mem::take(observation),
            dirty: EngineAside::exchange(dirty),
            now: *now,
            opened_by_settle: opened_by_settle.take(),
            settle_commits: std::mem::take(settle_commits),
            // the analysis reads what the run has not taken yet, and takes none of it from the run
            observed: EngineAside::exchange(observed),
            call: *call,
            running: *running,
            waited: std::mem::take(waited),
            suspended: suspended.take(),
            host_waits: std::mem::take(host_waits),
            cancel: cancel.take(),
            settle_ran: settle_ran.take(),
            passing: std::mem::take(passing),
            last_run: *last_run,
            continuation: *continuation,
            at_instant: std::mem::replace(at_instant, true),
            passes: std::mem::take(&mut plan.passes),
            tangents: tangents.take(),
        }
    }

    /// Puts back what `set_aside` took: whatever ran since, a failed instant included, never happened.
    pub fn put_back(&mut self, aside: EngineAside) {
        let EngineAside {
            store,
            queue,
            observation,
            dirty,
            now,
            opened_by_settle,
            settle_commits,
            observed,
            call,
            running,
            waited,
            suspended,
            host_waits,
            cancel,
            settle_ran,
            passing,
            last_run,
            continuation,
            at_instant,
            passes,
            tangents,
        } = aside;
        self.store = store;
        self.queue = queue;
        self.observation = observation;
        self.dirty = dirty;
        self.now = now;
        self.opened_by_settle = opened_by_settle;
        self.settle_commits = settle_commits;
        self.observed = observed;
        self.call = call;
        self.running = running;
        self.waited = waited;
        self.suspended = suspended;
        self.host_waits = host_waits;
        self.cancel = cancel;
        self.settle_ran = settle_ran;
        self.passing = passing;
        self.last_run = last_run;
        self.continuation = continuation;
        self.at_instant = at_instant;
        self.plan.passes = passes;
        self.tangents = tangents;
    }

    /// Whether the last instant entered is still to go on: it is suspended, or a commit is due at it.
    pub fn is_instant_open(&self) -> bool {
        self.suspended.is_some() || self.queue.next_due().is_some_and(|(due, _)| due <= self.now)
    }

    /// The path of the first instance with an `IRREVERSIBLE` reaction, which no state put back undoes (ABI §7).
    pub fn irreversible_instance(&self) -> Option<&str> {
        let mut readings = self.plan.instances.iter().zip(&self.plan.readings);
        readings.find(|(_, reading)| reading.reactions.iter().any(|reaction| reaction.irreversible)).map(|(instance, _)| instance.path.as_str())
    }

    /// Gives each net of `values` its bytes as the value it holds in the whole analysis, and settles the definitions
    /// that read them. Neither is a change a reaction sees: no `changed()` fires for them (§16.4). No reaction runs.
    /// For the globals that say which analysis runs, on an engine whose state is set aside.
    pub fn hold_for_analysis(&mut self, values: &[(DigitalNetId, Vec<u8>)]) -> Result<(), DigitalError> {
        for (net, bytes) in values {
            self.store.seed(*net, bytes);
            self.dirty.mark_net(&self.plan, *net);
        }
        let now = self.now;
        self.settle_definitions(now, EngineHorizon::uniform(now), EngineMode { is_static: true, settle: false })?;
        // the microstep it opened ends here: the instant of the analysis opens its own, and observes from its start
        self.opened_by_settle = None;
        self.observation.clear();
        Ok(())
    }
}
