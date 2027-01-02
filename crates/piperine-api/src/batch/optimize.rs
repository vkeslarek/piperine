//! `Optimize::run`: candidates run and ranked by their margins or their yield, and the report of the best.
//!
//! Data path: the varied params and their `where`s give a [`SearchSpace`], whose coordinates the search moves in; each list of
//! candidates it asks is a list of points of the batch engine (or a Monte Carlo run each, for a yield); what each run judged is
//! its [`CandidateRank`], kept with its margins in [`Candidates`] for the report. With `method = "gradient"` each candidate runs on
//! the design of the same request with every varied param among its `gradients`, and [`TargetSlopes`] ties each margin to its slope.

use std::collections::BTreeSet;
use piperine_ir::{Ir, ReservedField, ReservedStream};

use super::bounds::WhereBox;
use super::declared_targets::DeclaredTargets;
use super::design_cache::DesignCache;
use super::gradient_search::{AskedMargin, GradientSearch, MarginLine, Slopes};
use super::point::{BatchPoint, PointOutcome, StructuralValues};
use super::runner::BatchRunner;
use super::search::{CandidateRank, SearchEnd, SimplexSearch};
use super::{BatchOptions, BatchReport, BatchSink, CancelledBatch, Combine, CutPoint, Method, MonteCarlo, Objective, Optimize, OptimizeReport, OptimizeStop, PointResult};
use crate::compiled_design::CompiledDesign;
use crate::failure::Failure;
use crate::gradients::{GradientEntry, Gradients, NoGradient};
use crate::host_value::HostValue;
use crate::record::{Record, RecordField};
use crate::render_number::RenderNumber;
use crate::request::RunSpec;
use crate::session::{ParamPath, ParamTrial};
use crate::table::TableCell;
use crate::verdict::{TargetMargin, Verdict};

impl Optimize {
    /// The candidate that makes the margins of `objectives` largest while every margin of `constraints` is at least 0 and every
    /// `require` passes, searched from the values `spec` gives inside the box each `where` gives. Every candidate reaches `sink`,
    /// in order, the ones that did not run too.
    ///
    /// `P0010` for an objective or a list of params the search cannot take, before anything runs; `E0801` for a name of
    /// `objectives` or `constraints` that is no target of the design, before anything runs where the design says all its targets,
    /// and for one the first candidate that ran writes no target of; `Failure::Infeasible` when no candidate
    /// meets every constraint. When no candidate ran at all, the failure is the first one's own.
    ///
    /// With [`Method::Gradient`] also, before anything runs, `E0809` for a varied param that has no gradient and `P0010` for an
    /// analysis whose records have none; and `E0807` or `E0808` when the search comes to where a gradient does not exist.
    pub fn run(&self, design: &CompiledDesign, spec: &RunSpec, options: &BatchOptions, sink: &mut dyn BatchSink) -> Result<OptimizeReport, Failure> {
        self.refuse_yield_gradient()?;
        if self.objective != Objective::Targets {
            return Err(Optimize::refused("`objective = \"yield\"` asks the yield of a Monte Carlo run: give `mc` and `vary` too"));
        }
        if self.objectives.is_empty() {
            return Err(Optimize::refused("`objectives` is empty: an optimization makes at least one target large"));
        }
        let space = self.space(design, spec)?;
        self.refuse_undeclared(design, &space)?;
        if self.method == Method::Gradient {
            return self.run_gradient(&space, BatchCall { design, spec, options }, sink);
        }
        let mut candidates = Candidates::new(BatchCall { design, spec, options }, &space, sink);
        let searched = self.search(&space).run(&space.start(), &mut |points| candidates.judge_targets(self, points));
        let end = candidates.told_if_cancelled(searched)?;
        candidates.report(&end)
    }

    /// The search along the gradients over `space`. The design is built once more, with what it is differentiated by: that build
    /// refuses a param with no gradient, before any candidate runs.
    fn run_gradient(&self, space: &SearchSpace, call: BatchCall<'_>, sink: &mut dyn BatchSink) -> Result<OptimizeReport, Failure> {
        let spec = space.differentiated(call.design.ir(), call.spec)?;
        let design = call.design.variant(&spec)?;
        let mut candidates = Candidates::new(BatchCall { design: &design, spec: &spec, options: call.options }, space, sink);
        candidates.shown = &call.spec.streams;
        let limits = space.limits();
        let search = GradientSearch { combine: self.combine, max_iterations: self.iterations(limits.len()), limits };
        let searched = search.run(&space.start(), &mut |point| candidates.judge_slopes(self, point));
        let end = candidates.told_if_cancelled(searched)?;
        candidates.report(&end)
    }

    /// The candidate with the largest yield of `monte_carlo`, searched as [`Optimize::run`] does: each candidate is a Monte Carlo
    /// run of its own with the same seed, and so the same deviates. The draws of one candidate run at once, the candidates one
    /// after the other. `sink` gets one point per candidate, its table that of the candidate's `MonteCarloReport`.
    ///
    /// The constraints of a yield are those of `monte_carlo`: `objectives` and `constraints` here are `P0010`.
    pub fn run_yield(&self, monte_carlo: &MonteCarlo, design: &CompiledDesign, spec: &RunSpec, options: &BatchOptions, sink: &mut dyn BatchSink) -> Result<OptimizeReport, Failure> {
        self.refuse_yield_gradient()?;
        if self.objective != Objective::Yield {
            return Err(Optimize::refused("`optimize` and `mc` go together only with `objective = \"yield\"`"));
        }
        if !self.objectives.is_empty() || !self.constraints.is_empty() {
            return Err(Optimize::refused("`objective = \"yield\"` takes no `objectives` and no `constraints` in `optimize`: the constraints of a draw are those of `mc`"));
        }
        let space = self.space(design, spec)?;
        let mut candidates = Candidates::new(BatchCall { design, spec, options }, &space, sink);
        let searched = self.search(&space).run(&space.start(), &mut |points| candidates.judge_yields(monte_carlo, points));
        let end = candidates.told_if_cancelled(searched)?;
        candidates.report(&end)
    }

    /// The one score of the margins of the objectives, by `combine`: the smallest, or the sum. No number when a margin is none.
    pub(crate) fn combined(&self, margins: &[f64]) -> f64 {
        self.combine.score(margins)
    }

    /// `P0010` for the gradient of a yield: a yield counts draws, and a count has no slope.
    fn refuse_yield_gradient(&self) -> Result<(), Failure> {
        if self.method == Method::Gradient && self.objective == Objective::Yield {
            return Err(Optimize::refused("`objective = \"yield\"` counts the draws that pass, which has no gradient: `method = \"gradient\"` cannot search it, and `nelder-mead` can"));
        }
        Ok(())
    }

