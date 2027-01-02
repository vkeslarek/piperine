//! The search of an optimization along the gradients of its margins: sequential linear programs in a trust region, over the
//! coordinates, the box and the ranks of the simplex search.
//!
//! At the best candidate so far every margin is a line, or the smallest of a few. The program asks the highest score those lines
//! promise within the region, every constraint met; when no step of the region meets them all, the smallest sum of what they miss,
//! which is what an infeasible candidate is ranked by. The candidate the program gives is run. A better one becomes the place of the
//! next lines, and the region doubles when it kept most of the promise and halves when it did not; a worse one, or one with no
//! gradient, halves the region. The search ends when the region is as small as a simplex that has come together.
//!
//! A line promises too much of a constraint whose margin bends down, and a step to the edge of such a line lands outside: from a
//! place on the edge every step would. So a constraint is asked to keep, over 0, a reserve taken from what it last fell short of its
//! line by, which falls with the square of the region as the bend does.
//!
//! What is found may be a local optimum, as with the simplex search.

use std::iter::repeat_n;

use super::bounds::WhereBox;
use super::linear_program::LinearProgram;
use super::search::{CandidateRank, SearchEnd};
use super::{Combine, OptimizeStop};
use crate::failure::Failure;
use crate::gradients::NoGradient;

/// A margin of one instance near a candidate: its value there and its slope along each coordinate.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MarginLine {
    /// The margin at the candidate.
    pub(crate) value: f64,
    /// The slope along each coordinate.
    pub(crate) slopes: Vec<f64>,
}

impl MarginLine {
    /// The margin the line gives a step away.
    fn at(&self, step: &[f64]) -> f64 {
        self.value + self.slopes.iter().zip(step).map(|(slope, moved)| slope * moved).sum::<f64>()
    }

    /// The most the line changes when no coordinate moves by more than `region`.
    fn reach(&self, region: f64) -> f64 {
        self.steepness() * region
    }

    /// The sum of the magnitudes of the slopes.
    fn steepness(&self) -> f64 {
        self.slopes.iter().map(|slope| slope.abs()).sum()
    }

    /// Whether the value and every slope are finite numbers.
    fn is_number(&self) -> bool {
        self.value.is_finite() && self.slopes.iter().all(|slope| slope.is_finite())
    }

    /// The coefficients of `coefficient * extra - slopes * step`, `extra` the variable at `place` among the `extras` after the steps.
    fn row(&self, extras: usize, place: usize, coefficient: f64) -> Vec<f64> {
        let mut row: Vec<f64> = self.slopes.iter().map(|slope| -slope).chain(repeat_n(0.0, extras)).collect();
        if let Some(entry) = row.get_mut(self.slopes.len() + place) {
            *entry = coefficient;
        }
        row
    }
}

/// The margin one name asks: the smallest of the lines of the instances that write it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AskedMargin {
    /// The line of each instance, in the order of their first records.
    pub(crate) lines: Vec<MarginLine>,
}

impl AskedMargin {
    /// The margin the lines give a step away.
    fn at(&self, step: &[f64]) -> f64 {
        self.lines.iter().map(|line| line.at(step)).fold(f64::INFINITY, f64::min)
    }
}

/// What one candidate gave: its rank, and each margin with its slope along every coordinate.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Slopes {
    /// How good the candidate is.
    pub(crate) rank: CandidateRank,
    /// Each objective. Empty for a candidate that did not run.
    pub(crate) objectives: Vec<AskedMargin>,
    /// Each constraint.
    pub(crate) constraints: Vec<AskedMargin>,
}

impl Slopes {
    /// Whether the candidate ran and each of its lines is made of numbers, so that a program can be made of them.
    fn is_followed(&self) -> bool {
        self.rank.class != CandidateRank::FAILED && self.objectives.iter().chain(&self.constraints).flat_map(|margin| &margin.lines).all(MarginLine::is_number)
    }

