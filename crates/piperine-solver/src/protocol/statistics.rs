//! How a transient's accepted steps were spent: the protocol's own count of what ended each step
//! (`StepEnd`), the instants it ran, the steps it retook toward a crossing and the zero-width
//! solves it made (`ZeroWidthCause`). The analog side
//! keeps its own counts (`SolverStats`); this module counts what only the protocol knows.

use std::collections::HashMap;

use piperine_analog_solver::error::{AnalogError, Seconds, SolverDomain};

use super::sides::SideLandingCause;

/// How one accepted step ended: exactly one per step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StepEnd {
    /// The step ended on a landing, for this cause.
    Landing(SideLandingCause),
    /// The step was retaken to a located crossing and ended there.
    Crossing,
    /// The analog side's step was bounded by its `max_step`.
    MaxStep,
    /// The analog side's step was bounded by a `bound_step` cap.
    Cap,
    /// The step ended on the stop time, or on the instant that finishes the analysis.
    Stop,
    /// The step ended where the step controller proposed.
    Proposal,
}

impl StepEnd {
    /// Every end a step can have.
    pub const ALL: [StepEnd; 13] = [
        StepEnd::Landing(SideLandingCause::AnalogReadChanged),
        StepEnd::Landing(SideLandingCause::ContinuousRead),
        StepEnd::Landing(SideLandingCause::DeclaredReach),
        StepEnd::Landing(SideLandingCause::Irreversible),
        StepEnd::Landing(SideLandingCause::HostWaiter),
        StepEnd::Landing(SideLandingCause::HostStop),
        StepEnd::Landing(SideLandingCause::HostCancel),
        StepEnd::Landing(SideLandingCause::Observed),
        StepEnd::Crossing,
        StepEnd::MaxStep,
        StepEnd::Cap,
        StepEnd::Stop,
        StepEnd::Proposal,
    ];

    /// Why a step ended there, as a report of the run says it.
    pub fn reason(self) -> &'static str {
        match self {
            StepEnd::Landing(SideLandingCause::AnalogReadChanged) => "a value that `analog` reads changed",
            StepEnd::Landing(SideLandingCause::ContinuousRead) => "a reaction read a potential or a flow",
            StepEnd::Landing(SideLandingCause::DeclaredReach) => "a reaction ran that can change what `analog` or a probing reaction reads",
            StepEnd::Landing(SideLandingCause::Irreversible) => "a reaction ran that cannot be taken back",
            StepEnd::Landing(SideLandingCause::HostWaiter) => "something the host watches happened",
            StepEnd::Landing(SideLandingCause::HostStop) => "the host asked for that time",
            StepEnd::Landing(SideLandingCause::HostCancel) => "the host cancelled the run",
            StepEnd::Landing(SideLandingCause::Observed) => "a value that an operating-point variable reads changed",
            StepEnd::Crossing => "a crossing was located",
            StepEnd::MaxStep => "the step reached the largest one allowed",
            StepEnd::Cap => "a `bound_step` bounded the step",
            StepEnd::Stop => "the run ended",
            StepEnd::Proposal => "the truncation error allowed no longer step",
        }
    }
}

/// Why the protocol ran a discrete instant at an accepted step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InstantCause {
    /// A crossing fired at the step.
    Crossing,
    /// No crossing fired, and the discrete side held something at the step's time: a commit
    /// scheduled there, a suspended instant, a dirty function or a reaction on `settle`.
    Scheduled,
}

/// Why the protocol made a zero-width solve at a time point (docs/spec §15.2 rule 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ZeroWidthCause {
    /// A value `analog` reads passed through within the instant.
    PassedValue,
    /// After a zero-width solve, a crossing it made ran reactions that changed what `analog` reads.
    CrossingChange,
}

/// The protocol's count of a transient's steps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StepStatistics {
    ends: HashMap<StepEnd, u64>,
    instants: HashMap<InstantCause, u64>,
    retaken: u64,
    zero_width: HashMap<ZeroWidthCause, u64>,
}

impl StepStatistics {
    /// Counts one accepted step under `end`.
    pub fn record_end(&mut self, end: StepEnd) {
        *self.ends.entry(end).or_insert(0) += 1;
    }

    /// Counts one discrete instant run by the protocol at an accepted step, for `cause`.
    pub fn record_instant(&mut self, cause: InstantCause) {
        *self.instants.entry(cause).or_insert(0) += 1;
    }

    /// The steps of `self` that `earlier`, a copy taken before them, does not hold.
    pub(super) fn since(&self, earlier: &StepStatistics) -> StepStatistics {
        let mut since = self.clone();
        for (end, count) in &earlier.ends {
            if let Some(total) = since.ends.get_mut(end) {
                *total -= count;
            }
        }
        since.retaken -= earlier.retaken;
        since
    }

    /// Counts one step retaken toward a located crossing.
    pub fn record_retake(&mut self) {
        self.retaken += 1;
    }

    /// Counts one zero-width solve made for `cause`.
    pub fn record_zero_width(&mut self, cause: ZeroWidthCause) {
        *self.zero_width.entry(cause).or_insert(0) += 1;
    }

