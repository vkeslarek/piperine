//! Batches: a sweep over several axes, a Monte Carlo run and an optimization, each many sessions of one [`CompiledDesign`]
//! opened, written and run apart. This module holds the types a batch is asked with and answers with; each `impl` with
//! behaviour is in its own file:
//!
//! - `point`, `design_cache`, `runner`: one point run, one design for each structure, the threads and the order of delivery.
//! - `axis`, `sweep`: the values of an axis, the grid and its one table.
//! - `generator`, `vary`, `monte_carlo`: the reproducible draw of a param, what a `vary` entry names, the draws of a run.
//! - `bounds`, `directions`, `search`, `optimize`: the box a `where` gives, the directions a search polls, the search for the best
//!   candidate and its report.
//! - `request`: the batch a request asks.
//!
//! Data path: `RunSpec` → `Batch` → `BatchReport`, each point a `Session` of its own; a point's failure is its own
//! `Failure`, handed to the `BatchSink`, and the batch goes on.
//!
//! [`CompiledDesign`]: crate::compiled_design::CompiledDesign

use crate::cancel::CancelToken;
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::outcome::RunOutcome;
use crate::record::Record;
use crate::table::Table;
use crate::verdict::{TargetMargin, Verdict};

mod axis;
mod bounds;
pub(crate) mod declared_checks;
mod declared_targets;
mod unchecked;
pub use unchecked::UncheckedDraws;
mod design_cache;
mod directions;
mod generator;
mod gradient_search;
mod linear_program;
mod monte_carlo;
mod optimize;
mod point;
mod request;
mod runner;
mod search;
mod sweep;
mod vary;

pub use sweep::SweepReport;

/// A sweep over the product of its axes, the last moving fastest.
#[derive(Debug, Clone, PartialEq)]
pub struct Sweep {
    /// The axes, outermost first.
    pub axes: Vec<SweepAxis>,
}

/// One axis of a sweep: a param, by its path, and the values it takes in order.
#[derive(Debug, Clone, PartialEq)]
pub enum SweepAxis {
    /// `from + k * step` while not past `to`, as a `dc` run steps.
    Linear {
        /// Path of the param.
        param: String,
        /// The first value.
        from: f64,
        /// The limit, itself a value when a whole number of steps reaches it.
        to: f64,
        /// The increment, which points from `from` toward `to`.
        step: f64,
    },
    /// The values given, of any kind the param's type reads.
    Values {
        /// Path of the param.
        param: String,
        /// The values, in order.
        values: Vec<HostValue>,
    },
    /// `points` values from `from` to `to`, each the same ratio over the one before.
    Log {
        /// Path of the param.
        param: String,
        /// The first value.
        from: f64,
        /// The last value.
        to: f64,
        /// How many values, both ends counted.
        points: u32,
    },
}

/// A Monte Carlo run: `draws` points, each with every varied param drawn anew.
#[derive(Debug, Clone, PartialEq)]
pub struct MonteCarlo {
    /// How many draws.
    pub draws: u32,
    /// What the draws are made from: the same seed gives the same draws, whatever the number of threads.
    pub seed: u64,
    /// The params drawn.
    pub vary: Vec<Vary>,
    /// The targets whose last margin must be at least 0 for a draw to pass, beside every `require`.
    pub constraints: Vec<String>,
}

impl MonteCarlo {
    /// The seed of a run whose request gives none.
    pub const DEFAULT_SEED: u64 = 0;
}

/// A param a Monte Carlo run draws, and from what.
#[derive(Debug, Clone, PartialEq)]
pub struct Vary {
    /// `<Module>::<param>`, that param of every instance of the module, or the path of one param.
    pub param: String,
    /// The distribution of its values.
    pub distribution: Distribution,
    /// Whether the instances of `<Module>::<param>` are drawn apart or together.
    pub per: DrawScope,
}

/// The distribution of a drawn param. Its mean, where it has one, is the param's value in the design.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Distribution {
    /// A normal distribution around the param's value.
    Normal {
        /// The standard deviation.
        spread: Spread,
    },
    /// Uniform between two values.
    Uniform {
        /// The lowest value.
        lo: f64,
        /// The highest value.
        hi: f64,
    },
    /// Uniform around the param's value.
    UniformAround {
        /// The distance from the param's value to each end.
        spread: Spread,
    },
}

/// How far a drawn param goes from its value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spread {
    /// In the unit of the param.
    Absolute(f64),
    /// As a share of the magnitude of the param's value.
    Relative(f64),
}