    /// The lines of the constraints, in order.
    fn constraint_lines(&self) -> impl Iterator<Item = &MarginLine> {
        self.constraints.iter().flat_map(|margin| &margin.lines)
    }

    /// Whether the score has no slope here: the slopes of the worst line of each objective that makes the score add to 0. A
    /// search that could not leave such a place knows nothing of what is around it, a least as much as a most.
    fn is_level(&self, combine: Combine) -> bool {
        let worst = |margin: &AskedMargin| margin.lines.iter().min_by(|one, other| one.value.total_cmp(&other.value)).cloned();
        let mut scoring: Vec<MarginLine> = self.objectives.iter().filter_map(worst).collect();
        if combine == Combine::WorstMargin {
            scoring.sort_by(|one, other| one.value.total_cmp(&other.value));
            let least = scoring.first().map(|line| line.value);
            // any of the least margins that does not move holds the score where it is
            return scoring.iter().take_while(|line| Some(line.value) == least).any(|line| line.steepness() == 0.0);
        }
        let coordinates = scoring.first().map_or(0, |line| line.slopes.len());
        (0..coordinates).all(|coordinate| scoring.iter().map(|line| line.slopes[coordinate]).sum::<f64>() == 0.0)
    }

    /// The rank the lines promise a step away that meets every constraint.
    fn risen(&self, combine: Combine, step: &[f64]) -> CandidateRank {
        let margins: Vec<f64> = self.objectives.iter().map(|margin| margin.at(step)).collect();
        CandidateRank::feasible(combine.score(&margins))
    }

    /// The rank the lines promise a step away that misses a constraint.
    fn mended(&self, step: &[f64]) -> CandidateRank {
        CandidateRank::infeasible(self.constraints.iter().map(|margin| (-margin.at(step)).max(0.0)).sum())
    }
}

/// Judges one candidate: its slopes, or why one of them does not exist.
pub(crate) type SlopeJudge<'j> = dyn FnMut(&[f64]) -> Result<Result<Slopes, NoGradient>, Failure> + 'j;

/// The gradient search over normalized coordinates.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GradientSearch {
    /// How the margins of the objectives make one score.
    pub(crate) combine: Combine,
    /// The bounds of each coordinate: 0 and 1 for one with both.
    pub(crate) limits: Vec<WhereBox>,
    /// The bound on the candidates, the start among them.
    pub(crate) max_iterations: u32,
}

impl GradientSearch {
    /// How far the first step may go in each coordinate.
    const FIRST_REGION: f64 = 0.25;
    /// The search has converged when no step may go this far: the spread at which a simplex has come together.
    const SPREAD: f64 = 1e-6;
    /// The region after a candidate that kept its promise, over the one before.
    const GROWTH: f64 = 2.0;
    /// The region after any other, over the one before.
    const FALL: f64 = 0.5;
    /// The share of a promise that keeps it.
    const KEPT: f64 = 0.75;
    /// The reserve of a constraint over what its bend takes in a step of the whole region. At 4, after one halving the reserve is
    /// all that was missed, so it also covers a miss that does not fall as fast as a bend's: that of an inexact slope.
    const CAUTION: f64 = 4.0;
    /// How far inside a constraint every step stays, in the unit of a coordinate: a thousandth of the spread, over the rounding of a
    /// margin that is 0 on paper.
    const SETBACK: f64 = 1e-9;