    /// `E0801` for a name of `objectives` or `constraints` that no instance of `design` writes a target of, before any candidate
    /// runs. A design that does not say all its targets, and a search over a param that chooses the structure, whose candidates
    /// are other designs, are judged by what the first run writes alone.
    fn refuse_undeclared(&self, design: &CompiledDesign, space: &SearchSpace) -> Result<(), Failure> {
        let start = Candidates::given(&space.values(&space.start()));
        if !StructuralValues::of(design.ir(), &start)?.is_empty() {
            return Ok(());
        }
        match DeclaredTargets::of(design.ir()) {
            Some(declared) => Candidates::refuse_unknown(self, declared.targets(), "design"),
            None => Ok(()),
        }
    }

    /// The space of `vary`. `P0010` when it is empty, names a param twice or one that is no `f64`.
    fn space(&self, design: &CompiledDesign, spec: &RunSpec) -> Result<SearchSpace, Failure> {
        if self.vary.is_empty() {
            return Err(Optimize::refused("`vary` is empty: an optimization searches at least one param"));
        }
        SearchSpace::of(&self.vary, design, spec)
    }

    /// The search over `space`.
    fn search(&self, space: &SearchSpace) -> SimplexSearch {
        let limits = space.limits();
        SimplexSearch { max_iterations: self.iterations(limits.len()), limits }
    }

    /// The bound on the iterations of a search over `params` params: the one asked, else the default.
    fn iterations(&self, params: usize) -> u32 {
        match self.max_iterations {
            0 => Optimize::default_iterations(params),
            asked => asked,
        }
    }

    /// `P0010` for a request an optimization cannot take.
    fn refused(message: &str) -> Failure {
        Failure::Host { code: "P0010", message: message.to_string() }
    }
}

impl Combine {
    /// The one score of `margins`: the smallest, or the sum. No number when a margin is none.
    pub(crate) fn score(self, margins: &[f64]) -> f64 {
        if margins.iter().any(|margin| margin.is_nan()) {
            return f64::NAN;
        }
        match self {
            Combine::WorstMargin => margins.iter().copied().fold(f64::INFINITY, f64::min),
            Combine::Sum => margins.iter().sum(),
        }
    }
}

/// The varied params as the coordinates of a search.
#[derive(Debug, Clone, PartialEq)]
struct SearchSpace {
    /// One for each param, in the order of `vary`.
    coordinates: Vec<VariedParam>,
}

impl SearchSpace {
    /// The space of `vary` around the values `spec` gives, each param one a candidate may set.
    fn of(vary: &[String], design: &CompiledDesign, spec: &RunSpec) -> Result<SearchSpace, Failure> {
        let paths = SearchSpace::paths(vary, design.ir())?;
        let trial = ParamTrial::of(design, &spec.point())?;
        let coordinate = |path: &ParamPath| match path.real_in(design.ir(), trial.params()) {
            Some(start) => {
                trial.takes(&path.label(), &HostValue::Real(start))?;
                Ok(VariedParam::new(path.label(), start, WhereBox::of(design.ir(), path)))
            }
            None if path.is_none(design.ir(), trial.params()) => Err(Optimize::refused(&format!("`vary` names `{}`, which is `none` and has no value to start from", path.label()))),
            None => Err(Optimize::refused(&format!("`vary` names `{}`, which has no value to start from", path.label()))),
        };
        Ok(SearchSpace { coordinates: paths.iter().map(coordinate).collect::<Result<_, _>>()? })
    }

    /// The params `vary` names in `ir`: `E0801` for one that is none, `P0010` for one that is no `f64` or is named twice.
    fn paths(vary: &[String], ir: &Ir) -> Result<Vec<ParamPath>, Failure> {
        let mut paths: Vec<ParamPath> = Vec::new();
        for entry in vary {
            let path = ParamPath::resolve(ir, ir.top().path(), entry)?;
            let value_type = ir.instance_at(&path.instance).and_then(|instance| instance.body().params().iter().find(|param| param.name == path.param).map(|param| param.value_type.clone()));
            if let Some(other) = value_type.filter(|_| !path.is_real(ir)) {
                return Err(Optimize::refused(&format!("`vary` names `{}`, a param of type {}: an optimization searches an `f64`", path.label(), ir.written(&other))));
            }
            if paths.contains(&path) {
                return Err(Optimize::refused(&format!("`vary` names `{}` twice", path.label())));
            }
            paths.push(path);
        }
        Ok(paths)
    }

    /// `spec` as each candidate of the gradient search runs it: no batch key, and every varied param among its `gradients`, by full
    /// path, after the ones it asks itself. The stream `checks` is among the ones it keeps, whatever it asks: the margins are read
    /// from its records. A candidate's sink sees them only when `spec` keeps them, as with every other search. `P0010` for an analysis whose records have no gradient.
    fn differentiated(&self, ir: &Ir, spec: &RunSpec) -> Result<RunSpec, Failure> {
        if !spec.analysis.gives_gradients() {
            let name = spec.analysis.name();
            return Err(Optimize::refused(&format!("`method = \"gradient\"` cannot search a `{name}` run: only the records of `op`, `dc` and `transient` have a gradient")));
        }
        let asked = spec.gradients.iter().map(|entry| Ok(ParamPath::resolve(ir, ir.top().path(), entry)?.label())).collect::<Result<Vec<String>, Failure>>()?;
        let mut request = spec.point();
        let added = self.coordinates.iter().map(|coordinate| &coordinate.label).filter(|label| !asked.contains(label));
        request.gradients.extend(added.cloned());
        let checks = ReservedStream::Checks.name();
        // no stream named is every stream kept
        if !request.streams.is_empty() && !request.streams.iter().any(|stream| stream == checks) {
            request.streams.push(checks.to_string());
        }
        Ok(request)
    }

    /// The candidate the search starts from.
    fn start(&self) -> Vec<f64> {
        self.coordinates.iter().map(|coordinate| coordinate.origin).collect()
    }

    /// The bounds of each coordinate.
    fn limits(&self) -> Vec<WhereBox> {
        self.coordinates.iter().map(VariedParam::range).collect()
    }

    /// The params `point` puts on a bound, by full path.
    fn at_bounds(&self, point: &[f64]) -> Vec<String> {
        self.coordinates.iter().zip(point).filter(|(coordinate, at)| coordinate.is_at_bound(**at)).map(|(coordinate, _)| coordinate.label.clone()).collect()
    }

