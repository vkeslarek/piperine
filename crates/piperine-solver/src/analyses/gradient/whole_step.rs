//! A crossed expression over a whole step that no accepted slope leads to: the first after a jump, and the first of a run. The slope at the
//! point before such a step says nothing of what the expression does in it, so the step is followed along its own interpolant.
//!
//! The interpolant is the cubic through the values and the slopes at the two stages, taken back to the start of the step. The stages of such
//! a step are of first order: each value is corrected by what its solve left out, which the derivative of the solve in its own width tells
//! beside `dx/dt`. The bound on the error of the interpolant is that correction and the cubic's own highest term.

use piperine_analog_solver::device::CrossingSlope;

/// What a crossed expression did at an accepted point, as the next step reads it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CrossedPoint {
    /// Its slope there.
    pub(super) slope: CrossingSlope,
    /// Its value.
    pub(super) value: f64,
    /// Whether a zero-width solve replaced the solution of the point, and with it the value the run compares the next one with.
    pub(super) replaced: bool,
    /// By param: its derivative at the fixed time of the point; 0 for a value that did not rise to the point.
    pub(super) fixed: Vec<f64>,
}

impl CrossedPoint {
    /// The value the run compares the next one with, where it is this one.
    pub(super) fn compared(&self) -> Option<f64> {
        (!self.replaced).then_some(self.value)
    }

    /// Whether the value rose to the point, whose time moves by `time` with the param `param`, and stands under its level by no more than a change
    /// of the param by `change` moves it: a step that falls from there makes the point a near miss.
    pub(super) fn is_near(&self, param: usize, time: f64, change: f64) -> bool {
        let reach = ((self.fixed[param] + self.slope.slope * time) * change).abs();
        self.value <= 0.0 && self.slope.slope >= 0.0 && reach > 0.0 && -self.value <= reach
    }
}

/// The solution at one stage of a step looked at as a whole.
pub(super) struct StageLook {
    /// `dx/dt`.
    pub(super) rate: Vec<f64>,
    /// What the first-order solve of the stage left out of each unknown.
    pub(super) left_out: Vec<f64>,
    /// By param: the derivative of the unknowns, with the step moved as its start does.
    pub(super) moved: Vec<Vec<f64>>,
}

/// The crossed expression at one stage of a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct StageValue {
    /// The time since the start of the step, seconds.
    pub(super) elapsed: f64,
    /// Its value as solved.
    pub(super) value: f64,
    /// What the solve left out of it.
    pub(super) left_out: f64,
    /// Its slope.
    pub(super) slope: f64,
}

/// Where a crossed expression turns in a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Turn {
    /// The time since the start, as a part of the step: 0 at the jump the step reads.
    pub(super) at: f64,
    /// Its value.
    pub(super) value: f64,
    /// The bound on the error of the value.
    pub(super) error: f64,
}

impl Turn {
    /// Whether a change of the expression by `reach`, or the error of the value, may take the turn across the level: what is no number may.
    pub(super) fn may_cross(&self, reach: f64) -> bool {
        let bound = self.error + reach.abs();
        let margin = self.value.abs() - bound;
        bound != 0.0 && (margin <= 0.0 || margin.is_nan())
    }
}

/// A crossed expression from the start of a step to its end.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CrossedPath {
    /// The two stages.
    stages: [StageValue; 2],
    /// The value at the accepted point before the step, on the other side of the jump where it reads one.
    before: Option<f64>,
    /// Whether the step reads a jump.
    after_jump: bool,
    /// The cubic, with `w` the time from the end of the step in lengths of it: `value + slope w + square w^2 + cube w^2 (w - first)`.
    square: f64,
    /// Its highest coefficient.
    cube: f64,
}

impl CrossedPath {
    /// The path through `stages`, the last of which ends the step.
    pub(super) fn new(stages: [StageValue; 2], before: Option<f64>, after_jump: bool) -> CrossedPath {
        let [first, last] = stages;
        let width = first.elapsed / last.elapsed - 1.0;
        let (from, to) = (first.value + first.left_out, last.value + last.left_out);
        let (slope, end) = (first.slope * last.elapsed, last.slope * last.elapsed);
        let square = (from - to - end * width) / (width * width);
        let cube = (slope - end - 2.0 * square * width) / (width * width);
        CrossedPath { stages, before, after_jump, square, cube }
    }

