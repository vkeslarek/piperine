//! `TableModel`: the interpolant of a `table_model` (§22.2.15) as generated code reads it: the one `TableInterpolant` of the numeric
//! library, which the constant evaluator reads too, with an `x` outside the table under extrapolation `E` raised as the panic
//! coded `E0705`.

use super::control::Panic;
use super::numbers::interpolant::{TableInterpolant, TableOutside};

/// A table of `(abscissa, value)` samples with strictly increasing abscissae, and its interpolant.
#[derive(Debug)]
pub struct TableModel {
    /// The interpolant.
    interpolant: TableInterpolant,
    /// The call, `file:line:column`, named by the panic.
    origin: &'static str,
}

impl TableModel {
    /// The model of `samples` under `control` (the text the elaborator checked: `D`, `1`, `2` or `3`, then
    /// at most two of `C`, `L`, `E`; none is `L` at both ends, one applies to both), for the call at `origin`.
    pub fn new(samples: &[(f64, f64)], control: &str, origin: &'static str) -> TableModel {
        TableModel { interpolant: TableInterpolant::new(samples, control), origin }
    }

    /// The value of the interpolant at `x`; outside the table the extrapolation of that end decides (`E0705` for `E`).
    pub fn value(&self, x: f64) -> f64 {
        self.interpolant.value(x).unwrap_or_else(|outside| self.raise(outside))
    }

    /// The derivative of the interpolant at `x`: the segment on the right of a sample, on the left at the last one;
    /// outside the table `0` for `C`, the end slope for `L`, `E0705` for `E`.
    pub fn slope(&self, x: f64) -> f64 {
        self.interpolant.slope(x).unwrap_or_else(|outside| self.raise(outside))
    }

    /// The derivative of order `order` (2 or more) of the interpolant at `x`: 0 for the closest sample, for a line and from the
    /// fourth order on, and outside the table 0 for `C` and `L`, `E0705` for `E`.
    pub fn derivative(&self, x: f64, order: u32) -> f64 {
        self.interpolant.derivative(x, order).unwrap_or_else(|outside| self.raise(outside))
    }

    /// An `x` outside the table under extrapolation `E`: the panic coded `E0705` (§22.2.15 rule 6).
    fn raise(&self, outside: TableOutside) -> f64 {
        Panic::raise(format!("{}, in the call at {}", outside.message(), self.origin))
    }
}
