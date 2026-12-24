//! The derivative of a pure function by central differences, or the answer that it has none: a tool of the host, used where a
//! device declares no partial. It is no part of the device contract, and no device reads it.
//!
//! A central difference over a jump or a corner is a finite number and no derivative. What tells them apart is how the function
//! changes with the step `s`. Its *rise* is `f(+s) - f(-s)` and its *bend* `|f(+s) - 2 f(0) + f(-s)|`. When the step falls by 8,
//! a bend falls by 64 where the function is smooth, by 8 at a corner and not at all at a jump, and a rise falls by 8 but at a
//! jump. So two neighbouring steps are compared, and where they do not settle it other steps are tried: shorter ones first, as a
//! steep function looks like a jump until the step is short beside its own scale; then longer ones, as a function that loses digits
//! inside (`exp(x) - 1` near 0) or hardly moves beside its value shows its rounding at a short step and its slope at a long one. A
//! corner that two pairs in a row show, and a jump that every shorter pair shows with one height, are final.
//!
//! The first step is 1e-6 of the scale of the param. The shortest is the first over `8^4`, 2.4e-10: there the rounding of a value the
//! function reads is 1e-6 of its step, as much as two slopes may differ by, and a shorter step tells nothing. The longest is the
//! first times `8^6`, a quarter of the scale: the next would be longer than what moves.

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
    /// How far the rounding of the value may move the function.
    fn rounding(&self) -> f64 {
        if self.rise == 0.0 {
            return 0.0;
        }
        self.rise.abs() * CentralDifference::ROUNDINGS * f64::EPSILON * (self.value / self.change).abs()
    }

    /// Whether the value moves, over the longest step too, by too little to be told from its rounding.
    fn is_still(&self) -> bool {
        let longest = self.change * CentralDifference::SHRINK.powi(CentralDifference::SHORTER + CentralDifference::LONGER);
        longest.abs() <= CentralDifference::RESOLVED * f64::EPSILON * self.value.abs()
    }

    /// How far the rounding of all of `reads` may move the function: at most half the largest rise of one alone, which no jump and no
    /// corner hides under.
    fn rounding_of(reads: &[ReadRise]) -> f64 {
        let told = || reads.iter().filter(|read| read.rise.is_finite());
        let largest = told().map(|read| read.rise.abs()).fold(0.0, f64::max);
        told().map(ReadRise::rounding).sum::<f64>().min(0.5 * largest)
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

    /// Whether both are `middle`.
    fn is_flat(self, middle: f64) -> bool {
        self.ahead == middle && self.behind == middle
    }

    /// Whether the two differ from `middle`, but by too little to be told from rounding.
    fn is_faint(self, middle: f64) -> bool {
        let moved = self.rise().abs().max(self.bend(middle));
        !self.is_flat(middle) && moved < CentralDifference::RESOLVED * f64::EPSILON * middle.abs().max(self.magnitude())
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

    /// A bend that falls by less than this is of no corner: the middle, by ratio, of 1 and of the 8 of a corner.
    const HOLDS: f64 = 2.0 * std::f64::consts::SQRT_2;

    /// Whether every value is finite.
    fn is_finite(&self) -> bool {
        self.middle.is_finite() && self.wide.rise().is_finite() && self.narrow.rise().is_finite()
    }

    /// One rounding of the largest value.
    fn unit(&self) -> f64 {
        f64::EPSILON * self.middle.abs().max(self.wide.magnitude()).max(self.narrow.magnitude())
    }

    /// How far rounding may move a rise or a bend, `reads` of it from the values the function reads.
    fn rounding(&self, reads: f64) -> f64 {
        CentralDifference::ROUNDINGS * self.unit() + reads
    }

    /// Whether the slope over the longer step is the derivative: it stands above rounding, the two slopes agree, and there is no corner.
    fn has_slope(&self, reads: f64) -> bool {
        self.apart(reads) <= CentralDifference::AGREES && self.has_no_corner(reads) && self.is_resolved()
    }

    /// Whether the two slopes agree and the bend is that of a corner: it falls by about 8, neither as a curve's does nor by nothing, as
    /// that of rounding.
    fn has_corner(&self, reads: f64) -> bool {
        let falls = self.wide.bend(self.middle) >= Self::HOLDS * self.narrow.bend(self.middle);
        self.apart(reads) <= CentralDifference::AGREES && !self.has_no_corner(reads) && falls
    }

    /// Whether the slopes agree about as well as those of a neighbouring pair that has the slope.
    fn confirms(&self, reads: f64) -> bool {
        self.apart(reads) <= CentralDifference::SHRINK * CentralDifference::AGREES
    }

    /// How far the slopes over the two steps are apart beyond rounding, as a part of what the function does over the shorter; infinite
    /// where a value is not finite.
    fn apart(&self, reads: f64) -> f64 {
        if !self.is_finite() {
            return f64::INFINITY;
        }
        let (rise, bend) = (self.narrow.rise(), self.narrow.bend(self.middle));
        let beyond = (self.wide.rise() / CentralDifference::SHRINK - rise).abs() - self.rounding(reads);
        if beyond <= 0.0 { 0.0 } else { beyond / (rise.abs() + bend) }
    }

    /// Whether the bend is that of a curve, or none.
    fn has_no_corner(&self, reads: f64) -> bool {
        let bend = self.narrow.bend(self.middle);
        bend <= CentralDifference::AGREES * self.narrow.rise().abs() + self.rounding(reads) || self.wide.bend(self.middle) >= Self::FALLS * bend
    }

    /// Whether what the longer step shows stands above the rounding of the values: a rise that a rounding is under 1e-6 of, or none with a
    /// bend that is plain or none at all.
    fn is_resolved(&self) -> bool {
        let (rise, bend) = (self.wide.rise().abs(), self.wide.bend(self.middle));
        if rise == 0.0 { bend == 0.0 || bend >= Self::FALLS * self.rounding(0.0) } else { rise >= CentralDifference::RESOLVED * self.unit() }
    }

    /// The part of the rises that does not change with the step: the height of a jump in the middle, 0 of a slope.
    fn height(&self) -> f64 {
        (CentralDifference::SHRINK * self.narrow.rise() - self.wide.rise()) / (CentralDifference::SHRINK - 1.0)
    }
}

/// What the shorter steps tell of a function.
enum ShorterSteps {
    /// Its derivative.
    Slope(f64),
    /// It jumps or has a corner.
    NoSlope,
    /// Nothing: their differences are lost in rounding, or it is too steep.
    Unresolved,
}

impl ShorterSteps {
    /// What `pairs` tell, the first of them from the step `step`, `reads` being how far the rounding of what the function reads moves it.
    fn read(pairs: &[StepPair], step: f64, reads: f64) -> ShorterSteps {
        let mut step = step;
        for (position, pair) in pairs.iter().enumerate() {
            if Self::settles(pairs, position, reads) {
                return ShorterSteps::Slope(pair.wide.rise() / (2.0 * step));
            }
            if position > 0 && pair.has_corner(reads) && pairs[position - 1].has_corner(reads) {
                return ShorterSteps::NoSlope;
            }
            step /= CentralDifference::SHRINK;
        }
        match (Self::beside_a_cube(pairs, step, reads), pairs.last()) {
            (Some(slope), _) => ShorterSteps::Slope(slope),
            (None, Some(last)) if Self::jumps(pairs, last.height()) => ShorterSteps::NoSlope,
            _ => ShorterSteps::Unresolved,
        }
    }

    /// Whether the pair at `position` has the slope, and not by chance: the slopes came together up to it, the next pair confirms it, and
    /// it does not stand flat where a longer step moved the function, as one that rounds its value to steps of its own does.
    fn settles(pairs: &[StepPair], position: usize, reads: f64) -> bool {
        let pair = &pairs[position];
        let came_together = pairs[..=position].windows(2).all(|two| two[1].apart(reads) <= two[0].apart(reads));
        let is_confirmed = pairs.get(position + 1).is_none_or(|next| next.confirms(reads));
        pair.has_slope(reads) && !pair.wide.is_flat(pair.middle) && came_together && is_confirmed
    }

    /// The slope of a function whose cube hides it at every step, as `x^3` at 0 hides the slope 0. The slope over a step is the
    /// derivative and a part that falls by 64 with the step; what the last three, down to `step`, leave without that part is the
    /// derivative when both pairs of them leave the same.
    fn beside_a_cube(pairs: &[StepPair], step: f64, reads: f64) -> Option<f64> {
        let [.., before, last] = pairs else { return None };
        if !before.is_finite() || !last.is_finite() || last.narrow.rise() == 0.0 || !last.has_no_corner(reads) {
            return None;
        }
        let over = |ends: StepEnds, times: f64| ends.rise() / (2.0 * step * times);
        let (long, middle, short) = (over(before.wide, 64.0), over(last.wide, 8.0), over(last.narrow, 1.0));
        let left = |wide: f64, narrow: f64| (64.0 * narrow - wide) / 63.0;
        let (first, second) = (left(long, middle), left(middle, short));
        let rounding = CentralDifference::ROUNDINGS * f64::EPSILON * long.abs();
        let falls = middle != 0.0 && long.abs() >= StepPair::FALLS * middle.abs();
        (falls && (second - first).abs() <= CentralDifference::AGREES * second.abs() + rounding).then_some(second)
    }

    /// Whether every pair shows a jump of `height`, to an eighth of it: rounding shows another height at each.
    fn jumps(pairs: &[StepPair], height: f64) -> bool {
        height != 0.0 && pairs.iter().all(|pair| (pair.height() - height).abs() <= 0.125 * height.abs())
    }
}

/// What the longer steps tell of a function.
enum LongerSteps {
    /// Its derivative.
    Slope(f64),
    /// Nothing; the function at the longest step.
    Unresolved(StepEnds),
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

    /// How many times shorter each step is than the next longer one.
    pub const SHRINK: f64 = 8.0;

    /// How many times the first step is shrunk at most.
    pub const SHORTER: i32 = 4;

    /// How many times the first step is lengthened at most.
    pub const LONGER: i32 = 6;

    /// Two slopes that differ by this part agree: the bend, over the first step, of a function whose slope changes by its own size
    /// over the scale of what moves.
    pub const AGREES: f64 = Self::RELATIVE_STEP;

    /// A rise of this many roundings of the values is told to the part two slopes may differ by.
    const RESOLVED: f64 = 1.0 / Self::AGREES;

    /// How many roundings a rise or a bend may be off by: 16 in each of the four values it is made of.
    const ROUNDINGS: f64 = 64.0;

    /// The derivative, or `None` where the function has none or one that no step tells: it jumps, has a corner, is not finite, is steeper
    /// than the shortest step resolves, or moves by little more than its own rounding though what it reads moves plainly.
    ///
    /// `ends` gives the real ahead and behind at a step; it is asked for each step at most once, the first and the next shorter always and
    /// the others only when these two do not settle it. `reads` gives, for a step ahead, what each value that moves does alone; it is
    /// asked at most once, and only then. A smooth function gives the difference over the first step but where it is steep, loses digits
    /// or hardly moves. One that stands flat at the first two steps has the derivative 0 unless the longest step shows it creep.
    pub fn slope<E>(&self, mut ends: impl FnMut(f64) -> Result<(f64, f64), E>, reads: impl FnOnce(f64) -> Result<Vec<ReadRise>, E>) -> Result<Option<f64>, E> {
        let mut at = |step: f64| ends(step).map(|(ahead, behind)| StepEnds { ahead, behind });
        let first = StepPair { middle: self.middle, wide: at(self.step)?, narrow: at(self.step / Self::SHRINK)? };
        let shortest = self.step / Self::SHRINK.powi(Self::SHORTER);
        if first.wide.is_flat(self.middle) && first.narrow.is_flat(self.middle) {
            let longest = at(self.longest())?;
            return if longest.is_faint(self.middle) { Ok(self.faint_slope(longest, &reads(shortest)?)) } else { Ok(Some(0.0)) };
        }
        if first.has_slope(0.0) {
            return Ok(Some(first.wide.rise() / (2.0 * self.step)));
        }
        let reads = reads(shortest)?;
        let rounding = ReadRise::rounding_of(&reads);
        match ShorterSteps::read(&self.shorter_pairs(&mut at, first)?, self.step, rounding) {
            ShorterSteps::Slope(slope) => Ok(Some(slope)),
            ShorterSteps::NoSlope => Ok(None),
            ShorterSteps::Unresolved => match self.longer_steps(&mut at, first, rounding)? {
                LongerSteps::Slope(slope) => Ok(Some(slope)),
                LongerSteps::Unresolved(longest) => Ok(self.faint_slope(longest, &reads)),
            },
        }
    }

    /// The longest step.
    fn longest(&self) -> f64 {
        self.step * Self::SHRINK.powi(Self::LONGER)
    }

    /// The slope over the longest step, where the function is `longest`, of one that is faint there and whose every read is still, as one of
    /// a node that a param moves by rounding alone; `None` of any other.
    fn faint_slope(&self, longest: StepEnds, reads: &[ReadRise]) -> Option<f64> {
        let hardly_moves = longest.is_flat(self.middle) || longest.is_faint(self.middle);
        (hardly_moves && reads.iter().all(ReadRise::is_still)).then(|| longest.rise() / (2.0 * self.longest()))
    }

    /// `first` and every shorter pair, the longest first.
    fn shorter_pairs<E>(&self, at: &mut impl FnMut(f64) -> Result<StepEnds, E>, first: StepPair) -> Result<Vec<StepPair>, E> {
        let mut pairs = vec![first];
        let mut wide = first.narrow;
        let mut step = self.step / Self::SHRINK;
        for _ in 1..Self::SHORTER {
            step /= Self::SHRINK;
            let narrow = at(step)?;
            pairs.push(StepPair { middle: self.middle, wide, narrow });
            wide = narrow;
        }
        Ok(pairs)
    }

    /// The derivative over a step longer than the first, whose pair is `first`: that of the shortest pair that has it and that the next
    /// longer one confirms.
    fn longer_steps<E>(&self, at: &mut impl FnMut(f64) -> Result<StepEnds, E>, first: StepPair, reads: f64) -> Result<LongerSteps, E> {
        let mut step = self.step * Self::SHRINK;
        let mut pair = StepPair { middle: self.middle, wide: at(step)?, narrow: first.wide };
        for _ in 1..Self::LONGER {
            let next = StepPair { middle: self.middle, wide: at(step * Self::SHRINK)?, narrow: pair.wide };
            if pair.has_slope(reads) && next.confirms(reads) {
                return Ok(LongerSteps::Slope(pair.wide.rise() / (2.0 * step)));
            }
            step *= Self::SHRINK;
            pair = next;
        }
        Ok(LongerSteps::Unresolved(pair.wide))
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use super::{CentralDifference, ReadRise};

    /// Functions written by hand, differenced along values that all move by the step.
    struct Written;

    impl Written {
        /// The derivative of `function` at `values`, each moving by 1 per unit, over `scale`.
        fn slope<const N: usize>(function: impl Fn([f64; N]) -> f64, values: [f64; N], scale: f64) -> Option<f64> {
            let difference = CentralDifference { step: CentralDifference::RELATIVE_STEP * scale, middle: function(values) };
            let ends = |step: f64| Ok::<_, Infallible>((function(values.map(|value| value + step)), function(values.map(|value| value - step))));
            let alone = |step: f64| {
                let moved = |k: usize| std::array::from_fn(|other| if other == k { values[other] + step } else { values[other] });
                Ok((0..N).map(|k| ReadRise { rise: function(moved(k)) - function(values), value: values[k], change: step }).collect())
            };
            difference.slope(ends, alone).unwrap_or_else(|never| match never {})
        }

        /// The derivative of `function` at `value` over a scale of 1.
        fn slope_at(function: impl Fn(f64) -> f64, value: f64) -> Option<f64> {
            Written::slope(|[x]: [f64; 1]| function(x), [value], 1.0)
        }

        /// Asserts that `function` has the derivative `expected` at `value`, to the part two slopes may differ by.
        fn assert_slope(function: impl Fn(f64) -> f64, value: f64, expected: f64) {
            let found = Written::slope_at(function, value).unwrap_or_else(|| panic!("no slope at {value:e}"));
            assert!((found - expected).abs() <= CentralDifference::AGREES * expected.abs(), "{found:e} at {value:e} is not {expected:e}");
        }

        /// Asserts that `function` has no derivative at `value`.
        fn assert_none(function: impl Fn(f64) -> f64, value: f64) {
            assert_eq!(Written::slope_at(function, value), None, "at {value:e}");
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
    fn a_jump_does_not_hide_under_reads_that_hardly_move() {
        // over the shortest step, 2.4e-10 of the scale, each value moves by less than its rounding
        for scale in [1e-4, 1e-5, 1e-6, 1e-8] {
            assert_eq!(Written::slope(|[u, v]: [f64; 2]| if u + v > 1.5 { 1.0 } else { 0.0 }, [1.0, 0.5], scale), None, "over {scale:e}");
        }
    }

    #[test]
    fn a_corner_has_no_slope() {
        Written::assert_none(f64::abs, 0.0);
        Written::assert_none(|x| 5.0 + x.max(1.0), 1.0);
        Written::assert_none(f64::sqrt, 0.0);
        // the slope changes by 1e-4 of itself: under rounding at the shortest step, but not at the first two pairs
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
        // over the shortest step 1e21 x^3 adds 60 to the slope 1
        Written::assert_slope(|x| x + 1e21 * x * x * x, 0.0, 1.0);
    }

    #[test]
    fn a_function_that_is_level_has_the_slope_zero() {
        assert_eq!(Written::slope_at(|_| 7.0, 1.0), Some(0.0));
        assert_eq!(Written::slope_at(|x| x * x, 0.0), Some(0.0), "the vertex: both sides are equal");
        // a step far from the value
        assert_eq!(Written::slope_at(f64::floor, 2.5), Some(0.0));
        // the slope of x^3 over a step s is s^2, 1e-12 at the first, of which 64 roundings may be left
        assert!(Written::slope_at(|x| x * x * x, 0.0).is_some_and(|slope| slope.abs() <= 64.0 * f64::EPSILON * 1e-12));
    }

    #[test]
    fn what_two_reads_cancel_is_no_corner() {
        // only the rounding of 5.1 + s and 3.3 + s is left, 1e6 times as large; the slope is that rounding over a step
        let found = Written::slope(|[u, v]: [f64; 2]| 1e6 * (u - v - 1.8), [5.1, 3.3], 1.0).expect("a smooth function");
        let shortest = CentralDifference::RELATIVE_STEP / CentralDifference::SHRINK.powi(CentralDifference::SHORTER);
        assert!(found.abs() <= 1e6 * 4.0 * f64::EPSILON * 5.1 / shortest, "{found:e}");
    }

    #[test]
    fn digits_lost_inside_the_function_are_no_jump() {
        // exp(x) - 1 keeps the rounding of exp(x), about 2e-16, however small x is
        for x in [1.3e-4, 2.7e-5, 3.1e-6] {
            let found = Written::slope(|[x]: [f64; 1]| x.exp() - 1.0, [x], x).unwrap_or_else(|| panic!("no slope at {x:e}"));
            // the slopes of the pair may part by 1e-6 and those of the next by 8e-6; ten times that leaves room for how the roundings fall
            assert!((found - 1.0).abs() <= 10.0 * CentralDifference::SHRINK * CentralDifference::AGREES, "{found:e} at {x:e}");
        }
    }

    #[test]
    fn a_value_rounded_to_a_narrower_float_has_no_slope_of_zero() {
        // the shorter steps fall inside one spacing of `f32`, 1.2e-7 at 1.3
        assert_ne!(Written::slope_at(|x| f64::from(x as f32), 1.3), Some(0.0));
    }

    #[test]
    fn a_slope_beside_a_large_value_is_told_at_a_longer_step() {
        // 5 x adds 5e-9 to 1: over the first step it moves it by 45 roundings
        let found = Written::slope(|[x]: [f64; 1]| 1.0 + 5.0 * x, [1e-9], 1e-9).expect("a line");
        assert!((found - 5.0).abs() <= 5.0 * CentralDifference::AGREES, "{found:e}");
        // the value hides these corners at the first steps
        assert_eq!(Written::slope(|[x]: [f64; 1]| 1.0 + x.max(1e-9), [1e-9], 1e-9), None);
        assert_eq!(Written::slope(|[x]: [f64; 1]| 5.0 + (x - 1e-9).abs(), [1e-9], 1e-9), None);
        // 1e-12 moves 5 by under 600 roundings over the longest step: neither 0 nor another number is told
        assert_eq!(Written::slope(|[x]: [f64; 1]| 5.0 + x, [1e-12], 1e-12), None);
    }

    #[test]
    fn a_motion_of_rounding_alone_is_not_refused() {
        // over the longest step 0.6 moves by 2.6e-15, 24 of its roundings: the slope, 38 at 0.6, is told roughly and not refused
        let found = Written::slope(|[v]: [f64; 1]| (38.0 * (v - 0.6)).exp(), [0.6], 1e-14).expect("a node that stands still");
        assert!(found.abs() <= 2.0 * 38.0, "{found:e}");
    }
}
