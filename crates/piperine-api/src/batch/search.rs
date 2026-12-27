//! The simplex search of an optimization: candidates ranked, never scored against a weight, and restarted until nothing is better.
//!
//! The method is Nelder and Mead's: a simplex of one vertex more than there are coordinates, whose worst vertex is replaced by a
//! better one on the other side of the others, or drawn toward the best. It only compares, so an order of the candidates is all
//! it asks of a design, and it knows nothing of params or runs: a coordinate is a number, and one with both bounds goes from 0 to
//! 1.
//!
//! A simplex can come together where no optimum is, as on the edge of a constraint, so that alone is not believed: a poll of the
//! best, then a new simplex from it, must both find nothing better. A new simplex makes progress only when its best lies farther
//! from the one before than the spread a simplex stops at: a better rank nearer than that is what the runs cannot tell apart.
//! The poll steps along the coordinates and along bases turned a
//! new way each time ([`PollDirections`]), so it can follow an edge. What is left may still be a local optimum.
//!
//! `reference/nelder_mead.py` of the feature `sweeps-montecarlo-optimization` is the same search step by step, and the numbers
//! the tests pin are what it prints.

use std::cmp::Ordering;

use crate::batch::OptimizeStop;
use crate::batch::bounds::WhereBox;
use crate::batch::directions::PollDirections;
use crate::failure::Failure;

/// How good a candidate is: compared by class, then by score, and larger is better. Any feasible candidate is above any
/// infeasible one, and any that ran above one that did not, whatever their scores.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub(crate) struct CandidateRank {
    /// 0 for a candidate that did not run or whose run failed, 1 for an infeasible one, 2 for a feasible one.
    pub(crate) class: u8,
    /// The order inside the class.
    pub(crate) score: f64,
}

impl CandidateRank {
    /// The class of a candidate with no run to judge.
    pub(crate) const FAILED: u8 = 0;
    /// The class of a candidate that misses a constraint.
    pub(crate) const INFEASIBLE: u8 = 1;
    /// The class of a candidate that meets every constraint.
    pub(crate) const FEASIBLE: u8 = 2;

    /// A candidate that did not run, or whose run failed.
    pub(crate) fn failed() -> CandidateRank {
        CandidateRank { class: CandidateRank::FAILED, score: 0.0 }
    }

    /// A candidate that misses its constraints by `shortfall` in all.
    pub(crate) fn infeasible(shortfall: f64) -> CandidateRank {
        CandidateRank { class: CandidateRank::INFEASIBLE, score: CandidateRank::ordered(-shortfall) }
    }

    /// A candidate that meets every constraint, of the combined objective `score`.
    pub(crate) fn feasible(score: f64) -> CandidateRank {
        CandidateRank { class: CandidateRank::FEASIBLE, score: CandidateRank::ordered(score) }
    }

    /// Whether this candidate is strictly better than `other`.
    fn beats(&self, other: &CandidateRank) -> bool {
        self > other
    }

    /// `score`, or the lowest of all when it is no number: such a candidate is the worst of its class, and every two ranks compare.
    fn ordered(score: f64) -> f64 {
        if score.is_nan() { f64::NEG_INFINITY } else { score }
    }
}

/// Where a search ended.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SearchEnd {
    /// The best candidate, in the search's coordinates.
    pub(crate) best: Vec<f64>,
    /// Its rank.
    pub(crate) rank: CandidateRank,
    /// Why the search ended.
    pub(crate) stopped: OptimizeStop,
    /// The iterations it took, of [`SimplexSearch::max_iterations`].
    pub(crate) iterations: u32,
}

/// Ranks a list of candidates, in order; the candidates of one list do not depend on each other, so they may run at once.
type Judge<'j> = dyn FnMut(&[Vec<f64>]) -> Result<Vec<CandidateRank>, Failure> + 'j;

/// The search of Nelder and Mead over normalized coordinates.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SimplexSearch {
    /// The bounds of each coordinate: 0 and 1 for one with both.
    pub(crate) limits: Vec<WhereBox>,
    /// The bound on the iterations of the whole search: those of every simplex, and one for each candidate of a poll.
    pub(crate) max_iterations: u32,
}

