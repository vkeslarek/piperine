//! The crossings a host waits for (feature `host-iii`): `v(plus) - v(minus)` through a level, located beside the `CROSS`
//! watches of the devices with the same estimator and the tolerances of the session. A falling crossing is the rising
//! one of the negated value, and either is both.

use piperine_analog_solver::crossing::CrossDirection;
use piperine_analog_solver::device::Rising;

use super::TransientSolver;
use super::attempt::DeviceRun;
use crate::protocol::HostCrossing;

/// One crossing waited for.
#[derive(Clone, Debug)]
struct ArmedCrossing {
    /// The index of its wait.
    index: u32,
    /// What is waited for.
    crossing: HostCrossing,
    /// The value at the last accepted solution; `None` before the first.
    before: Option<f64>,
}

impl ArmedCrossing {
    /// The value watched at the solution `x`: zero at the level.
    fn value(&self, x: &[f64]) -> f64 {
        let voltage = |unknown: Option<usize>| unknown.map_or(0.0, |index| x[index]);
        voltage(self.crossing.plus) - voltage(self.crossing.minus) - self.crossing.level
    }

    /// The value at the last accepted solution and at `x`, as a rising crossing sees them, when it crosses between the
    /// two in the direction waited for: from `<= 0` to `> 0`.
    fn risen(&self, x: &[f64]) -> Option<(f64, f64)> {
        let (before, now) = (self.before?, self.value(x));
        let rises = before <= 0.0 && now > 0.0;
        let falls = before >= 0.0 && now < 0.0;
        match self.crossing.direction {
            CrossDirection::Rising | CrossDirection::Either if rises => Some((before, now)),
            CrossDirection::Falling | CrossDirection::Either if falls => Some((-before, -now)),
            _ => None,
        }
    }
}

/// The crossings a host waits for, in the order it gave them; empty in a run no host pauses.
#[derive(Clone, Debug, Default)]
pub(super) struct HostCrossings(Vec<ArmedCrossing>);

impl HostCrossings {
    /// The instance a host's crossing is located under, which no instance of a circuit has: its watch is its place in
    /// the host's list.
    const HOST: usize = usize::MAX;

    /// Whether the host waits for none.
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The solution `x` is accepted: the next step's crossings are counted from it.
    pub(super) fn follow(&mut self, x: &[f64]) {
        for armed in &mut self.0 {
            armed.before = Some(armed.value(x));
        }
    }

    /// The crossings the step to the solution `x` makes, for the locator.
    pub(super) fn rising<'c>(&'c self, x: &'c [f64]) -> impl Iterator<Item = Rising> + 'c {
        self.0.iter().enumerate().filter_map(|(watch, armed)| {
            let (before, now) = armed.risen(x)?;
            Some(Rising { instance: HostCrossings::HOST, watch, before, now, ttol: None, etol: None })
        })
    }

    /// The solution `x` is accepted: the index of the wait of each crossing it made.
    pub(super) fn accept(&mut self, x: &[f64]) -> Vec<u32> {
        let fired = self.0.iter().filter(|armed| armed.risen(x).is_some()).map(|armed| armed.index).collect();
        self.follow(x);
        fired
    }
}

impl TransientSolver<'_> {
    /// The host waits for `watches` from now on, in place of the last ones, each counted from the last accepted
    /// solution. While there is one the steps end on the tick grid, as in a design with a `CROSS` watch.
    pub(crate) fn device_watch_crossings(&self, run: &mut DeviceRun, watches: &[(u32, HostCrossing)]) {
        let mut armed = HostCrossings(
            watches.iter().map(|(index, crossing)| ArmedCrossing { index: *index, crossing: *crossing, before: None }).collect(),
        );
        let solution = self.device_solution();
        if !solution.is_empty() {
            armed.follow(solution);
        }
        // a step retaken at the time the host waits from is judged on the new list, not on the one it was solved with
        if let Some(undo) = &mut run.undo {
            undo.host_crossings = armed.clone();
        }
        run.locates = run.design_locates || !armed.is_empty();
        run.host_crossings = armed;
    }
}
