//! The host's two entries into the protocol (ABI Annex D, §5.2, §9.3, §9.4). A host waiter is an `IRREVERSIBLE` reaction on an event net: the
//! discrete side stops before an instant that fires it, the owner lands there,
//! runs the instant after the acceptance, calls the waiter once and queues what
//! it writes at the next microstep. A host write to a net is checked on the
//! discrete side's shadow before it is committed.

use piperine_analog_solver::error::Result;

use super::super::sides::{EventNetId, NetId, AnalogSide, SideAnalysisKind, DigitalSide, HostStop, SideHorizon, InstantMode, InstantOutcome, Restart, ShadowOutcome, Tick};
use super::Protocol;

/// What became of a host write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetOutcome {
    /// Queued as a host commit.
    Committed,
    /// Not committed: a `check` came out false, or a `RESHAPE` inside a transient.
    Refused {
        /// Explanation of the failed check or transient reshape.
        reason: String,
    },
    /// Outside a transient, the write needs `instance` re-created (ABI §9.3, §9.4);
    /// nothing was committed.
    Reshape {
        /// Instance that must be recreated for the write.
        instance: String,
    },
}

/// A host write `(net, offset, bytes)` as the protocol performs it.
type Write<'a> = dyn FnMut(NetId, u32, &[u8]) -> Result<SetOutcome> + 'a;

/// What a waiter sees: the instant, the event that fired, and a way to write.
pub struct HostContext<'a> {
    time: f64,
    event: EventNetId,
    write: &'a mut Write<'a>,
}

impl HostContext<'_> {
    /// The time of the instant.
    pub fn time(&self) -> f64 {
        self.time
    }

    /// The event net that fired.
    pub fn event(&self) -> EventNetId {
        self.event
    }

    /// Writes `bytes` at `offset` of `net`, due at the next microstep.
    pub fn set(&mut self, net: NetId, offset: u32, bytes: &[u8]) -> Result<SetOutcome> {
        (self.write)(net, offset, bytes)
    }
}

/// A host waiter.
pub type Waiter = Box<dyn FnMut(&mut HostContext<'_>)>;


impl<D: DigitalSide, A: AnalogSide> Protocol<'_, D, A> {
    /// Checks a host write on the shadow, then commits it at `at`.
    pub(super) fn host_write(
        discrete: &mut D,
        in_transient: bool,
        net: NetId,
        offset: u32,
        bytes: &[u8],
        at: Tick,
    ) -> Result<SetOutcome> {
        if let Some(refused) = Self::host_refusal(discrete, in_transient, net, offset, bytes)? {
            return Ok(refused);
        }
        discrete.host_commit(net, offset, bytes, at)?;
        Ok(SetOutcome::Committed)
    }

    /// What the shadow says against a host write; `None` when it may be committed.
    pub(super) fn host_refusal(discrete: &D, in_transient: bool, net: NetId, offset: u32, bytes: &[u8]) -> Result<Option<SetOutcome>> {
        Ok(match discrete.shadow(net, offset, bytes)? {
            ShadowOutcome::Accept => None,
            ShadowOutcome::Refused { check } => Some(SetOutcome::Refused { reason: format!("where condition {check} is false") }),
            ShadowOutcome::Reshape { instance } if in_transient => {
                Some(SetOutcome::Refused { reason: format!("instance {instance} would need another shape inside a transient") })
            }
            ShadowOutcome::Reshape { instance } => Some(SetOutcome::Reshape { instance }),
        })
    }

    /// Writes `bytes` at `offset` of `net` from the host (ABI Annex D): checked on the discrete side's shadow first (P6), then queued
    /// as a host commit at `at` (a scheduled write) or at the current time.
    /// A false `check` refuses it; a `RESHAPE` is refused inside a transient and
    /// reported outside one, with nothing committed.
    ///
    /// Between runs, a write due now is applied at once: the instant at the
    /// current time runs (no settle; it reads the accepted solution there) and
    /// what it changed reaches the analog side with the restart the next step
    /// starts from (the small one after a param write). The next transient
    /// then steps forward, never zero-length.
    pub fn set(&mut self, net: NetId, offset: u32, bytes: &[u8], at: Option<f64>) -> Result<SetOutcome> {
        let now_tick = self.now_tick;
        let tick = at.map_or(now_tick, |t| self.tick(t)).max(now_tick);
        let outcome = Self::host_write(&mut self.discrete, self.in_transient, net, offset, bytes, tick)?;
        if outcome == SetOutcome::Committed && self.started && !self.in_transient && tick == now_tick {
            self.deliver_held_settle()?;
            let mode = InstantMode { is_static: false, settle: false };
            let ran = self.run_whole_instant(now_tick, SideHorizon { stop: now_tick, crossing: now_tick }, mode)?;
            if self.analog.has_unknowns() && !ran.boundary.is_empty() {
                let restart = if ran.host_param_write { Restart::IntegratorSmall } else { Restart::Integrator };
                self.deliver(&ran.boundary, restart)?;
            }
            if ran.finish {
                self.finished = Some(self.now);
            }
            let analysis = if self.now > 0.0 { SideAnalysisKind::Transient } else { SideAnalysisKind::OperatingPoint };
            self.collect(analysis);
            self.delivery.flush(self.now);
        }
        Ok(outcome)
    }

    /// Calls `waiter` once each time event net `net` fires at an accepted instant.
    pub fn on_event(&mut self, net: EventNetId, waiter: Waiter) {
        self.discrete.wait(net);
        self.waiters.push((net, waiter));
    }

    /// Runs the instant `at` to its end, whatever waits of the host's fire on the way: they are kept, to be judged and
    /// reported after the operating point the instant is of.
    pub(super) fn run_whole_instant(&mut self, at: Tick, limit: SideHorizon, mode: InstantMode) -> Result<InstantOutcome> {
        let mut whole = InstantOutcome::default();
        while let Some(stop) = self.run_to_quiet(at, limit, mode, &mut whole)? {
            if let Some(host) = &mut self.host {
                host.fired.extend(stop.fired);
            }
        }
        Ok(whole)
    }

    /// Runs the instant `at` on the last accepted samples until it is quiet (`None`) or suspended for a wait of the
    /// host's, joining what each part did to `whole`; it calls the waiters of each host event
    /// it fires and queues their writes at the next microstep.
    pub(super) fn run_to_quiet(&mut self, at: Tick, limit: SideHorizon, mode: InstantMode, whole: &mut InstantOutcome) -> Result<Option<HostStop>> {
        loop {
            self.give_motion()?;
            let part = self.discrete.run_instant(at, &self.samples, limit, mode)?;
            whole.boundary.extend(part.boundary);
            whole.settle_boundary.extend(part.settle_boundary);
            whole.settle_continues = part.settle_continues;
            // each part reports what the instant passed through so far: the last part's is the whole
            whole.passing = part.passing;
            whole.host_param_write |= part.host_param_write;
            whole.finish |= part.finish;
            if part.host_events.is_empty() {
                return Ok(part.host_stop);
            }
            let time = self.time(at);
            let in_transient = self.in_transient;
            let Protocol { discrete, waiters, .. } = self;
            for event in part.host_events {
                for (net, waiter) in waiters.iter_mut().filter(|(net, _)| *net == event) {
                    let mut write = |n: NetId, offset: u32, bytes: &[u8]| Self::host_write(discrete, in_transient, n, offset, bytes, at);
                    waiter(&mut HostContext { time, event: *net, write: &mut write });
                }
            }
            if part.host_stop.is_some() {
                return Ok(part.host_stop);
            }
        }
    }
}
