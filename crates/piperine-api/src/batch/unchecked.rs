//! `UncheckedDraws`: the draws of a batch that reached no check, for the one warning of the batch.

use super::{Batch, BatchReport, PointResult};

/// The draws of a Monte Carlo run, or of the candidates of a yield search, that reached no check. They count as passing, so a
/// host says how many there were.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UncheckedDraws {
    /// Whether a point of the batch is one draw; otherwise a point says how many of its own draws reached none.
    point_is_a_draw: bool,
    /// How many draws reached no check.
    draws: usize,
}

impl UncheckedDraws {
    /// The count of `batch`, before its first point.
    pub fn of(batch: &Batch) -> UncheckedDraws {
        UncheckedDraws { point_is_a_draw: matches!(batch, Batch::MonteCarlo(_) | Batch::SweptMonteCarlo { .. }), draws: 0 }
    }

    /// Takes what one point of the batch gave.
    pub fn take(&mut self, point: &PointResult) {
        let verdict = &point.verdict;
        self.draws += match self.point_is_a_draw {
            true => usize::from(verdict.requires().is_empty() && verdict.targets().is_empty() && verdict.fatal().is_none()),
            false => point.draws_with_no_check,
        };
    }

    /// Counts again from what `report` tells: the draws of a swept point nothing of which was judged are no draws that
    /// passed, and are not counted.
    pub fn told(&mut self, report: &BatchReport) {
        match report {
            BatchReport::SweptMonteCarlo(points) => {
                let judged = points.iter().filter_map(|swept| swept.report.as_ref().ok()).filter(|report| report.yield_share.is_some());
                self.draws = judged.map(|report| report.draws_with_no_check).sum();
            }
            report if report.nothing_judged().is_some() => self.draws = 0,
            _ => {}
        }
    }

    /// The warning of the batch; `None` when every draw reached a check.
    pub fn warning(&self) -> Option<String> {
        let draws = match self.draws {
            0 => return None,
            1 => "1 draw, which counts".to_string(),
            count => format!("{count} draws, which count"),
        };
        Some(format!("no check was reached in {draws} as passing; likely causes: the run stops before its checks, or this analysis does not run them"))
    }
}
