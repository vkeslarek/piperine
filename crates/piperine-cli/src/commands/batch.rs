//! `BatchCommand`: a request with a batch key, under `piperine run` and `piperine test`. The design is compiled once, the
//! library runs the batch (`Batch::run`), and this command writes each point as it arrives and the report at the end. Which
//! points exist, their order, what a draw passes and the yield are `piperine-api`'s. Under `test` it writes the `PASS` or
//! `FAIL` of the run in place of its tables. The records of a point are written under its line as `run` writes a run's, or
//! to the file `records` names; a sweep's `plot` is the family of its points (`Plot::family`).

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::Path;

use piperine_api::{
    CancelToken, FastPoints, UncheckedDraws,
    Batch, BatchOptions, BatchReport, BatchSink, CancelledBatch, Code, CompiledDesign, CsvTable, CutPoint, Failure, HostValue, JsonRecord,
    MonteCarloReport, OptimizeReport, Plot, PointResult, Project, RunSpec, Settings, SweepReport, SweptReport, Table, TargetMargin,
};

use crate::cli::Out;
use crate::commands::Warnings;
use crate::commands::run::{CommandRunStop, RunCommand};
use crate::exit::CliExit;
use crate::interrupt::Interrupt;
use crate::render::batch::{BatchLines, CandidateState};
use crate::render::delivery::Delivery;
use crate::render::diagnostic::DiagnosticReport;
use crate::render::gradients::GradientTable;
use crate::render::record::RecordLine;
use crate::render::plot_output::PlotOutput;
use crate::render::table::TextTable;

/// A batch of one run of a project.
pub struct BatchCommand<'a> {
    /// The project of the run.
    pub project: &'a Project,
    /// The run's request, its batch keys included.
    pub spec: &'a RunSpec,
    /// The batch the request asks.
    pub batch: &'a Batch,
    /// Where `rustc` and the cache are.
    pub settings: &'a Settings,
    /// What a relative output path is under.
    pub base: &'a Path,
    /// Whether the run is judged (`piperine test`) and not shown (`piperine run`).
    pub judge: bool,
    /// The token of an interrupt the caller watches: a judged batch is stopped by it; a shown one watches its own.
    pub cancel: Option<CancelToken>,
    /// Standard output, where an output of `-` goes; the report is written where `run` is given.
    pub standard: &'a Out,
}