    /// Searches from `start`; `judge` gives each candidate's slopes, its coordinates already held inside their bounds.
    ///
    /// The code of a [`NoGradient`] when the start has no gradient, when the last candidate had none as the region became the
    /// spread, or at once for a derivative no run carries; `P0010` when a margin of the start or its slope is no finite number. A start that did not run ends the search there,
    /// with its rank: there is no line to follow from it.
    pub(crate) fn run(&self, start: &[f64], judge: &mut SlopeJudge<'_>) -> Result<SearchEnd, Failure> {
        let start: Vec<f64> = start.iter().zip(&self.limits).map(|(at, limits)| limits.clip(*at)).collect();
        let slopes = judge(&start)?.map_err(|missing| GradientSearch::ended_by(&missing))?;
        if slopes.rank.class == CandidateRank::FAILED {
            return Ok(SearchEnd { best: start, rank: slopes.rank, stopped: OptimizeStop::Converged, iterations: 1 });
        }
        if !slopes.is_followed() {
            let message = "`method = \"gradient\"`: a margin of the start, or its slope, is no finite number, so there is no way to follow; start from other values or use `nelder-mead`";
            return Err(Failure::Host { code: "P0010", message: message.to_string() });
        }
        Walk { search: self, point: start, slopes, region: GradientSearch::FIRST_REGION, bends: Vec::new(), missing: None, judged: 1 }.finish(judge)
    }

    /// The failure of a search that ends where a gradient does not exist.
    fn ended_by(missing: &NoGradient) -> Failure {
        Failure::Host { code: missing.code(), message: format!("`method = \"gradient\"` has no gradient to follow: {}", missing.reason()) }
    }
}

/// The positions the next step may reach: the region around a point, cut by the bounds.
#[derive(Debug, Clone, PartialEq)]
struct StepBox {
    /// The lowest position in each coordinate.
    lowest: Vec<f64>,
    /// The highest.
    highest: Vec<f64>,
    /// The step to each lowest position.
    down: Vec<f64>,
    /// The step to each highest position.
    up: Vec<f64>,
}

impl StepBox {
    /// The box around `point` with sides `region` away, inside `limits`.
    fn around(point: &[f64], limits: &[WhereBox], region: f64) -> StepBox {
        let side = |distance: f64| point.iter().zip(limits).map(|(at, limits)| limits.clip(at + distance)).collect::<Vec<f64>>();
        let steps = |side: &[f64]| side.iter().zip(point).map(|(end, at)| end - at).collect::<Vec<f64>>();
        let (lowest, highest) = (side(-region), side(region));
        StepBox { down: steps(&lowest), up: steps(&highest), lowest, highest }
    }

    /// Where `step` leads from `point`: a side of the box exactly when it is the step to that side.
    fn moved(&self, point: &[f64], step: &[f64]) -> Vec<f64> {
        let place = |(coordinate, (at, moved)): (usize, (&f64, &f64))| {
            if *moved == self.up[coordinate] {
                self.highest[coordinate]
            } else if *moved == self.down[coordinate] {
                self.lowest[coordinate]
            } else {
                (at + moved).clamp(self.lowest[coordinate], self.highest[coordinate])
            }
        };
        point.iter().zip(step).enumerate().map(place).collect()
    }
}

/// The candidate a program gives.
#[derive(Debug, Clone, PartialEq)]
struct Proposal {
    /// Its coordinates.
    point: Vec<f64>,
    /// The step to it.
    step: Vec<f64>,
    /// The rank the lines promise there.
    promised: CandidateRank,
}

impl Proposal {
    /// The most a coordinate moves.
    fn length(&self) -> f64 {
        self.step.iter().fold(0.0, |longest, moved| moved.abs().max(longest))
    }
}

/// A search as it moves: the best candidate so far and how far its lines are trusted.
struct Walk<'s> {
    /// The search.
    search: &'s GradientSearch,
    /// The best candidate that had a gradient.
    point: Vec<f64>,
    /// What it gave.
    slopes: Slopes,
    /// How far the next step may go in each coordinate.
    region: f64,
    /// How each line of a constraint bends down: what it promised too much, over the square of the step. Empty while none is known.
    bends: Vec<f64>,
    /// Why the last candidate had no gradient; `None` when it had one.
    missing: Option<NoGradient>,
    /// How many candidates were judged.
    judged: u32,
}