/// What one draw is shared by, for a `<Module>::<param>` entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawScope {
    /// Each instance has a draw of its own (mismatch).
    Instance,
    /// Every instance has the same deviate, each around its own value (process).
    Global,
}

/// An optimization: the values of `vary` that make the objectives largest while no constraint is missed.
#[derive(Debug, Clone, PartialEq)]
pub struct Optimize {
    /// The params searched, by path; the start is each one's value, and its `where` bounds it.
    pub vary: Vec<String>,
    /// The targets whose margins are made large.
    pub objectives: Vec<String>,
    /// The targets whose margins must be at least 0.
    pub constraints: Vec<String>,
    /// How several objectives make one score.
    pub combine: Combine,
    /// How the search goes.
    pub method: Method,
    /// What a candidate is scored by.
    pub objective: Objective,
    /// The bound on the iterations of the whole search.
    pub max_iterations: u32,
}

impl Optimize {
    /// The iterations a search has for each varied param when nothing says how many.
    const ITERATIONS_FOR_EACH_PARAM: u32 = 200;

    /// The bound on the iterations of a search of `params` params whose request gives no `max_iterations`, or 0.
    pub fn default_iterations(params: usize) -> u32 {
        Optimize::ITERATIONS_FOR_EACH_PARAM.saturating_mul(u32::try_from(params).unwrap_or(u32::MAX))
    }
}

/// How the margins of several objectives make one score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Combine {
    /// The smallest margin.
    #[default]
    WorstMargin,
    /// The sum of the margins.
    Sum,
}

/// How an optimization searches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Method {
    /// The simplex search of Nelder and Mead, which reads no derivative.
    #[default]
    NelderMead,
    /// A search along the gradients of the margins, one run with gradients for each candidate. An analysis that has none, and a
    /// yield, are refused with `P0010`.
    Gradient,
}

/// What an optimization scores a candidate by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Objective {
    /// The margins of its `objectives`, from one run.
    #[default]
    Targets,
    /// The yield of a Monte Carlo run at the candidate.
    Yield,
}

/// How a batch runs, whatever it is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BatchOptions {
    /// How many points run at once, at least 1. `None` is one for each core, and **one alone for a design that places an
    /// `extern "cosim"` device** (`CompiledDesign::shares_state_between_sessions`): a firmware's mutable `static`s are shared
    /// by every session of the process, so two points at once would run into each other. A number given is used as it is, for
    /// such a design too, up to [`BatchOptions::MOST_AT_ONCE`]: the host that names it answers for the firmware having no such
    /// state.
    pub jobs: Option<usize>,
    /// The token that stops the batch: no further point starts, and the call returns `Failure::Cancelled` once every point
    /// that finished has reached the sink.
    pub cancel: Option<CancelToken>,
}

/// What one point of a batch gives: its rows and what its run gives beside them.
#[derive(Debug, Clone)]
pub struct PointResult {
    /// The table of the point's run.
    pub table: Table,
    /// What the run gave beside its table, as `Session::outcome` gives it for a run alone.
    pub outcome: RunOutcome,
    /// The checks and the targets of the run, judged as `piperine test` judges a run alone: on all its records, those of the
    /// streams the request does not keep included.
    pub verdict: Verdict,
    /// The records of the streams the request keeps, in the order the run gave them. They live as long as the table does: a
    /// batch drops them once its sink returns, and no report holds them.
    pub records: Vec<Record>,
    /// The yield of a candidate of a yield optimization, whose table is that of its draws; `None` for a point that is one run.
    pub yield_share: Option<f64>,
    /// How many draws of that yield reached no check; 0 for a point that is one run.
    pub draws_with_no_check: usize,
}

impl PointResult {
    /// Whether the candidate of an optimization this point is can be its answer: the draws of a yield candidate have a share
    /// above 0, and any other point passes by the rule a draw passes by, under `constraints`.
    pub fn is_feasible(&self, constraints: &[String]) -> bool {
        match self.yield_share {
            Some(share) => share > 0.0,
            None => DrawResult::of(&self.verdict).passed(constraints),
        }
    }
}

/// What a cancelled batch had made when it ended, as its sink is told (`BatchSink::interrupted`).
#[derive(Debug)]
pub struct CancelledBatch {
    /// The report of the points that finished.
    pub report: BatchReport,
    /// The points the cancel found in the middle of their run: no report holds them.
    pub cut: Vec<CutPoint>,
}

