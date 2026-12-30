//! The print grid of a transient: the rows at the multiples of its step, and what of a run each row takes. A row and an
//! instant are compared as ticks (§15 T2), never as seconds: far from t = 0 the product `k * step` and the time of a tick
//! differ by more than any share of the step.

use piperine_digital_solver::tick::{DigitalTick, TickResolution};

/// The multiples of `step`, each at the tick nearest it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PrintGrid {
    /// The step, in seconds.
    pub(crate) step: f64,
    /// The session's tick.
    pub(crate) resolution: TickResolution,
}

impl PrintGrid {
    /// The time of the row of `multiple`, in seconds.
    pub(crate) fn time(&self, multiple: u64) -> f64 {
        multiple as f64 * self.step
    }

    /// The tick nearest `time`; the last one for a time past the tick count.
    fn tick(&self, time: f64) -> i64 {
        self.resolution.tick_of(time).map_or(i64::MAX, |DigitalTick(tick)| tick)
    }

    /// Whether a row at `row` seconds takes what happens at `time`: its tick is not after the row's.
    pub(crate) fn takes(&self, row: f64, time: f64) -> bool {
        self.tick(time) <= self.tick(row)
    }

    /// The time of the tick of a row at `row` seconds: what a value the host holds by its time is read at.
    pub(crate) fn on_tick(&self, row: f64) -> f64 {
        self.resolution.seconds_of(self.tick(row))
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

    /// The last multiple whose row lies on no tick after the one of `stop`, a time that is not negative.
    pub(crate) fn last_to(&self, stop: f64) -> u64 {
        let first = self.first_from(stop);
        if self.takes(stop, self.time(first)) { first } else { first.saturating_sub(1) }
    }
}