impl SimplexSearch {
    /// How far the worst vertex goes past the centre of the others.
    const REFLECTION: f64 = 1.0;
    /// How far it goes when the reflected one is the best so far.
    const EXPANSION: f64 = 2.0;
    /// How far from the centre it stops when the reflected one is no better than the others.
    const CONTRACTION: f64 = 0.5;
    /// How far from the best every other vertex is left when no contraction helps.
    const SHRINK: f64 = 0.5;
    /// The size of the first simplex in each coordinate.
    const FIRST_STEP: f64 = 0.05;
    /// The search has converged when every vertex is this near the best in every coordinate.
    const SPREAD: f64 = 1e-6;
    /// How many sizes a poll steps by. Each size asks at most 4 candidates for each coordinate, up and down along the axes and
    /// along one turned basis, so a poll that finds nothing costs at most 20 for each.
    const POLL_SIZES: usize = 5;
    /// The first size of a poll, as a share of the box, or of the first step in a coordinate with no box.
    const POLL_START: f64 = 0.25;
    /// Each size of a poll over the one before.
    const POLL_FALL: f64 = 0.25;

    /// Searches from `start`, and goes on from what a poll or a new simplex around the best finds, until neither finds anything
    /// better, or the new simplex finds a better one only within [`SimplexSearch::SPREAD`] of it. `judge` ranks each list of candidates, its coordinates already held inside their bounds.
    pub(crate) fn run(&self, start: &[f64], judge: &mut Judge<'_>) -> Result<SearchEnd, Failure> {
        let directions = PollDirections::new(self.limits.len());
        let mut simplex = Simplex { limits: &self.limits, iterations_left: self.max_iterations, judge, vertices: Vec::new(), directions };
        let end = self.walk(&mut simplex, start)?;
        Ok(SearchEnd { iterations: self.max_iterations - simplex.iterations_left, ..end })
    }

    /// [`SimplexSearch::run`] on `simplex`: the simplexes and polls, until the search ends.
    fn walk(&self, simplex: &mut Simplex<'_, '_>, start: &[f64]) -> Result<SearchEnd, Failure> {
        let first_steps = vec![SimplexSearch::FIRST_STEP; self.limits.len()];
        let mut found = simplex.descend(start, &first_steps)?;
        while found.stopped == OptimizeStop::Converged {
            match simplex.poll(&found)? {
                Poll::Better { point, size } => {
                    let steps = simplex.steps(size);
                    found = simplex.descend(&point, &steps)?;
                    continue;
                }
                Poll::CutShort => return Ok(SearchEnd { stopped: OptimizeStop::MaxIterations, ..found }),
                Poll::Nothing => {}
            }
            let again = simplex.descend(&found.best, &first_steps)?;
            if !again.rank.beats(&found.rank) {
                return Ok(SearchEnd { stopped: again.stopped, ..found });
            }
            if SimplexSearch::is_within_spread(&again.best, &found.best) {
                return Ok(again);
            }
            found = again;
        }
        Ok(found)
    }

    /// Whether `point` is within the spread of `best`, in every coordinate: where a simplex takes two candidates for one.
    fn is_within_spread(point: &[f64], best: &[f64]) -> bool {
        point.iter().zip(best).all(|(t, b)| (t - b).abs() <= SimplexSearch::SPREAD)
    }
}

/// What a poll around the best candidate found.
enum Poll {
    /// A better candidate.
    Better {
        /// Its coordinates.
        point: Vec<f64>,
        /// The size of the step that found it.
        size: f64,
    },
    /// Nothing better, every candidate judged.
    Nothing,
    /// Nothing better before the iterations ran out.
    CutShort,
}

/// A candidate that was ranked.
#[derive(Debug, Clone)]
struct Vertex {
    /// Its coordinates.
    point: Vec<f64>,
    /// Its rank.
    rank: CandidateRank,
}

impl Vertex {
    /// The order of a simplex: the best first.
    fn best_first(one: &Vertex, other: &Vertex) -> Ordering {
        other.rank.partial_cmp(&one.rank).unwrap_or(Ordering::Equal)
    }
}