    /// The time from the end of the step to its first stage, in lengths of the step.
    fn first(&self) -> f64 {
        self.stages[0].elapsed / self.stages[1].elapsed - 1.0
    }

    /// The interpolant at `at`, with the bound on its error.
    fn turn(&self, at: f64) -> Turn {
        let [first, last] = self.stages;
        let from_end = at - 1.0;
        let highest = self.cube * from_end * from_end * (from_end - self.first());
        let value = last.value + last.left_out + last.slope * last.elapsed * from_end + self.square * from_end * from_end + highest;
        Turn { at, value, error: first.left_out.abs().max(last.left_out.abs()) + highest.abs() }
    }

    /// The slope of the interpolant at `at`, per second.
    pub(super) fn slope(&self, at: f64) -> f64 {
        let (last, from_end) = (self.stages[1], at - 1.0);
        last.slope + (2.0 * self.square * from_end + self.cube * from_end * (3.0 * from_end - 2.0 * self.first())) / last.elapsed
    }

    /// The extrema of the interpolant inside the step, in order.
    fn extrema(&self) -> Vec<Turn> {
        let last = self.stages[1];
        let (second, first, constant) = (3.0 * self.cube, 2.0 * (self.square - self.cube * self.first()), last.slope * last.elapsed);
        let discriminant = first * first - 4.0 * second * constant;
        if discriminant < 0.0 {
            return Vec::new();
        }
        // the root that adds two numbers of one sign, and the other from the product of both
        let sum = -0.5 * (first + discriminant.sqrt().copysign(first));
        let mut inside: Vec<f64> = [sum / second, constant / sum].into_iter().map(|from_end| from_end + 1.0).filter(|at| *at > 0.0 && *at < 1.0).collect();
        inside.sort_by(f64::total_cmp);
        inside.into_iter().map(|at| self.turn(at)).collect()
    }

    /// The slope at the first stage, which with that at the end tells the curvature.
    pub(super) fn middle(&self, start: f64) -> CrossingSlope {
        CrossingSlope { time: start + self.stages[0].elapsed, slope: self.stages[0].slope }
    }

    /// Whether the jump the step reads took the expression past its level, so that its crossing is at the time of the jump.
    pub(super) fn starts_past(&self) -> bool {
        let start = self.turn(0.0);
        self.after_jump && start.value > start.error
    }

    /// Whether the expression ends the step under its value before it.
    pub(super) fn falls(&self) -> bool {
        self.before.is_some_and(|before| self.stages[1].value < before)
    }

    /// Where it turns in the step: at its extrema, and at the jump when it starts as one. A step whose crossing `rose` has the event whatever
    /// the jump did, so its start is no turn.
    pub(super) fn turns(&self, rose: bool) -> Vec<Turn> {
        let (start, mut turns) = (self.turn(0.0), self.extrema());
        let next = turns.first().map_or(self.stages[1].value, |turn| turn.value);
        let from_above = self.before.is_some_and(|before| before > 0.0);
        let is_turn = if from_above { next > start.value } else { next < start.value };
        if self.after_jump && !rose && is_turn {
            turns.insert(0, start);
        }
        turns
    }

    /// Whether the expression passes its level upwards inside the step more often than the run saw, which reads the ends alone: once where
    /// the crossing `rose`.
    pub(super) fn hides_a_crossing(&self, rose: bool) -> bool {
        let inside = std::iter::once(self.turn(0.0)).chain(self.extrema()).map(|turn| turn.value);
        let values: Vec<f64> = self.before.filter(|_| self.after_jump).into_iter().chain(inside).chain([self.stages[1].value]).collect();
        values.windows(2).filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0).count() > usize::from(rose)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The length of the step, seconds.
    const LENGTH: f64 = 2.5e-7;
    /// Where its first stage is, in lengths of it.
    const FIRST: f64 = 0.585_786_437_626_904_9;

