//! `MonteCarlo::run`: the draws run and judged, the yield, and the report as a table.
//!
//! The means are read from a session of the request that never runs; each draw is one point of the batch engine, its values
//! those of [`VaryTargets::draw`]. A draw's table goes to the sink and is dropped: the report keeps margins and verdicts.

use std::cell::Cell;

use super::generator::DrawGenerator;
use super::point::{BatchPoint, PointOutcome};
use super::runner::BatchRunner;
use super::vary::VaryTargets;
use super::{BatchOptions, BatchSink, CheckVerdict, DrawOutcome, DrawResult, MonteCarlo, MonteCarloReport};
use crate::compiled_design::CompiledDesign;
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::request::RunSpec;
use crate::table::{Table, TableCell};

impl MonteCarlo {
    /// The `draws` points of `spec` on `design`, each with every param of `vary` drawn anew, handed to `sink` in order.
    ///
    /// `P0010` for no draw and for no `vary` entry, `E0801` for an entry that names no param and for a name of `constraints`
    /// the first draw that ran writes no target of. A draw that fails is its own outcome, and the run goes on.
    pub fn run(&self, design: &CompiledDesign, spec: &RunSpec, options: &BatchOptions, sink: &mut dyn BatchSink) -> Result<MonteCarloReport, Failure> {
        self.refuse_empty()?;
        let targets = self.targets(design, spec)?;
        let generator = DrawGenerator::new(self.seed);
        let stopped = Cell::new(false);
        let mut draws = DrawList::of(&self.constraints);
        let mut fault = None;
        let mut points = (0..self.draws).take_while(|_| !stopped.get()).map(|index| {
            let values = targets.draw(&generator, index).into_iter().map(|(path, value)| (path, HostValue::Real(value))).collect();
            BatchPoint { index, values }
        });
        BatchRunner::new(design, spec, options).run(&mut points, &mut |outcome| {
            if stopped.get() {
                return;
            }
            sink.point(outcome.index, &outcome.values, &outcome.shown());
            if let Err(failure) = draws.push(outcome) {
                fault = Some(failure);
                stopped.set(true);
            }
        })?;
        match fault {
            Some(failure) => Err(failure),
            None => Ok(draws.report(self.draws)),
        }
    }

    /// `P0010` for a run that draws nothing.
    fn refuse_empty(&self) -> Result<(), Failure> {
        let fault = match (self.draws, self.vary.is_empty()) {
            (0, _) => "`draws` is 0: a Monte Carlo run draws at least once",
            (_, true) => "`vary` is empty: a Monte Carlo run draws at least one param",
            _ => return Ok(()),
        };
        Err(Failure::Host { code: "P0010", message: fault.to_string() })
    }

    /// What `vary` names in `design`, around the values `spec` gives: those of the param table of a session that never runs.
    fn targets(&self, design: &CompiledDesign, spec: &RunSpec) -> Result<VaryTargets, Failure> {
        let session = design.session(&spec.point())?;
        let ir = session.ir();
        VaryTargets::of(&self.vary, ir, ir.top().path(), &session.params)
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
        let result = outcome.result.map(|run| DrawResult {
            targets: run.verdict.targets().to_vec(),
            requires: run.verdict.requires().iter().map(|(name, passed)| (name.clone(), if *passed { CheckVerdict::Pass } else { CheckVerdict::Fail })).collect(),
            fatal: run.verdict.fatal().is_some(),
        });
        if let Ok(judged) = &result
            && !self.judged
        {
            self.judged = true;
            if let Some(unwritten) = self.constraints.iter().find(|name| !judged.targets.iter().any(|(target, _)| target == *name)) {
                let message = format!("the constraint `{unwritten}` is no target of the run: it writes no `target` of that name");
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
    /// Whether the draw ran, every `require` passed, no `fatal` was called and every name of `constraints` has a margin at or
    /// above 0.
    pub fn passed(&self, constraints: &[String]) -> bool {
        let Ok(result) = &self.result else { return false };
        !result.fatal
            && result.requires.iter().all(|(_, verdict)| *verdict == CheckVerdict::Pass)
            && constraints.iter().all(|name| result.targets.iter().any(|(target, margin)| target == name && *margin >= 0.0))
    }
}

impl MonteCarloReport {
    /// One row per draw: `draw`, each varied param, each target and each `require` (a flag). A cell of what a draw did not
    /// judge, the whole of them for one that failed, is absent.
    pub fn table(&self) -> Table {
        let params: Vec<&str> = self.draws.first().map_or_else(Vec::new, |draw| draw.values.iter().map(|(path, _)| path.as_str()).collect());
        let mut targets: Vec<&str> = Vec::new();
        let mut requires: Vec<&str> = Vec::new();
        for result in self.draws.iter().filter_map(|draw| draw.result.as_ref().ok()) {
            for (name, _) in &result.targets {
                if !targets.contains(&name.as_str()) {
                    targets.push(name);
                }
            }
            for (name, _) in &result.requires {
                if !requires.contains(&name.as_str()) {
                    requires.push(name);
                }
            }
        }
        let columns = std::iter::once("draw").chain(params.iter().copied()).chain(targets.iter().copied()).chain(requires.iter().copied()).map(str::to_string).collect();
        let rows = self
            .draws
            .iter()
            .map(|draw| {
                let result = draw.result.as_ref().ok();
                let mut row = vec![TableCell::Integer(i128::from(draw.index))];
                row.extend(draw.values.iter().map(|(_, value)| TableCell::Real(*value)));
                row.extend(targets.iter().map(|name| {
                    let margin = result.and_then(|result| result.targets.iter().find(|(target, _)| target == name));
                    margin.map_or(TableCell::Absent, |(_, margin)| TableCell::Real(*margin))
                }));
                row.extend(requires.iter().map(|name| {
                    let verdict = result.and_then(|result| result.requires.iter().find(|(require, _)| require == name));
                    verdict.map_or(TableCell::Absent, |(_, verdict)| TableCell::Bool(*verdict == CheckVerdict::Pass))
                }));
                row
            })
            .collect();
        Table { columns, rows }
    }

    /// Whether every draw ran, with no failing `require` and no `fatal`. A target only reports (X3).
    pub fn passed(&self) -> bool {
        self.draws.iter().all(|draw| draw.passed(&[]))
    }
}