/// The simplex of a search as it moves.
struct Simplex<'s, 'j> {
    /// The bounds of each coordinate.
    limits: &'s [WhereBox],
    /// The iterations the search may still take.
    iterations_left: u32,
    /// Ranks a list of candidates.
    judge: &'s mut Judge<'j>,
    /// The vertices, the best first at the start of each iteration.
    vertices: Vec<Vertex>,
    /// The directions of the polls, new ones for each.
    directions: PollDirections,
}

impl Simplex<'_, '_> {
    /// One simplex from `origin`, opened by `steps`, until its vertices come together or no iteration is left.
    fn descend(&mut self, origin: &[f64], steps: &[f64]) -> Result<SearchEnd, Failure> {
        self.open(origin, steps)?;
        loop {
            self.vertices.sort_by(Vertex::best_first);
            if self.has_converged() {
                return Ok(self.end(OptimizeStop::Converged));
            }
            if self.iterations_left == 0 {
                return Ok(self.end(OptimizeStop::MaxIterations));
            }
            self.iterations_left -= 1;
            self.step()?;
        }
    }

    /// The first simplex: `origin`, and one vertex a step of `steps` away in each coordinate, inward where the step would leave the
    /// bounds.
    fn open(&mut self, origin: &[f64], steps: &[f64]) -> Result<(), Failure> {
        let mut points = vec![origin.to_vec()];
        for (k, (limits, step)) in self.limits.iter().zip(steps).enumerate() {
            let mut moved = origin.to_vec();
            let outward = moved[k] + step;
            moved[k] = if limits.hi.is_none_or(|hi| outward <= hi) { outward } else { moved[k] - step };
            points.push(moved);
        }
        self.vertices = self.judged(points)?;
        Ok(())
    }

    /// One iteration: the worst vertex replaced, or every vertex drawn toward the best.
    fn step(&mut self) -> Result<(), Failure> {
        let last = self.vertices.len() - 1;
        let centre = self.centre();
        let reflected = self.away_from_worst(&centre, SimplexSearch::REFLECTION)?;
        if reflected.rank.beats(&self.vertices[0].rank) {
            let expanded = self.away_from_worst(&centre, SimplexSearch::REFLECTION * SimplexSearch::EXPANSION)?;
            self.vertices[last] = if expanded.rank.beats(&reflected.rank) { expanded } else { reflected };
            return Ok(());
        }
        if reflected.rank.beats(&self.vertices[last - 1].rank) {
            self.vertices[last] = reflected;
            return Ok(());
        }
        self.contract(&centre, &reflected)
    }

    /// The worst vertex moved to half way between `centre` and the better of itself and `reflected`; a shrink when that is no
    /// better than the one it is half way to.
    fn contract(&mut self, centre: &[f64], reflected: &Vertex) -> Result<(), Failure> {
        let last = self.vertices.len() - 1;
        let worst = self.vertices[last].rank;
        let (factor, to_beat) = if reflected.rank.beats(&worst) {
            (SimplexSearch::REFLECTION * SimplexSearch::CONTRACTION, reflected.rank)
        } else {
            (-SimplexSearch::CONTRACTION, worst)
        };
        let contracted = self.away_from_worst(centre, factor)?;
        if contracted.rank.beats(&to_beat) {
            self.vertices[last] = contracted;
            return Ok(());
        }
        self.shrink()
    }

    /// Every vertex but the best drawn toward it, judged as one list.
    fn shrink(&mut self) -> Result<(), Failure> {
        let best = self.vertices[0].point.clone();
        let drawn = |vertex: &Vertex| best.iter().zip(&vertex.point).map(|(b, t)| b + SimplexSearch::SHRINK * (t - b)).collect::<Vec<f64>>();
        let points = self.vertices[1..].iter().map(drawn).collect();
        let shrunk = self.judged(points)?;
        self.vertices.truncate(1);
        self.vertices.extend(shrunk);
        Ok(())
    }

    /// The centre of every vertex but the worst.
    fn centre(&self) -> Vec<f64> {
        let others = &self.vertices[..self.vertices.len() - 1];
        (0..self.limits.len()).map(|k| others.iter().map(|vertex| vertex.point[k]).sum::<f64>() / others.len() as f64).collect()
    }

