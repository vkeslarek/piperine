//! The print grid of a transient: the rows at the multiples of its step, and what of a run each row takes. A row is
//! `k * step` in `f64` and an instant of the run is a tick told as an `f64`; the two are sums made in different ways, so
//! equal decimal instants are numbers a few units in the last place apart, which far from t = 0 is more than a tick.
//! [`PrintGrid::takes`] is the one comparison of the two.

use piperine_digital_solver::tick::TickResolution;

/// The multiples of `step`, seen by a run that counts time in ticks of `resolution`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PrintGrid {
    /// The step, in seconds.
    pub(crate) step: f64,
    /// The session's tick.
    pub(crate) resolution: TickResolution,
}

impl PrintGrid {
    /// The units in the last place of a time within which two numbers cannot be told apart: a tick told as a time and a
    /// multiple of the step are each a unit or two from the instant they name.
    const UNITS_APART: f64 = 4.0;

    /// The share of the step past which two times are two instants whatever the tick is: a tick as long as the step
    /// itself must not put a row after the stop, nor a change in the row before it.
    const STEP_SHARE: f64 = 1e-6;

    /// The time of the row of `multiple`, in seconds.
    pub(crate) fn time(&self, multiple: u64) -> f64 {
        multiple as f64 * self.step
    }

    /// The latest time that is the instant of `row` seconds: half a tick after it, or a few units in the last place of
    /// it where those are longer.
    pub(crate) fn latest(&self, row: f64) -> f64 {
        let half_a_tick = (0.5 * self.resolution.seconds_per_tick).min(PrintGrid::STEP_SHARE * self.step);
        let unit = row.abs().next_up() - row.abs();
        row + half_a_tick.max(PrintGrid::UNITS_APART * unit)
    }

    /// Whether a row at `row` seconds takes what happens at `time`: it happens before the row or at its instant.
    pub(crate) fn takes(&self, row: f64, time: f64) -> bool {
        time <= self.latest(row)
    }

    /// The first multiple whose row takes `time`.
    pub(crate) fn first_from(&self, time: f64) -> u64 {
        let mut multiple = (time / self.step).ceil().max(0.0) as u64;
        while !self.takes(self.time(multiple), time) {
            multiple += 1;
        }
        while multiple > 0 && self.takes(self.time(multiple - 1), time) {
            multiple -= 1;
        }
        multiple
    }

    /// The last multiple whose row lies at no instant after `stop`, a time that is not negative.
    pub(crate) fn last_to(&self, stop: f64) -> u64 {
        let first = self.first_from(stop);
        if self.takes(stop, self.time(first)) { first } else { first.saturating_sub(1) }
    }
}
