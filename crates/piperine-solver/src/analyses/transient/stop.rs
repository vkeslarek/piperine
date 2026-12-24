//! The tick a transient stops on (§15 T2): the one rule that says whether a time reaches another, for the solver that
//! ends there and the host that checks the run got there, which step of a run is its last, and how the stop of a run moves.

use super::live::{LiveTransient, RunParts};
use super::{ExactStop, TransientAnalysisOptions};
use crate::circuit::result::Result;
use piperine_analog_solver::error::{AnalogError, RunCode, SolverDomain};
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

/// The stop of a transient on its tick grid.
#[derive(Clone, Copy, Debug)]
pub struct StopTick {
    /// The stop in seconds: the time of the stop tick, or the time the host gave when it lies within a few ulps of
    /// its tick or is exact.
    seconds: f64,
    /// The length of a tick.
    resolution: TickResolution,
}

impl StopTick {
    /// The stop at `seconds` on the grid of `resolution`.
    pub(super) fn new(seconds: f64, resolution: TickResolution) -> Self {
        Self { seconds, resolution }
    }

    /// The stop in seconds.
    pub fn seconds(&self) -> f64 {
        self.seconds
    }

    /// The time of the tick whose instant runs at the stop of a run that starts at the tick `start` (§15): the one
    /// `exact` names, or the stop's own for a stop that is no exact one. Every tick before it lies before the stop.
    pub(super) fn instant_time(&self, start: DigitalTick, exact: Option<ExactStop>) -> f64 {
        let Ok(DigitalTick(nearest)) = self.resolution.tick_of(self.seconds) else { return self.seconds };
        let tick = match exact {
            None | Some(ExactStop::Nearest) => return self.seconds,
            Some(ExactStop::AtLeast(ticks)) => nearest.max(start.0.saturating_add(ticks).min(self.next_tick(nearest))),
            Some(ExactStop::AtMost(ticks)) => nearest.min(start.0.saturating_add(ticks)),
        };
        tick as f64 * self.resolution.seconds_per_tick
    }

    /// The largest step `given` on the grid of `resolution` (§15 T2). A `written` one of zero ticks is refused; the
    /// default, the stop over 100, is never under one tick.
    pub(super) fn largest_step(given: f64, written: bool, resolution: TickResolution) -> Result<f64> {
        let spt = resolution.seconds_per_tick;
        if written && (given.is_nan() || resolution.tick_of(given).is_ok_and(|ticks| ticks.0 < 1)) {
            return Err(AnalogError::simple(SolverDomain::Transient, format!("the largest step, {given:e} s, is zero ticks of {spt:e} s")));
        }
        Ok(TransientAnalysisOptions::grid_time(given, spt).max(spt))
    }

    /// The first tick not before the stop, whose `nearest` tick is given; a stop a few ulps off a tick is on it.
    fn next_tick(&self, nearest: i64) -> i64 {
        let on_grid = TransientAnalysisOptions::grid_time(self.seconds, self.resolution.seconds_per_tick) == self.seconds;
        let before = nearest as f64 * self.resolution.seconds_per_tick < self.seconds;
        if before && !on_grid { nearest + 1 } else { nearest }
    }

    /// Whether a run at `time` has got to `instant`: the tick nearest `time` is not before the tick nearest
    /// `instant`. A time outside the range of the tick count reaches nothing.
    pub fn reaches(&self, time: f64, instant: f64) -> bool {
        match (self.resolution.tick_of(time), self.resolution.tick_of(instant)) {
            (Ok(time), Ok(instant)) => time.0 >= instant.0,
            _ => false,
        }
    }
}

impl LiveTransient {
    /// Moves the stop of a run that got to its stop to the later time `stop`; nothing runs here. `max_step` is its largest
    /// step from there; for `None` it is the one the host wrote before, else `stop / 100`. A run that has not got to its
    /// stop, one the model finished and one that failed are refused, and so is a stop not after the last instant. A stop moved
    /// before anything ran after the last one can move again, to any later time.
    pub fn extend(&mut self, stop: f64, max_step: Option<f64>) -> Result<()> {
        self.refuse_failed()?;
        let Some(parts) = &mut self.parts else {
            return Err(LiveTransient::refused("the run has not got to its stop: it has not begun"));
        };
        if parts.protocol.is_finished() {
            return Err(LiveTransient::refused("the model finished the run: it has no later stop"));
        }
        let resolution = parts.digital.plan().resolution;
        let (now, now_tick) = parts.protocol.instant();
        let reached = resolution.tick_of(parts.solver.options.stop_time).is_ok_and(|tick| now_tick >= tick.0) || self.left_stop == Some(now_tick);
        if parts.protocol.is_inside_an_instant() || !reached {
            return Err(LiveTransient::refused(format!("the run is at t = {now:e} s and has not got to its stop, {:e} s", parts.solver.options.stop_time)));
        }
        let Ok(DigitalTick(tick)) = resolution.tick_of(stop) else {
            return Err(AnalogError::run(RunCode::E0502, SolverDomain::Transient, format!("the stop time {stop:e} s is outside the range of the tick count")));
        };
        if tick <= now_tick {
            return Err(LiveTransient::refused(format!("the stop {stop:e} s is not after the last instant of the run, t = {now:e} s")));
        }
        let written = max_step.or(self.written_step);
        let largest = StopTick::largest_step(written.unwrap_or(stop / 100.0), written.is_some(), resolution)?;
        self.written_step = written;
        self.left_stop = Some(now_tick);
        parts.move_stop(TransientAnalysisOptions::grid_time(stop, resolution.seconds_per_tick), tick, largest);
        Ok(())
    }
}

impl RunParts {
    /// The run ends at `stop`, the time of `tick`, with steps of at most `largest`: told to every part that holds the stop.
    fn move_stop(&mut self, stop: f64, tick: i64, largest: f64) {
        let options = &mut self.solver.options;
        options.stop_time = stop;
        options.max_time_step = largest;
        if options.min_time_step == TransientAnalysisOptions::SMALLEST_STEP {
            options.min_time_step = largest.min(TransientAnalysisOptions::SMALLEST_STEP);
        }
        self.solver.tfinal = stop;
        // the loop counts from the epoch, which the next step moves on when the run passed 2^52 ticks since
        let from_epoch = self.protocol.from_epoch(stop, tick);
        self.device.time_loop.stop = from_epoch;
        self.device.time_loop.stop_instant = from_epoch;
    }
}