    /// The candidate on the line from the worst vertex through `centre`, `factor` times their distance past the centre.
    fn away_from_worst(&mut self, centre: &[f64], factor: f64) -> Result<Vertex, Failure> {
        let worst = &self.vertices[self.vertices.len() - 1].point;
        let point = centre.iter().zip(worst).map(|(c, w)| c + factor * (c - w)).collect();
        let judged = self.judged(vec![point])?;
        judged.into_iter().next().ok_or_else(Simplex::unranked)
    }

    /// Judges rings of candidates around `found`, from the widest in, and stops at the first ring with a better one: its best, the
    /// first of equals. Each size has a ring along the axes and one along a turned basis. A ring is one list, and each of its
    /// candidates takes an iteration.
    fn poll(&mut self, found: &SearchEnd) -> Result<Poll, Failure> {
        let mut size = SimplexSearch::POLL_START;
        for _ in 0..SimplexSearch::POLL_SIZES {
            let axes = self.directions.axes();
            match self.poll_along(found, size, &axes)? {
                Poll::Nothing => {}
                ended => return Ok(ended),
            }
            if let Some(turned) = self.directions.turned() {
                match self.poll_along(found, size, &turned)? {
                    Poll::Nothing => {}
                    ended => return Ok(ended),
                }
            }
            size *= SimplexSearch::POLL_FALL;
        }
        Ok(Poll::Nothing)
    }

    /// One ring of a poll, of the size `size` along `basis`.
    fn poll_along(&mut self, found: &SearchEnd, size: f64, basis: &[Vec<f64>]) -> Result<Poll, Failure> {
        let mut ring = self.ring(&found.best, &self.steps(size), basis);
        let whole = ring.len();
        ring.truncate(self.iterations_left as usize);
        let is_whole = ring.len() == whole;
        self.iterations_left -= ring.len() as u32;
        let mut ranked = self.judged(ring)?;
        ranked.sort_by(Vertex::best_first);
        Ok(match ranked.into_iter().next().filter(|vertex| vertex.rank.beats(&found.rank)) {
            Some(better) => Poll::Better { point: better.point, size },
            None if is_whole => Poll::Nothing,
            None => Poll::CutShort,
        })
    }

    /// `size` in each coordinate: a share of the box, or of the first step where there is no box.
    fn steps(&self, size: f64) -> Vec<f64> {
        let step = |limits: &WhereBox| if limits.lo.is_some() && limits.hi.is_some() { size } else { size * SimplexSearch::FIRST_STEP };
        self.limits.iter().map(step).collect()
    }

    /// `best` moved by `steps` up, then down, along each direction of `basis` in turn, and held inside the bounds; a point met before
    /// is left out.
    fn ring(&self, best: &[f64], steps: &[f64], basis: &[Vec<f64>]) -> Vec<Vec<f64>> {
        let mut ring: Vec<Vec<f64>> = Vec::new();
        for direction in basis {
            for sign in [1.0, -1.0] {
                let mut point: Vec<f64> = best.iter().zip(steps).zip(direction).map(|((t, step), d)| t + sign * step * d).collect();
                self.hold(&mut point);
                if point != best && !ring.contains(&point) {
                    ring.push(point);
                }
            }
        }
        ring
    }

    /// Holds `point` inside the bounds.
    fn hold(&self, point: &mut [f64]) {
        for (coordinate, limits) in point.iter_mut().zip(self.limits) {
            *coordinate = limits.clip(*coordinate);
        }
    }

    /// `points`, held inside their bounds and ranked as one list.
    fn judged(&mut self, mut points: Vec<Vec<f64>>) -> Result<Vec<Vertex>, Failure> {
        for point in &mut points {
            self.hold(point);
        }
        let ranks = (self.judge)(&points)?;
        if ranks.len() != points.len() {
            return Err(Simplex::unranked());
        }
        Ok(points.into_iter().zip(ranks).map(|(point, rank)| Vertex { point, rank }).collect())
    }

    /// Whether every vertex is within the spread of the best, in every coordinate.
    fn has_converged(&self) -> bool {
        let best = &self.vertices[0].point;
        self.vertices[1..].iter().all(|vertex| SimplexSearch::is_within_spread(&vertex.point, best))
    }

    /// The end of a search at the best vertex.
    fn end(&self, stopped: OptimizeStop) -> SearchEnd {
        // `run` writes the iterations of the whole search
        SearchEnd { best: self.vertices[0].point.clone(), rank: self.vertices[0].rank, stopped, iterations: 0 }
    }