impl Walk<'_> {
    /// Judges one proposal after the other until the region is the spread or no candidate is left.
    fn finish(mut self, judge: &mut SlopeJudge<'_>) -> Result<SearchEnd, Failure> {
        while self.region >= GradientSearch::SPREAD {
            let Some(proposal) = self.proposal() else {
                self.region *= GradientSearch::FALL;
                continue;
            };
            if self.judged >= self.search.max_iterations {
                return Ok(self.end(OptimizeStop::MaxIterations));
            }
            self.judged += 1;
            match judge(&proposal.point)? {
                Ok(slopes) => self.take(&proposal, slopes),
                // the run carries this derivative nowhere, so no smaller step finds one
                Err(missing @ (NoGradient::NotCarried { .. } | NoGradient::Rounded { .. })) => return Err(GradientSearch::ended_by(&missing)),
                Err(missing) => {
                    self.missing = Some(missing);
                    self.draw_in(&proposal);
                }
            }
        }
        match &self.missing {
            Some(missing) => Err(GradientSearch::ended_by(missing)),
            None => Ok(self.end(OptimizeStop::Converged)),
        }
    }

    /// The end of the search at the best candidate: each candidate is one iteration.
    fn end(self, stopped: OptimizeStop) -> SearchEnd {
        // nothing but the start was judged, and the score has no slope there: that is no optimum
        let level = stopped == OptimizeStop::Converged && self.judged == 1 && self.slopes.is_level(self.search.combine);
        let stopped = if level { OptimizeStop::Flat } else { stopped };
        SearchEnd { best: self.point, rank: self.slopes.rank, stopped, iterations: self.judged }
    }

    /// The candidate to judge next; `None` when the lines promise nothing better in this region, or only a step below the spread. A
    /// step that promises to meet the constraints the place misses is taken however short it is.
    fn proposal(&self) -> Option<Proposal> {
        let sides = StepBox::around(&self.point, &self.search.limits, self.region);
        let proposal = self.rising(&sides).or_else(|| self.mending(&sides))?;
        let is_long = proposal.length() >= GradientSearch::SPREAD || proposal.promised.class != self.slopes.rank.class;
        (is_long && proposal.promised > self.slopes.rank).then_some(proposal)
    }

    /// The step to the highest promised score that keeps every constraint with its reserve; `None` when there is none.
    fn rising(&self, sides: &StepBox) -> Option<Proposal> {
        let step = self.solved(self.score_program(sides))?;
        let promised = self.slopes.risen(self.search.combine, &step);
        Some(Proposal { point: sides.moved(&self.point, &step), step, promised })
    }

    /// The step to the smallest promised sum of what the constraints miss, from a place that misses one; `None` from any other.
    fn mending(&self, sides: &StepBox) -> Option<Proposal> {
        if self.slopes.rank.class != CandidateRank::INFEASIBLE {
            return None;
        }
        let step = self.solved(self.shortfall_program(sides))?;
        let promised = self.slopes.mended(&step);
        Some(Proposal { point: sides.moved(&self.point, &step), step, promised })
    }

    /// The step of the solution of `program`, whose first variables are the coordinates.
    fn solved(&self, program: LinearProgram) -> Option<Vec<f64>> {
        let mut solution = program.solve()?;
        solution.truncate(self.point.len());
        Some(solution)
    }

    /// The largest score within `sides`: after the steps, one variable below every line of every objective for the worst margin, or
    /// one for each objective, added up, for the sum.
    fn score_program(&self, sides: &StepBox) -> LinearProgram {
        let objectives = &self.slopes.objectives;
        let scores = match self.search.combine {
            Combine::WorstMargin => 1,
            Combine::Sum => objectives.len(),
        };
        let mut program = Walk::program(sides, scores, 1.0);
        let mut bounds = vec![(f64::INFINITY, f64::INFINITY); scores];
        for (place, margin) in objectives.iter().enumerate() {
            let score = place.min(scores - 1);
            for line in &margin.lines {
                let reach = line.reach(self.region);
                bounds[score] = (bounds[score].0.min(line.value - reach), bounds[score].1.min(line.value + reach));
                program.rows.push((line.row(scores, score, 1.0), line.value));
            }
        }
        program.low.extend(bounds.iter().map(|(low, _)| low));
        program.high.extend(bounds.iter().map(|(_, high)| high));
        let kept = self.slopes.constraint_lines().enumerate().map(|(place, line)| (line.row(scores, 0, 0.0), line.value - self.reserve(place, line)));
        program.rows.extend(kept);
        program
    }

    /// The smallest sum of what the constraints miss within `sides`: after the steps, one variable for what each constraint misses.
    fn shortfall_program(&self, sides: &StepBox) -> LinearProgram {
        let constraints = &self.slopes.constraints;
        let mut program = Walk::program(sides, constraints.len(), -1.0);
        for (place, margin) in constraints.iter().enumerate() {
            let furthest = margin.lines.iter().map(|line| line.reach(self.region) - line.value).fold(0.0, f64::max);
            program.low.push(0.0);
            program.high.push(furthest);
            program.rows.extend(margin.lines.iter().map(|line| (line.row(constraints.len(), place, -1.0), line.value)));
        }
        program
    }

    /// The program over the steps of `sides` and `extras` variables after them, whose bounds the caller gives, each of which counts
    /// `weight` in the objective.
    fn program(sides: &StepBox, extras: usize, weight: f64) -> LinearProgram {
        let objective = repeat_n(0.0, sides.down.len()).chain(repeat_n(weight, extras)).collect();
        LinearProgram { objective, rows: Vec::new(), low: sides.down.clone(), high: sides.up.clone() }
    }

    /// How far over 0 `line`, the constraint line at `place`, is to stay in this region.
    fn reserve(&self, place: usize, line: &MarginLine) -> f64 {
        GradientSearch::CAUTION * self.bend(place) * self.region * self.region + GradientSearch::SETBACK * line.steepness()
    }

    /// The bend known of the constraint line at `place`; 0 while none is.
    fn bend(&self, place: usize) -> f64 {
        self.bends.get(place).copied().unwrap_or(0.0)
    }

    /// Takes what the candidate of `proposal` gave: the search moves to it when it is better and its lines can be followed.
    fn take(&mut self, proposal: &Proposal, slopes: Slopes) {
        self.missing = None;
        if slopes.is_followed() {
            self.learn_bends(proposal, &slopes);
        }
        if !slopes.is_followed() || slopes.rank <= self.slopes.rank {
            self.draw_in(proposal);
            return;
        }
        self.region *= if self.keeps_promise(proposal, &slopes.rank) { GradientSearch::GROWTH } else { GradientSearch::FALL };
        self.point = proposal.point.clone();
        self.slopes = slopes;
    }

    /// Halves the region until it no longer holds the step of `proposal`: a shorter region that did would give the same candidate.
    fn draw_in(&mut self, proposal: &Proposal) {
        let length = proposal.length();
        self.region *= GradientSearch::FALL;
        while self.region >= length && self.region >= GradientSearch::SPREAD {
            self.region *= GradientSearch::FALL;
        }
    }

    /// Whether a candidate of rank `found`, better than the place, gained at least the share [`GradientSearch::KEPT`] of what
    /// `proposal` promised. From a place that misses a constraint, meeting them all is the whole promise.
    fn keeps_promise(&self, proposal: &Proposal, found: &CandidateRank) -> bool {
        let from = &self.slopes.rank;
        if found.class > from.class {
            return true;
        }
        let promised = if proposal.promised.class == from.class { proposal.promised.score } else { 0.0 };
        found.score - from.score >= GradientSearch::KEPT * (promised - from.score)
    }

    /// Measures how far each constraint line promised too much of the candidate of `proposal`. A bend known before is forgotten by
    /// halves, so one bad step does not hold the search back for good.
    fn learn_bends(&mut self, proposal: &Proposal, found: &Slopes) {
        if found.constraint_lines().count() != self.slopes.constraint_lines().count() {
            self.bends.clear();
            return;
        }
        let length = proposal.length().max(GradientSearch::SPREAD);
        let missed = self.slopes.constraint_lines().zip(found.constraint_lines()).map(|(line, now)| line.at(&proposal.step) - now.value);
        let bends = missed.enumerate().map(|(place, missed)| (missed / (length * length)).max(0.5 * self.bend(place))).collect();
        self.bends = bends;
    }
}