impl BatchCommand<'_> {
    /// Exit 0 when the batch is done; 1 when a point of a sweep failed in its analysis (a point a `where` refuses does not
    /// count), when a judged run has a failing draw or point or simulated nothing at all, or when the batch returned a failure; 2 never.
    /// A shown batch an interrupt stopped writes what finished and exits 130.
    pub fn run(&self, out: &Out, err: &mut dyn Write) -> CliExit {
        match self.attempt(out, err) {
            Ok(exit) => exit,
            // a build the interrupt ended is no failure of the run
            Err(_) if self.cancel.as_ref().is_some_and(CancelToken::is_cancelled) => CliExit::Interrupted,
            Err(CommandRunStop::Failed(failure) | CommandRunStop::Usage(failure)) => {
                // a closed standard error leaves nothing to tell; the command fails either way
                let _ = DiagnosticReport::write(&failure, err);
                if self.judge {
                    let why = match &failure {
                        Failure::Infeasible { .. } => "no feasible candidate".to_string(),
                        Failure::MarginNotFinite { .. } => failure.to_string(),
                        _ if failure.is_nothing_to_judge() => failure.to_string(),
                        _ => "did not run".to_string(),
                    };
                    let _ = Self::print(out, &self.judged("FAIL", &why));
                }
                CliExit::Failed
            }
            Err(CommandRunStop::Closed(error)) => {
                let _ = writeln!(err, "error: cannot write to standard output: {error}");
                CliExit::Failed
            }
        }
    }

    /// Writes the warnings of a batch that ran, once each: `report` is what it gave, `None` when it failed.
    fn warn(&self, printer: &mut BatchPrinter, report: Option<&BatchReport>, err: &mut dyn Write) {
        // draws nothing of was judged count as nothing, and their yield line says so
        if let Some(report) = report {
            printer.unchecked.told(report);
        }
        let of_params = report.and_then(BatchReport::not_varied_warning);
        for warning in [printer.fast.warning(), printer.unchecked.warning(), of_params].into_iter().flatten() {
            // a closed standard error leaves nothing to tell
            let _ = writeln!(err, "warning: run `{}`: {warning}", self.spec.name);
        }
    }

    /// Builds the design, runs the batch and writes what it gives.
    fn attempt(&self, out: &Out, err: &mut dyn Write) -> Result<CliExit, CommandRunStop> {
        let design = CompiledDesign::build_announced(self.project, self.spec, self.settings, &mut |top, step| RunCommand::announce(err, &self.spec.name, top, step, self.settings))?;
        Warnings::write(design.warnings(), err);
        if !self.judge {
            let header = self.header(&design)?;
            Self::print(out, &format!("{header}\n"))?;
        }
        let mut printer = BatchPrinter::of(self.batch, self.judge, out.clone());
        printer.all_checks = self.spec.all_checks;
        if !self.judge {
            if let Some(path) = &self.spec.records {
                printer.file = Some(self.delivery().stream(path)?);
            }
            // the rows of each point are kept for the plot alone
            printer.family = self.spec.plot.as_ref().map(|_| Vec::new());
            printer.summaries = self.spec.csv.is_none();
            // a search by gradients takes them of its own params too: the tables are of a request that names some
            printer.gradients = !self.spec.gradients.is_empty();
        }
        // `test` judges a whole batch or none, and watches for its interrupt itself
        let interrupt = if self.judge { None } else { Some(Interrupt::handled()?) };
        let cancel = self.cancel.clone().or_else(|| interrupt.map(Interrupt::token));
        let options = BatchOptions { jobs: self.spec.jobs, cancel };
        let report = {
            let _watched = interrupt.map(Interrupt::watch);
            self.batch.run(&design, self.spec, &options, &mut printer)
        };
        for cause in &printer.causes {
            // the cause of a structure that did not build, once for all its points
            let _ = err.write_all(cause.as_bytes());
        }
        self.warn(&mut printer, report.as_ref().ok(), err);
        if let Some(error) = printer.closed.take() {
            return Err(error.into());
        }
        self.finish_records(&mut printer)?;
        let report = match report {
            Ok(report) => report,
            Err(Failure::Cancelled) if !self.judge => return self.interrupted(&mut printer, out),
            Err(Failure::Cancelled) => {
                Self::print(out, &printer.held_text())?;
                Self::print(out, &self.interrupted_lines(Some(printer.finished), &[])?)?;
                return Ok(CliExit::Interrupted);
            }
            Err(failure) => {
                Self::print(out, &printer.held_text())?;
                return Err(failure.into());
            }
        };
        self.report(report, &printer, out)
    }

    /// The end of a batch that gave `report`.
    fn report(&self, report: BatchReport, printer: &BatchPrinter, out: &Out) -> Result<CliExit, CommandRunStop> {
        match report {
            BatchReport::Sweep(report) => self.sweep(&report, printer, out),
            BatchReport::MonteCarlo(report) => self.monte_carlo(&report, printer, out),
            BatchReport::SweptMonteCarlo(reports) => self.swept_monte_carlo(&reports, printer, out),
            BatchReport::Optimize(report) => self.optimization(&report, out),
        }
    }

    /// The end of a batch an interrupt stopped: the outputs of the points that finished, as a whole batch writes them, then
    /// how many of how many finished and the points left out in the middle of their run.
    fn interrupted(&self, printer: &mut BatchPrinter, out: &Out) -> Result<CliExit, CommandRunStop> {
        let cancelled = printer.cancelled.take();
        // the report of a search says itself that it was interrupted, and after how many candidates
        let mut said = false;
        let cut = match cancelled {
            // nothing to lay out when no point finished
            Some(CancelledBatch { report, cut }) if printer.finished > 0 => {
                said = matches!(report, BatchReport::Optimize(_));
                self.report(report, printer, out)?;
                cut
            }
            cancelled => {
                Self::print(out, &printer.held_text())?;
                cancelled.map_or_else(Vec::new, |cancelled| cancelled.cut)
            }
        };
        Self::print(out, &self.interrupted_lines((!said).then_some(printer.finished), &cut)?)?;
        Ok(CliExit::Interrupted)
    }

    /// The lines that say a batch was interrupted after `finished` points, when that is not said yet, and name `cut`, the
    /// points that were running.
    fn interrupted_lines(&self, finished: Option<usize>, cut: &[CutPoint]) -> Result<String, Failure> {
        let count = |finished: usize| Ok::<_, Failure>(match self.batch {
            Batch::Sweep(sweep) => format!("{finished} of {}", Self::counted(sweep.point_count()?, "point")),
            Batch::MonteCarlo(monte_carlo) => format!("{finished} of {}", Self::counted(monte_carlo.draws as usize, "draw")),
            Batch::SweptMonteCarlo { sweep, monte_carlo } => {
                format!("{finished} of {}", Self::counted(sweep.point_count()? * monte_carlo.draws as usize, "draw"))
            }
            // a search has no number of candidates before it ends
            Batch::Optimize(_) | Batch::YieldOptimize { .. } => Self::counted(finished, "candidate"),
        });
        let mut lines = match finished {
            Some(finished) => format!("interrupted: {} finished\n", count(finished)?),
            None => String::new(),
        };
        for point in cut {
            let named = BatchLines::point_header(point.index, &point.values);
            lines.push_str(&format!("left out, stopped in the middle of its run: {}\n", named.trim_end_matches(':')));
        }
        Ok(lines)
    }

    /// Where the outputs of the batch go.
    fn delivery(&self) -> Delivery<'_> {
        Delivery { base: self.base, standard: self.standard }
    }

    /// Writes out what the records file has buffered; the error of a failed write, whenever it happened, is the command's.
    fn finish_records(&self, printer: &mut BatchPrinter) -> Result<(), Failure> {
        let (Some(path), Some(file)) = (&self.spec.records, &mut printer.file) else { return Ok(()) };
        let flushed = file.flush();
        match printer.file_error.take().map_or(flushed, Err) {
            Ok(()) => Ok(()),
            Err(error) => Err(Failure::Io { path: path.clone(), error }),
        }
    }

    /// The plot of the family of `points`, written where `plot` says.
    fn plot(&self, points: &[(Vec<(String, HostValue)>, Table)], out: &Out) -> Result<(), CommandRunStop> {
        let Some(target) = self.spec.plot_target() else { return Ok(()) };
        let mut out = out.borrow_mut();
        PlotOutput::write(&Plot::family(points, &self.spec.analysis)?, &target, self.base, &mut *out)?;
        out.flush()?;
        Ok(())
    }

    /// The first line of a shown batch.
    fn header(&self, design: &CompiledDesign) -> Result<String, Failure> {
        Ok(self.points_header(design)? + &RunCommand::fast_label(self.spec))
    }

    /// The header of the batch but for the speed of its points.
    fn points_header(&self, design: &CompiledDesign) -> Result<String, Failure> {
        let (run, analysis, top) = (&self.spec.name, self.spec.analysis.name(), design.top());
        let what = match self.batch {
            Batch::Sweep(sweep) => Self::counted(sweep.point_count()?, "point"),
            Batch::MonteCarlo(monte_carlo) => format!("{}, seed {}", Self::counted(monte_carlo.draws as usize, "draw"), monte_carlo.seed),
            Batch::SweptMonteCarlo { sweep, monte_carlo } => {
                let points = Self::counted(sweep.point_count()?, "point");
                format!("{points}, {}, seed {}", Self::counted(monte_carlo.draws as usize, "draw"), monte_carlo.seed)
            }
            Batch::Optimize(optimize) | Batch::YieldOptimize { optimize, .. } => return Ok(BatchLines::search_header(run, analysis, top, optimize.vary.len())),
        };
        Ok(BatchLines::header(run, analysis, top, &what, BatchOptions { jobs: self.spec.jobs, cancel: None }.points_at_once(design, self.spec)))
    }

    /// `<count> <noun>`, the noun in the plural but for one.
    fn counted(count: usize, noun: &str) -> String {
        let plural = if count == 1 { "" } else { "s" };
        format!("{count} {noun}{plural}")
    }

    /// The end of a sweep: its one table, with a line where the rows of a failed point would be, or its verdict.
    fn sweep(&self, report: &SweepReport, printer: &BatchPrinter, out: &Out) -> Result<CliExit, CommandRunStop> {
        let table = &report.table;
        let text = if self.judge {
            let verdict = if report.passed() {
                let idle = match report.idle() {
                    0 => String::new(),
                    idle => format!("; {idle} of {} points had nothing to judge", report.points),
                };
                self.judged("PASS", &format!("{}{idle}", Self::counted(report.points, "point")))
            } else if report.failed() == 0 && report.simulated == 0 {
                self.nothing_simulated()
            } else if let (0, Some(none)) = (report.failed(), report.nothing_judged()) {
                self.judged("FAIL", &none)
            } else {
                self.judged("FAIL", &format!("{} of {} points failed", report.failed(), report.points))
            };
            verdict + &printer.held_text()
        } else if let Some(file) = &self.spec.csv {
            let mut csv = Vec::new();
            CsvTable::write(table, &mut csv)?;
            if self.delivery().whole(file, &csv)? {
                format!("{}wrote {} ({} rows)\n", printer.held_text(), file.display(), table.rows.len())
            } else {
                printer.held_text()
            }
        } else {
            BatchLines::placed(&Self::laid_out(table)?, &printer.held)
        };
        Self::print(out, &text)?;
        if let Some(points) = &printer.family {
            self.plot(points, out)?;
        }
        let passed = if self.judge { report.passed() } else { report.completed() };
        Ok(if passed { CliExit::Done } else { CliExit::Failed })
    }

    /// The end of a Monte Carlo run: its table and yield, or its verdict and yield.
    fn monte_carlo(&self, report: &MonteCarloReport, printer: &BatchPrinter, out: &Out) -> Result<CliExit, CommandRunStop> {
        let passed = !self.judge || report.passed();
        let mut text = if self.judge { self.draws_verdict(std::slice::from_ref(&report)) + &printer.held_text() } else { Self::laid_out(&report.table())? };
        text.push_str(&Self::yield_of(report, printer));
        text.push('\n');
        Self::print(out, &text)?;
        Ok(if passed { CliExit::Done } else { CliExit::Failed })
    }

    /// The end of a Monte Carlo run at every point of a sweep: each point's report under its values, or why it has none.
    fn swept_monte_carlo(&self, reports: &[SweptReport], printer: &BatchPrinter, out: &Out) -> Result<CliExit, CommandRunStop> {
        let mut text = if self.judge { self.swept_verdict(reports) + &printer.held_text() } else { String::new() };
        let mut analysis_failed = false;
        for swept in reports {
            text.push_str(&BatchLines::swept_point(&swept.values));
            text.push('\n');
            match &swept.report {
                Ok(report) => {
                    if !self.judge {
                        text.push_str(&Self::laid_out(&report.table())?);
                    }
                    text.push_str(&Self::yield_of(report, printer));
                    text.push('\n');
                }
                Err(failure) => {
                    analysis_failed |= !failure.is_refused_by_where();
                    text.push_str(&failure.report());
                }
            }
        }
        Self::print(out, &text)?;
        let failed = if self.judge { !SweptReport::all_passed(reports) } else { analysis_failed };
        Ok(if failed { CliExit::Failed } else { CliExit::Done })
    }

    /// The `PASS` or `FAIL` line of a swept Monte Carlo run: a point with no report fails it, as a draw that does not pass does.
    fn swept_verdict(&self, reports: &[SweptReport]) -> String {
        let ran: Vec<&MonteCarloReport> = reports.iter().filter_map(|swept| swept.report.as_ref().ok()).collect();
        let missing = reports.len() - ran.len();
        if ran.is_empty() && reports.iter().all(|swept| swept.report.as_ref().is_err_and(Failure::is_refused_by_where)) {
            return self.nothing_simulated();
        }
        if missing == 0 { self.swept_draws_verdict(&ran) } else { self.judged("FAIL", &format!("{missing} of {} points did not run", reports.len())) }
    }

    /// The `PASS` or `FAIL` line of the points of a swept run that all ran: by the draws of those that were judged, naming how
    /// many points had nothing to judge. It is that nothing was judged only when no point was.
    fn swept_draws_verdict(&self, reports: &[&MonteCarloReport]) -> String {
        let judged: Vec<&MonteCarloReport> = reports.iter().copied().filter(|report| report.yield_share.is_some()).collect();
        let idle = reports.len() - judged.len();
        if judged.is_empty() || idle == 0 {
            return self.draws_verdict(reports);
        }
        let verdict = self.draws_verdict(&judged);
        let named = format!("; {idle} of {} points had nothing to judge)", reports.len());
        match verdict.rsplit_once(')') {
            Some((before, after)) => format!("{before}{named}{after}"),
            None => verdict,
        }
    }

    /// The end of an optimization: the best candidate, its params that lie on a bound, and why the search stopped. Every candidate it gives meets the
    /// constraints and passes its checks (an optimization with none is `Failure::Infeasible`), so a judged one passes.
    fn optimization(&self, report: &OptimizeReport, out: &Out) -> Result<CliExit, CommandRunStop> {
        let mut text = String::new();
        if self.judge {
            text = self.judged("PASS", &BatchLines::searched(report));
        }
        // an interrupted search may have found no candidate that meets every constraint
        let best = (!report.best.is_empty()).then(|| BatchLines::best(&report.best, &report.margins) + &BatchLines::unreached_of_best(report.draws_with_no_check));
        let end = [best, BatchLines::at_bounds(&report.at_bounds), Some(BatchLines::stopped(report))];
        for line in end.into_iter().flatten() {
            text.push_str(&line);
            text.push('\n');
        }
        Self::print(out, &text)?;
        Ok(CliExit::Done)
    }

    /// The `PASS` or `FAIL` line of the draws of `reports`: a draw fails the run when it did not run, fails a `require` or
    /// calls `fatal`; a target only informs.
    fn draws_verdict(&self, reports: &[&MonteCarloReport]) -> String {
        if let (true, Some(none)) = (reports.iter().all(|report| report.yield_share.is_none()), reports.iter().find_map(|report| report.nothing_judged())) {
            return self.judged("FAIL", &none);
        }
        let mut results = reports.iter().flat_map(|report| &report.draws).map(|draw| &draw.result);
        if results.all(|result| result.as_ref().is_err_and(Failure::is_refused_by_where)) {
            return self.nothing_simulated();
        }
        let draws: usize = reports.iter().map(|report| report.draws.len()).sum();
        let failed = reports.iter().flat_map(|report| &report.draws).filter(|draw| !draw.passed(&[])).count();
        if failed == 0 {
            let unreached = BatchLines::unreached(reports.iter().map(|report| report.draws_with_no_check).sum());
            self.judged("PASS", &format!("{}{unreached}", Self::counted(draws, "draw")))
        } else {
            let why = format!("{failed} of {draws} draws failed{}", BatchLines::unreached(reports.iter().map(|report| report.draws_with_no_check).sum()));
            self.judged("FAIL", &why)
        }
    }

    /// A verdict line: `<result> <run> (<why>)`, and for a fast run that it is one.
    fn judged(&self, result: &str, why: &str) -> String {
        format!("{result} {} ({why}){}\n", self.spec.name, RunCommand::fast_label(self.spec))
    }

    /// The `FAIL` line of a run no value of which the design took: it judged nothing, so it passes nothing.
    fn nothing_simulated(&self) -> String {
        self.judged("FAIL", "nothing was simulated")
    }

    /// The yield line of `report`, the constraints of the run counted.
    fn yield_of(report: &MonteCarloReport, printer: &BatchPrinter) -> String {
        if let Some(none) = report.nothing_judged() {
            return format!("yield: none, {none}");
        }
        let passed = report.draws.iter().filter(|draw| draw.passed(&printer.constraints)).count();
        BatchLines::yield_line(passed, report.draws.len(), report.draws_with_no_check)
    }

    /// `table` as `run` prints a table.
    fn laid_out(table: &Table) -> Result<String, CommandRunStop> {
        let mut text = Vec::new();
        TextTable::write(table, &mut text)?;
        Ok(String::from_utf8_lossy(&text).into_owned())
    }

    /// Writes and flushes `text`.
    fn print(out: &Out, text: &str) -> io::Result<()> {
        let mut out = out.borrow_mut();
        out.write_all(text.as_bytes())?;
        out.flush()
    }
}

