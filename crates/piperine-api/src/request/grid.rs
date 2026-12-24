//! The frequency grid of an `ac` or a `noise` run.

/// The frequency grid of an `ac` run.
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
}