#[cfg(test)]
mod tests {
    use super::{AskedMargin, GradientSearch, MarginLine, Slopes};
    use crate::batch::bounds::WhereBox;
    use crate::batch::search::{CandidateRank, SearchEnd};
    use crate::batch::{Combine, OptimizeStop};
    use crate::failure::Failure;
    use crate::gradients::NoGradient;

    /// A margin with its slopes, at a point of two coordinates or one.
    type Written = (f64, Vec<f64>);

    /// Searches of written margins over the unit box.
    struct OnPaper;

    impl OnPaper {
        /// What a candidate of `objectives` and `constraints` gave, ranked by the worst objective.
        fn slopes(objectives: Vec<Written>, constraints: Vec<Written>) -> Slopes {
            let asked = |margins: Vec<Written>| margins.into_iter().map(|(value, slopes)| AskedMargin { lines: vec![MarginLine { value, slopes }] }).collect();
            let missed: f64 = constraints.iter().map(|(value, _)| (-value).max(0.0)).sum();
            let worst = objectives.iter().map(|(value, _)| *value).fold(f64::INFINITY, f64::min);
            let rank = if missed > 0.0 { CandidateRank::infeasible(missed) } else { CandidateRank::feasible(worst) };
            Slopes { rank, objectives: asked(objectives), constraints: asked(constraints) }
        }

