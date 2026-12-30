//! How a transient's steps were spent, as a host reads it: the protocol's count of what ended
//! each accepted step and the analog side's count of its rejections and jump steps. No run key
//! and no flag names it; a session returns it after its transient (`RunOutcome::statistics`).

use piperine_solver::prelude::{Seconds, SolverStats};
use piperine_solver::protocol::StepStatistics;

use crate::outcome::RunOutcome;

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
    /// Accepted steps taken under a `bound_step`, and the cap of a moving delay (§14.6.6), raised to the fast step.
    pub raised_bounds: usize,
    /// Accepted steps shorter than the fast step: time points closer to the one before than it.
    pub close_points: usize,
    /// The shortest of those distances, seconds; 0 when there is none.
    pub closest: f64,
    /// Pulses shorter than the fast step: how often a node left a value and came back within one fast step, by more than
    /// a twentieth of the range it has covered. 0 does not say that the run is right: an oscillation of four or five
    /// steps a period loses its size and leaves none.
    pub pulses: usize,
    /// The time of the first of them, seconds, and the path of its node.
    pub first_pulse: Option<(f64, String)>,
}

/// The points of a fast batch whose runs show pulses shorter than their fast step, for the one warning of the batch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FastPoints {
    /// How many points show such pulses.
    points: usize,
    /// The number of the first of them, and the warning of its run.
    first: Option<(u32, String)>,
}

impl FastPoints {
    /// Takes the outcome of the point `index`.
    pub fn take(&mut self, index: u32, outcome: &RunOutcome) {
        let Some(warning) = outcome.fast.as_ref().and_then(FastReport::warning) else { return };
        self.points += 1;
        self.first.get_or_insert((index, warning));
    }

    /// The warning of the batch: how many points show such pulses, and what the first of them says; `None` when no point does.
    pub fn warning(&self) -> Option<String> {
        let (index, warning) = self.first.as_ref()?;
        let (points, show) = if self.points == 1 { ("point", "shows") } else { ("points", "show") };
        Some(format!("{} {points} {show} pulses shorter than the fast step; point {index}: {warning}", self.points))
    }
}

impl FastReport {
    /// What whatever shows a result of a run fast at `step` says of it: `fast (step 2 us)`.
    pub fn label(step: f64) -> String {
        format!("fast (step {})", Seconds(step))
    }

    /// The warning of a run whose points show pulses shorter than its fast step; `None` when they show none, which does
    /// not say that the run is right.
    pub fn warning(&self) -> Option<String> {
        let (time, node) = self.first_pulse.as_ref()?;
        let pulses = if self.pulses == 1 { "pulse" } else { "pulses" };
        Some(format!("{} {pulses} shorter than the fast step, first at {} on {node}", self.pulses, Seconds(*time)))
    }

    /// The lines that close what the command line says of a fast run: what was accepted untested, and the warning of the
    /// pulses when there is one.
    pub fn closing_lines(&self) -> String {
        let share = self.untested_time * 100.0;
        let closest = if self.close_points > 0 { format!(", the closest {}", Seconds(self.closest)) } else { String::new() };
        let warning = self.warning().map(|warning| format!("\nwarning: {warning}")).unwrap_or_default();
        format!(
            "fast: {} of {} steps untested ({share:.1} % of the time);\n      {} step bounds raised; {} time points closer than the step{closest}{warning}",
            self.untested_steps, self.steps, self.raised_bounds, self.close_points
        )
    }

    /// The report of a run fast at `step` with the counts of `analog`, which got to the time `reached`, whose first pulse
    /// is `first_pulse`.
    pub(crate) fn new(step: f64, analog: &SolverStats, reached: f64, first_pulse: Option<(f64, String)>) -> FastReport {
        let counts = analog.fast;
        FastReport {
            step,
            untested_steps: counts.untested_steps,
            steps: analog.steps_accepted,
            untested_time: if reached > 0.0 { (counts.untested_time / reached).min(1.0) } else { 0.0 },
            raised_bounds: counts.raised_bounds,
            close_points: counts.close_points,
            closest: counts.closest,
            pulses: counts.pulses,
            first_pulse,
        }
    }
}