    /// The params `values`, those of a candidate, put on a bound of their `where`, by full path.
    fn on_a_bound(&self, values: &[(String, f64)]) -> Vec<String> {
        let on = |(coordinate, (_, value)): &(&VariedParam, &(String, f64))| coordinate.limits.lo == Some(*value) || coordinate.limits.hi == Some(*value);
        self.coordinates.iter().zip(values).filter(on).map(|(coordinate, _)| coordinate.label.clone()).collect()
    }

    /// The value of each param at `point`, by full path.
    fn values(&self, point: &[f64]) -> Vec<(String, f64)> {
        self.coordinates.iter().zip(point).map(|(coordinate, at)| (coordinate.label.clone(), coordinate.value(*at))).collect()
    }
}

/// One varied param: how its value and its coordinate give each other. A param with both bounds goes from 0 to 1 over them; any
/// other is measured in the magnitude of its start.
#[derive(Debug, Clone, PartialEq)]
struct VariedParam {
    /// Full path of the param.
    label: String,
    /// The value the search starts from.
    start: f64,
    /// The coordinate of `start`.
    origin: f64,
    /// What the param's `where` allows.
    limits: WhereBox,
}

impl VariedParam {
    /// The slope along the coordinate of a margin whose derivative with respect to the param is `derivative`.
    fn slope(&self, derivative: f64) -> f64 {
        derivative * self.span().map_or(self.scale(), |(_, width)| width)
    }

    /// The coordinate of the param `label`, from the value `start`.
    fn new(label: String, start: f64, limits: WhereBox) -> VariedParam {
        let mut coordinate = VariedParam { label, start, origin: 0.0, limits };
        coordinate.origin = match coordinate.span() {
            Some((lo, width)) if width > 0.0 => (start - lo) / width,
            // one value alone is allowed: every coordinate gives it
            Some(_) => 0.0,
            None => start / coordinate.scale(),
        };
        coordinate
    }

    /// The lower bound and the distance to the upper one, of a param that has both.
    fn span(&self) -> Option<(f64, f64)> {
        Some((self.limits.lo?, self.limits.hi? - self.limits.lo?))
    }

    /// What one unit of an unbounded coordinate is worth: the magnitude of the start, 1 for a start at 0.
    fn scale(&self) -> f64 {
        if self.start == 0.0 { 1.0 } else { self.start.abs() }
    }

    /// The bounds in this coordinate: 0 and 1 for a param with both, the one bound in the unit of the start for one with one.
    fn range(&self) -> WhereBox {
        match self.span() {
            Some(_) => WhereBox { lo: Some(0.0), hi: Some(1.0) },
            None => WhereBox { lo: self.limits.lo.map(|lo| lo / self.scale()), hi: self.limits.hi.map(|hi| hi / self.scale()) },
        }
    }

    /// Whether the coordinate `at` is one of the bounds.
    fn is_at_bound(&self, at: f64) -> bool {
        let range = self.range();
        range.lo == Some(at) || range.hi == Some(at)
    }

    /// The value at the coordinate `at`: the start itself at the origin and a bound itself at its end, with no rounding, and never
    /// outside the bounds.
    fn value(&self, at: f64) -> f64 {
        if at == self.origin {
            return self.start;
        }
        let range = self.range();
        let end = [(range.lo, self.limits.lo), (range.hi, self.limits.hi)].into_iter().find(|(end, _)| *end == Some(at));
        if let Some(bound) = end.and_then(|(_, bound)| bound) {
            return bound;
        }
        self.limits.clip(match self.span() {
            Some((lo, width)) => lo + at * width,
            None => at * self.scale(),
        })
    }
}

/// What every candidate of one optimization runs on.
#[derive(Clone, Copy)]
struct BatchCall<'a> {
    /// The compiled design.
    design: &'a CompiledDesign,
    /// The request.
    spec: &'a RunSpec,
    /// How its points run.
    options: &'a BatchOptions,
}

/// What one candidate was judged.
#[derive(Debug, Clone, PartialEq)]
struct JudgedCandidate {
    /// The value of each varied param, by full path.
    values: Vec<(String, f64)>,
    /// Its rank.
    rank: CandidateRank,
    /// The margin of each objective, then of each constraint; none for a candidate that did not run.
    margins: Vec<(String, f64)>,
    /// In a yield search, how many of its draws reached no check.
    unreached: usize,
    /// What it misses, with how far below 0: each constraint not met, else each `require` that failed and a `fatal`.
    missed: Vec<(String, f64)>,
}

impl JudgedCandidate {
    /// What a failed `require` or a `fatal` counts for among the shortfalls of the constraints.
    const FAILED_CHECK: f64 = 1.0;

    /// A candidate that did not run, or whose run failed.
    fn failed(values: Vec<(String, f64)>) -> JudgedCandidate {
        JudgedCandidate { values, rank: CandidateRank::failed(), margins: Vec::new(), unreached: 0, missed: Vec::new() }
    }

    /// A candidate whose Monte Carlo run has the yield `share`. One no draw of which passes misses its yield, so a search that
    /// ends there found no design; its rank stays the lowest yield, below every other candidate that ran.
    fn of_yield(values: Vec<(String, f64)>, share: f64, unreached: usize) -> JudgedCandidate {
        let margins = vec![("yield".to_string(), share)];
        let missed = if share > 0.0 { Vec::new() } else { margins.clone() };
        JudgedCandidate { values, rank: CandidateRank::feasible(share), margins, unreached, missed }
    }

    /// A candidate whose run `verdict` judged, under the targets of `optimize`. A candidate with an objective or a constraint
    /// that is not finite has failed (§22.6.3 rule 7): it is never feasible and never better than another, and the error names it,
    /// the objectives together when each is finite and their sum is not.
    fn of_targets(optimize: &Optimize, values: Vec<(String, f64)>, verdict: &Verdict) -> Result<JudgedCandidate, Failure> {
        // a margin the run did not write is no number, and is never met
        let margin = |name: &String| TargetMargin::worst(verdict.targets(), name).unwrap_or(f64::NAN);
        let objectives: Vec<f64> = optimize.objectives.iter().map(margin).collect();
        let constraints: Vec<(String, f64)> = optimize.constraints.iter().map(|name| (name.clone(), margin(name))).collect();
        let mut margins: Vec<(String, f64)> = optimize.objectives.iter().cloned().zip(objectives.iter().copied()).collect();
        margins.extend(constraints.iter().cloned());
        if let Some((name, margin)) = margins.iter().find(|(_, margin)| !margin.is_finite()) {
            return Err(Failure::MarginNotFinite { target: name.clone(), margin: *margin });
        }
        let score = optimize.combined(&objectives);
        if !score.is_finite() {
            return Err(Failure::MarginNotFinite { target: optimize.objectives.join(" + "), margin: score });
        }
        let unmet: Vec<(String, f64)> = constraints.iter().filter(|(_, margin)| !TargetMargin::is_met(*margin)).cloned().collect();
        let failed_checks = verdict.requires().iter().filter(|(_, passed)| !passed).map(|(name, _)| name.as_str()).chain(verdict.fatal().map(|_| "fatal"));
        let failed_checks: Vec<(String, f64)> = failed_checks.map(|name| (name.to_string(), -JudgedCandidate::FAILED_CHECK)).collect();
        let rank = if unmet.is_empty() && failed_checks.is_empty() {
            CandidateRank::feasible(score)
        } else {
            CandidateRank::infeasible(unmet.iter().chain(&failed_checks).map(|(_, margin)| -margin).sum())
        };
        Ok(JudgedCandidate { values, rank, margins, unreached: 0, missed: if unmet.is_empty() { failed_checks } else { unmet } })
    }

