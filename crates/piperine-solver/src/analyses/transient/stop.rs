//! The tick a transient stops on (§15 T2): the one rule that says whether a time reaches another, for the solver that
//! ends there and the host that checks the run got there, and which step of a run is its last.

use piperine_digital_solver::tick::TickResolution;

/// The stop of a transient on its tick grid.
#[derive(Clone, Copy, Debug)]
pub struct StopTick {
    /// The stop in seconds: the time of the stop tick, or the time the host gave when it lies within a few ulps of
    /// its tick.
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

    /// The time of the last tick not after the stop: the stop itself when it lies on the grid.
    pub(super) fn last_tick_time(&self) -> f64 {
        self.last_tick() * self.resolution.seconds_per_tick
    }

    /// Whether a step to `time` is the run's last, which ends at the stop itself: `time` lies on the last tick not
    /// after the stop, or past it.
    pub(super) fn ends_at(&self, time: f64) -> bool {
        time / self.resolution.seconds_per_tick + 0.5 > self.last_tick()
    }

    /// The last tick not after the stop, a stop a few ulps short of a tick being that tick.
    fn last_tick(&self) -> f64 {
        let ticks = self.seconds / self.resolution.seconds_per_tick;
        (ticks + (1e-9 + ticks.abs() * 1e-13).min(0.5)).floor()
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