    /// The failure of a judge that did not rank every candidate it was given.
    fn unranked() -> Failure {
        Failure::Backend("the search was not given a rank for each of its candidates".into())
    }
}

#[cfg(test)]
mod tests {
    use super::{CandidateRank, SearchEnd, SimplexSearch};
    use crate::batch::OptimizeStop;
    use crate::batch::bounds::WhereBox;
    use crate::failure::Failure;

    /// A bowl whose highest point is (0.3, 0.6), searched from (0.9, 0.1) inside the unit square.
    struct Bowl;

    impl Bowl {
        /// The bounds of a coordinate that has both.
        const BOX: WhereBox = WhereBox { lo: Some(0.0), hi: Some(1.0) };

        /// The rank of `point` with no constraint.
        fn open(point: &[f64]) -> CandidateRank {
            let (x, y) = (point[0] - 0.3, point[1] - 0.6);
            CandidateRank::feasible(-(x * x + y * y))
        }

        /// The rank of `point` when `x + y` may be at most 0.5.
        fn constrained(point: &[f64]) -> CandidateRank {
            let (x, y) = (point[0], point[1]);
            if x + y > 0.5 { CandidateRank { class: CandidateRank::INFEASIBLE, score: 0.5 - x - y } } else { Bowl::open(point) }
        }

        /// The rank of `point` in the bowl of highest point (0.31, 0.57), with a noise of 1e-9 that its bits choose.
        fn noisy(point: &[f64]) -> CandidateRank {
            let (x, y) = (point[0] - 0.31, point[1] - 0.57);
            let bits = point.iter().fold(0u64, |held, t| (held.wrapping_mul(1_000_003) ^ t.to_bits()).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let noise = 1e-9 * ((bits >> 11) as f64 / (1u64 << 53) as f64 - 0.5);
            CandidateRank::feasible(-(x * x + y * y) + noise)
        }

        /// The rank of `point` in a narrow floor with steep sides whose lowest point is (0.7, 0.3): 100 times the distance from the line along
        /// (0.8, 0.6) through it, and the square of the distance along it.
        fn narrow_floor(point: &[f64]) -> CandidateRank {
            let (x, y) = (point[0] - 0.7, point[1] - 0.3);
            let (along, across) = (0.8 * x + 0.6 * y, (0.6 * x - 0.8 * y).abs());
            CandidateRank::feasible(-(100.0 * across + along * along))
        }

        /// The end of the search under `rank`, and every list of candidates it asked.
        fn searched(rank: fn(&[f64]) -> CandidateRank, max_iterations: u32) -> (SearchEnd, Vec<Vec<Vec<f64>>>) {
            Bowl::searched_from([0.9, 0.1], rank, max_iterations)
        }

        /// [`Bowl::searched`] from `start`.
        fn searched_from(start: [f64; 2], rank: fn(&[f64]) -> CandidateRank, max_iterations: u32) -> (SearchEnd, Vec<Vec<Vec<f64>>>) {
            let mut lists = Vec::new();
            let search = SimplexSearch { limits: vec![Bowl::BOX; 2], max_iterations };
            let end = search.run(&start, &mut |points| {
                lists.push(points.to_vec());
                Ok(points.iter().map(|point| rank(point)).collect())
            });
            (end.unwrap_or_else(|f| panic!("{f}")), lists)
        }

        /// How many candidates `lists` hold.
        fn candidates(lists: &[Vec<Vec<f64>>]) -> usize {
            lists.iter().map(Vec::len).sum()
        }

        /// Whether both coordinates of `end` are within `distance` of `point`.
        fn ends_near(end: &SearchEnd, point: [f64; 2], distance: f64) -> bool {
            end.best.iter().zip(point).all(|(found, expected)| (found - expected).abs() <= distance)
        }
    }

