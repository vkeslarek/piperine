//! `MonteCarlo::run`: the draws run and judged, the yield, and the report as a table.
//!
//! The means are read from the params of the request, which no `where` judges yet; each draw is one point of the batch engine, its values
//! those of [`VaryTargets::draw`]. A draw's table goes to the sink and is dropped: the report keeps margins and verdicts.

use std::cell::Cell;

use super::design_cache::DesignCache;
use super::generator::DrawGenerator;
use super::point::{BatchPoint, PointOutcome};
use super::runner::BatchRunner;
use super::vary::VaryTargets;
use super::{CancelledBatch, BatchOptions, BatchReport, BatchSink, CheckVerdict, DrawOutcome, DrawResult, MonteCarlo, MonteCarloReport};
use crate::compiled_design::CompiledDesign;
use crate::failure::Failure;
use crate::verdict::Verdict;
use crate::host_value::HostValue;
use crate::outcome::RunOutcome;
use crate::request::{PointLimit, RunSpec};
use crate::session::ParamTrial;
use crate::table::{Table, TableCell};
use crate::verdict::TargetMargin;

impl MonteCarlo {
    /// The `draws` points of `spec` on `design`, each with every param of `vary` drawn anew, handed to `sink` in order.
    ///
    /// `P0010` for no draw, for more than the limit and for no `vary` entry, `E0801` for an entry that names no param and for a name of `constraints`
    /// the first draw that ran writes no target of. A draw that fails is its own outcome, and the run goes on. A run of which
    /// draws ran and none judged anything ([`DrawResult::judged`]) has no yield: [`Failure::nothing_judged`], after the sink
    /// has had every draw.
    pub fn run(&self, design: &CompiledDesign, spec: &RunSpec, options: &BatchOptions, sink: &mut dyn BatchSink) -> Result<MonteCarloReport, Failure> {
        self.refuse_draws()?;
        let targets = self.targets(design, spec)?;
        let generator = DrawGenerator::new(self.seed);
        let stopped = Cell::new(false);
        let mut draws = DrawList::of(&self.constraints);
        let mut fault = None;
        let mut points = (0..self.draws).take_while(|_| !stopped.get()).map(|index| MonteCarlo::point(&targets, &generator, index));
        let runner = BatchRunner::new(design, spec, options);
        let ran = runner.run(&mut points, &mut |outcome| {
            if stopped.get() {
                return;
            }
            sink.point(outcome.index, &outcome.values, &outcome.shown());
            if let Err(failure) = draws.push(outcome) {
                fault = Some(failure);
                stopped.set(true);
            }
        });
        if let Err(Failure::Cancelled) = ran {
            // the yield is of the draws that finished
            let finished = u32::try_from(draws.draws.len()).unwrap_or(self.draws).max(1);
            let report = BatchReport::MonteCarlo(draws.report(finished));
            sink.interrupted(CancelledBatch { report, cut: runner.cut() });
            return Err(Failure::Cancelled);
        }
        ran?;
        if let Some(failure) = fault {
            return Err(failure);
        }
        let report = draws.report(self.draws);
        match report.judged_nothing() {
            true => Err(Failure::nothing_judged()),
            false => Ok(report),
        }
    }

    /// What the first draw that opens gives beside its table before it runs, or the refusal of the first draw when none does:
    /// a point of a sweep and a candidate whose own values a `where` refuses are not simulated, and only the draws tell, for
    /// each gives its params values of its own.
    pub(crate) fn opened(&self, design: &CompiledDesign, spec: &RunSpec, options: &BatchOptions) -> Result<RunOutcome, Failure> {
        self.refuse_draws()?;
        let targets = self.targets(design, spec)?;
        let generator = DrawGenerator::new(self.seed);
        let mut designs = DesignCache::new(design, options);
        let mut first = None;
        for index in 0..self.draws {
            let point = MonteCarlo::point(&targets, &generator, index);
            let opened = designs.design(spec, &point).and_then(|design| point.session(&design, spec, options.cancel.as_ref()));
            match opened {
                Ok(session) => return Ok(session.outcome().clone()),
                Err(Failure::Cancelled) => return Err(Failure::Cancelled),
                Err(failure) => first = first.or(Some(failure)),
            }
        }
        Err(first.unwrap_or_else(|| Failure::Backend("a Monte Carlo run of no draw opens nothing".to_string())))
    }