    /// The end of a search whose best candidate this is, when it misses something: the most negative of what it misses.
    fn infeasible(&self) -> Option<Failure> {
        let (constraint, margin) = self.missed.iter().min_by(|(_, one), (_, other)| one.total_cmp(other))?;
        Some(Failure::Infeasible { constraint: constraint.clone(), margin: *margin, values: self.values.clone() })
    }
}

/// The candidates of one optimization: runs each list the search asks, hands every candidate to the sink and keeps what each was
/// judged.
struct Candidates<'a> {
    /// What the candidates run on.
    call: BatchCall<'a>,
    /// The params and their coordinates.
    space: &'a SearchSpace,
    /// The streams the host's request keeps, all of them when it names none: `call` may run with `checks` beside them.
    shown: &'a [String],
    /// The host's sink.
    sink: &'a mut dyn BatchSink,
    /// Every candidate so far, in order.
    judged: Vec<JudgedCandidate>,
    /// How many of them ran.
    ran: u32,
    /// The params a candidate of a yield search left at 0 in every draw.
    not_varied: BTreeSet<String>,
    /// How many of them a `where` refused.
    not_simulated: u32,
    /// Whether the names of the objectives and the constraints were held to the targets of a run.
    names_checked: bool,
    /// Why the first candidate that failed did.
    first_failure: Option<Failure>,
    /// The candidates a cancel found in the middle of their run.
    cut: Vec<CutPoint>,
}