    #[test]
    fn smo12_a_rank_is_compared_by_class_then_by_score() {
        let rising = [(0, 0.0), (1, -5.0), (1, -0.1), (2, -3.0), (2, 0.5)].map(|(class, score)| CandidateRank { class, score });
        for pair in rising.windows(2) {
            assert!(pair[0] < pair[1] && pair[1].beats(&pair[0]) && !pair[0].beats(&pair[1]), "{pair:?}");
        }
        assert!(!rising[3].beats(&rising[3]), "an equal rank is not better");
        // a score that is no number is the worst of its class
        assert_eq!(CandidateRank::feasible(f64::NAN), CandidateRank { class: 2, score: f64::NEG_INFINITY });
        assert!(CandidateRank::feasible(f64::NAN).beats(&CandidateRank::infeasible(0.1)));
        assert!(CandidateRank::infeasible(f64::NAN).beats(&CandidateRank::failed()));
    }

    #[test]
    fn smo09_the_search_finds_the_top_of_a_bowl() {
        let (end, lists) = Bowl::searched(Bowl::open, 400);
        assert_eq!(end.stopped, OptimizeStop::Converged);
        assert!(Bowl::ends_near(&end, [0.3, 0.6], 1e-5), "{end:?}");
        // the candidates `reference/nelder_mead.py` takes on the same bowl: its simplexes and a poll of 40
        assert_eq!(Bowl::candidates(&lists), 202);
    }

    #[test]
    fn smo09_the_search_finds_the_top_of_a_bowl_cut_by_a_constraint() {
        // the point of `x + y = 0.5` nearest (0.3, 0.6)
        let (end, lists) = Bowl::searched(Bowl::constrained, 400);
        assert_eq!((end.stopped, end.rank.class), (OptimizeStop::Converged, CandidateRank::FEASIBLE));
        assert!(Bowl::ends_near(&end, [0.1, 0.4], 1e-4), "{end:?}");
        assert_eq!(Bowl::candidates(&lists), 460);
    }

    #[test]
    fn smo12_a_restart_that_gains_only_the_noise_of_the_runs_ends_the_search() {
        // the bowl of highest point (0.31, 0.57) with a noise far under what a run resolves: the second simplex ranks a point
        // next to the first one's higher, which is no progress
        let (end, lists) = Bowl::searched(Bowl::noisy, 400);
        assert_eq!(end.stopped, OptimizeStop::Converged);
        assert!(Bowl::ends_near(&end, [0.31, 0.57], 1e-5), "{end:?}");
        // `reference/nelder_mead.py`, "bowl with noise"
        assert_eq!(Bowl::candidates(&lists), 326);
    }

    #[test]
    fn smo12_a_restart_that_moves_along_a_narrow_floor_counts() {
        // a narrow floor with steep sides along (0.8, 0.6): the first simplex comes together 0.3 from its lowest point and no poll
        // finds the way, so the simplex opened again from there is what reaches it
        let (end, lists) = Bowl::searched_from([0.9, 0.9], Bowl::narrow_floor, 400);
        assert_eq!(end.stopped, OptimizeStop::Converged);
        assert!(Bowl::ends_near(&end, [0.7, 0.3], 1e-6), "{end:?}");
        // `reference/nelder_mead.py`, "sharp floor"
        assert_eq!(Bowl::candidates(&lists), 403);
    }

    #[test]
    fn smo09_the_first_simplex_and_a_shrink_are_one_list_each() {
        let (_, lists) = Bowl::searched(Bowl::open, 400);
        assert_eq!(lists[0], [[0.9, 0.1], [0.9 + 0.05, 0.1], [0.9, 0.1 + 0.05]]);
        // ranks that never improve leave a shrink as the only move: a list of every vertex but the best
        let flat = Bowl::searched(|_| CandidateRank::feasible(0.0), 1).1;
        assert_eq!(flat.iter().map(Vec::len).collect::<Vec<_>>(), [3, 1, 1, 2]);
    }

    #[test]
    fn smo10_no_candidate_leaves_the_bounds_of_its_coordinate() {
        // the score rises toward the corner (1, 0) and beyond it
        let (end, lists) = Bowl::searched(|point| CandidateRank::feasible(point[0] - point[1]), 400);
        assert!(lists.iter().flatten().flatten().all(|t| (0.0..=1.0).contains(t)), "{lists:?}");
        assert_eq!(end.best, [1.0, 0.0]);
        // from the corner the first step in `x` goes inward
        let mut first = Vec::new();
        let search = SimplexSearch { limits: vec![Bowl::BOX, WhereBox::default()], max_iterations: 0 };
        let end = search.run(&[1.0, 1.0], &mut |points| {
            first.extend_from_slice(points);
            Ok(vec![CandidateRank::failed(); points.len()])
        });
        assert_eq!(end.unwrap_or_else(|f| panic!("{f}")).stopped, OptimizeStop::MaxIterations);
        assert_eq!(first, [[1.0, 1.0], [1.0 - 0.05, 1.0], [1.0, 1.0 + 0.05]]);
    }

