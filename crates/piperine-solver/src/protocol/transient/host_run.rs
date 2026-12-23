//! A run a host pauses: what it waits for, and the call that runs to it. A pause comes only after a step's attempt was
//! accepted, so no step the host saw is rejected; the run goes on from the microstep after the one it paused at.

use piperine_analog_solver::error::{AnalogError, Result, SolverDomain};

use super::super::sides::{AnalogSide, DigitalSide, DigitalWaits, DigitalWatch, HostCrossing, Tick};
use super::{Ended, PauseReason, Protocol};

/// What a host waits for in one `Protocol::advance_until`. Each wait has an index; of the ones that fire at one
/// microstep the lowest is reported.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProtocolWaits {
    /// The watches on nets, each with the index of its wait.
    pub watches: Vec<(u32, DigitalWatch)>,
    /// The times waited for, seconds, each with its index: the run pauses after microstep 0 of the time's instant.
    pub times: Vec<(u32, f64)>,
    /// The crossings waited for, each with its index.
    pub crossings: Vec<(u32, HostCrossing)>,
    /// The time to pause at after the whole instant, seconds; `None` for the stop of the run.
    pub stop: Option<f64>,
}

/// The state of a run a host pauses, beside the protocol's own.
#[derive(Debug, Default)]
pub(super) struct HostRun {
    /// The tick of each time waited for, with the index of its wait.
    times: Vec<(u32, Tick)>,
    /// The tick to pause at after its whole instant.
    pause: Option<Tick>,
    /// Whether a net or a crossing is waited for, which can fire at any instant.
    watches: bool,
    /// The waits an operating point fired: reported once, after it settled.
    pub(super) fired: Vec<u32>,
    /// An operating point has settled and nothing ran after it.
    settled: bool,
}

impl HostRun {
    /// The operating point at `tick` has settled: the waits for its time have come, too.
    pub(super) fn settled(&mut self, tick: Tick) {
        self.fired.extend(self.times_at(tick));
        self.settled = true;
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
        if self.watches {
            return tick;
        }
        let times = self.times.iter().map(|(_, at)| *at).filter(|at| *at > tick);
        times.chain([self.target(stop_tick)]).min().unwrap_or(stop_tick).max(tick)
    }
}

impl<D: DigitalSide, A: AnalogSide> Protocol<'_, D, A> {
    /// What the host waits for from now on, in place of what it waited for before; from the first call on the run
    /// pauses for its host. A time that has passed is refused, and the last call's waits stay: a wait for a time comes
    /// after the instant the run is at (at it, before the operating point ran), and the stop not before it.
    pub fn wait_for(&mut self, waits: &ProtocolWaits) -> Result<()> {
        let instant = self.step.as_ref().map_or(self.now_tick, |progress| progress.step.tick);
        let first = if self.started || self.step.is_some() { instant + 1 } else { instant };
        if let Some((_, time)) = waits.times.iter().find(|(_, time)| self.tick(*time) < first) {
            return Err(self.time_passed("the time waited for", *time));
        }
        if let Some(stop) = waits.stop.filter(|stop| self.tick(*stop) < instant) {
            return Err(self.time_passed("the stop", stop));
        }
        let times: Vec<(u32, Tick)> = waits.times.iter().map(|(index, time)| (*index, self.tick(*time))).collect();
        let stop = times.iter().map(|(_, at)| *at).min();
        self.discrete.watch_host(&DigitalWaits { watches: waits.watches.clone(), stop });
        self.analog.watch_crossings(&waits.crossings);
        let pause = waits.stop.map(|time| self.tick(time));
        let watches = !waits.watches.is_empty() || !waits.crossings.is_empty();
        let host = self.host.get_or_insert_default();
        host.times = times;
        host.pause = pause;
        host.watches = watches;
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
        AnalogError::simple(SolverDomain::Transient, format!("{what}, {time:e} s, lies before what is left of the run, which is past t = {:e} s", self.now))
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
        self.in_transient = true;
        let ended = self.transient_loop(self.tick(stop));
        self.in_transient = false;
        if !matches!(ended, Ok(Ended::Paused(_))) {
            self.delivery.flush_all();
        }
        ended
    }
}