impl<'a> Candidates<'a> {
    /// No candidate yet.
    fn new(call: BatchCall<'a>, space: &'a SearchSpace, sink: &'a mut dyn BatchSink) -> Candidates<'a> {
        Candidates { shown: &call.spec.streams, call, space, sink, judged: Vec::new(), ran: 0, not_varied: BTreeSet::new(), not_simulated: 0, names_checked: false, first_failure: None, cut: Vec::new() }
    }

    /// Runs the candidates at `points` as one batch and ranks each by the targets of `optimize`.
    fn judge_targets(&mut self, optimize: &Optimize, points: &[Vec<f64>]) -> Result<Vec<CandidateRank>, Failure> {
        self.run_targets(optimize, points, &mut |_| {})
    }

    /// Runs the candidate at `point` and gives its rank with the slope of each margin of `optimize`, or why one of them has none.
    fn judge_slopes(&mut self, optimize: &Optimize, point: &[f64]) -> Result<Result<Slopes, NoGradient>, Failure> {
        let (space, mut ran) = (self.space, None);
        let ranks = self.run_targets(optimize, &[point.to_vec()], &mut |result| ran = Some(TargetSlopes::of_run(result, space)))?;
        let rank = ranks.first().copied().ok_or_else(|| Failure::Backend("a candidate of the gradient search was not ranked".into()))?;
        // one whose margin is no number has failed, and nothing is asked of it
        let Some(slopes) = ran.filter(|_| rank != CandidateRank::failed()) else { return Ok(Ok(Slopes { rank, objectives: Vec::new(), constraints: Vec::new() })) };
        Ok(slopes?.asked(optimize, rank))
    }

    /// Runs the candidates at `points` as one batch, ranks each by the targets of `optimize` and hands what each that ran gave to
    /// `ran`, in order, before the sink has what the host's request keeps of it.
    fn run_targets(&mut self, optimize: &Optimize, points: &[Vec<f64>], ran: &mut dyn FnMut(&PointResult)) -> Result<Vec<CandidateRank>, Failure> {
        let first = self.judged.len();
        let values: Vec<Vec<(String, f64)>> = points.iter().map(|point| self.space.values(point)).collect();
        // the engine counts the points of one batch from 0; the sink sees one count over the whole search
        let mut batch = values.iter().enumerate().map(|(index, values)| BatchPoint { index: index as u32, values: Candidates::given(values) });
        let runner = BatchRunner::new(self.call.design, self.call.spec, self.call.options);
        let mut unknown = None;
        let ended = runner.run(&mut batch, &mut |outcome| {
            if unknown.is_none() {
                let values = values[outcome.index as usize].clone();
                if let Ok(result) = &outcome.result {
                    ran(result);
                }
                unknown = self.take(optimize, values, outcome).err();
            }
        });
        let cut = runner.cut().into_iter().map(|cut| CutPoint { index: first as u32 + cut.index, values: cut.values });
        self.cut.extend(cut);
        match unknown {
            Some(failure) => Err(failure),
            None => ended.map(|()| self.ranks_from(first)),
        }
    }

    /// Hands one outcome to the sink, and keeps what it was judged. `E0801` when it is the first that ran
    /// and writes no target of a name `optimize` gives. A run with a margin that is not finite reaches the sink as a failed candidate,
    /// `Failure::MarginNotFinite` naming it.
    fn take(&mut self, optimize: &Optimize, values: Vec<(String, f64)>, outcome: PointOutcome) -> Result<(), Failure> {
        let mut names = Ok(());
        let (result, judged) = match outcome.result {
            Ok(point) => {
                if !self.names_checked {
                    self.names_checked = true;
                    names = Candidates::refuse_unknown(optimize, point.verdict.targets(), "run");
                }
                match JudgedCandidate::of_targets(optimize, values.clone(), &point.verdict) {
                    Ok(candidate) => (Ok(point), Some(candidate)),
                    // an unknown name has no margin either: the request is refused for it, the point as it ran
                    Err(_) if names.is_err() => (Ok(point), None),
                    Err(failure) => (Err(failure), None),
                }
            }
            Err(failure) => (Err(failure), None),
        };
        self.hand_over(&outcome.values, result);
        names?;
        self.judged.push(judged.unwrap_or_else(|| JudgedCandidate::failed(values)));
        Ok(())
    }

    /// Takes the Monte Carlo run of each candidate at `points`, one after the other, and ranks each by its yield.
    fn judge_yields(&mut self, monte_carlo: &MonteCarlo, points: &[Vec<f64>]) -> Result<Vec<CandidateRank>, Failure> {
        let first = self.judged.len();
        for point in points {
            let values = self.space.values(point);
            let given = Candidates::given(&values);
            let (share, result) = match self.drawn(monte_carlo, &given) {
                Ok((share, point)) => (Some((share, point.draws_with_no_check)), Ok(point)),
                // a value the param's `where` refuses: the candidate is not simulated, and the search goes on
                Err(refusal) if refusal.is_refused_by_where() => (None, Err(refusal)),
                // a later candidate whose draws build nothing that can be judged has no yield; the first one refuses the search
                Err(none) if none.is_nothing_to_judge() && self.ran > 0 => (None, Err(none)),
                Err(Failure::Cancelled) => {
                    self.cut.push(CutPoint { index: self.judged.len() as u32, values: given });
                    return Err(Failure::Cancelled);
                }
                Err(failure) => return Err(failure),
            };
            self.hand_over(&given, result);
            self.judged.push(match share {
                Some((share, unreached)) => JudgedCandidate::of_yield(values, share, unreached),
                None => JudgedCandidate::failed(values),
            });
        }
        Ok(self.ranks_from(first))
    }

    /// The yield of the Monte Carlo run around the values `given`, and the point that shows it: the table of its draws. The draws
    /// are many runs, so the point has no verdict and no record of its own, and its outcome is that of a session not yet run.
    fn drawn(&mut self, monte_carlo: &MonteCarlo, given: &[(String, HostValue)]) -> Result<(f64, PointResult), Failure> {
        let point = BatchPoint { index: 0, values: given.to_vec() };
        let design = DesignCache::new(self.call.design, self.call.options).design(self.call.spec, &point)?;
        let spec = point.request_on(&design, self.call.spec)?;
        let outcome = monte_carlo.opened(&design, &spec, self.call.options)?;
        let report = monte_carlo.run_candidate(&design, &spec, self.call.options)?;
        self.not_varied.extend(report.not_varied.iter().cloned());
        let draws_with_no_check = report.draws_with_no_check;
        let Some(share) = report.yield_share else { return Err(Failure::nothing_to_judge(report.nothing_judged().unwrap_or_default())) };
        Ok((share, PointResult { table: report.table(), outcome, verdict: Verdict::new(), records: Vec::new(), yield_share: Some(share), draws_with_no_check }))
    }

    /// Hands the next candidate to the sink, with what the host's request keeps of its records, and counts it when it ran.
    fn hand_over(&mut self, given: &[(String, HostValue)], result: Result<PointResult, Failure>) {
        let result = result.map(|point| self.shown_of(point));
        self.sink.point(self.judged.len() as u32, given, &result);
        match result {
            Ok(_) => self.ran += 1,
            Err(failure) => {
                self.not_simulated += u32::from(failure.is_refused_by_where());
                if self.first_failure.is_none() {
                    self.first_failure = Some(failure);
                }
            }
        }
    }

    /// `point` without the records of `checks` the host's request does not keep, nor their gradients; one that fails the
    /// verdict stays.
    fn shown_of(&self, mut point: PointResult) -> PointResult {
        point.records.retain(|record| Verdict::fails(record) || self.shows(&record.instance, &record.stream));
        if let Some(gradients) = &mut point.outcome.gradients {
            gradients.entries.retain(|entry| self.shows(&entry.instance, &entry.stream));
        }
        point
    }

    /// Whether the host's request keeps the stream `stream` of `instance`, which the run of a candidate kept: only one of `checks` may be
    /// there for the search alone.
    fn shows(&self, instance: &str, stream: &str) -> bool {
        let is_kept = |entry: &String| entry == stream || entry.strip_suffix(stream).and_then(|path| path.strip_suffix('.')) == Some(instance);
        !ReservedStream::Checks.is(stream) || self.shown.is_empty() || self.shown.iter().any(is_kept)
    }

    /// `E0801` for a name or path of `objectives` or `constraints` that is none of `targets`, the targets of the `whole` named.
    fn refuse_unknown(optimize: &Optimize, targets: &[TargetMargin], whole: &str) -> Result<(), Failure> {
        let written: Vec<String> = targets.iter().map(TargetMargin::label).collect();
        let keys = [("objectives", &optimize.objectives), ("constraints", &optimize.constraints)];
        for (key, names) in keys {
            if let Some(name) = names.iter().find(|name| TargetMargin::worst(targets, name).is_none()) {
                let listed = if written.is_empty() { "none".to_string() } else { written.join(", ") };
                return Err(Failure::Host { code: "E0801", message: format!("`{key}` names `{name}`, which is no target of the {whole}; its targets: {listed}") });
            }
        }
        Ok(())
    }

    /// The values of a candidate as a point of a batch gives them.
    fn given(values: &[(String, f64)]) -> Vec<(String, HostValue)> {
        values.iter().map(|(path, value)| (path.clone(), HostValue::Real(*value))).collect()
    }

    /// The ranks of the candidates from the one numbered `first` on.
    fn ranks_from(&self, first: usize) -> Vec<CandidateRank> {
        self.judged[first..].iter().map(|candidate| candidate.rank).collect()
    }

    /// Whether no feasible candidate moved the objective: two or more are feasible, and each is written with one score.
    fn is_flat(&self) -> bool {
        let mut scores = self.judged.iter().filter(|candidate| candidate.rank.class == CandidateRank::FEASIBLE).map(|candidate| RenderNumber::text(&TableCell::Real(candidate.rank.score)));
        let Some(first) = scores.next() else { return false };
        let mut others = scores.peekable();
        others.peek().is_some() && others.all(|score| score == first)
    }

    /// `searched` as it is; a cancelled search first tells the sink what it made.
    fn told_if_cancelled<T>(&mut self, searched: Result<T, Failure>) -> Result<T, Failure> {
        if let Err(Failure::Cancelled) = searched {
            let report = BatchReport::Optimize(self.so_far());
            let cut = std::mem::take(&mut self.cut);
            self.sink.interrupted(CancelledBatch { report, cut });
        }
        searched
    }

    /// The report of a search that stops with the candidates judged so far: the first of the best of those that meet every
    /// constraint.
    fn so_far(&self) -> OptimizeReport {
        let feasible = self.judged.iter().rev().filter(|candidate| candidate.rank.class == CandidateRank::FEASIBLE);
        let best = feasible.max_by(|one, other| one.rank.score.total_cmp(&other.rank.score));
        let candidates = self.judged.len() as u32 - self.not_simulated;
        OptimizeReport {
            best: best.map_or_else(Vec::new, |best| best.values.clone()),
            margins: best.map_or_else(Vec::new, |best| best.margins.clone()),
            at_bounds: best.map_or_else(Vec::new, |best| self.space.on_a_bound(&best.values)),
            candidates,
            failed: candidates - self.ran,
            not_simulated: self.not_simulated,
            iterations: 0,
            stopped: OptimizeStop::Interrupted,
            draws_with_no_check: best.map_or(0, |best| best.unreached),
            not_varied: self.not_varied.iter().cloned().collect(),
        }
    }

    /// The report of a search that ended at `end`. `Failure::Infeasible` when its candidate misses a constraint, and the failure of
    /// the first candidate when none ran.
    fn report(self, end: &SearchEnd) -> Result<OptimizeReport, Failure> {
        let values = self.space.values(&end.best);
        let at_bounds = self.space.at_bounds(&end.best);
        // every candidate of the search has one place in `judged`
        let candidates = self.judged.len() as u32 - self.not_simulated;
        let failed = candidates - self.ran;
        let stopped = if end.stopped == OptimizeStop::Converged && self.is_flat() { OptimizeStop::Flat } else { end.stopped };
        let best = self.judged.into_iter().find(|candidate| candidate.values == values && candidate.rank == end.rank);
        let unjudged = || Failure::Backend("the search ended at a candidate that was not judged".into());
        let best = best.ok_or_else(unjudged)?;
        if best.rank.class == CandidateRank::FAILED {
            return Err(self.first_failure.unwrap_or_else(unjudged));
        }
        if let Some(infeasible) = best.infeasible() {
            return Err(infeasible);
        }
        Ok(OptimizeReport {
            best: best.values,
            margins: best.margins,
            at_bounds,
            candidates,
            failed,
            not_simulated: self.not_simulated,
            iterations: end.iterations,
            stopped,
            draws_with_no_check: best.unreached,
            not_varied: self.not_varied.into_iter().collect(),
        })
    }
}

/// The last margin of each target of a run with its slope along each coordinate of a search.
#[derive(Debug, Clone, PartialEq)]
struct TargetSlopes {
    /// Each target of each instance, in the order of its first record, with its slopes or why one of them does not exist. The slopes
    /// of a margin that is no number are none.
    targets: Vec<(TargetMargin, Result<Vec<f64>, NoGradient>)>,
}

impl TargetSlopes {
    /// The targets of what the run of a candidate of the gradient search gave.
    fn of_run(result: &PointResult, space: &SearchSpace) -> Result<TargetSlopes, Failure> {
        let given = result.outcome.gradients.as_ref().ok_or_else(|| Failure::Backend("a candidate of the gradient search ran with no gradients".into()))?;
        TargetSlopes::of(&result.records, given, space)
    }

