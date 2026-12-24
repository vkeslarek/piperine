//! The most points or rows one request may ask for, and the count each form of a request gives.

use super::RequestGrid;

/// The bound on what a run holds one of per point: the points of a sweep and the rows of a print grid. A request above it is
/// refused before anything is reserved.
pub(crate) struct PointLimit;

impl PointLimit {
    /// The most points of a sweep, frequencies of a grid or rows of a print grid.
    pub(crate) const MOST: usize = 10_000_000;

    /// The points `from + k*step` of a `dc` sweep while not past `to`; `None` above the limit, or when they cannot be counted.
    /// The tolerance on k absorbs the rounding of `(to - from) / step` (a whole number of steps that lands a hair under).
    pub(crate) fn sweep(from: f64, to: f64, step: f64) -> Option<usize> {
        let steps = ((to - from) / step + 1e-9).floor();
        (steps < PointLimit::MOST as f64).then(|| steps as usize + 1)
    }

    /// The frequencies of `grid` from `from` to `to`; `None` above the limit.
    pub(crate) fn frequencies(grid: RequestGrid, from: f64, to: f64) -> Option<usize> {
        Some(grid.steps(from, to)).filter(|count| *count <= PointLimit::MOST)
    }
}
