//! The search of an optimization along the gradients of its margins: sequential linear programs in a trust region, over the
//! coordinates, the box and the ranks of the simplex search.

use super::Combine;
use super::bounds::WhereBox;
use super::search::{CandidateRank, SearchEnd};
use crate::failure::Failure;
use crate::gradients::NoGradient;

/// What one candidate gave: its rank, and each margin with its slope along every coordinate.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Slopes {
    /// How good the candidate is.
    pub(crate) rank: CandidateRank,
    /// Each objective: its margin, and the slope along each coordinate. Empty for a candidate that did not run.
    pub(crate) objectives: Vec<(f64, Vec<f64>)>,
    /// Each constraint, in the same form.
    pub(crate) constraints: Vec<(f64, Vec<f64>)>,
}

/// Judges one candidate: its slopes, or why one of them does not exist.
pub(crate) type SlopeJudge<'j> = dyn FnMut(&[f64]) -> Result<Result<Slopes, NoGradient>, Failure> + 'j;

/// The gradient search over normalized coordinates.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GradientSearch {
    /// How the margins of the objectives make one score.
    pub(crate) combine: Combine,
    /// The bounds of each coordinate: 0 and 1 for one with both.
    pub(crate) limits: Vec<WhereBox>,
    /// The bound on the candidates.
    pub(crate) max_iterations: u32,
}

impl GradientSearch {
    /// Searches from `start`; `judge` gives each candidate's slopes, its coordinates already held inside their bounds. Refused
    /// until the search is written.
    pub(crate) fn run(&self, _start: &[f64], _judge: &mut SlopeJudge<'_>) -> Result<SearchEnd, Failure> {
        Err(GradientSearch::not_written())
    }

    /// The `P0010` of `method = "gradient"` while no search is written.
    pub(crate) fn not_written() -> Failure {
        let message = "`method = \"gradient\"` waits for the feature `gradients`; the method of today is `nelder-mead`".to_string();
        Failure::Host { code: "P0010", message }
    }
}