    /// The targets among `records`, what the run of a candidate gave, with `given`, its gradients with respect to every param of
    /// `space`.
    ///
    /// A gradient names its record by stream, instance and field and not by the name of the target, so the two are read together:
    /// for each param, the entries of the margins are in the order of the records that hold one. A run whose entries and records do
    /// not pair is a failure, never a slope of 0.
    fn of(records: &[Record], given: &Gradients, space: &SearchSpace) -> Result<TargetSlopes, Failure> {
        let of_param = |coordinate: &VariedParam| given.entries.iter().filter(|entry| TargetSlopes::is_of_a_margin(entry) && entry.param == coordinate.label).collect::<Vec<_>>();
        let entries: Vec<Vec<&GradientEntry>> = space.coordinates.iter().map(of_param).collect();
        let mut slopes = TargetSlopes { targets: Vec::new() };
        let mut held = 0;
        for record in records.iter().filter(|record| ReservedStream::Checks.is(&record.stream)) {
            let margin = TargetSlopes::margin_of(record);
            let along = match margin {
                Some(_) => TargetSlopes::along(&entries, held, record, space)?,
                None => Ok(Vec::new()),
            };
            held += usize::from(margin.is_some());
            slopes.keep(record, margin.unwrap_or(f64::NAN), along);
        }
        match entries.iter().position(|of_param| of_param.len() != held) {
            Some(place) => Err(TargetSlopes::unpaired(&space.coordinates[place].label)),
            None => Ok(slopes),
        }
    }

    /// Whether `entry` is the derivative of the margin of a check.
    fn is_of_a_margin(entry: &GradientEntry) -> bool {
        ReservedStream::Checks.is(&entry.stream) && ReservedField::Margin.is(&entry.field)
    }

    /// The real margin `record` holds.
    fn margin_of(record: &Record) -> Option<f64> {
        record.fields.iter().find_map(|(name, field)| match field {
            RecordField::Real(margin) if ReservedField::Margin.is(name) => Some(*margin),
            _ => None,
        })
    }

    /// The text `record` holds in the field `asked`.
    fn text_of<'r>(record: &'r Record, asked: &str) -> Option<&'r str> {
        record.fields.iter().find_map(|(name, field)| match field {
            RecordField::Text(text) if name == asked => Some(text.as_str()),
            _ => None,
        })
    }

    /// The slopes of the margin of `record`, the one numbered `held` among those of its run, along each coordinate of `space`.
    fn along(entries: &[Vec<&GradientEntry>], held: usize, record: &Record, space: &SearchSpace) -> Result<Result<Vec<f64>, NoGradient>, Failure> {
        let mut slopes = Vec::with_capacity(entries.len());
        for (of_param, coordinate) in entries.iter().zip(&space.coordinates) {
            let entry = of_param.get(held).filter(|entry| entry.instance == record.instance).ok_or_else(|| TargetSlopes::unpaired(&coordinate.label))?;
            match &entry.value {
                Ok(derivative) => slopes.push(coordinate.slope(*derivative)),
                Err(missing) => return Ok(Err(missing.clone())),
            }
        }
        Ok(Ok(slopes))
    }

    /// Keeps `margin` and its slopes as the last of the target `record` writes; a check that is no target is passed over.
    fn keep(&mut self, record: &Record, margin: f64, along: Result<Vec<f64>, NoGradient>) {
        let (Some("target"), Some(name)) = (TargetSlopes::text_of(record, "kind"), TargetSlopes::text_of(record, "name")) else { return };
        match self.targets.iter_mut().find(|(kept, _)| kept.instance == record.instance && kept.name == name) {
            Some((kept, slopes)) => {
                kept.margin = margin;
                *slopes = along;
            }
            None => self.targets.push((TargetMargin { instance: record.instance.clone(), name: name.to_string(), margin }, along)),
        }
    }

    /// The slopes of the margins `optimize` asks, for a candidate of rank `rank`; why one of them does not exist, when it does not.
    fn asked(&self, optimize: &Optimize, rank: CandidateRank) -> Result<Slopes, NoGradient> {
        let margins = |names: &[String]| names.iter().map(|name| self.margin(name)).collect::<Result<Vec<AskedMargin>, NoGradient>>();
        Ok(Slopes { rank, objectives: margins(&optimize.objectives)?, constraints: margins(&optimize.constraints)? })
    }

    /// The margin asked as `name`: a line for each instance that writes it. One no instance wrote in this run is a line of no number.
    fn margin(&self, name: &str) -> Result<AskedMargin, NoGradient> {
        let meant = self.targets.iter().filter(|(target, _)| TargetMargin::worst(std::slice::from_ref(target), name).is_some());
        let mut lines = meant.map(|(target, slopes)| Ok(MarginLine { value: target.margin, slopes: slopes.clone()? })).collect::<Result<Vec<MarginLine>, NoGradient>>()?;
        if lines.is_empty() {
            lines.push(MarginLine { value: f64::NAN, slopes: Vec::new() });
        }
        Ok(AskedMargin { lines })
    }

    /// The failure of a run whose gradients with respect to `param` are not those of its margins.
    fn unpaired(param: &str) -> Failure {
        Failure::Backend(format!("the gradients with respect to `{param}` do not pair with the margins of the run"))
    }
}

