//! A crossed expression over a whole step that no accepted slope leads to: the first after a jump, and the first of a run. The slope at the
//! point before such a step says nothing of what the expression does in it, so the step is followed along its own interpolant.
//!
//! The first look is the cubic through the values and the slopes at the two stages, each value corrected by what its first-order solve left
//! out. An expression that stays further from its level than it moves in the step is done with there. Any other is looked at again, with its
//! value just after the start of the step, which two more solves give: that tells a value that jumped from one that goes on, and takes the
//! interpolant to the fourth order. How far the two interpolants lie apart, with the correction of the stages, is the estimate of the error. It
//! is an estimate and no bound: a term of a higher order that both leave out is in neither.

use piperine_analog_solver::device::CrossingSlope;

/// What a crossed expression did at an accepted point, as the next step reads it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CrossedPoint {
    /// Its slope there.
    pub(super) slope: CrossingSlope,
    /// Its value, which the run compares the next one with.
    pub(super) value: f64,
    /// By param: its derivative at the fixed time of the point; `None` for a value that was not on its way to the level.
    pub(super) fixed: Vec<Option<f64>>,
    /// Whether a zero-width solve gave the value, which the derivatives are not of.
    pub(super) replaced: bool,
}

impl CrossedPoint {
    /// Whether the value at the point, on its way to the level, goes on to it: up from under it, or down from over it.
    pub(super) fn heads_for_its_level(&self) -> bool {
        if self.value > 0.0 { self.slope.slope < 0.0 } else { self.slope.slope >= 0.0 }
    }

    /// How the value at the point moves with the param `param`, by which the time of the point moves by `time`.
    pub(super) fn moves_by(&self, param: usize, time: f64) -> f64 {
        self.fixed[param].unwrap_or(0.0) + self.slope.slope * time
    }

    /// The same where the derivative is that of the value; `None` where it is not known.
    pub(super) fn known_to_move_by(&self, param: usize, time: f64) -> Option<f64> {
        self.fixed[param].filter(|_| !self.replaced).map(|fixed| fixed + self.slope.slope * time)
    }

    /// Whether the value rose to the point and stands under its level by no more than `reach`: a step that falls from there makes the point a
    /// near miss.
    pub(super) fn is_near(&self, reach: f64) -> bool {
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
    /// The estimate of the error of the value.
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

/// Where a crossed expression rises through its level inside a step whose crossings are not located.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rise {
    /// The time since the start, as a part of the step.
    pub(super) at: f64,
    /// The slope of the interpolant there, per second.
    pub(super) slope: f64,
    /// Its second derivative there, per second squared.
    curvature: f64,
    /// The estimate of the error of the slope: of the interpolant itself, and of the place it is read at.
    slope_error: f64,
}

impl Rise {
    /// The largest part of a derivative its error may be: what a derivative is right to, or refused.
    pub(super) const RESOLVED: f64 = 1e-4;

    /// Whether the rise lies within `ttol` seconds of an extremum of the expression.
    pub(super) fn grazes(&self, ttol: f64) -> bool {
        self.slope.abs() <= self.curvature.abs() * ttol
    }

    /// How the time of the rise moves with a param the expression moves with by `fixed`, known to within `error`, at a fixed time; `None` where the step does not
    /// resolve it. What is no number is not resolved.
    pub(super) fn time_motion(&self, (fixed, error): (f64, f64)) -> Option<f64> {
        let unresolved = error * self.slope + self.slope_error * fixed.abs();
        (self.slope > 0.0 && unresolved <= Self::RESOLVED * self.slope * fixed.abs()).then_some(-fixed / self.slope)
    }
}

/// What is known of a crossed expression where a step starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct StepOrigin {
    /// Its value and its slope at the accepted point before the step; `None` in the first step of a run.
    pub(super) before: Option<(f64, f64)>,
    /// Whether the step reads a jump.
    pub(super) after_jump: bool,
}

/// A crossed expression just after the start of a step, from a solve there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct OriginValue {
    /// Its value.
    pub(super) value: f64,
    /// Whether it is another value than before the jump, and no motion that goes on.
    pub(super) jumped: bool,
}

/// A crossed expression from the start of a step to its end.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CrossedPath {
    /// The two stages.
    stages: [StageValue; 2],
    /// Where the step starts.
    origin: StepOrigin,
    /// The value just after the start; `None` in a first look, or where no solve gave it.
    start: Option<OriginValue>,
    /// The coefficients of the interpolant by the powers of `w`, the time from the end of the step in lengths of it.
    powers: Vec<f64>,
    /// The coefficient of the highest term, which is that times `w^2 (w - first)` in a first look and `w^2 (w - first)^2` in a second.
    highest: f64,
}