        /// The search over the unit box, for the worst margin.
        fn search(coordinates: usize) -> GradientSearch {
            GradientSearch { combine: Combine::WorstMargin, limits: vec![WhereBox { lo: Some(0.0), hi: Some(1.0) }; coordinates], max_iterations: 400 }
        }

        /// The end of the search from `start` and every candidate it judged.
        fn searched(start: &[f64], judge: impl Fn(&[f64]) -> Result<Slopes, NoGradient>) -> (Result<SearchEnd, Failure>, Vec<Vec<f64>>) {
            let mut seen = Vec::new();
            let end = OnPaper::search(start.len()).run(start, &mut |point| {
                seen.push(point.to_vec());
                Ok(judge(point))
            });
            (end, seen)
        }

        /// The end of a search that converges, near `expected` in every coordinate, and how many candidates it took.
        fn converges(start: &[f64], expected: &[f64], judge: impl Fn(&[f64]) -> Slopes) -> (SearchEnd, usize) {
            let (end, seen) = OnPaper::searched(start, |point| Ok(judge(point)));
            let end = end.unwrap_or_else(|f| panic!("{f}"));
            assert_eq!((end.stopped, end.rank.class), (OptimizeStop::Converged, CandidateRank::FEASIBLE), "{end:?}");
            assert!(end.best.iter().zip(expected).all(|(found, expected)| (found - expected).abs() <= 1e-5), "{end:?}, not {expected:?}");
            assert!(seen.iter().flatten().all(|at| (0.0..=1.0).contains(at)), "{seen:?}");
            (end, seen.len())
        }

        /// A crossing that only touches its level.
        fn grazing() -> NoGradient {
            NoGradient::Grazing { cross: "Top.over".into(), time: 1e-6 }
        }
    }

