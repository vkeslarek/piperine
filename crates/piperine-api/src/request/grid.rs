//! The frequency grid of an `ac`, a `noise` or an `sp` run.

use piperine_solver::prelude::AcSweepAnalysisOptions;

/// How the frequencies of a sweep are spaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestGrid {
    /// Logarithmic, `n` points per decade (ngspice `dec`).
    PerDecade(u32),
    /// Linear, `n` points in all.
    Points(u32),
}

impl RequestGrid {
    /// The number of frequencies from `from` to `to`: `round(n * log10(to / from)) + 1` per
    /// decade, `n` in all (AC 6).
    pub fn steps(&self, from: f64, to: f64) -> usize {
        match self {
            RequestGrid::PerDecade(n) => ((f64::from(*n) * (to / from).log10()).round() as usize).saturating_add(1),
            RequestGrid::Points(n) => *n as usize,
        }
    }

    /// The solver's sweep from `from` to `to` hertz on this grid.
    pub fn sweep(&self, from: f64, to: f64) -> AcSweepAnalysisOptions {
        AcSweepAnalysisOptions { start_frequency: from, stop_frequency: to, steps: self.steps(from, to), logarithmic: matches!(self, RequestGrid::PerDecade(_)) }
    }
}