    /// A path from what the expression and its slope are at a time, with nothing left out of its stages.
    fn path(value: impl Fn(f64) -> f64, slope: impl Fn(f64) -> f64, before: f64) -> CrossedPath {
        let stage = |elapsed: f64| StageValue { elapsed, value: value(elapsed), left_out: 0.0, slope: slope(elapsed) };
        CrossedPath::new([stage(FIRST * LENGTH), stage(LENGTH)], Some(before), true)
    }

    /// The parabola of 1e12 V/s2 whose peak, `peak` volts over the level, is `at` seconds after the jump.
    fn parabola(peak: f64, at: f64) -> CrossedPath {
        path(|time| peak - 1e12 * (time - at).powi(2), |time| -2e12 * (time - at), -1.0)
    }

    #[test]
    fn a_peak_anywhere_in_the_step_is_found_where_it_is() {
        for at in [0.02e-6, 0.1e-6, 0.15e-6, 0.22e-6] {
            let path = parabola(-5e-7, at);
            let turns = path.turns(false);
            assert_eq!(turns.len(), 1, "a peak at {at}: {turns:?}");
            assert!((turns[0].at * LENGTH - at).abs() < 1e-12, "{turns:?}");
            assert!((turns[0].value + 5e-7).abs() < 1e-12, "{turns:?}");
            assert!(turns[0].may_cross(1e-6) && !turns[0].may_cross(1e-8), "{turns:?}");
            assert!(!path.hides_a_crossing(false));
        }
    }

    #[test]
    fn a_peak_clearly_under_the_level_crosses_nothing() {
        let turns = parabola(-1e-3, 0.15e-6).turns(false);
        assert!(!turns.is_empty() && turns.iter().all(|turn| !turn.may_cross(1e-6)), "{turns:?}");
    }

    #[test]
    fn both_touches_of_one_step_are_found() {
        // a cubic with a peak at 0.05 us and a valley at 0.2 us
        let (peak, valley, scale) = (0.05e-6, 0.2e-6, 1e18);
        let slope = |time: f64| scale * (time - peak) * (time - valley);
        let value = |time: f64| scale * (time.powi(3) / 3.0 - (peak + valley) * time.powi(2) / 2.0 + peak * valley * time);
        for (touched, position) in [(peak, 0), (valley, 1)] {
            let path = path(|time| value(time) - value(touched), slope, -1.0);
            let turns = path.extrema();
            assert_eq!(turns.len(), 2, "{turns:?}");
            assert!((turns[position].at * LENGTH - touched).abs() < 1e-12, "{turns:?}");
            assert!(turns[position].may_cross(0.0), "{turns:?}");
        }
    }

    #[test]
    fn a_crossing_the_ends_do_not_show_is_told() {
        // over the level between two ends under it, and at the jump alone
        assert!(parabola(1e-3, 0.15e-6).hides_a_crossing(false));
        assert!(path(|time| 0.01 - 1e6 * time, |_| -1e6, -1.0).hides_a_crossing(false));
        // the jump took it over the level, where it stays: the crossing the run has
        let jumped = path(|_| 1.0, |_| 0.0, -1.0);
        assert!(!jumped.hides_a_crossing(true) && jumped.starts_past() && jumped.turns(true).is_empty());
    }

    #[test]
    fn what_a_first_order_stage_leaves_out_is_put_back_and_bounds_the_error() {
        // the charge of a current that falls as `2 (at - time)`: a backward-Euler stage leaves out half its width squared times the curvature
        let at = 0.15e-6;
        let stage = |elapsed: f64| StageValue { elapsed, value: -5e-7 + 1e12 * (2.0 * elapsed * (at - elapsed) - at * at), left_out: 1e12 * elapsed * elapsed, slope: 2e12 * (at - elapsed) };
        let path = CrossedPath::new([stage(FIRST * LENGTH), stage(LENGTH)], Some(-1e12 * at * at), true);
        let turns = path.extrema();
        assert!((turns[0].value + 5e-7).abs() < 1e-9 && turns[0].may_cross(0.0), "{turns:?}");
    }
}
