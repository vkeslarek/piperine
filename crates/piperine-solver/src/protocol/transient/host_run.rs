//! A run a host pauses: what it waits for, and the call that runs to it. A pause comes only after a step's attempt was
//! accepted, so no step the host saw is rejected; the run goes on from the microstep after the one it paused at.

use piperine_analog_solver::error::{AnalogError, Result, SolverDomain};

use super::super::sides::{AnalogSide, DigitalSide, DigitalWaits, DigitalWatch, HostCrossing, Tick};
use super::{Ended, Protocol};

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
    /// The waits an instant that is reported whole has fired.
    pub(super) fired: Vec<u32>,
}

impl HostRun {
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
        let first = if self.started { self.now_tick + 1 } else { self.now_tick };
        if let Some((_, time)) = waits.times.iter().find(|(_, time)| self.tick(*time) < first) {
            return Err(self.time_passed("the time waited for", *time));
        }
        if let Some(stop) = waits.stop.filter(|stop| self.tick(*stop) < self.now_tick) {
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

    /// The refusal of `what`, the time `time`, which the run has passed.
    fn time_passed(&self, what: &str, time: f64) -> AnalogError {
        AnalogError::simple(SolverDomain::Transient, format!("{what}, {time:e} s, is not after the instant the run is at, t = {:e} s", self.now))
    }

    /// Runs the transient to `stop`, the stop of the run, from where it is: a paused step goes on first, and no
    /// accepted step is taken again. It ends sooner, as `Ended::Paused`, at the first of what `wait_for` was given.
    pub fn advance_until(&mut self, stop: f64) -> Result<Ended> {
        if let Some(finished) = self.finished {
            return Ok(Ended::Finish(finished));
        }
        self.host.get_or_insert_default();
        self.in_transient = true;
        let ended = self.transient_loop(self.tick(stop));
        self.in_transient = false;
        if !matches!(ended, Ok(Ended::Paused(_))) {
            self.delivery.flush_all();
        }
        ended
    }
}
