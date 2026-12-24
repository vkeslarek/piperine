//! The crossings a host waits for (feature `host-iii`): `v(plus) - v(minus)` through a level, located beside the `CROSS`
//! watches of the devices with the same estimator and the tolerances of the session. A falling crossing is the rising
//! one of the negated value, and either is both. A side is an unknown, read from the solution, or the value of a signal that has
//! none, evaluated at the solution: the wait adds no unknown for it.

use piperine_analog_solver::device::{Rising, SolveEnvironment};

use super::TransientSolver;
use super::attempt::DeviceRun;
use crate::circuit::result::Result;
use crate::protocol::{CrossingSide, HostCrossing};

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
    /// The value at the last accepted solution and `now`, as a rising crossing sees them, when it crosses between the
    /// two in the direction waited for: from `<= 0` to `> 0`.
    fn risen(&self, now: f64) -> Option<(f64, f64)> {
        let before = self.before?;
        let rises = before <= 0.0 && now > 0.0 && now.is_finite();
        let falls = before >= 0.0 && now < 0.0 && now.is_finite();
        if self.crossing.rises && rises {
            Some((before, now))
        } else if self.crossing.falls && falls {
            Some((-before, -now))
        } else {
            None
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

    /// Whether a side of one is the value of a signal that has no unknown, which moves with no solve.
    pub(super) fn reads_a_readout(&self) -> bool {
        self.0.iter().any(|armed| [armed.crossing.plus, armed.crossing.minus].into_iter().flatten().any(|side| matches!(side, CrossingSide::Readout(..))))
    }

    /// The solution where the crossings have `values` is accepted: the next step's are counted from it.
    pub(super) fn follow(&mut self, values: &[f64]) {
        for (armed, value) in self.0.iter_mut().zip(values) {
            armed.before = Some(*value);
        }
    }

    /// The crossings the step to the solution where they have `values` makes, for the locator.
    pub(super) fn rising(&self, values: &[f64]) -> Vec<Rising> {
        let rising = |(watch, (armed, value)): (usize, (&ArmedCrossing, &f64))| {
            let (before, now) = armed.risen(*value)?;
            Some(Rising { instance: HostCrossings::HOST, watch, before, now, ttol: None, etol: None })
        };
        self.0.iter().zip(values).enumerate().filter_map(rising).collect()
    }

    /// The solution where the crossings have `values` is accepted: the index of the wait of each one it made.
    pub(super) fn accept(&mut self, values: &[f64]) -> Vec<u32> {
        let fired = self.0.iter().zip(values).filter(|(armed, value)| armed.risen(**value).is_some()).map(|(armed, _)| armed.index).collect();
        self.follow(values);
        fired
    }
}

impl TransientSolver<'_> {
    /// The host waits for `watches` from now on, in place of the last ones, each counted from the last accepted
    /// solution. While there is one the steps end on the tick grid, as in a design with a `CROSS` watch.
    pub(crate) fn device_watch_crossings(&mut self, run: &mut DeviceRun, watches: &[(u32, HostCrossing)]) -> Result<()> {
        let mut armed = HostCrossings(
            watches.iter().map(|(index, crossing)| ArmedCrossing { index: *index, crossing: *crossing, before: None }).collect(),
        );
        if self.terms_evaluated {
            armed.follow(&self.crossing_values_here(run, &armed)?);
        }
        // a step retaken at the time the host waits from is judged on the new list, not on the one it was solved with
        if let Some(undo) = &mut run.undo {
            undo.host_crossings = armed.clone();
        }
        run.locates = run.design_locates || !armed.is_empty();
        run.host_crossings = armed;
        Ok(())
    }

    /// The value of each of `crossings` at the last accepted solution.
    pub(super) fn crossing_values_here(&mut self, run: &DeviceRun, crossings: &HostCrossings) -> Result<Vec<f64>> {
        let ambient = if run.time_loop.steps_accepted == 0 { self.operating_point_ambient() } else { SolveEnvironment { time: run.accepted_time(), ..self.system.ambient() } };
        self.crossing_values(crossings, &self.device_solution().to_vec(), ambient)
    }

    /// The value of each of `crossings` at the solution `x`: zero at its level.
    pub(super) fn crossing_values(&mut self, crossings: &HostCrossings, x: &[f64], ambient: SolveEnvironment) -> Result<Vec<f64>> {
        let analog = &mut self.device_bound().analog;
        let mut side = |side: Option<CrossingSide>| match side {
            None => Ok(0.0),
            Some(CrossingSide::Unknown(unknown)) => Ok(x[unknown]),
            Some(CrossingSide::Readout(instance, term)) => analog.readout((instance, term), x, ambient),
        };
        crossings.0.iter().map(|armed| Ok(side(armed.crossing.plus)? - side(armed.crossing.minus)? - armed.crossing.level)).collect()
    }
}
