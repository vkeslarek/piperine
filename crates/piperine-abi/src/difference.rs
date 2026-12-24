//! The derivative of a pure function by central differences, or the answer that it has none: a tool of the host, used where a
//! device declares no partial. It is no part of the device contract, and no device reads it.
//!
//! A central difference over a jump or a corner is a finite number and no derivative. What tells them apart is how the function
//! changes with the step `s`. Its *rise* is `f(+s) - f(-s)` and its *bend* `|f(+s) - 2 f(0) + f(-s)|`. When the step falls by 8,
//! a bend falls by 64 where the function is smooth, by 8 at a corner and not at all at a jump, and a rise falls by 8 but at a
//! jump. So two neighbouring steps are compared, and a shorter pair is tried while they disagree: a steep function looks like a
//! jump until the step is short beside its own scale. A corner that two pairs in a row show is one, though rounding may hide it at a
//! shorter step.
//!
//! The first step is 1e-6 of the scale of the param. The last is the first over `8^4`, 2.4e-10: there the rounding of a value the
//! function reads is 1e-6 of its step, as much as two slopes may differ by, and a shorter step tells nothing.

/// How one value a function reads moved it, alone, over the step [`CentralDifference::slope`] asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReadRise {
    /// The change of the function, the other values held.
    pub rise: f64,
    /// The value in the middle.
    pub value: f64,
    /// The change of the value.
    pub change: f64,
}

impl ReadRise {
    /// How far the rounding of the value may move the function. At most half the rise, which no jump and no corner hides under.
    fn rounding(&self) -> f64 {
        if !self.rise.is_finite() {
            return 0.0;
        }
        let part = CentralDifference::ROUNDINGS * f64::EPSILON * (self.value / self.change).abs();
        self.rise.abs() * part.min(0.5)
    }
}

/// The function at one step to either side.
#[derive(Clone, Copy, Debug)]
struct StepEnds {
    /// Its value ahead.
    ahead: f64,
    /// Its value behind.
    behind: f64,
}

impl StepEnds {
    /// The change from behind to ahead.
    fn rise(self) -> f64 {
        self.ahead - self.behind
    }

    /// How far the two stand from a line through `middle`.
    fn bend(self, middle: f64) -> f64 {
        ((self.ahead - middle) - (middle - self.behind)).abs()
    }

    /// The larger magnitude of the two.
    fn magnitude(self) -> f64 {
        self.ahead.abs().max(self.behind.abs())
    }
}

/// Two neighbouring steps, the second [`CentralDifference::SHRINK`] times the shorter.
#[derive(Clone, Copy, Debug)]
struct StepPair {
    /// The function in the middle.
    middle: f64,
    /// At the longer step.
    wide: StepEnds,
    /// At the shorter step.
    narrow: StepEnds,
}

impl StepPair {
    /// A bend that falls by this or more is of a smooth function: the middle, by ratio, of the 8 of a corner and the 64 of a curve.
    const FALLS: f64 = CentralDifference::SHRINK * 2.0 * std::f64::consts::SQRT_2;

    /// Whether every value is finite.
    fn is_finite(&self) -> bool {
        self.middle.is_finite() && self.wide.rise().is_finite() && self.narrow.rise().is_finite()
    }

    /// How far rounding may move a rise or a bend, `reads` of it from the values the function reads.
    fn rounding(&self, reads: f64) -> f64 {
        let largest = self.middle.abs().max(self.wide.magnitude()).max(self.narrow.magnitude());
        CentralDifference::ROUNDINGS * f64::EPSILON * largest + reads
    }

    /// Whether the slope over the longer step is the derivative: the two slopes agree, and there is no corner.
    fn has_slope(&self, reads: f64) -> bool {
        self.slopes_agree(reads) && self.has_no_corner(reads)
    }

    /// Whether the two slopes agree and the bend is that of a corner.
    fn has_corner(&self, reads: f64) -> bool {
        self.slopes_agree(reads) && !self.has_no_corner(reads)
    }

    /// Whether the slopes over the two steps are one.
    fn slopes_agree(&self, reads: f64) -> bool {
        let (rise, bend) = (self.narrow.rise(), self.narrow.bend(self.middle));
        let apart = (self.wide.rise() / CentralDifference::SHRINK - rise).abs();
        self.is_finite() && apart <= CentralDifference::AGREES * (rise.abs() + bend) + self.rounding(reads)
    }