    #[test]
    fn smo11_the_search_stops_at_its_bound_on_iterations() {
        let (end, lists) = Bowl::searched(Bowl::open, 3);
        assert_eq!((end.stopped, end.iterations), (OptimizeStop::MaxIterations, 3));
        // `reference/nelder_mead.py`, three iterations
        assert_eq!((end.best.as_slice(), Bowl::candidates(&lists)), ([0.5249999999999997, 0.39374999999999993].as_slice(), 9));
    }

    #[test]
    fn smo12_a_poll_leaves_a_top_where_the_simplex_came_together() {
        // a low top at 0.1, and a higher one at 0.35 that no simplex from 0.1 reaches
        let two_tops = |point: &[f64]| CandidateRank::feasible(if point[0] > 0.3 { 1.0 - (point[0] - 0.35).abs() } else { -(point[0] - 0.1).abs() });
        let mut candidates = 0;
        let search = SimplexSearch { limits: vec![Bowl::BOX], max_iterations: 400 };
        let end = search.run(&[0.1], &mut |points| {
            candidates += points.len();
            Ok(points.iter().map(|point| two_tops(point)).collect())
        });
        let end = end.unwrap_or_else(|f| panic!("{f}"));
        // `reference/nelder_mead.py`, "two tops"
        assert_eq!((end.best.as_slice(), end.stopped, candidates), ([0.35].as_slice(), OptimizeStop::Converged, 118));
    }

    #[test]
    fn smo12_a_poll_follows_the_edge_of_a_constraint() {
        // the largest `x * y` under `x + y <= 1`, from the corner (1, 0): along each coordinate alone nothing is better there, and
        // the way up lies between them
        let wedge = |point: &[f64]| {
            let (x, y) = (point[0], point[1]);
            if x + y <= 1.0 { CandidateRank::feasible(x * y) } else { CandidateRank { class: CandidateRank::INFEASIBLE, score: 1.0 - x - y } }
        };
        let search = SimplexSearch { limits: vec![Bowl::BOX; 2], max_iterations: 400 };
        let end = search.run(&[1.0, 0.0], &mut |points| Ok(points.iter().map(|point| wedge(point)).collect())).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!((end.stopped, end.rank.class), (OptimizeStop::Converged, CandidateRank::FEASIBLE));
        assert!(Bowl::ends_near(&end, [0.5, 0.5], 1e-4), "{end:?}");
    }

    #[test]
    fn smo11_a_poll_the_iterations_cut_short_is_no_convergence() {
        // every rank is equal: a simplex comes together after 16 iterations and 67 candidates, a poll takes 40 and finds nothing
        let run = |max_iterations| Bowl::searched(|_| CandidateRank::feasible(0.0), max_iterations);
        let (whole, lists) = run(400);
        assert_eq!((whole.stopped, Bowl::candidates(&lists)), (OptimizeStop::Converged, 67 + 40 + 67));
        for (bound, candidates) in [(17, 67 + 1), (16 + 39, 67 + 39)] {
            let (cut, lists) = run(bound);
            assert_eq!((cut.stopped, Bowl::candidates(&lists)), (OptimizeStop::MaxIterations, candidates), "{bound} iterations");
        }
    }

    #[test]
    fn a_judge_that_fails_ends_the_search() {
        let search = SimplexSearch { limits: vec![Bowl::BOX], max_iterations: 10 };
        let failed = search.run(&[0.5], &mut |_| Err(Failure::Cancelled));
        assert!(matches!(failed, Err(Failure::Cancelled)), "{failed:?}");
        let short = search.run(&[0.5], &mut |_| Ok(Vec::new()));
        assert!(matches!(short, Err(Failure::Backend(_))), "{short:?}");
    }
}
