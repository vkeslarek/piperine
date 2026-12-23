//! The tick a transient stops on (§15 T2): the one rule that says whether a time reaches another, for the solver that
//! ends there and the host that checks the run got there.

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

    /// Whether a run at `time` has got to `instant`: the tick nearest `time` is not before the tick nearest
    /// `instant`. A time outside the range of the tick count reaches nothing.
    pub fn reaches(&self, time: f64, instant: f64) -> bool {
        match (self.resolution.tick_of(time), self.resolution.tick_of(instant)) {
            (Ok(time), Ok(instant)) => time.0 >= instant.0,
            _ => false,
        }
    }
}