    #[test]
    fn two_lines_end_at_their_corner_in_few_candidates() {
        // `1 + x - 2 y` and `2 - 3 x + y`: on `y = 0` they cross at `x = 1/4`, both 5/4, and every way up in `y` lowers the first
        let (end, judged) = OnPaper::converges(&[0.1, 0.9], &[0.25, 0.0], |at| {
            OnPaper::slopes(vec![(1.0 + at[0] - 2.0 * at[1], vec![1.0, -2.0]), (2.0 - 3.0 * at[0] + at[1], vec![-3.0, 1.0])], Vec::new())
        });
        assert_eq!(end.best[1], 0.0, "a coordinate that ends on a bound is that bound");
        assert!(judged <= 6, "{judged}");
    }

    #[test]
    fn the_sum_of_two_lines_ends_elsewhere() {
        // their sum, `3 - 2 x - y`, is highest at the origin
        let search = GradientSearch { combine: Combine::Sum, ..OnPaper::search(2) };
        let end = search.run(&[0.1, 0.9], &mut |at| {
            let (rise, fall) = (1.0 + at[0] - 2.0 * at[1], 2.0 - 3.0 * at[0] + at[1]);
            let slopes = OnPaper::slopes(vec![(rise, vec![1.0, -2.0]), (fall, vec![-3.0, 1.0])], Vec::new());
            Ok(Ok(Slopes { rank: CandidateRank::feasible(rise + fall), ..slopes }))
        });
        assert_eq!(end.unwrap_or_else(|f| panic!("{f}")).best, [0.0, 0.0]);
    }

    #[test]
    fn the_worst_of_two_instances_is_followed_as_two_lines() {
        // one objective that two instances write: the same corner, which the line of the worst one alone would walk past
        let (end, _) = OnPaper::converges(&[0.1, 0.9], &[0.25, 0.0], |at| {
            let lines = vec![MarginLine { value: 1.0 + at[0] - 2.0 * at[1], slopes: vec![1.0, -2.0] }, MarginLine { value: 2.0 - 3.0 * at[0] + at[1], slopes: vec![-3.0, 1.0] }];
            let rank = CandidateRank::feasible(lines[0].value.min(lines[1].value));
            Slopes { rank, objectives: vec![AskedMargin { lines }], constraints: Vec::new() }
        });
        assert!((end.rank.score - 1.25).abs() <= 1e-5, "{end:?}");
    }

    #[test]
    fn a_hill_is_climbed_to_its_top() {
        OnPaper::converges(&[0.9, 0.1], &[0.3, 0.6], |at| {
            let (x, y) = (at[0] - 0.3, at[1] - 0.6);
            OnPaper::slopes(vec![(-x * x - y * y, vec![-2.0 * x, -2.0 * y])], Vec::new())
        });
    }

    #[test]
    fn a_curved_constraint_is_followed_along_its_edge() {
        // the largest `x + 2 y` with `x^2 + y^2 <= 1` is at `(1, 2) / sqrt(5)`; a line of the constraint always promises too much, so
        // without a reserve every step from a place on the edge would land outside
        let expected = [1.0 / 5.0_f64.sqrt(), 2.0 / 5.0_f64.sqrt()];
        // from inside, and from a corner that misses the constraint
        for start in [[0.0, 0.0], [0.9, 0.1], [1.0, 1.0]] {
            OnPaper::converges(&start, &expected, |at| {
                OnPaper::slopes(vec![(at[0] + 2.0 * at[1], vec![1.0, 2.0])], vec![(1.0 - at[0] * at[0] - at[1] * at[1], vec![-2.0 * at[0], -2.0 * at[1]])])
            });
        }
    }

    #[test]
    fn constraints_no_step_meets_end_at_the_least_they_miss() {
        // `x >= 2` in the unit box: 1 is missed at the bound, and the end is infeasible
        let (end, judged) = OnPaper::searched(&[0.5], |at| Ok(OnPaper::slopes(vec![(0.0, vec![0.0])], vec![(at[0] - 2.0, vec![1.0])])));
        assert_eq!(end.unwrap_or_else(|f| panic!("{f}")), SearchEnd { best: vec![1.0], rank: CandidateRank::infeasible(1.0), stopped: OptimizeStop::Converged, iterations: judged.len() as u32 });
    }