    /// The zero-width solves made for `cause`.
    /// Kept for a host that reports the zero-width instants of one cause (`tests/protocol_transient.rs`).
    pub fn zero_width_for(&self, cause: ZeroWidthCause) -> u64 {
        self.zero_width.get(&cause).copied().unwrap_or(0)
    }

    /// The zero-width solves made, whatever their cause.
    /// Kept for a host that reports the zero-width solves of a run.
    pub fn zero_width_solves(&self) -> u64 {
        self.zero_width.values().sum()
    }

    /// The accepted steps: each is counted under exactly one end.
    pub fn accepted(&self) -> u64 {
        self.ends.values().sum()
    }

    /// The accepted steps that ended as `end`.
    pub fn ended(&self, end: StepEnd) -> u64 {
        self.ends.get(&end).copied().unwrap_or(0)
    }

    /// The accepted steps that ended on a landing for `cause`.
    pub fn landings(&self, cause: SideLandingCause) -> u64 {
        self.ended(StepEnd::Landing(cause))
    }

    /// The instants the protocol ran at accepted steps.
    /// Kept for a host that reports the instants a run took (`piperine-api` `tests/buck_long.rs`).
    pub fn instants_run(&self) -> u64 {
        self.instants.values().sum()
    }

    /// The instants the protocol ran at accepted steps for `cause`.
    /// Kept for a host that reports the instants one cause ran (`piperine-api` `tests/buck_accuracy.rs`).
    pub fn instants_for(&self, cause: InstantCause) -> u64 {
        self.instants.get(&cause).copied().unwrap_or(0)
    }

    /// The steps retaken toward a located crossing.
    pub fn retaken(&self) -> u64 {
        self.retaken
    }

    /// The share of accepted steps that ended on a landing only because a reaction reads a
    /// continuous pin, 0.0 when no step was accepted.
    /// Kept for a host that reports the share of instants spent sampling (`piperine-api` `tests/buck_long.rs`).
    pub fn sampling_share(&self) -> f64 {
        match self.accepted() {
            0 => 0.0,
            accepted => self.landings(SideLandingCause::ContinuousRead) as f64 / accepted as f64,
        }
    }
}

/// The numbers of a transient that has made every step attempt it is allowed (`max_steps`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepBudget {
    /// The attempts it was allowed.
    pub attempts: usize,
    /// The last accepted time, seconds.
    pub time: f64,
    /// The time the budget is counted from, seconds: the start of the run, or of the stretch.
    pub start: f64,
    /// The stop time, seconds.
    pub stop: f64,
    /// Whether the run was continued, so these numbers are of the stretch from `start` to `stop` alone.
    pub continued: bool,
    /// The step the controller holds, seconds.
    pub time_step: f64,
    /// The smallest step taken, seconds.
    pub smallest_time_step: f64,
    /// The attempts accepted.
    pub accepted: usize,
    /// The attempts rejected, by the truncation error or by Newton.
    pub rejected: usize,
    /// The steps retaken at the smallest step allowed.
    pub floor_hits: usize,
    /// The steps accepted at the smallest step allowed although their truncation error is too large.
    pub floor_accepts: usize,
}

impl StepBudget {
    /// The failure of the run: where it stopped, its numbers, and from them and from `statistics` what spent the attempts, the
    /// largest part first. Only a run that reached the smallest step is said to have collapsed onto it.
    pub fn refusal(&self, statistics: &StepStatistics) -> AnalogError {
        let progress = (self.time - self.start) / (self.stop - self.start).max(f64::MIN_POSITIVE);
        let span = if self.continued { format!("this stretch, from t = {} to {}", Seconds(self.start), Seconds(self.stop)) } else { "the run".to_string() };
        let mut message = format!(
            "exceeded the {} step budget at t = {} of {} ({:.2}% of {span}) with dt = {} \
             (accepted {}, rejected {}, step floor hits {}, accepted at the floor {}, smallest dt seen {}). ",
            self.attempts,
            Seconds(self.time),
            Seconds(self.stop),
            progress * 100.0,
            Seconds(self.time_step),
            self.accepted,
            self.rejected,
            self.floor_hits,
            self.floor_accepts,
            Seconds(self.smallest_time_step),
        );
        message.push_str(&self.cost_sentence(statistics));
        if self.floor_hits + self.floor_accepts > 0 {
            message.push_str(
                "The timestep has collapsed onto the smallest one allowed: the circuit is stiff at a switching edge or has a \
                 discontinuity the solver cannot land on. Soften it (a source that jumps, a hard step across a capacitor, a switch \
                 with no transition time), or raise `max_steps` to let it run longer.",
            );
        } else {
            message.push_str("Raise `max_steps` to let it run longer.");
        }
        AnalogError::simple(SolverDomain::Transient, message)
    }