impl CrossedPath {
    /// The halvings that take a root from the length of a step to the last bit of a double.
    const HALVINGS: usize = 60;

    /// What is nothing beside the motion of an expression.
    const NOTHING: f64 = 1e-12;

    /// The first look at the path through `stages`, the last of which ends the step.
    pub(super) fn new(stages: [StageValue; 2], origin: StepOrigin) -> CrossedPath {
        let [first, last] = stages;
        let width = first.elapsed / last.elapsed - 1.0;
        let (from, to) = (first.value + first.left_out, last.value + last.left_out);
        let (slope, end) = (first.slope * last.elapsed, last.slope * last.elapsed);
        let square = (from - to - end * width) / (width * width);
        let cube = (slope - end - 2.0 * square * width) / (width * width);
        CrossedPath { stages, origin, start: None, powers: vec![to, end, square - cube * width, cube], highest: cube }
    }

    /// The second look, with the value `start` just after the start of the step.
    pub(super) fn from_start(mut self, start: OriginValue) -> CrossedPath {
        let first = self.first();
        // `w^2 (w - first)^2` is 0 with its slope at both stages, and `(1 + first)^2` at the start
        let fourth = (start.value - Self::at(&self.powers, -1.0)) / ((1.0 + first) * (1.0 + first));
        for (power, more) in self.powers.iter_mut().skip(2).zip([first * first, -2.0 * first]) {
            *power += fourth * more;
        }
        self.powers.push(fourth);
        self.highest = fourth;
        self.start = Some(start);
        self
    }

    /// The time from the end of the step to its first stage, in lengths of the step.
    fn first(&self) -> f64 {
        self.stages[0].elapsed / self.stages[1].elapsed - 1.0
    }

    /// The polynomial `powers` at `w`.
    fn at(powers: &[f64], w: f64) -> f64 {
        powers.iter().rev().fold(0.0, |sum, power| sum * w + power)
    }

    /// The derivative of the polynomial `powers`.
    fn derivative(powers: &[f64]) -> Vec<f64> {
        (0u32..).zip(powers).skip(1).map(|(power, coefficient)| f64::from(power) * coefficient).collect()
    }

    /// Where the polynomial `powers` changes its sign inside the step, in order: once at most between two places where its derivative does.
    fn sign_changes(powers: &[f64]) -> Vec<f64> {
        if powers.len() < 2 {
            return Vec::new();
        }
        let mut places = vec![-1.0];
        places.extend(Self::sign_changes(&Self::derivative(powers)));
        places.push(0.0);
        places.windows(2).filter_map(|ends| Self::sign_change(powers, [ends[0], ends[1]])).collect()
    }

    /// Where the polynomial `powers`, which is monotone between `low` and `high`, changes its sign there.
    fn sign_change(powers: &[f64], [mut low, mut high]: [f64; 2]) -> Option<f64> {
        let from = Self::at(powers, low);
        if from * Self::at(powers, high) >= 0.0 {
            return None;
        }
        for _ in 0..Self::HALVINGS {
            let middle = 0.5 * (low + high);
            if from * Self::at(powers, middle) > 0.0 { low = middle } else { high = middle }
        }
        Some(0.5 * (low + high))
    }

    /// The interpolant at `at`, with the estimate of its error.
    fn turn(&self, at: f64) -> Turn {
        let (w, from_first) = (at - 1.0, at - 1.0 - self.first());
        let highest = self.highest * w * w * from_first * if self.start.is_some() { from_first } else { 1.0 };
        Turn { at, value: Self::at(&self.powers, w), error: self.left_out() + highest.abs() }
    }

    /// The most a stage left out.
    fn left_out(&self) -> f64 {
        let [first, last] = self.stages;
        first.left_out.abs().max(last.left_out.abs())
    }

    /// The slope of the interpolant at `at`, per second.
    pub(super) fn slope(&self, at: f64) -> f64 {
        Self::at(&Self::derivative(&self.powers), at - 1.0) / self.stages[1].elapsed
    }