/// What the points of a batch are, which decides what is said of each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PointKind {
    /// Points of a sweep: their rows are in the one table at the end.
    Sweep,
    /// Draws of a Monte Carlo run.
    Draws,
    /// Candidates of an optimization.
    Candidates,
}

/// The sink of a batch: what each point says, written at once or held until the report.
struct BatchPrinter {
    /// What the points are.
    kind: PointKind,
    /// Whether the run is judged and not shown.
    judge: bool,
    /// Where a line written at once goes.
    out: Out,
    /// The constraint targets of the run.
    constraints: Vec<String>,
    /// The targets a candidate's line shows: the objectives, then the constraints.
    shown: Vec<String>,
    /// The rows of the points that arrived.
    rows: usize,
    /// How many points arrived.
    finished: usize,
    /// What the batch had made when it was cancelled.
    cancelled: Option<CancelledBatch>,
    /// The lines waiting for the report, each with the rows before it.
    held: Vec<(usize, String)>,
    /// The points of a fast batch with pulses shorter than their fast step.
    fast: FastPoints,
    /// The draws that reached no check.
    unchecked: UncheckedDraws,
    /// The report of each structure that did not build.
    causes: Vec<String>,
    /// The values of those structures.
    seen: BTreeSet<String>,
    /// The first write to standard output that failed.
    closed: Option<io::Error>,
    /// Whether the terminal shows the passing checks too.
    all_checks: bool,
    /// Where the records go in place of the terminal.
    file: Option<Box<dyn Write>>,
    /// The first write to that file that failed.
    file_error: Option<io::Error>,
    /// Whether the summary of a noise point is written, as `run` writes a run's under its text table.
    summaries: bool,
    /// Whether each point writes its gradient table: the request names params to differentiate by.
    gradients: bool,
    /// The values and rows of each point that ran, kept when the run plots them.
    family: Option<Vec<(Vec<(String, HostValue)>, Table)>>,
}