    /// The sentence that says what spent the attempts, the largest part first; empty when none was made.
    fn cost_sentence(&self, statistics: &StepStatistics) -> String {
        let ends = StepEnd::ALL.iter().map(|end| (statistics.ended(*end), end.reason()));
        let rejected = (self.rejected as u64, "the attempt was rejected and made again");
        let retaken = (statistics.retaken(), "the attempt went past a crossing and was made again to it");
        let mut parts: Vec<(u64, &str)> = ends.chain([rejected, retaken]).filter(|(count, _)| *count > 0).collect();
        // a stable sort: equal parts stay in the order of `StepEnd::ALL`
        parts.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
        if parts.is_empty() {
            return String::new();
        }
        let parts: Vec<String> = parts.iter().map(|(count, reason)| format!("{count} because {reason}")).collect();
        format!("What spent the attempts: {}. ", parts.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Statistics filled with values the tests read.
    struct FilledStatistics;

    impl FilledStatistics {
        fn filled() -> StepStatistics {
            let mut statistics = StepStatistics::default();
            for (index, end) in StepEnd::ALL.iter().enumerate() {
                for _ in 0..=index {
                    statistics.record_end(*end);
                }
            }
            statistics
        }
    }

    /// A run of 12 attempts that ended by its budget, with `floor_hits` steps at the smallest one.
    struct ExhaustedBudget;

    impl ExhaustedBudget {
        fn with_floor_hits(floor_hits: usize) -> StepBudget {
            StepBudget { attempts: 12, time: 8e-9, start: 0.0, stop: 1e-7, continued: false, time_step: 1e-9, smallest_time_step: 1e-10, accepted: 9, rejected: 3, floor_hits, floor_accepts: 0 }
        }

        /// Seven steps of the largest size and two landings.
        fn statistics() -> StepStatistics {
            let mut statistics = StepStatistics::default();
            (0..7).for_each(|_| statistics.record_end(StepEnd::MaxStep));
            (0..2).for_each(|_| statistics.record_end(StepEnd::Landing(SideLandingCause::HostWaiter)));
            statistics
        }
    }

    #[test]
    fn an_exhausted_budget_says_what_used_it_the_largest_part_first() {
        let text = ExhaustedBudget::with_floor_hits(0).refusal(&ExhaustedBudget::statistics()).to_string();
        assert!(text.contains("exceeded the 12 step budget at t = 8 ns of 100 ns (8.00% of the run)"), "{text}");
        let spent = "What spent the attempts: 7 because the step reached the largest one allowed, \
                     3 because the attempt was rejected and made again, 2 because something the host watches happened. ";
        assert!(text.contains(spent), "{text}");
    }

    #[test]
    fn only_a_run_at_the_smallest_step_is_said_to_have_failed_by_collapse() {
        let refusal = |floor_hits| ExhaustedBudget::with_floor_hits(floor_hits).refusal(&ExhaustedBudget::statistics()).to_string();
        assert!(!refusal(0).contains("collapsed"), "{}", refusal(0));
        assert!(refusal(2).contains("collapsed onto the smallest one allowed"), "{}", refusal(2));
    }

    #[test]
    fn the_ends_sum_to_the_accepted_steps() {
        let statistics = FilledStatistics::filled();
        let summed: u64 = StepEnd::ALL.iter().map(|end| statistics.ended(*end)).sum();
        assert_eq!(statistics.accepted(), summed);
        assert_eq!(statistics.accepted(), 91, "1 + 2 + ... + 13");
        assert_eq!(statistics.ended(StepEnd::Cap), 11);
    }

    #[test]
    fn landings_read_the_landing_ends() {
        let statistics = FilledStatistics::filled();
        assert_eq!(statistics.landings(SideLandingCause::AnalogReadChanged), 1);
        assert_eq!(statistics.landings(SideLandingCause::HostWaiter), 5);
        assert_eq!(statistics.landings(SideLandingCause::HostStop), 6);
        assert_eq!(statistics.landings(SideLandingCause::HostCancel), 7);
        assert_eq!(statistics.landings(SideLandingCause::Observed), 8);
    }

    #[test]
    fn the_sampling_share_is_continuous_read_landings_over_accepted_steps() {
        assert_eq!(FilledStatistics::filled().sampling_share(), 2.0 / 91.0);
        assert_eq!(StepStatistics::default().sampling_share(), 0.0);
    }

    #[test]
    fn instants_and_retakes_are_counted_apart_from_ends() {
        let mut statistics = StepStatistics::default();
        statistics.record_instant(InstantCause::Scheduled);
        statistics.record_instant(InstantCause::Crossing);
        statistics.record_retake();
        statistics.record_zero_width(ZeroWidthCause::PassedValue);
        statistics.record_zero_width(ZeroWidthCause::PassedValue);
        statistics.record_zero_width(ZeroWidthCause::CrossingChange);
        assert_eq!((statistics.instants_run(), statistics.retaken(), statistics.accepted()), (2, 1, 0));
        assert_eq!(
            (statistics.zero_width_for(ZeroWidthCause::PassedValue), statistics.zero_width_for(ZeroWidthCause::CrossingChange)),
            (2, 1)
        );
        assert_eq!(statistics.zero_width_solves(), 3);
        assert_eq!((statistics.instants_for(InstantCause::Scheduled), statistics.instants_for(InstantCause::Crossing)), (1, 1));
    }
}