    /// Where the interpolant rises through the level inside the step, the first place if there are more; `None` where it does not. One
    /// that starts over the level by no more than its error rises at the start.
    pub(super) fn rise(&self) -> Option<Rise> {
        let mut places = vec![-1.0];
        places.extend(Self::sign_changes(&Self::derivative(&self.powers)));
        places.push(0.0);
        let rising = |ends: &&[f64]| Self::at(&self.powers, ends[0]) <= 0.0 && Self::at(&self.powers, ends[1]) > 0.0;
        let inside = places.windows(2).find(rising).map(|ends| Self::sign_change(&self.powers, [ends[0], ends[1]]).unwrap_or(ends[0]));
        let start = self.turn(0.0);
        let at_the_start = || (start.value > 0.0 && start.value <= start.error + self.nothing()).then_some(-1.0);
        inside.or_else(at_the_start).map(|w| self.rise_at(w))
    }

    /// The rise at `w`, the time from the end of the step in lengths of it.
    fn rise_at(&self, w: f64) -> Rise {
        let (length, first) = (self.stages[1].elapsed, self.first());
        let slopes = Self::derivative(&self.powers);
        let slope = Self::at(&slopes, w) / length;
        let curvature = Self::at(&Self::derivative(&slopes), w) / (length * length);
        // the value at the start is none of the four the cubic is drawn through, so how far off the cubic is there tells of all it leaves out, of the
        // stages too: the most the highest term and its slope are in the step. Without that value the cubic tells only of itself
        let (value_error, slope_error) = if self.start.is_some() {
            (self.highest.abs(), 2.0 * self.highest.abs())
        } else {
            (self.turn(w + 1.0).error, (self.highest * w * (3.0 * w - 2.0 * first)).abs() + self.left_out())
        };
        let of_the_interpolant = slope_error / length;
        let of_the_place = (curvature / slope).abs() * value_error;
        Rise { at: w + 1.0, slope, curvature, slope_error: of_the_interpolant + of_the_place }
    }

    /// The extrema of the interpolant inside the step, in order.
    fn extrema(&self) -> Vec<Turn> {
        Self::sign_changes(&Self::derivative(&self.powers)).into_iter().map(|w| self.turn(w + 1.0)).collect()
    }

    /// The derivative of the expression at `at` by a param, at a fixed time, from those at the two stages.
    pub(super) fn fixed_at(&self, at: f64, [first, last]: [f64; 2]) -> f64 {
        last + (last - first) * (at - 1.0) / -self.first()
    }

    /// The derivative at `at` as [`fixed_at`](Self::fixed_at), with the estimate of its error, where `start` is that just after the start of the step: the parabola
    /// through the three, whose highest term is the most the stages and the parabola are off by. Without that at the start, what it changes by over the step.
    pub(super) fn fixed_with_error(&self, at: f64, stages: [f64; 2], start: Option<f64>) -> (f64, f64) {
        let (line, first, w) = (self.fixed_at(at, stages), self.first(), at - 1.0);
        let Some(start) = start else { return (line, ((stages[1] - stages[0]) / first).abs()) };
        let square = (start - self.fixed_at(0.0, stages)) / (1.0 + first);
        (line + square * w * (w - first), square.abs())
    }

    /// The value at the first stage.
    pub(super) fn first_value(&self) -> f64 {
        self.stages[0].value
    }

    /// The slope at the first stage, which with that at the end tells the curvature.
    pub(super) fn middle(&self, start: f64) -> CrossingSlope {
        CrossingSlope { time: start + self.stages[0].elapsed, slope: self.stages[0].slope }
    }

