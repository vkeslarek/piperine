//! A run a host pauses: what it waits for, and the call that runs to it. A pause comes only after a step's attempt was
//! accepted, so no step the host saw is rejected; the run goes on from the microstep after the one it paused at.

use piperine_analog_solver::error::Seconds;
use piperine_analog_solver::error::{AnalogError, Result, SolverDomain};

use super::super::sides::{AnalogSide, DigitalSide, DigitalWaits, DigitalWatch, DigitalWatchCondition, HostCrossing, HostPlace, HostWork, Tick};
use super::host::SetOutcome;
use super::{Ended, PauseReason, Protocol};

/// What a host waits for in one `Protocol::advance_until`. Each wait has an index; of the ones that fire at one
/// microstep the lowest is reported.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProtocolWaits {
    /// The watches on nets, each with the index of its wait.
    pub watches: Vec<(u32, DigitalWatch)>,
    /// The index of each wait a force or a release of the host's fires: it is due like a commit, so nothing runs past it.
    pub forces: Vec<u32>,
    /// The times waited for, seconds, each with its index: the run pauses after microstep 0 of the time's instant.
    pub times: Vec<(u32, f64)>,
    /// The crossings waited for, each with its index.
    pub crossings: Vec<(u32, HostCrossing)>,
    /// The time to pause at after the whole instant, seconds; `None` for the stop of the run.
    pub stop: Option<f64>,
}

/// The state of a run a host pauses, beside the protocol's own.
#[derive(Debug, Default)]
pub(super) struct RunHost {
    /// The tick of each time waited for, with the index of its wait.
    times: Vec<(u32, Tick)>,
    /// The tick to pause at after its whole instant.
    pause: Option<Tick>,
    /// The watches on nets, each with the index of its wait.
    watches: Vec<(u32, DigitalWatch)>,
    /// Whether a crossing, a force or a release is waited for, which can come at any instant and is no watch on a net.
    anywhere: bool,
    /// The waits an operating point fired, those that hold once it settled: reported once.
    pub(super) fired: Vec<u32>,
    /// An operating point has settled and nothing ran after it.
    settled: bool,
    /// What the host did before the run: done at its start, before the first solve.
    given: Vec<HostWork>,
    /// The host acted at the last instant after it was over: the instant is open again, and runs first.
    reopened: bool,
}

impl RunHost {
    /// The operating point at `tick` has settled: what its rounds fired is judged on what the nets have now, which
    /// `holds` reads, and the waits for its time have come, too. A change and a record of a round stand. A value stands
    /// when the place still has it: the last round it changed in gave it. An edge does not: what a net had in a round is
    /// an iterate, and the settled value is its first one.
    pub(super) fn settled(&mut self, tick: Tick, holds: impl Fn(HostPlace, &[u8]) -> bool) {
        let stands = |fired: &u32| {
            let mut watches = self.watches.iter().filter(|(index, _)| index == fired);
            watches.all(|(_, watch)| match &watch.condition {
                DigitalWatchCondition::Change | DigitalWatchCondition::Record => true,
                DigitalWatchCondition::Rise | DigitalWatchCondition::Fall => false,
                DigitalWatchCondition::Equals(bytes) => holds(watch.place, bytes),
            })
        };
        let mut fired = std::mem::take(&mut self.fired);
        fired.retain(stands);
        fired.extend(self.times_at(tick));
        self.fired = fired;
        self.settled = true;
    }

    /// Whether the last instant is open again; it is run once.
    pub(super) fn take_reopened(&mut self) -> bool {
        std::mem::take(&mut self.reopened)
    }

    /// The index of each wait for the time of `tick`.
    pub(super) fn times_at(&self, tick: Tick) -> Vec<u32> {
        self.times.iter().filter(|(_, at)| *at == tick).map(|(index, _)| *index).collect()
    }

    /// The tick this call runs to, in a run that ends at `stop_tick`.
    pub(super) fn target(&self, stop_tick: Tick) -> Tick {
        self.pause.map_or(stop_tick, |pause| pause.min(stop_tick))
    }

    /// The last tick through which the host changes nothing, seen from the instant `tick` of a run that ends at
    /// `stop_tick`: the instant itself while a wait can fire at any.
    pub(super) fn horizon(&self, tick: Tick, stop_tick: Tick) -> Tick {
        if self.anywhere || !self.watches.is_empty() {
            return tick;
        }
        let times = self.times.iter().map(|(_, at)| *at).filter(|at| *at > tick);
        times.chain([self.target(stop_tick)]).min().unwrap_or(stop_tick).max(tick)
    }
}

