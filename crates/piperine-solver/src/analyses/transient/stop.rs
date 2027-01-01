//! The tick a transient stops on (§15 T2): the one rule that says whether a time reaches another, for the solver that
//! ends there and the host that checks the run got there, which step of a run is its last, and how the stop of a run moves.

use piperine_analog_solver::error::Seconds;
use super::{ExactStop, TransientAnalysisOptions};
use crate::circuit::result::Result;
use piperine_analog_solver::error::{AnalogError, SolverDomain};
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

    /// The refusal of a stop at `seconds` that no count of ticks of `resolution` holds: the longest run at it, and what
    /// gives a longer one (§15, `E0502`).
    pub(crate) fn past_the_ticks(seconds: f64, resolution: TickResolution) -> String {
        let spt = resolution.seconds_per_tick;
        let longest = i64::MAX as f64 * spt;
        format!("the stop time {} is outside the range of the tick count: the longest run at a resolution of {} is {}, so give a coarser `resolution`", Seconds(seconds), Seconds(spt), Seconds(longest))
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
            return Err(AnalogError::simple(SolverDomain::Transient, format!("the largest step, {given}, is zero ticks of {spt}", given = Seconds(given), spt = Seconds(spt))));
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
