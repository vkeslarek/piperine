//! The linear program each step of the gradient search solves: a small dense one, every variable between two bounds.

/// The largest `objective` over the points of a box that meet every row.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct LinearProgram {
    /// The coefficient of each variable in what is made largest.
    pub(crate) objective: Vec<f64>,
    /// Each constraint: its coefficients, and the bound their sum may not pass.
    pub(crate) rows: Vec<(Vec<f64>, f64)>,
    /// The lowest value of each variable.
    pub(crate) low: Vec<f64>,
    /// The highest value of each variable.
    pub(crate) high: Vec<f64>,
}