/// A point that was running when its batch was cancelled.
#[derive(Debug, Clone, PartialEq)]
pub struct CutPoint {
    /// Its number, as the sink would have been given it.
    pub index: u32,
    /// The value of each param it sets, by full path.
    pub values: Vec<(String, HostValue)>,
}

/// What a host lends a batch to observe it: each point as it is done, in the order of the points.
pub trait BatchSink {
    /// The point `index`, with the value of each param it sets by full path, and its result or why it has none.
    fn point(&mut self, index: u32, values: &[(String, HostValue)], result: &Result<PointResult, Failure>) {
        let _ = (index, values, result);
    }

    /// A sweep or a Monte Carlo run was cancelled: what it had made, told once, just before the call returns
    /// `Failure::Cancelled`. An optimization tells nothing: its candidates are what it made.
    fn interrupted(&mut self, cancelled: CancelledBatch) {
        let _ = cancelled;
    }
}

/// A batch sink that observes nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Unwatched;

impl BatchSink for Unwatched {}

/// What a Monte Carlo run gives.
#[derive(Debug)]
pub struct MonteCarloReport {
    /// Every draw, in order.
    pub draws: Vec<DrawOutcome>,
    /// The draws that passed over all of them, from 0 to 1; `None` when nothing was judged: no draw of this report was run on
    /// a design that holds something that can fail it, and `constraints` names nothing ([`MonteCarloReport::nothing_judged`]).
    pub yield_share: Option<f64>,
    /// The params every draw leaves at 0, their `rel` given around 0, by full path.
    pub not_varied: Vec<String>,
    /// How many draws ran and reached no check ([`DrawOutcome::reached_no_check`]). They count as passing in a yield.
    pub draws_with_no_check: usize,
}

/// One draw of a Monte Carlo run.
#[derive(Debug)]
pub struct DrawOutcome {
    /// Its number, from 0.
    pub index: u32,
    /// The value drawn for each param, by full path.
    pub values: Vec<(String, f64)>,
    /// What its run judged, or why it did not run.
    pub result: Result<DrawResult, Failure>,
}

/// What the run of one draw judged.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawResult {
    /// The last margin of each target of each instance.
    pub targets: Vec<TargetMargin>,
    /// The verdict of each `require`, by name.
    pub requires: Vec<(String, CheckVerdict)>,
    /// Whether the model called `fatal`.
    pub fatal: bool,
}

/// Whether every record of a `require` passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckVerdict {
    /// Every one did.
    Pass,
    /// At least one did not.
    Fail,
}

/// What an optimization gives.
#[derive(Debug, Clone, PartialEq)]
pub struct OptimizeReport {
    /// The best candidate: the value of each varied param, by full path.
    pub best: Vec<(String, f64)>,
    /// The margin of each objective and constraint there.
    pub margins: Vec<(String, f64)>,
    /// The varied params whose best value lies on a bound of their `where`, by full path: there the bound decides the answer, not
    /// the objectives.
    pub at_bounds: Vec<String>,
    /// How many candidates were simulated: those that ran and those whose run failed.
    pub candidates: u32,
    /// How many of `candidates` failed in their run.
    pub failed: u32,
    /// How many more were not simulated: a `where` refused a value of each.
    pub not_simulated: u32,
    /// The iterations the search took, of `Optimize::max_iterations`: one for each step of a simplex and for each candidate of a
    /// poll, so not the number of candidates.
    pub iterations: u32,
    /// Why the search ended.
    pub stopped: OptimizeStop,
    /// In a yield search, how many draws of the best candidate reached no check, which count as passing; else 0.
    pub draws_with_no_check: usize,
    /// In a yield search, the params some candidate left at 0 in every draw, their `rel` given around 0, by full path.
    pub not_varied: Vec<String>,
}

/// Why an optimization ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptimizeStop {
    /// The search ended at an optimum, which may be a local one. By the simplex, the candidates came together, and neither a poll
    /// around the best nor a new start from it found anything better; along the gradients, no step longer than the smallest
    /// region gave anything better.
    Converged,
    /// The candidates came together on a plateau: every feasible candidate the search tried, two or more, has the combined
    /// objective of the best one, as a margin is written (`RenderNumber`). The search saw nothing that moves the objective, so
    /// its end says nothing of an optimum. A gradient search is also `Flat` when the score has no slope at the start and it
    /// judged no other candidate: a least looks the same there as a most.
    Flat,
    /// `Optimize::max_iterations` was reached.
    MaxIterations,
    /// The batch was cancelled. Only the report of a `CancelledBatch` says so: its `best` is the best of the candidates
    /// judged until then that meets every constraint, empty when none does, and its `iterations` are not counted.
    Interrupted,
}