    /// Draw `index` of `targets` as a point of the batch.
    fn point(targets: &VaryTargets, generator: &DrawGenerator, index: u32) -> BatchPoint {
        let values = targets.draw(generator, index).into_iter().map(|(path, value)| (path, HostValue::Real(value))).collect();
        BatchPoint { index, values }
    }

    /// `P0010` for a run that draws nothing, or more than the limit: the report keeps one outcome for each draw.
    fn refuse_draws(&self) -> Result<(), Failure> {
        if usize::try_from(self.draws).map_or(true, |draws| draws > PointLimit::MOST) {
            let message = format!("`draws` {} gives more than {} points", self.draws, PointLimit::MOST);
            return Err(Failure::Host { code: "P0010", message });
        }
        let fault = match (self.draws, self.vary.is_empty()) {
            (0, _) => "`draws` is 0: a Monte Carlo run draws at least once",
            (_, true) => "`vary` is empty: a Monte Carlo run draws at least one param",
            _ => return Ok(()),
        };
        Err(Failure::Host { code: "P0010", message: fault.to_string() })
    }

    /// What `vary` names in `design`, around the values `spec` gives, each param one a draw may set.
    fn targets(&self, design: &CompiledDesign, spec: &RunSpec) -> Result<VaryTargets, Failure> {
        let trial = ParamTrial::of(design, &spec.point())?;
        let ir = design.ir();
        let targets = VaryTargets::of(&self.vary, ir, ir.top().path(), trial.params())?;
        targets.refuse_unwritten(&trial)?;
        Ok(targets)
    }
}

/// The outcomes of the draws of a run, as they arrive in order.
struct DrawList<'a> {
    /// The targets a passing draw meets.
    constraints: &'a [String],
    /// Every draw so far.
    draws: Vec<DrawOutcome>,
    /// Whether a draw that ran has shown the run's targets.
    judged: bool,
}

impl<'a> DrawList<'a> {
    /// No draw yet.
    fn of(constraints: &'a [String]) -> DrawList<'a> {
        DrawList { constraints, draws: Vec::new(), judged: false }
    }

    /// Keeps what `outcome` judged and drops its table. `E0801` when it is the first draw that ran and writes no target of a
    /// name of the constraints.
    fn push(&mut self, outcome: PointOutcome) -> Result<(), Failure> {
        let values = outcome
            .values
            .into_iter()
            .filter_map(|(path, value)| match value {
                HostValue::Real(real) => Some((path, real)),
                _ => None,
            })
            .collect();
        let constrained = !self.constraints.is_empty();
        let result = outcome.result.map(|run| {
            let result = DrawResult::of(&run.verdict);
            DrawResult { judged: result.judged || constrained, ..result }
        });
        if let Ok(judged) = &result
            && !self.judged
        {
            self.judged = true;
            if let Some(unwritten) = self.constraints.iter().find(|name| TargetMargin::worst(&judged.targets, name).is_none()) {
                let message = format!("the constraint `{unwritten}` is no target of the run: no instance writes a `target` of that name or path");
                return Err(Failure::Host { code: "E0801", message });
            }
        }
        self.draws.push(DrawOutcome { index: outcome.index, values, result });
        Ok(())
    }

    /// The report of a run of `asked` draws.
    fn report(self, asked: u32) -> MonteCarloReport {
        let passing = self.draws.iter().filter(|draw| draw.passed(self.constraints)).count();
        MonteCarloReport { yield_share: passing as f64 / f64::from(asked), draws: self.draws }
    }
}

impl DrawOutcome {
    /// Whether the draw ran and judged nothing: it wrote no `require` and no `target`, called no `fatal` and its run names no
    /// constraint.
    pub fn judged_nothing(&self) -> bool {
        self.result.as_ref().is_ok_and(|result| !result.judged)
    }

