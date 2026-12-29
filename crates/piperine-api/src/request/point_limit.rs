//! The most points or rows one request may ask for, and the count each form of a request gives.

use piperine_solver::prelude::Seconds;
use super::RequestGrid;
use crate::failure::Failure;

/// Why the ends and the step of a sweep give no points to run.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SweepFault {
    /// The step is 0, or no number.
    NoStep,
    /// The step moves away from the end of the sweep, as the text says.
    PointsAway(String),
    /// The points are above [`PointLimit::MOST`], or cannot be counted, as the text says.
    TooMany(String),
}

impl SweepFault {
    /// What a refusal of the sweep says.
    pub(crate) fn message(&self) -> &str {
        match self {
            SweepFault::NoStep => "`step` must not be 0",
            SweepFault::PointsAway(message) | SweepFault::TooMany(message) => message,
        }
    }

    /// The label under the step where the request writes one.
    pub(crate) fn label(&self) -> &'static str {
        match self {
            SweepFault::NoStep => "a step of 0",
            SweepFault::PointsAway(_) => "points away from `to`",
            SweepFault::TooMany(_) => "too many points",
        }
    }

    /// The refusal of a request a host wrote itself, which no project file passed by the request rules.
    pub(crate) fn of_a_host(&self) -> Failure {
        Failure::Host { code: "P0010", message: self.message().to_string() }
    }
}

/// The bound on what a run holds one of per point: the points of a sweep and the rows of a print grid. A request above it is
/// refused before anything is reserved.
pub(crate) struct PointLimit;

impl PointLimit {
    /// The most points of a sweep, frequencies of a grid or rows of a print grid.
    pub(crate) const MOST: usize = 10_000_000;

    /// The points `from + k*step` of a `dc` sweep while not past `to`, or why it has none: the one rule of a request read from a
    /// project, of one a host wrote itself and of an axis of `sweeps`. The tolerance on k absorbs the rounding of
    /// `(to - from) / step` (a whole number of steps that lands a hair under).
    pub(crate) fn sweep(from: f64, to: f64, step: f64) -> Result<usize, SweepFault> {
        if step == 0.0 || !step.is_finite() {
            return Err(SweepFault::NoStep);
        }
        if (to - from) * step < 0.0 {
            return Err(SweepFault::PointsAway(format!("`step` {step} points away from `to` ({from} to {to})")));
        }
        let steps = ((to - from) / step + 1e-9).floor();
        if steps < PointLimit::MOST as f64 {
            return Ok(steps as usize + 1);
        }
        Err(SweepFault::TooMany(format!("`step` {step:e} from {from} to {to} gives more than {} points", PointLimit::MOST)))
    }

    /// What a print grid of `step` seconds over `span` seconds says when it has more rows than the limit; `None` within it.
    pub(crate) fn rows(run: &str, step: f64, span: f64) -> Option<String> {
        (span / step >= PointLimit::MOST as f64).then(|| format!("run `{run}`: `print_step` {step} over {span} gives more than {} rows", PointLimit::MOST, step = Seconds(step), span = Seconds(span)))
    }

    /// The points of a grid of `points` with one more axis of `count` values; `None` above the limit.
    pub(crate) fn product(points: usize, count: usize) -> Option<usize> {
        points.checked_mul(count).filter(|all| *all <= PointLimit::MOST)
    }

    /// The frequencies of `grid` from `from` to `to`; `None` above the limit.
    pub(crate) fn frequencies(grid: RequestGrid, from: f64, to: f64) -> Option<usize> {
        Some(grid.steps(from, to)).filter(|count| *count <= PointLimit::MOST)
    }
}