/// The batch a request asks.
#[derive(Debug, Clone, PartialEq)]
pub enum Batch {
    /// A sweep.
    Sweep(Sweep),
    /// A Monte Carlo run.
    MonteCarlo(MonteCarlo),
    /// A Monte Carlo run at every point of a sweep, each with the same seed.
    SweptMonteCarlo {
        /// The points.
        sweep: Sweep,
        /// The run at each.
        monte_carlo: MonteCarlo,
    },
    /// An optimization of the margins of its targets.
    Optimize(Optimize),
    /// An optimization of the yield of a Monte Carlo run.
    YieldOptimize {
        /// The search.
        optimize: Optimize,
        /// The run at each candidate.
        monte_carlo: MonteCarlo,
    },
}

/// What a batch gives, one kind for each result.
#[derive(Debug)]
pub enum BatchReport {
    /// The one table of a sweep, and how its points ended.
    Sweep(SweepReport),
    /// The report of a Monte Carlo run.
    MonteCarlo(MonteCarloReport),
    /// The report at each point of a sweep, in order.
    SweptMonteCarlo(Vec<SweptReport>),
    /// The report of an optimization, of margins or of a yield.
    Optimize(OptimizeReport),
}

impl BatchReport {
    /// Whether the batch passes: nothing it ran failed, and it simulated something. An optimization that gives a candidate at
    /// all gives one that passes (with none it is `Failure::Infeasible`).
    pub fn passed(&self) -> bool {
        match self {
            BatchReport::Sweep(report) => report.passed(),
            BatchReport::MonteCarlo(report) => report.passed(),
            BatchReport::SweptMonteCarlo(points) => SweptReport::all_passed(points),
            BatchReport::Optimize(_) => true,
        }
    }

    /// The one warning of the params that a `rel` around 0 did not vary; `None` when every one varied.
    pub fn not_varied_warning(&self) -> Option<String> {
        let reports = match self {
            BatchReport::Sweep(_) => return None,
            BatchReport::MonteCarlo(report) => vec![&report.not_varied],
            BatchReport::SweptMonteCarlo(points) => points.iter().filter_map(|swept| swept.report.as_ref().ok()).map(|report| &report.not_varied).collect(),
            BatchReport::Optimize(report) => vec![&report.not_varied],
        };
        let mut named: Vec<&str> = reports.into_iter().flatten().map(String::as_str).collect();
        named.sort_unstable();
        named.dedup();
        if named.is_empty() {
            return None;
        }
        let named: Vec<String> = named.into_iter().map(|name| format!("`{name}`")).collect();
        Some(format!("`rel` gives no spread around a value of 0, and these did not vary: {}", named.join(", ")))
    }

    /// Why nothing of a sweep or of a Monte Carlo run was judged; `None` when something was. Each point of a swept Monte
    /// Carlo run has its own yield or none; this says that no point has one.
    pub fn nothing_judged(&self) -> Option<String> {
        match self {
            BatchReport::Sweep(report) => report.nothing_judged(),
            BatchReport::MonteCarlo(report) => report.nothing_judged(),
            BatchReport::SweptMonteCarlo(points) => {
                let mut reports = points.iter().filter_map(|swept| swept.report.as_ref().ok());
                let first = reports.next()?.nothing_judged()?;
                reports.all(|report| report.yield_share.is_none()).then_some(first)
            }
            BatchReport::Optimize(_) => None,
        }
    }
}

/// The Monte Carlo run at one point of a sweep.
#[derive(Debug)]
pub struct SweptReport {
    /// The value of each axis at the point, by full path.
    pub values: Vec<(String, HostValue)>,
    /// The run there, or why the point has none: a point that fails does not stop the others.
    pub report: Result<MonteCarloReport, Failure>,
}

#[cfg(test)]
mod tests {
    use super::{BatchOptions, Combine, Method, Objective};

    #[test]
    fn the_defaults_are_the_ones_the_run_keys_state() {
        assert_eq!(BatchOptions::default(), BatchOptions { jobs: None, cancel: None });
        assert_eq!(Combine::default(), Combine::WorstMargin);
        assert_eq!(Method::default(), Method::NelderMead);
        assert_eq!(Objective::default(), Objective::Targets);
    }
}