#[cfg(test)]
mod tests {
    use super::{JudgedCandidate, SearchSpace, TargetSlopes, VariedParam};
    use crate::batch::bounds::WhereBox;
    use crate::batch::search::CandidateRank;
    use crate::batch::{Combine, Method, Objective, Optimize};
    use crate::failure::Failure;
    use crate::gradients::{GradientEntry, Gradients, NoGradient};
    use crate::record::{Record, RecordField};
    use crate::verdict::Verdict;

    /// An optimization of the targets `gain` and `speed` under the constraint `area`, and what a run judged of it.
    struct Judging;

    impl Judging {
        /// The optimization, its objectives combined by `combine`.
        fn optimize(combine: Combine) -> Optimize {
            Optimize {
                vary: vec!["r".into()],
                objectives: vec!["gain".into(), "speed".into()],
                constraints: vec!["area".into()],
                combine,
                method: Method::NelderMead,
                objective: Objective::Targets,
                max_iterations: 0,
            }
        }

        /// A record of the stream `stream`.
        fn record(stream: &str, fields: Vec<(&str, RecordField)>) -> Record {
            let fields = fields.into_iter().map(|(name, field)| (name.to_string(), field)).collect();
            Record { time: Some(1e-6), point: None, microstep: 0, instance: "Top".into(), stream: stream.into(), fields, iteration: None, analysis: None }
        }

        /// A target of margin `margin`.
        fn target(name: &str, margin: f64) -> Record {
            Judging::record("checks", vec![("kind", RecordField::Text("target".into())), ("name", RecordField::Text(name.into())), ("margin", RecordField::Real(margin))])
        }

        /// A `require` that failed.
        fn failed_require(name: &str) -> Record {
            Judging::record("checks", vec![("kind", RecordField::Text("require".into())), ("name", RecordField::Text(name.into())), ("pass", RecordField::Bool(false))])
        }

        /// The candidate `Top.r = 1` whose run wrote the margins 0.5 and -0.25, the constraint `area` and `others`.
        fn candidate(area: f64, others: Vec<Record>) -> JudgedCandidate {
            Judging::judged(area, others).unwrap_or_else(|name| panic!("the margin of `{name}` is not finite"))
        }

        /// [`Judging::candidate`], or the name of the margin that is not finite.
        fn judged(area: f64, others: Vec<Record>) -> Result<JudgedCandidate, String> {
            let mut records = vec![Judging::target("gain", 0.5), Judging::target("speed", -0.25), Judging::target("area", area)];
            records.extend(others);
            JudgedCandidate::of_targets(&Judging::optimize(Combine::WorstMargin), vec![("Top.r".into(), 1.0)], &Verdict::judge(&records)).map_err(|failure| match failure {
                Failure::MarginNotFinite { target, .. } => target,
                other => panic!("{other}"),
            })
        }

        /// `record` as the instance `instance` writes it.
        fn of_instance(instance: &str, record: Record) -> Record {
            Record { instance: instance.into(), ..record }
        }

        /// The space of the one param `Top.r`, from 0 to 10 and so ten times as steep in its coordinate.
        fn space() -> SearchSpace {
            SearchSpace { coordinates: vec![VariedParam::new("Top.r".into(), 5.0, WhereBox { lo: Some(0.0), hi: Some(10.0) })] }
        }

        /// The derivative `value` with respect to `Top.r` of the margin of a check of `instance`.
        fn entry(instance: &str, value: Result<f64, NoGradient>) -> GradientEntry {
            GradientEntry { stream: "checks".into(), instance: instance.into(), time: Some(1e-6), point: None, field: "margin".into(), param: "Top.r".into(), value }
        }

        /// The constraint and the margin the end at `candidate` names.
        fn missed(candidate: &JudgedCandidate) -> Option<(String, f64)> {
            match candidate.infeasible() {
                Some(Failure::Infeasible { constraint, margin, .. }) => Some((constraint, margin)),
                _ => None,
            }
        }
    }

    #[test]
    fn smo09_ac2_sum_adds_the_objective_margins() {
        assert_eq!(Judging::optimize(Combine::WorstMargin).combined(&[0.5, -0.25]), -0.25);
        assert_eq!(Judging::optimize(Combine::Sum).combined(&[0.5, -0.25]), 0.25);
        // a margin that is no number is not passed over
        for combine in [Combine::WorstMargin, Combine::Sum] {
            assert!(Judging::optimize(combine).combined(&[f64::NAN, 0.5]).is_nan(), "{combine:?}");
        }
    }