impl BatchPrinter {
    /// The sink of `batch`.
    fn of(batch: &Batch, judge: bool, out: Out) -> BatchPrinter {
        let (kind, constraints, shown) = match batch {
            Batch::Sweep(_) => (PointKind::Sweep, Vec::new(), Vec::new()),
            Batch::MonteCarlo(monte_carlo) | Batch::SweptMonteCarlo { monte_carlo, .. } => (PointKind::Draws, monte_carlo.constraints.clone(), Vec::new()),
            Batch::Optimize(optimize) | Batch::YieldOptimize { optimize, .. } => {
                let shown = optimize.objectives.iter().chain(&optimize.constraints).cloned().collect();
                (PointKind::Candidates, optimize.constraints.clone(), shown)
            }
        };
        BatchPrinter {
            kind,
            judge,
            out,
            constraints,
            shown,
            rows: 0,
            finished: 0,
            cancelled: None,
            held: Vec::new(),
            fast: FastPoints::default(),
            unchecked: UncheckedDraws::of(batch),
            causes: Vec::new(),
            seen: BTreeSet::new(),
            closed: None,
            all_checks: false,
            file: None,
            file_error: None,
            summaries: false,
            gradients: false,
            family: None,
        }
    }

    /// The held lines, one after the other.
    fn held_text(&self) -> String {
        self.held.iter().map(|(_, line)| format!("{line}\n")).collect()
    }