    /// How far the expression moves in the step and at its start, and how near its level it comes, by what a first look knows of it.
    fn sweep(&self) -> (f64, f64) {
        let before = self.origin.before.map(|(value, _)| value);
        let looked = std::iter::once(self.turn(0.0)).chain(self.extrema()).map(|turn| turn.value);
        let values: Vec<f64> = before.into_iter().chain(looked).chain(self.stages.map(|stage| stage.value)).collect();
        let (least, most) = values.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), value| (least.min(*value), most.max(*value)));
        let nearest = values.iter().fold(f64::INFINITY, |nearest, value| nearest.min(value.abs()));
        (most - least, nearest)
    }

    /// Whether the expression stays further from its level than it moves in the step.
    pub(super) fn stays_apart(&self) -> bool {
        let (moves, nearest) = self.sweep();
        nearest > moves + self.left_out()
    }

    /// What is nothing beside the motion of the expression in the step: a reach under it is the rounding of a derivative that is 0.
    pub(super) fn nothing(&self) -> f64 {
        Self::NOTHING * self.sweep().0
    }

    /// Whether a solve gave the value just after the start.
    pub(super) fn has_start(&self) -> bool {
        self.start.is_some()
    }

    /// Whether the turn at the start is the value of the accepted point before the step, which no jump changed.
    pub(super) fn starts_as_it_was(&self) -> bool {
        self.origin.before.is_some() && !self.jumps()
    }

    /// The value just after the start of the step: as solved there, as it was before a jump that left it, or by the interpolant.
    fn start(&self) -> Turn {
        match (self.start, self.origin.before) {
            (Some(start), Some((value, _))) if !start.jumped => Turn { at: 0.0, value, error: 0.0 },
            (Some(start), _) => Turn { at: 0.0, value: start.value, error: 0.0 },
            (None, _) => self.turn(0.0),
        }
    }

    /// Whether the value may be another one after the jump the step reads than before it.
    fn jumps(&self) -> bool {
        self.origin.after_jump && self.start.is_none_or(|start| start.jumped)
    }

    /// Whether the jump the step reads took the expression past its level, so that its crossing is at the time of the jump.
    pub(super) fn starts_past(&self) -> bool {
        let start = self.start();
        self.jumps() && start.value > start.error
    }

    /// Whether the expression ends the step under its value before it.
    pub(super) fn falls(&self) -> bool {
        self.origin.before.is_some_and(|(before, _)| self.stages[1].value < before)
    }

    /// Whether the expression turns at the start, which goes on to `next`: a value that jumped is a turn on the side it came from, and one that
    /// did not is one only where its slope turns round. A value that goes on through its level is a crossing and no turn.
    fn turns_at_the_start(&self, next: f64) -> bool {
        let (start, before) = (self.start().value, self.origin.before);
        let from_above = before.is_some_and(|(value, _)| value > 0.0);
        let turned = before.filter(|_| !self.jumps()).is_none_or(|(_, slope)| if from_above { slope < 0.0 } else { slope >= 0.0 });
        self.origin.after_jump && turned && if from_above { next > start } else { next < start }
    }

    /// Where it turns in the step: at its extrema, and at the jump when it starts as one. A step whose crossing `rose` has the event whatever
    /// the jump did, so its start is no turn.
    pub(super) fn turns(&self, rose: bool) -> Vec<Turn> {
        let mut turns = self.extrema();
        let next = turns.first().map_or(self.stages[1].value, |turn| turn.value);
        if !rose && self.turns_at_the_start(next) {
            turns.insert(0, self.start());
        }
        turns
    }

    /// Whether the expression passes its level upwards inside the step more often than the run saw, which reads the ends alone: once where
    /// the crossing `rose`. Between two ends over the level it sees none, and no small move of a param makes it see one: the edge that a
    /// crossing's own reaction throws back under the level, and that comes over it again in the step, hides nothing.
    pub(super) fn hides_a_crossing(&self, rose: bool) -> bool {
        if self.origin.before.is_some_and(|(value, _)| value > 0.0) && self.stages[1].value > 0.0 {
            return false;
        }
        let before = self.origin.before.filter(|_| self.jumps()).map(|(value, _)| value);
        let inside = std::iter::once(self.start()).chain(self.extrema()).map(|turn| turn.value);
        let values: Vec<f64> = before.into_iter().chain(inside).chain([self.stages[1].value]).collect();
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

    /// The paths the tests look at.
    struct Paths;

    impl Paths {
        /// A path from what the expression and its slope are at a time, with nothing left out of its stages.
        fn path(value: impl Fn(f64) -> f64, slope: impl Fn(f64) -> f64, before: f64) -> CrossedPath {
            let stage = |elapsed: f64| StageValue { elapsed, value: value(elapsed), left_out: 0.0, slope: slope(elapsed) };
            let origin = StepOrigin { before: Some((before, 0.0)), after_jump: true };
            CrossedPath::new([stage(FIRST * LENGTH), stage(LENGTH)], origin).from_start(OriginValue { value: value(0.0), jumped: true })
        }

        /// A path that goes on through the start of the step, where a jump elsewhere left it.
        fn going_on(value: impl Fn(f64) -> f64, slope: impl Fn(f64) -> f64) -> CrossedPath {
            let mut path = Paths::path(&value, &slope, value(0.0));
            path.origin.before = Some((value(0.0), slope(0.0)));
            path.start = Some(OriginValue { value: value(0.0), jumped: false });
            path
        }

        /// The parabola of 1e12 V/s2 whose peak, `peak` volts over the level, is `at` seconds after the jump.
        fn parabola(peak: f64, at: f64) -> CrossedPath {
            Paths::path(|time| peak - 1e12 * (time - at).powi(2), |time| -2e12 * (time - at), -1.0)
        }
    }

    #[test]
    fn a_peak_anywhere_in_the_step_is_found_where_it_is() {
        for at in [0.02e-6, 0.1e-6, 0.15e-6, 0.22e-6] {
            let path = Paths::parabola(-5e-7, at);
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
        let turns = Paths::parabola(-1e-3, 0.15e-6).turns(false);
        assert!(!turns.is_empty() && turns.iter().all(|turn| !turn.may_cross(1e-6)), "{turns:?}");
    }

    #[test]
    fn a_rise_has_the_slope_of_its_own_place_and_not_of_the_end() {
        // 2.5e-3 V over the level at the peak: the rise is 50 ns before it, with the slope 2 a d = 1e5 V/s wherever the peak is
        for peak in [0.15e-6, 0.25e-6, 0.26e-6, 0.27e-6, 0.299e-6] {
            let rise = Paths::parabola(2.5e-3, peak).rise().expect("it rises in the step");
            assert!((rise.at * LENGTH - (peak - 50e-9)).abs() < 1e-14, "a peak at {peak}: {rise:?}");
            assert!((rise.slope - 1e5).abs() < 1e-3 && rise.time_motion((-1.0, 0.0)).is_some_and(|time| (time - 1e-5).abs() < 1e-12), "a peak at {peak}: {rise:?}");
            assert!(rise.grazes(51e-9) && !rise.grazes(49e-9), "a peak at {peak}: {rise:?}");
        }
        assert_eq!(Paths::parabola(-1e-3, 0.15e-6).rise(), None);
    }

    #[test]
    fn a_rise_the_step_does_not_resolve_has_no_sound_slope() {
        // five radians of a sine in one step
        let rate = 5.0 / LENGTH;
        let coarse = Paths::path(|time| (rate * time).sin() - 0.9, |time| rate * (rate * time).cos(), -1.0);
        assert!(coarse.rise().is_none_or(|rise| rise.time_motion((-1.0, 0.0)).is_none()), "{coarse:?}");
    }

    #[test]
    fn a_derivative_that_changes_in_the_step_is_right_or_refused() {
        // `A sin(w t + 0.5)` by `A`, at the level it has a tenth of the step after the start: the line through the stages is 1 % off at w h = 0.2
        let given = |turned: f64, from_start: bool| {
            let (rate, sine) = (turned / LENGTH, |time: f64| (turned * time / LENGTH + 0.5).sin());
            let level = sine(0.1 * LENGTH);
            let path = Paths::path(|time| sine(time) - level, |time| rate * (rate * time + 0.5).cos(), -1.0);
            let right = -level / (rate * (0.1 * turned + 0.5).cos());
            let fixed = path.fixed_with_error(path.rise().expect("it rises").at, [sine(FIRST * LENGTH), sine(LENGTH)], from_start.then(|| sine(0.0)));
            path.rise().and_then(|rise| rise.time_motion(fixed)).map(|time| time / right - 1.0)
        };
        for turned in [0.4, 0.2, 0.1, 0.05] {
            assert_eq!((given(turned, true), given(turned, false)), (None, None), "{turned}");
        }
        assert!(given(0.01, true).is_some_and(|error| error.abs() < 1e-6), "{:?}", given(0.01, true));
        assert_eq!(given(0.01, false), None);
    }

    #[test]
    fn both_touches_of_one_step_are_found() {
        // a cubic with a peak at 0.05 us and a valley at 0.2 us
        let (peak, valley, scale) = (0.05e-6, 0.2e-6, 1e18);
        let slope = |time: f64| scale * (time - peak) * (time - valley);
        let value = |time: f64| scale * (time.powi(3) / 3.0 - (peak + valley) * time.powi(2) / 2.0 + peak * valley * time);
        for (touched, position) in [(peak, 0), (valley, 1)] {
            let path = Paths::path(|time| value(time) - value(touched), slope, -1.0);
            let turns = path.extrema();
            assert_eq!(turns.len(), 2, "{turns:?}");
            assert!((turns[position].at * LENGTH - touched).abs() < 1e-12, "{turns:?}");
            assert!(turns[position].may_cross(1e-9), "{turns:?}");
        }
        // the fifth value tells a cubic from a wave of a higher order, so a level 1 mV over the peak is clear of it
        let apart = Paths::path(|time| value(time) - value(peak) - 1e-3, slope, -1.0);
        assert!(apart.turns(false).iter().all(|turn| !turn.may_cross(1e-6)), "{apart:?}");
    }

    #[test]
    fn a_crossing_that_goes_on_is_no_turn_for_either_watch() {
        // a sine of 1 kHz landed 1 ps after its zero, whose reaction starts the step
        let rate = 2e3 * std::f64::consts::PI;
        for sign in [1.0, -1.0] {
            let path = Paths::going_on(|time| sign * (rate * (time + 1e-12)).sin(), |time| sign * rate * (rate * (time + 1e-12)).cos());
            assert!(path.turns(false).is_empty() && !path.hides_a_crossing(false), "{path:?}");
        }
    }

    #[test]
    fn a_value_that_turns_round_or_jumps_back_at_the_start_is_a_turn() {
        let mut corner = Paths::going_on(|time| -1e-9 - 1e3 * time, |_| -1e3);
        corner.origin.before = Some((-1e-9, 1e3));
        assert_eq!(corner.turns(false).len(), 1, "it rose to there and falls from there");
    }

    #[test]
    fn a_value_thrown_back_hides_a_crossing_only_from_an_end_under_the_level() {
        // it had crossed, the jump took it 1 mV back, and it is over the level again before the end: the run sees no second crossing
        let thrown_back = Paths::path(|time| 1e5 * time - 1e-3, |_| 1e5, 1e-9);
        assert!(!thrown_back.hides_a_crossing(false));
        assert!(thrown_back.turns(false).iter().all(|turn| !turn.may_cross(1e-6)), "{thrown_back:?}");
        // the same with an end under the level: over it at 0.1 us, and back under it at 0.2 us
        let back_under = Paths::path(|time| 1e12 * (time - 1e-7) * (2e-7 - time), |time| 1e12 * (3e-7 - 2.0 * time), 1e-9);
        assert!(back_under.hides_a_crossing(false));
    }

    #[test]
    fn the_error_is_told_where_the_cubic_has_no_highest_term() {
        // a cosine of 10 V that peaks half way between the stages, 0.3 radians in the step
        let (peak, rate) = (0.5 * (1.0 + FIRST) * LENGTH, 0.3 / LENGTH);
        let path = Paths::path(|time| 10.0 * (rate * (time - peak)).cos() - 10.0, |time| -10.0 * rate * (rate * (time - peak)).sin(), -1.0);
        let turns = path.extrema();
        assert_eq!(turns.len(), 1, "{turns:?}");
        assert!(turns[0].value.abs() < turns[0].error, "{turns:?}");
    }

    #[test]
    fn a_crossing_the_ends_do_not_show_is_told() {
        // over the level between two ends under it, and at the jump alone
        assert!(Paths::parabola(1e-3, 0.15e-6).hides_a_crossing(false));
        assert!(Paths::path(|time| 0.01 - 1e6 * time, |_| -1e6, -1.0).hides_a_crossing(false));
        assert!(Paths::path(|_| -1.0, |_| 0.0, -1.0).stays_apart());
        // the jump took it over the level, where it stays: the crossing the run has
        let jumped = Paths::path(|_| 1.0, |_| 0.0, -1.0);
        assert!(!jumped.hides_a_crossing(true) && jumped.starts_past() && jumped.turns(true).is_empty());
    }

    #[test]
    fn what_a_first_order_stage_leaves_out_is_put_back_and_bounds_the_error() {
        // the charge of a current that falls as `2 (at - time)`: a backward-Euler stage leaves out half its width squared times the curvature
        let at = 0.15e-6;
        let stage = |elapsed: f64| StageValue { elapsed, value: -5e-7 + 1e12 * (2.0 * elapsed * (at - elapsed) - at * at), left_out: 1e12 * elapsed * elapsed, slope: 2e12 * (at - elapsed) };
        let start = -5e-7 - 1e12 * at * at;
        let origin = StepOrigin { before: Some((start, 2e12 * at)), after_jump: true };
        let path = CrossedPath::new([stage(FIRST * LENGTH), stage(LENGTH)], origin).from_start(OriginValue { value: start, jumped: false });
        let turns = path.extrema();
        assert!((turns[0].value + 5e-7).abs() < 1e-9 && turns[0].may_cross(0.0), "{turns:?}");
    }
}