    #[test]
    fn each_target_has_the_slope_of_its_last_record() {
        // `gain` of two instances, a `require` with no margin between them, and `speed`; then `gain` of the first again
        let written = [
            Judging::of_instance("Top.a", Judging::target("gain", 0.5)),
            Judging::of_instance("Top.a", Judging::failed_require("window")),
            Judging::of_instance("Top.b", Judging::target("gain", 0.25)),
            Judging::of_instance("Top.b", Judging::target("speed", 1.0)),
            Judging::of_instance("Top.a", Judging::target("gain", 0.75)),
        ];
        let touch = NoGradient::EventAppears { event: "Top.b.over".into() };
        // entries of another field, stream or param are no slope of a margin
        let others = [
            GradientEntry { field: "peak".into(), ..Judging::entry("Top.a", Ok(9.0)) },
            GradientEntry { stream: "trip".into(), ..Judging::entry("Top.a", Ok(9.0)) },
            GradientEntry { param: "Top.c".into(), ..Judging::entry("Top.a", Ok(9.0)) },
        ];
        let margins = [Judging::entry("Top.a", Ok(1.0)), Judging::entry("Top.b", Ok(2.0)), Judging::entry("Top.b", Err(touch.clone())), Judging::entry("Top.a", Ok(3.0))];
        let given = Gradients { entries: others.into_iter().chain(margins).collect(), signal_columns: Vec::new(), signal_params: Vec::new() };
        let slopes = TargetSlopes::of(&written, &given, &Judging::space()).unwrap_or_else(|f| panic!("{f}"));

        let lines = |name: &str| slopes.margin(name).map(|margin| margin.lines.into_iter().map(|line| (line.value, line.slopes)).collect::<Vec<_>>());
        assert_eq!(lines("gain"), Ok(vec![(0.75, vec![30.0]), (0.25, vec![20.0])]));
        assert_eq!(lines("b.gain"), Ok(vec![(0.25, vec![20.0])]));
        // the missing one is the answer to its own name alone
        assert_eq!(lines("speed"), Err(touch));
        assert!(lines("power").is_ok_and(|lines| lines.len() == 1 && lines[0].0.is_nan()), "a target no instance wrote is no number");
    }

    #[test]
    fn entries_that_do_not_pair_with_the_margins_are_a_failure() {
        let written = [Judging::of_instance("Top.a", Judging::target("gain", 0.5)), Judging::of_instance("Top.b", Judging::target("gain", 0.25))];
        let (first, second) = (Judging::entry("Top.a", Ok(1.0)), Judging::entry("Top.b", Ok(2.0)));
        let cases = [vec![], vec![first.clone()], vec![second.clone(), first.clone()], vec![first.clone(), second.clone(), second]];
        for entries in cases {
            let given = Gradients { entries, signal_columns: Vec::new(), signal_params: Vec::new() };
            let paired = TargetSlopes::of(&written, &given, &Judging::space());
            assert!(matches!(&paired, Err(Failure::Backend(message)) if message.contains("`Top.r`")), "{paired:?}");
        }
    }

    #[test]
    fn a_slope_is_measured_in_the_unit_of_its_coordinate() {
        // a box of 0 to 10 is one unit long; with one bound the unit is the magnitude of the start, and 1 for a start at 0
        assert_eq!(Judging::space().coordinates[0].slope(3.0), 30.0);
        assert_eq!(VariedParam::new("Top.r".into(), -4.0, WhereBox { lo: Some(-6.0), hi: None }).slope(3.0), 12.0);
        assert_eq!(VariedParam::new("Top.r".into(), 0.0, WhereBox::default()).slope(3.0), 3.0);
    }

    #[test]
    fn smo12_a_candidate_is_ranked_by_what_it_misses_before_what_it_reaches() {
        let met = Judging::candidate(0.0, Vec::new());
        assert_eq!(met.rank, CandidateRank { class: 2, score: -0.25 });
        assert_eq!(met.margins, [("gain".to_string(), 0.5), ("speed".to_string(), -0.25), ("area".to_string(), 0.0)]);
        assert_eq!(Judging::missed(&met), None);

        let small = Judging::candidate(-0.5, Vec::new());
        assert_eq!(small.rank, CandidateRank { class: 1, score: -0.5 });
        assert_eq!(Judging::missed(&small), Some(("area".to_string(), -0.5)));

        // a failed `require` and a `fatal` count 1 each, and are named only when every constraint is met
        let fatal = Judging::record("sim", vec![("failed", RecordField::Bool(true)), ("msg", RecordField::Text("stop".into()))]);
        let broken = Judging::candidate(-0.5, vec![Judging::failed_require("window"), fatal.clone()]);
        assert_eq!(broken.rank, CandidateRank { class: 1, score: -2.5 });
        assert_eq!(Judging::missed(&broken), Some(("area".to_string(), -0.5)));
        assert_eq!(Judging::missed(&Judging::candidate(0.1, vec![Judging::failed_require("window")])), Some(("window".to_string(), -1.0)));
        assert_eq!(Judging::missed(&Judging::candidate(0.1, vec![fatal])), Some(("fatal".to_string(), -1.0)));

        // a candidate with a margin that is not finite (§22.6.3 rule 7) has failed, so it is below every candidate that ran; it was ranked
        // infeasible before, above the ones that failed (the coordinator's ruling on finding C1 of the correctness review)
        for margin in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(Judging::judged(margin, Vec::new()).err(), Some("area".to_string()), "{margin}");
        }
    }

    #[test]
    fn smo10_a_coordinate_gives_its_start_exactly_and_stays_in_its_box() {
        // `lo + t * (hi - lo)` rounds the start 2000 to 2000.0000000000002
        let boxed = VariedParam::new("Top.r".into(), 2e3, WhereBox { lo: Some(100.0), hi: Some(1e5) });
        assert_eq!([boxed.origin, 0.0, 1.0].map(|at| boxed.value(at)), [2e3, 100.0, 1e5]);
        // with one bound or none, the unit is the magnitude of the start
        let above = VariedParam::new("Top.r".into(), -4.0, WhereBox { lo: Some(-6.0), hi: None });
        assert_eq!((above.origin, above.span()), (-1.0, None));
        assert_eq!([-1.0, -0.5, -9.0].map(|at| above.value(at)), [-4.0, -2.0, -6.0]);
        assert_eq!(above.range(), WhereBox { lo: Some(-1.5), hi: None });
        // a bound is known as one, on either kind
        assert_eq!([0.0, 0.5, 1.0].map(|at| boxed.is_at_bound(at)), [true, false, true]);
        assert_eq!([-1.5, -1.0].map(|at| above.is_at_bound(at)), [true, false]);
        assert_eq!(above.value(-1.5), -6.0);
        let zero = VariedParam::new("Top.r".into(), 0.0, WhereBox::default());
        assert_eq!([0.0, 0.05].map(|at| zero.value(at)), [0.0, 0.05]);
        // a `where` that allows one value alone
        let fixed = VariedParam::new("Top.r".into(), 3.0, WhereBox { lo: Some(3.0), hi: Some(3.0) });
        assert_eq!([0.0, 0.05, 1.0].map(|at| fixed.value(at)), [3.0; 3]);
    }
}