    /// `line` held for the report (a sweep's table, a judged run's verdict) or written now.
    fn say(&mut self, line: String) {
        if self.kind == PointKind::Sweep || self.judge {
            self.held.push((self.rows, line));
        } else {
            self.write(&format!("{line}\n"));
        }
    }

    /// `text` written now, unless standard output has already refused a write.
    fn write(&mut self, text: &str) {
        if self.closed.is_none()
            && let Err(error) = BatchCommand::print(&self.out, text)
        {
            self.closed = Some(error);
        }
    }

    /// What a shown point carries beside its rows: its records, to the file when one is named and else under `header` on
    /// the terminal, the summary of a noise run under them, then the gradient table and the Fourier tables.
    fn attached(&mut self, header: Option<String>, point: &PointResult) {
        if self.judge {
            return;
        }
        let mut text = Vec::new();
        for record in &point.records {
            match &mut self.file {
                Some(file) => {
                    if self.file_error.is_none() {
                        self.file_error = JsonRecord::write(record, file).err();
                    }
                }
                None if !self.all_checks && record.is_passing_check() => {}
                // a vector takes every write
                None => _ = RecordLine::write(record, &mut text),
            }
        }
        if let (true, Some(report)) = (self.summaries, &point.outcome.noise) {
            // a vector takes every write
            let _ = TextTable::write_summary(&Table::summary(report), &mut text);
        }
        if let (true, Some(gradients)) = (self.gradients, &point.outcome.gradients) {
            // a vector takes every write
            let _ = GradientTable::write_lost(gradients, &point.table, &mut text).and_then(|()| GradientTable::write(gradients, &mut text));
        }
        // a vector takes every write; as `run` does, the blocks are printed whether the table goes to a file or not
        let _ = RunCommand::write_fourier(&point.outcome.fourier, &mut text);
        if !text.is_empty() {
            let header = header.map(|line| format!("{line}\n")).unwrap_or_default();
            self.write(&format!("{header}{}", String::from_utf8_lossy(&text)));
        }
    }