    /// Whether the bend is that of a curve, or none.
    fn has_no_corner(&self, reads: f64) -> bool {
        let bend = self.narrow.bend(self.middle);
        bend <= CentralDifference::AGREES * self.narrow.rise().abs() + self.rounding(reads) || self.wide.bend(self.middle) >= Self::FALLS * bend
    }

    /// Whether the rise falls away faster than the step does, as that of `x^3` at 0: the derivative is 0, which no two slopes agree on.
    fn is_level(&self, reads: f64) -> bool {
        self.is_finite() && self.wide.rise().abs() >= Self::FALLS * self.narrow.rise().abs() && self.has_no_corner(reads)
    }
}

/// The central difference of one real a function writes, along one motion of what it reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CentralDifference {
    /// The first step to either side; finite and above 0.
    pub step: f64,
    /// The real in the middle.
    pub middle: f64,
}

impl CentralDifference {
    /// The first step, as a part of the scale of what moves.
    pub const RELATIVE_STEP: f64 = 1e-6;

    /// How many times shorter each step is than the one before.
    pub const SHRINK: f64 = 8.0;

    /// How many pairs of steps are tried at most.
    pub const PAIRS: usize = 4;

    /// Two slopes that differ by this part agree: the bend, over the first step, of a function whose slope changes by its own size
    /// over the scale of what moves.
    pub const AGREES: f64 = Self::RELATIVE_STEP;

    /// How many roundings a rise or a bend may be off by: 16 in each of the four values it is made of.
    const ROUNDINGS: f64 = 64.0;

    /// The derivative, or `None` where the function has none or one that no step tells: it jumps, has a corner, is not finite, or is
    /// steeper than the last step resolves.
    ///
    /// `ends` gives the real ahead and behind at a step; it is asked for each step at most once, the longest first. `reads` gives, for
    /// a step ahead, what each value that moves does alone; it is asked at most once, and only when the first pair disagrees. A
    /// smooth function gives the difference over the longest step whose pair agrees, the first one but where it is steep.
    pub fn slope<E>(&self, mut ends: impl FnMut(f64) -> Result<(f64, f64), E>, reads: impl FnOnce(f64) -> Result<Vec<ReadRise>, E>) -> Result<Option<f64>, E> {
        let mut at = |step: f64| ends(step).map(|(ahead, behind)| StepEnds { ahead, behind });
        let mut wide_step = self.step;
        let mut pair = StepPair { middle: self.middle, wide: at(wide_step)?, narrow: at(wide_step / Self::SHRINK)? };
        if pair.has_slope(0.0) {
            return Ok(Some(pair.wide.rise() / (2.0 * wide_step)));
        }
        let rounding: f64 = reads(self.last_step())?.iter().map(ReadRise::rounding).sum();
        let mut had_corner = false;
        for tried in 1..=Self::PAIRS {
            if pair.has_slope(rounding) {
                return Ok(Some(pair.wide.rise() / (2.0 * wide_step)));
            }
            let has_corner = pair.has_corner(rounding);
            if had_corner && has_corner {
                return Ok(None);
            }
            had_corner = has_corner;
            if tried < Self::PAIRS {
                wide_step /= Self::SHRINK;
                pair = StepPair { middle: self.middle, wide: pair.narrow, narrow: at(wide_step / Self::SHRINK)? };
            }
        }
        Ok(pair.is_level(rounding).then(|| pair.narrow.rise() / (2.0 * self.last_step())))
    }

