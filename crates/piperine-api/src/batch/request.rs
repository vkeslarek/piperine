//! The batch a request asks, and the keys that do not go together.

use super::axis::SweepGrid;
use super::design_cache::DesignCache;
use super::point::BatchPoint;
use super::{
    Batch, BatchOptions, BatchReport, BatchSink, CancelledBatch, CutPoint, MonteCarlo, MonteCarloReport, Objective, PointResult, Sweep, SweptReport,
};
use crate::compiled_design::CompiledDesign;
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::request::{PointLimit, RunSpec};
use crate::session::ParamTrial;

impl Batch {
    /// The batch `spec` asks, `None` for a request with no batch key. `P0010` naming the keys for keys that do not go together,
    /// for a `plot`, a `csv` or a `records` file with `mc` or `optimize`, which have no single table of the analysis, and for a
    /// `raw` file with any of them, which holds one plot.
    pub fn of(spec: &RunSpec) -> Result<Option<Batch>, Failure> {
        let batch = match (&spec.sweep, &spec.monte_carlo, &spec.optimize) {
            (None, None, None) => return Ok(None),
            (Some(sweep), None, None) => Batch::Sweep(sweep.clone()),
            (None, Some(monte_carlo), None) => Batch::MonteCarlo(monte_carlo.clone()),
            (Some(sweep), Some(monte_carlo), None) => {
                Batch::SweptMonteCarlo { sweep: sweep.clone(), monte_carlo: monte_carlo.clone() }
            }
            (Some(_), _, Some(_)) => return Err(Batch::refused(spec, "`optimize` does not go with `sweeps`")),
            (None, None, Some(optimize)) if optimize.objective == Objective::Targets => Batch::Optimize(optimize.clone()),
            (None, None, Some(_)) => {
                return Err(Batch::refused(spec, "`objective = \"yield\"` needs `mc`, the Monte Carlo run whose yield it is"));
            }
            (None, Some(monte_carlo), Some(optimize)) if optimize.objective == Objective::Yield => {
                Batch::YieldOptimize { optimize: optimize.clone(), monte_carlo: monte_carlo.clone() }
            }
            (None, Some(_), Some(_)) => {
                return Err(Batch::refused(spec, "`optimize` goes with `mc` only when it gives `objective = \"yield\"`"));
            }
        };
        if spec.monte_carlo.as_ref().is_some_and(|monte_carlo| monte_carlo.vary.is_empty()) {
            return Err(Batch::refused(spec, "`mc` needs `vary`, the params it draws"));
        }
        batch.refuse_single_files(spec)?;
        Ok(Some(batch))
    }

    /// Runs the batch on `design`, the design of `spec`, handing each point to `sink` in order. `spec.jobs` is read where
    /// `options` names no number of points at once.
    pub fn run(
        &self,
        design: &CompiledDesign,
        spec: &RunSpec,
        options: &BatchOptions,
        sink: &mut dyn BatchSink,
    ) -> Result<BatchReport, Failure> {
        let options = BatchOptions { jobs: options.jobs.or(spec.jobs), cancel: options.cancel.clone() };
        if options.jobs == Some(0) {
            return Err(Batch::refused(spec, "`jobs` is 0: at least 1 point runs at once"));
        }
        // every point opens a session of its own, so each would write the file over the one before
        for (name, given) in [("table_file", &spec.options.table_file), ("record_file", &spec.options.record_file)] {
            if given.is_some() {
                return Err(Batch::refused(spec, &format!("`{name}` does not go with a batch: it is the file of one run")));
            }
        }
        match self {
            Batch::Sweep(sweep) => sweep.report(design, spec, &options, sink).map(BatchReport::Sweep),
            Batch::MonteCarlo(monte_carlo) => monte_carlo.run(design, spec, &options, sink).map(BatchReport::MonteCarlo),
            Batch::SweptMonteCarlo { sweep, monte_carlo } => {
                let swept = SweptRun { sweep, monte_carlo, design, spec, options: &options };
                swept.run(sink).map(BatchReport::SweptMonteCarlo)
            }
            Batch::Optimize(optimize) => optimize.run(design, spec, &options, sink).map(BatchReport::Optimize),
            Batch::YieldOptimize { optimize, monte_carlo } => {
                optimize.run_yield(monte_carlo, design, spec, &options, sink).map(BatchReport::Optimize)
            }
        }
    }

    /// The `P0010` of the run of `spec` that `why` says.
    fn refused(spec: &RunSpec, why: &str) -> Failure {
        spec.fault(None, format!("run `{}`: {why}", spec.name), "keys of a batch")
    }

    /// Refuses a `raw` file for every batch, and a `plot`, a `csv` or a `records` file for a batch that is no sweep.
    fn refuse_single_files(&self, spec: &RunSpec) -> Result<(), Failure> {
        let key = match self {
            Batch::Sweep(_) => "sweeps",
            Batch::MonteCarlo(_) | Batch::SweptMonteCarlo { .. } => "mc",
            Batch::Optimize(_) | Batch::YieldOptimize { .. } => "optimize",
        };
        if spec.raw.is_some() {
            return Err(Batch::refused(spec, &format!("`raw` does not go with `{key}`: a raw file is one plot")));
        }
        if matches!(self, Batch::Sweep(_)) {
            return Ok(());
        }
        let files = [("plot", &spec.plot), ("csv", &spec.csv), ("records", &spec.records)];
        match files.iter().find(|(_, given)| given.is_some()) {
            Some((file, _)) => {
                Err(Batch::refused(spec, &format!("`{file}` does not go with `{key}`: it has no single table of the analysis")))
            }
            None => Ok(()),
        }
    }
}