    /// A point of a sweep or a draw that ran: said only when its model called `fatal`, or when it is judged and fails a check.
    fn ran(&mut self, index: u32, values: &[(String, HostValue)], point: &PointResult) {
        let verdict = &point.verdict;
        if let Some(fatal) = verdict.fatal() {
            if self.kind == PointKind::Sweep || self.judge {
                self.say(BatchLines::failed_point(index, values, &RunCommand::fatal_line(fatal)));
            }
        } else if self.judge && !verdict.passed() {
            let why = format!("{} of {} checks failed", verdict.failed().len(), verdict.checks());
            let mut line = BatchLines::failed_point(index, values, &why).into_bytes();
            for record in verdict.failed() {
                line.push(b'\n');
                // a vector takes every write
                let _ = RecordLine::write(record, &mut line);
            }
            self.say(String::from_utf8_lossy(&line).trim_end().to_string());
        }
    }

    /// A point of a sweep or a draw that did not give its rows.
    fn stopped(&mut self, index: u32, values: &[(String, HostValue)], failure: &Failure) {
        if let Failure::Structure { values, cause } = failure
            && self.seen.insert(values.clone())
        {
            self.causes.push(cause.report());
        }
        self.say(BatchLines::failed_point(index, values, &failure.to_string()));
    }