    /// The shortest step.
    fn last_step(&self) -> f64 {
        (0..Self::PAIRS).fold(self.step, |step, _| step / Self::SHRINK)
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use super::{CentralDifference, ReadRise};

    /// Functions written by hand, differenced along values that all move by the step.
    struct Written;

    impl Written {
        /// The derivative of `function` at `values`, each moving by 1 per unit, over a scale of 1.
        fn slope<const N: usize>(function: impl Fn([f64; N]) -> f64, values: [f64; N]) -> Option<f64> {
            let difference = CentralDifference { step: CentralDifference::RELATIVE_STEP, middle: function(values) };
            let ends = |step: f64| Ok::<_, Infallible>((function(values.map(|value| value + step)), function(values.map(|value| value - step))));
            let alone = |step: f64| {
                let moved = |k: usize| std::array::from_fn(|other| if other == k { values[other] + step } else { values[other] });
                Ok((0..N).map(|k| ReadRise { rise: function(moved(k)) - function(values), value: values[k], change: step }).collect())
            };
            difference.slope(ends, alone).unwrap_or_else(|never| match never {})
        }

        /// Asserts that `function` has the derivative `expected` at `value`, to the part two slopes may differ by.
        fn assert_slope(function: impl Fn(f64) -> f64, value: f64, expected: f64) {
            let found = Written::slope(|[x]: [f64; 1]| function(x), [value]).unwrap_or_else(|| panic!("no slope at {value:e}"));
            assert!((found - expected).abs() <= CentralDifference::AGREES * expected.abs(), "{found:e} at {value:e} is not {expected:e}");
        }

        /// Asserts that `function` has no derivative at `value`.
        fn assert_none(function: impl Fn(f64) -> f64, value: f64) {
            assert_eq!(Written::slope(|[x]: [f64; 1]| function(x), [value]), None, "at {value:e}");
        }
    }

    #[test]
    fn a_jump_has_no_slope() {
        Written::assert_none(|x| (x * 4.0).floor() / 4.0, 0.5);
        Written::assert_none(|x| if x > 0.5 { 1.0 } else { 0.0 }, 0.5);
        // -1, 0 and 1 stand on one line: only the slopes tell it from a slope
        Written::assert_none(|x| if x == 0.0 { 0.0 } else { x.signum() }, 0.0);
        // a small jump on a slope
        Written::assert_none(|x| if x > 0.5 { x + 1e-9 } else { x }, 0.5);
    }

    #[test]
    fn a_corner_has_no_slope() {
        Written::assert_none(f64::abs, 0.0);
        Written::assert_none(|x| 5.0 + x.max(1.0), 1.0);
        Written::assert_none(f64::sqrt, 0.0);
        // the slope changes by 1e-4 of itself: under rounding at the last step, but not at the first two pairs
        Written::assert_none(|x| if x > 1.0 { 3.0 * x + 3e-4 * (x - 1.0) } else { 3.0 * x }, 1.0);
    }

    #[test]
    fn a_smooth_function_has_its_slope_however_steep() {
        Written::assert_slope(|x| 3.0 * x - 2.0, 1.0, 3.0);
        Written::assert_slope(|x| x * x, 0.5, 1.0);
        // d exp(k (x - 1)) = k at 1; over the first step the exponent moves by 0.1 and by 1
        Written::assert_slope(|x| (1e5 * (x - 1.0)).exp(), 1.0, 1e5);
        Written::assert_slope(|x| (1e6 * (x - 1.0)).exp(), 1.0, 1e6);
        // a switch about as narrow as the first step, which stands on one line with its middle as a jump of three levels does
        Written::assert_slope(|x| (5e5 * x).tanh(), 0.0, 5e5);
        // exp(1000) overflows at the first step; exp(125) = 2e54 adds 2e-246 at the second
        Written::assert_slope(|x| x + 1e-300 * (1e9 * x).exp(), 0.0, 1.0);
    }

    #[test]
    fn a_function_that_is_level_has_the_slope_zero() {
        assert_eq!(Written::slope(|[_]: [f64; 1]| 7.0, [1.0]), Some(0.0));
        assert_eq!(Written::slope(|[x]: [f64; 1]| x * x, [0.0]), Some(0.0), "the vertex: both sides are equal");
        // a step far from the value
        assert_eq!(Written::slope(|[x]: [f64; 1]| x.floor(), [2.5]), Some(0.0));
        // x^3 has the slope s^2 over a step s, under 1e-18 at the last
        assert!(Written::slope(|[x]: [f64; 1]| x * x * x, [0.0]).is_some_and(|slope| slope.abs() < 1e-18));
    }

    #[test]
    fn what_two_reads_cancel_is_no_corner() {
        // only the rounding of 5.1 + s and 3.3 + s is left, 1e6 times as large; the slope is that rounding over the first step
        let found = Written::slope(|[u, v]: [f64; 2]| 1e6 * (u - v - 1.8), [5.1, 3.3]).expect("a smooth function");
        assert!(found.abs() <= 1e6 * 4.0 * f64::EPSILON * 5.1 / CentralDifference::RELATIVE_STEP, "{found:e}");
    }
}