/// A Monte Carlo run at every point of a sweep.
struct SweptRun<'a> {
    sweep: &'a Sweep,
    monte_carlo: &'a MonteCarlo,
    design: &'a CompiledDesign,
    spec: &'a RunSpec,
    options: &'a BatchOptions,
}

impl SweptReport {
    /// Whether the point has a report and it passed: the verdict of a swept run fails when any point's does.
    pub fn passed(&self) -> bool {
        self.report.as_ref().is_ok_and(MonteCarloReport::passed)
    }

    /// Whether the swept run of `points` passes: some point was judged, and every point that was passes. A point with nothing
    /// to judge neither passes nor fails it, and one with no report fails it.
    pub fn all_passed(points: &[SweptReport]) -> bool {
        let judged = |swept: &SweptReport| matches!(&swept.report, Ok(report) if report.yield_share.is_some());
        let idle = |swept: &SweptReport| matches!(&swept.report, Ok(report) if report.yield_share.is_none());
        points.iter().any(judged) && points.iter().all(|swept| idle(swept) || swept.passed())
    }
}

impl SweptRun<'_> {
    /// The reports of the grid's points, in order, each with the same seed. A point that fails keeps its failure and the sweep
    /// goes on; a cancelled batch ends. A point that changes a structural param runs on the design of its value, built once for
    /// each distinct one.
    fn run(&self, sink: &mut dyn BatchSink) -> Result<Vec<SweptReport>, Failure> {
        let ir = self.design.ir();
        let grid = SweepGrid::of(self.sweep, ir, ir.top().path())?;
        grid.refuse_unreadable(&ParamTrial::of(self.design, &self.spec.point())?)?;
        let draws = self.monte_carlo.draws;
        // the sink numbers every draw of every point
        if usize::try_from(draws).ok().and_then(|draws| PointLimit::product(grid.len(), draws)).is_none() {
            let why = format!("`sweeps` has {} points of `mc`'s {draws} draws each, more than {} points in all", grid.len(), PointLimit::MOST);
            return Err(Batch::refused(self.spec, &why));
        }
        let mut designs = DesignCache::new(self.design, self.options);
        let mut reports = Vec::with_capacity(grid.len());
        for point in grid {
            if self.options.cancel.as_ref().is_some_and(|cancel| cancel.is_cancelled()) {
                sink.interrupted(CancelledBatch { report: BatchReport::SweptMonteCarlo(reports), cut: Vec::new() });
                return Err(Failure::Cancelled);
            }
            let mut cut = Vec::new();
            let report = match self.point(&mut designs, &point, sink, &mut reports, &mut cut) {
                Err(Failure::Cancelled) => {
                        sink.interrupted(CancelledBatch { report: BatchReport::SweptMonteCarlo(reports), cut });
                    return Err(Failure::Cancelled);
                }
                report => report,
            };
            reports.push(SweptReport { values: point.values, report });
        }
        Ok(reports)
    }

    /// The Monte Carlo run at `point`, its draws numbered after those of the points before it. A cancel leaves the draws of
    /// the point that finished, when there are some, at the end of `reports`, and the ones it found running in `cut`.
    fn point(
        &self,
        designs: &mut DesignCache,
        point: &BatchPoint,
        sink: &mut dyn BatchSink,
        reports: &mut Vec<SweptReport>,
        cut: &mut Vec<CutPoint>,
    ) -> Result<MonteCarloReport, Failure> {
        let design = designs.design(self.spec, point)?;
        let spec = point.request_on(&design, self.spec)?;
        self.monte_carlo.opened(&design, &spec, self.options)?;
        let mut numbered = SweptSink { sink, first: point.index * self.monte_carlo.draws, values: &point.values, partial: None, cut: Vec::new() };
        let ran = self.monte_carlo.run(&design, &spec, self.options, &mut numbered);
        if let Some(partial) = numbered.partial.filter(|partial| !partial.draws.is_empty()) {
            reports.push(SweptReport { values: point.values.clone(), report: Ok(partial) });
        }
        *cut = numbered.cut;
        ran
    }
}

/// The sink of the draws at one point of a sweep: it numbers them among all the draws and puts the point's values first.
struct SweptSink<'s, 'v> {
    sink: &'s mut dyn BatchSink,
    /// The number of this point's first draw.
    first: u32,
    values: &'v [(String, HostValue)],
    /// The report of the draws that finished, when the run of the point was cancelled.
    partial: Option<MonteCarloReport>,
    /// The draws the cancel found running, numbered and valued as `point` numbers and values them.
    cut: Vec<CutPoint>,
}

impl BatchSink for SweptSink<'_, '_> {
    fn point(&mut self, index: u32, values: &[(String, HostValue)], result: &Result<PointResult, Failure>) {
        let all: Vec<_> = self.values.iter().chain(values).cloned().collect();
        self.sink.point(self.first + index, &all, result);
    }

    fn interrupted(&mut self, cancelled: CancelledBatch) {
        if let BatchReport::MonteCarlo(report) = cancelled.report {
            self.partial = Some(report);
        }
        self.cut = cancelled.cut.into_iter().map(|cut| CutPoint { index: self.first + cut.index, values: self.values.iter().cloned().chain(cut.values).collect() }).collect();
    }
}