    /// The line of a candidate. A candidate is feasible by the rule a draw passes by, and one of a yield optimization when a draw
    /// of its own passes: its line shows its yield in place of margins.
    fn candidate(&mut self, index: u32, values: &[(String, HostValue)], result: &Result<PointResult, Failure>) {
        if self.judge {
            return;
        }
        let mut unreached = 0;
        let (margins, state) = match result {
            Ok(point) => {
                unreached = point.draws_with_no_check;
                let margins = match point.yield_share {
                    Some(share) => vec![("yield".to_string(), share)],
                    None => self.shown.iter().filter_map(|name| Some((name.clone(), TargetMargin::worst(point.verdict.targets(), name)?))).collect(),
                };
                (margins, if point.is_feasible(&self.constraints) { CandidateState::Feasible } else { CandidateState::Infeasible })
            }
            Err(failure) if failure.is_refused_by_where() => (Vec::new(), CandidateState::NotSimulated(Self::code(failure))),
            Err(failure) => (Vec::new(), CandidateState::failed(failure.code().map(Code::as_str), &failure.to_string(), failure.root_cause().as_deref())),
        };
        self.say(BatchLines::candidate(index, values, &margins, &state) + &BatchLines::unreached(unreached));
    }

    /// The code of `failure`, or the stage that failed when it has none.
    fn code(failure: &Failure) -> String {
        match failure {
            Failure::Host { code, .. } => code.to_string(),
            Failure::Structure { cause, .. } => Self::code(cause),
            other => other.stage().to_string(),
        }
    }
}

impl BatchSink for BatchPrinter {
    /// One point, in the order of the points.
    fn point(&mut self, index: u32, values: &[(String, HostValue)], result: &Result<PointResult, Failure>) {
        self.finished += 1;
        if let Ok(point) = result {
            self.fast.take(index, &point.outcome);
            self.unchecked.take(point);
        }
        match (self.kind, result) {
            (PointKind::Candidates, _) => {
                // the candidate's line is the header of its records
                self.candidate(index, values, result);
                if let Ok(point) = result {
                    self.attached(None, point);
                }
            }
            (_, Ok(point)) => {
                self.attached(Some(BatchLines::point_header(index, values)), point);
                if let Some(family) = &mut self.family {
                    family.push((values.to_vec(), point.table.clone()));
                }
                self.rows += point.table.rows.len();
                self.ran(index, values, point);
            }
            (_, Err(failure)) => self.stopped(index, values, failure),
        }
    }

    /// Keeps what a cancelled batch had made for its report.
    fn interrupted(&mut self, cancelled: CancelledBatch) {
        self.cancelled = Some(cancelled);
    }
}