    /// Whether the draw ran, judged something, every `require` passed, no `fatal` was called and every name of `constraints` has a margin that
    /// meets it ([`TargetMargin::is_met`]). A bare name that several instances write is the worst of theirs, and a path names one ([`TargetMargin::worst`]).
    pub fn passed(&self, constraints: &[String]) -> bool {
        self.result.as_ref().is_ok_and(|result| (result.judged || !constraints.is_empty()) && result.passed(constraints))
    }
}

impl DrawResult {
    /// What `verdict` judged, as a draw keeps it.
    pub(crate) fn of(verdict: &Verdict) -> DrawResult {
        DrawResult {
            targets: verdict.targets().to_vec(),
            requires: verdict.requires().iter().map(|(name, passed)| (name.clone(), if *passed { CheckVerdict::Pass } else { CheckVerdict::Fail })).collect(),
            fatal: verdict.fatal().is_some(),
            judged: !verdict.requires().is_empty() || !verdict.targets().is_empty() || verdict.fatal().is_some(),
        }
    }

    /// Whether every `require` passed, no `fatal` was called and every name of `constraints` has a margin that meets it.
    pub(crate) fn passed(&self, constraints: &[String]) -> bool {
        !self.fatal
            && self.requires.iter().all(|(_, verdict)| *verdict == CheckVerdict::Pass)
            && constraints.iter().all(|name| TargetMargin::worst(&self.targets, name).is_some_and(TargetMargin::is_met))
    }
}

impl MonteCarloReport {
    /// One row per draw: `draw`, each varied param, each target by its full path and each `require` (a flag). A cell of what a draw did not
    /// judge, the whole of them for one that failed, is absent.
    pub fn table(&self) -> Table {
        let params: Vec<&str> = self.draws.first().map_or_else(Vec::new, |draw| draw.values.iter().map(|(path, _)| path.as_str()).collect());
        let mut targets: Vec<String> = Vec::new();
        let mut requires: Vec<&str> = Vec::new();
        for result in self.draws.iter().filter_map(|draw| draw.result.as_ref().ok()) {
            for label in result.targets.iter().map(TargetMargin::label) {
                if !targets.contains(&label) {
                    targets.push(label);
                }
            }
            for (name, _) in &result.requires {
                if !requires.contains(&name.as_str()) {
                    requires.push(name);
                }
            }
        }
        let columns = std::iter::once("draw").chain(params.iter().copied()).chain(targets.iter().map(String::as_str)).chain(requires.iter().copied()).map(str::to_string).collect();
        let rows = self
            .draws
            .iter()
            .map(|draw| {
                let result = draw.result.as_ref().ok();
                let mut row = vec![TableCell::Integer(i128::from(draw.index))];
                row.extend(draw.values.iter().map(|(_, value)| TableCell::Real(*value)));
                row.extend(targets.iter().map(|label| {
                    let target = result.and_then(|result| result.targets.iter().find(|target| target.label() == *label));
                    target.map_or(TableCell::Absent, |target| TableCell::Real(target.margin))
                }));
                row.extend(requires.iter().map(|name| {
                    let verdict = result.and_then(|result| result.requires.iter().find(|(require, _)| require == name));
                    verdict.map_or(TableCell::Absent, |(_, verdict)| TableCell::Bool(*verdict == CheckVerdict::Pass))
                }));
                row
            })
            .collect();
        Table::new(columns, rows)
    }

    /// Whether draws ran and none of them judged anything, so that there is no share of them to give.
    fn judged_nothing(&self) -> bool {
        let mut ran = self.draws.iter().filter_map(|draw| draw.result.as_ref().ok()).peekable();
        ran.peek().is_some() && ran.all(|result| !result.judged)
    }

    /// Whether every draw ran and judged something, with no failing `require` and no `fatal`. A target only reports (X3).
    pub fn passed(&self) -> bool {
        self.draws.iter().all(|draw| draw.passed(&[]))
    }
}