impl<D: DigitalSide, A: AnalogSide> Protocol<'_, D, A> {
    /// The tick of the instant the run is at: the one it is suspended in, else the last one run.
    fn instant_tick(&self) -> Tick {
        self.step.as_ref().map_or(self.now_tick, |progress| progress.step.tick)
    }

    /// Whether the model finished the run.
    pub(crate) fn has_finished(&self) -> bool {
        self.finished.is_some()
    }

    /// Has `work` done at the start of the run, which has not begun: at microstep 0, before the first solve.
    pub(crate) fn give_at_start(&mut self, work: Vec<HostWork>) {
        self.host.get_or_insert_default().given = work;
    }

    /// Does at `at`, the start, what the host gave for it.
    pub(super) fn act_at_start(&mut self, at: Tick) -> Result<()> {
        let given = self.host.as_mut().map(|host| std::mem::take(&mut host.given)).unwrap_or_default();
        given.iter().try_for_each(|work| self.perform(work, at))
    }

    /// Does `work` between two calls: at microstep 0 of the time `at`, which must come after the instant the run is at, or
    /// at the next microstep of that instant (`None`), which the next call runs first when the instant was over. It is
    /// checked before the instant is opened again: a refused one, an error or a write the shadow refuses, changes nothing.
    pub(crate) fn act(&mut self, work: &HostWork, at: Option<f64>) -> Result<SetOutcome> {
        let tick = self.act_tick(at)?;
        if let HostWork::Commit { net, bytes } = work
            && let Some(refused) = Self::host_refusal(&self.discrete, true, *net, 0, bytes)?
        {
            return Ok(refused);
        }
        self.enter(std::slice::from_ref(work), tick)?;
        Ok(SetOutcome::Committed)
    }

    /// [`Protocol::act`] for writes that are one (§23.1 rule 6): the caller judged every `where` over the values they leave,
    /// so none is judged on some of them. An error enters none.
    pub(crate) fn act_judged(&mut self, works: &[HostWork], at: Option<f64>) -> Result<()> {
        let tick = self.act_tick(at)?;
        self.enter(works, tick)
    }

    /// The tick of an action given for `at`: the instant's own for `None`; a time that is not after it is refused.
    fn act_tick(&self, at: Option<f64>) -> Result<Tick> {
        let instant = self.instant_tick();
        let tick = at.map_or(instant, |time| self.tick(time));
        match at.filter(|_| tick <= instant) {
            Some(time) => Err(self.time_passed("the time of the action", time)),
            None => Ok(tick),
        }
    }

    /// Does `works` at `tick`, each checked before the first is done; the instant is opened again when it was over.
    fn enter(&mut self, works: &[HostWork], tick: Tick) -> Result<()> {
        works.iter().try_for_each(|work| self.discrete.check_host(work, tick))?;
        if tick == self.instant_tick() && self.step.is_none() {
            let host = self.host.get_or_insert_default();
            if !std::mem::replace(&mut host.reopened, true) {
                self.discrete.reopen(tick, true);
            }
        }
        works.iter().try_for_each(|work| self.perform(work, tick))
    }

    /// Gives `work` to the discrete side, due at `at`.
    fn perform(&mut self, work: &HostWork, at: Tick) -> Result<()> {
        match work {
            HostWork::Commit { net, bytes } => self.discrete.host_commit(*net, 0, bytes, at),
            HostWork::Force { place, bytes } => self.discrete.force(*place, bytes, at),
            HostWork::Release { place } => self.discrete.release_force(*place, at),
        }
    }

    /// What the host waits for from now on, in place of what it waited for before; from the first call on the run
    /// pauses for its host. A time that has passed is refused, and the last call's waits stay: a wait for a time comes
    /// after the instant the run is at (at it, before the operating point ran), and the stop not before it.
    pub fn wait_for(&mut self, waits: &ProtocolWaits) -> Result<()> {
        let instant = self.instant_tick();
        let first = if self.started || self.step.is_some() { instant + 1 } else { instant };
        if let Some((_, time)) = waits.times.iter().find(|(_, time)| self.tick(*time) < first) {
            return Err(self.time_passed("the time waited for", *time));
        }
        if let Some(stop) = waits.stop.filter(|stop| self.tick(*stop) < instant) {
            return Err(self.time_passed("the stop", stop));
        }
        let times: Vec<(u32, Tick)> = waits.times.iter().map(|(index, time)| (*index, self.tick(*time))).collect();
        let stop = times.iter().map(|(_, at)| *at).min();
        self.discrete.watch_host(&DigitalWaits { watches: waits.watches.clone(), forces: waits.forces.clone(), stop });
        self.analog.watch_crossings(&waits.crossings)?;
        let pause = waits.stop.map(|time| self.tick(time));
        let host = self.host.get_or_insert_default();
        host.times = times;
        host.pause = pause;
        host.watches.clone_from(&waits.watches);
        host.anywhere = !waits.crossings.is_empty() || !waits.forces.is_empty();
        Ok(())
    }

    /// The pause right after an operating point: the first of the waits it fired, else a cancel that came during it.
    fn pause_after_operating_point(&mut self) -> Result<Option<Ended>> {
        let host = self.host.get_or_insert_default();
        let fired = std::mem::take(&mut host.fired);
        let settled = std::mem::take(&mut host.settled);
        if let Some(first) = fired.into_iter().min() {
            return Ok(Some(Ended::Paused(self.paused_at(PauseReason::Wait(first)))));
        }
        if settled && self.finished.is_none() { self.refuse_cancelled(self.now) } else { Ok(None) }
    }

    /// The refusal of `what`, the time `time`, which the run has passed.
    fn time_passed(&self, what: &str, time: f64) -> AnalogError {
        let [time, now] = Seconds::apart(time, self.now);
        AnalogError::simple(SolverDomain::Transient, format!("{what}, {time}, lies before what is left of the run, which is past t = {now}"))
    }

    /// Runs the transient to `stop`, the stop of the run, from where it is: a paused step goes on first, and no
    /// accepted step is taken again. It ends sooner, as `Ended::Paused`, at the first of what `wait_for` was given or
    /// when the host cancels it. The settle commits held at the stop are kept (§15 S6): they land at the first time
    /// point of a later call, or `end_sweep` drops them when the run is over for good.
    pub fn advance_until(&mut self, stop: f64) -> Result<Ended> {
        if let Some(ended) = self.pause_after_operating_point()? {
            return Ok(ended);
        }
        if let Some(finished) = self.finished {
            return Ok(Ended::Finish(finished));
        }
        self.deliver_held_settle()?;
        self.in_transient = true;
        let stop_tick = self.tick(stop);
        self.delivery.end_at(self.time(stop_tick), stop);
        let ended = self.transient_loop(stop_tick);
        self.in_transient = false;
        if !matches!(ended, Ok(Ended::Paused(_))) {
            self.delivery.flush_all();
        }
        ended
    }
}