    #[test]
    fn a_missing_gradient_halves_the_region_at_the_last_point_that_had_one() {
        // the margin is `x`, with no gradient from 0.3 to 0.4: the first step, 0.25, lands in the gap and half of it does not
        let gap = |at: &[f64]| if (0.3..0.4).contains(&at[0]) { Err(OnPaper::grazing()) } else { Ok(OnPaper::slopes(vec![(at[0], vec![1.0])], Vec::new())) };
        let (end, seen) = OnPaper::searched(&[0.125], gap);
        assert_eq!(end.unwrap_or_else(|f| panic!("{f}")).best, [1.0]);
        assert_eq!(seen, [[0.125], [0.375], [0.25], [0.5], [1.0]]);
    }

    #[test]
    fn a_missing_gradient_at_the_spread_ends_the_search_with_its_code() {
        // no gradient from 0.5 on, where the margin goes on rising
        let wall = |at: &[f64]| if at[0] >= 0.5 { Err(OnPaper::grazing()) } else { Ok(OnPaper::slopes(vec![(at[0], vec![1.0])], Vec::new())) };
        // a start with none has no last point to go back to: one candidate
        for (start, fewest) in [(0.25, 2), (0.75, 1)] {
            let (end, seen) = OnPaper::searched(&[start], wall);
            match end {
                Err(Failure::Host { code: "E0807", message }) => assert!(message.contains("`Top.over`") && !message.contains("E0807"), "{message}"),
                other => panic!("E0807, found {other:?}"),
            }
            assert!(seen.len() >= fewest && (fewest > 1 || seen.len() == 1), "{seen:?}");
        }
    }

    #[test]
    fn a_derivative_that_is_not_carried_ends_the_search_at_once() {
        let (end, seen) = OnPaper::searched(&[0.25], |at| {
            if at[0] > 0.25 { Err(NoGradient::NotCarried { what: "Top.level".into() }) } else { Ok(OnPaper::slopes(vec![(at[0], vec![1.0])], Vec::new())) }
        });
        assert!(matches!(&end, Err(Failure::Host { code: "P0010", message }) if message.contains("`Top.level`")), "{end:?}");
        assert_eq!(seen, [[0.25], [0.5]]);
    }

    #[test]
    fn a_start_with_no_line_to_follow_is_no_search() {
        let failed = Slopes { rank: CandidateRank::failed(), objectives: Vec::new(), constraints: Vec::new() };
        let (end, seen) = OnPaper::searched(&[0.5], |_| Ok(failed.clone()));
        assert_eq!((end.unwrap_or_else(|f| panic!("{f}")).rank, seen.len()), (CandidateRank::failed(), 1));
        let (end, seen) = OnPaper::searched(&[0.5], |_| Ok(OnPaper::slopes(vec![(0.0, vec![f64::NAN])], Vec::new())));
        assert!(matches!(end, Err(Failure::Host { code: "P0010", .. })), "{end:?}");
        assert_eq!(seen.len(), 1);
    }

    #[test]
    fn the_bound_on_the_candidates_counts_the_start() {
        let search = GradientSearch { max_iterations: 3, ..OnPaper::search(1) };
        let mut judged = 0;
        let end = search.run(&[0.0], &mut |at| {
            judged += 1;
            Ok(Ok(OnPaper::slopes(vec![(-(at[0] - 0.7).powi(2), vec![-2.0 * (at[0] - 0.7)])], Vec::new())))
        });
        assert_eq!((end.unwrap_or_else(|f| panic!("{f}")).stopped, judged), (OptimizeStop::MaxIterations, 3));
    }
}
