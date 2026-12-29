//! How a transient's steps were spent, as a host reads it: the protocol's count of what ended
//! each accepted step and the analog side's count of its rejections and jump steps. No run key
//! and no flag names it; a session returns it after its transient (`RunOutcome::statistics`).

use piperine_solver::prelude::SolverStats;
use piperine_solver::protocol::StepStatistics;

/// The counts of one transient run.
#[derive(Debug, Clone)]
pub struct TransientStatistics {
    steps: StepStatistics,
    analog: SolverStats,
}

impl TransientStatistics {
    /// The counts of a transient that ended with the protocol's `steps` and the analog side's
    /// `analog`.
    pub fn new(steps: StepStatistics, analog: SolverStats) -> TransientStatistics {
        TransientStatistics { steps, analog }
    }

    /// The protocol's count: accepted steps by end, instants run, steps retaken toward a crossing.
    pub fn steps(&self) -> &StepStatistics {
        &self.steps
    }

    /// The analog side's count: rejections by cause, jump steps, steps at `max_step`.
    pub fn analog(&self) -> &SolverStats {
        &self.analog
    }
}

/// What a fast run accepted without testing (§17.2), beside its statistics: `RunOutcome::fast`.
#[derive(Debug, Clone, PartialEq)]
pub struct FastReport {
    /// The fast step, seconds.
    pub step: f64,
    /// Steps accepted without the truncation test.
    pub untested_steps: usize,
    /// Accepted steps, tested or not.
    pub steps: usize,
    /// The share of the run's time the untested steps cover, from 0 to 1.
    pub untested_time: f64,
    /// The largest truncation error of the untested steps, as a multiple of the bound (`trtol`).
    pub worst_error: f64,
    /// The `ddt` state of `worst_error`, as `<instance>.<term>`; `None` when no untested step had an error.
    pub worst_state: Option<String>,
    /// The time of the step of `worst_error`, seconds.
    pub worst_time: f64,
    /// Accepted steps taken under a `bound_step` that was raised to the fast step.
    pub raised_bounds: usize,
    /// Accepted steps shorter than the fast step: time points closer to the one before than it.
    pub close_points: usize,
    /// The shortest of those distances, seconds; 0 when there is none.
    pub closest: f64,
}

impl FastReport {
    /// The report of a run fast at `step` with the counts of `analog`, which got to the time `reached`, whose worst state
    /// is `worst_state`.
    pub(crate) fn new(step: f64, analog: &SolverStats, reached: f64, worst_state: Option<String>) -> FastReport {
        let counts = analog.fast;
        FastReport {
            step,
            untested_steps: counts.untested_steps,
            steps: analog.steps_accepted,
            untested_time: if reached > 0.0 { (counts.untested_time / reached).min(1.0) } else { 0.0 },
            worst_error: counts.worst_error,
            worst_state,
            worst_time: counts.worst_time,
            raised_bounds: counts.raised_bounds,
            close_points: counts.close_points,
            closest: counts.closest,
        }
    }
}
