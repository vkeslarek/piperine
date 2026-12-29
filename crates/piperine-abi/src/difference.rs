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
//! A slope counts when it stands above the rounding of the values, a neighbouring pair confirms it, and it explains every shorter step
//! taken: a function that rounds its value to stairs moves by none or by a whole one over the shortest step, and not by its slope.
//!
//! The first step is 1e-6 of the scale of the param. The shortest is the first over `8^4`, 2.4e-10: there the rounding of a value the
//! function reads is 1e-6 of its step, as much as two slopes may differ by, and a shorter step tells nothing. The longest is the
//! first times `8^6`, a quarter of the scale, but for a function whose rises are all lost in rounding, as where what it reads is small
//! beside its value (`1.5 - x` at 1e-12). There the scale of the param says nothing of the step: it is lengthened until the function
//! moves plainly, and a corner or a jump that near is still told.
//!
//! A value the param moves by less than its rounding shows no slope at any step of the param, nor the corner it may stand on. Such *still*
//! values are held there, and then moved together along their motions by a longer step, which moves one of them by a part of its own size:
//! that of the value, or the absolute tolerance its solver holds it to where that is larger. Those that are still over that step too have one
//! of their own after it. The derivative is the sum over these steps, and there is none where one of them shows none.
//!
//! The first step of a param that is 0 is a guess, and may cross a clamp
//! at every one of these: where the function still moves plainly at the shortest, and no rounding of what it reads forbids it, all is
//! done again from there.

use std::collections::BTreeMap;

/// One value a function reads that moves with a param.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MovedRead {
    /// The value where the param is.
    pub value: f64,
    /// Its derivative by the param.
    pub motion: f64,
    /// The absolute tolerance its solver holds it to; 0 of a value no solver finds.
    pub tolerance: f64,
}

impl MovedRead {
    /// The magnitude a change of the value is measured against.
    fn size(&self) -> f64 {
        self.value.abs().max(self.tolerance)
    }

    /// Whether `step` of the param moves the value by too little to be told from its rounding.
    fn is_still(&self, step: f64) -> bool {
        (step * self.motion).abs() <= CentralDifference::RESOLVED * f64::EPSILON * self.size()
    }

    /// The first step of the param that moves the value by [`CentralDifference::RELATIVE_STEP`] of its own size.
    fn own_step(&self) -> f64 {
        CentralDifference::RELATIVE_STEP * (self.size() / self.motion.abs())
    }
}

/// A function that can be called with some of the values it reads moved.
pub trait MovedFunction {
    /// Why it cannot be called.
    type Error;

    /// The values it reads, in the order [`moved`](Self::moved) names them. One whose motion is 0 is held.
    fn reads(&self) -> Vec<MovedRead>;

    /// The real it gives with each value of `moves`, by its position, moved by the number beside it. One that is not finite where it
    /// cannot be called, farther from here than the first step of the param: that step then tells nothing.
    fn moved(&mut self, moves: &[(usize, f64)]) -> Result<f64, Self::Error>;
}

/// A function of one value, which is the param itself, as `real` gives it for a change of that value.
#[derive(Clone, Copy, Debug)]
pub struct OwnFunction<F> {
    /// The value where the param is.
    pub value: f64,
    /// The function.
    pub real: F,
}

impl<E, F: FnMut(f64) -> Result<f64, E>> MovedFunction for OwnFunction<F> {
    type Error = E;

    fn reads(&self) -> Vec<MovedRead> {
        vec![MovedRead { value: self.value, motion: 1.0, tolerance: 0.0 }]
    }

    fn moved(&mut self, moves: &[(usize, f64)]) -> Result<f64, E> {
        (self.real)(moves.iter().map(|(_, change)| change).sum())
    }
}

/// How one value a function reads moved it, alone.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ReadRise {
    /// The change of the function, the other values held.
    rise: f64,
    /// The value in the middle.
    value: f64,
    /// The change of the value.
    change: f64,
}

impl ReadRise {
    /// How far the rounding of the value may move the function.
    fn rounding(&self) -> f64 {
        if self.rise == 0.0 {
            return 0.0;
        }
        self.rise.abs() * CentralDifference::ROUNDINGS * f64::EPSILON * (self.value / self.change).abs()
    }

    /// Whether the value moves by too little to be told from its rounding.
    fn is_still(&self) -> bool {
        self.change.abs() <= CentralDifference::RESOLVED * f64::EPSILON * self.value.abs()
    }

    /// How far the rounding of all of `reads` may move the function: at most 1/16 of the largest rise of one alone. A jump whose height the
    /// shortest step no longer reaches sets two slopes apart by an eighth of it, and does not hide under that.
    fn rounding_of(reads: &[ReadRise]) -> f64 {
        let told = || reads.iter().filter(|read| read.rise.is_finite());
        let largest = told().map(|read| read.rise.abs()).fold(0.0, f64::max);
        told().map(ReadRise::rounding).sum::<f64>().min(largest / 16.0)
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

    /// Whether the pair shows a slope: the longer step moves the function above its rounding, the two slopes agree, and there is no corner.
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
    /// plain bend.
    fn is_resolved(&self) -> bool {
        let (rise, bend) = (self.wide.rise().abs(), self.wide.bend(self.middle));
        if rise == 0.0 { bend > 0.0 && bend >= Self::FALLS * self.rounding(0.0) } else { rise >= CentralDifference::RESOLVED * self.unit() }
    }

    /// Whether every one of `pairs` shows a jump of one height, to an eighth of it, above what rounding makes of a value: it
    /// mostly shows another height at each, and by chance the same, of one rounding or two.
    fn jump(pairs: &[StepPair], reads: f64) -> bool {
        let height = pairs.last().map_or(0.0, StepPair::height);
        pairs.last().is_some_and(|pair| height.abs() > pair.rounding(reads)) && pairs.iter().all(|pair| (pair.height() - height).abs() <= 0.125 * height.abs())
    }

    /// The part of the rises that does not change with the step: the height of a jump in the middle, 0 of a slope.
    fn height(&self) -> f64 {
        (CentralDifference::SHRINK * self.narrow.rise() - self.wide.rise()) / (CentralDifference::SHRINK - 1.0)
    }
}

/// What the steps around one first step tell of a function.
enum FoundSlope {
    /// Its derivative; `None` where it has none.
    Settled(Option<f64>),
    /// None, but it still moves plainly over the shortest of them: a shorter first step may tell more.
    StillMoves,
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

/// The steps taken of one difference. Level 0 is the first step, and each level above it is [`CentralDifference::SHRINK`] times longer.
struct StepSearch<'s, F> {
    /// The difference.
    difference: CentralDifference,
    /// The function.
    function: &'s mut F,
    /// The values that move here, by position; the others are held.
    along: &'s [(usize, MovedRead)],
    /// What it gave, by level.
    taken: BTreeMap<i32, StepEnds>,
    /// How far the rounding of what the function reads may move it.
    reads: f64,
}

impl<F: MovedFunction> StepSearch<'_, F> {
    /// How far each value alone moves the function over `step`.
    fn rises(&mut self, step: f64) -> Result<Vec<ReadRise>, F::Error> {
        let mut rises = Vec::with_capacity(self.along.len());
        for (position, read) in self.along {
            let change = step * read.motion;
            rises.push(ReadRise { rise: self.function.moved(&[(*position, change)])? - self.difference.middle, value: read.value, change });
        }
        Ok(rises)
    }

    /// The step of `level`.
    fn step(&self, level: i32) -> f64 {
        self.difference.step * CentralDifference::SHRINK.powi(level)
    }

    /// The function at `level`, called there once.
    fn at(&mut self, level: i32) -> Result<StepEnds, F::Error> {
        if let Some(ends) = self.taken.get(&level) {
            return Ok(*ends);
        }
        let step = self.step(level);
        let ahead = self.function.moved(&CentralDifference::moves(self.along, step))?;
        let behind = self.function.moved(&CentralDifference::moves(self.along, -step))?;
        let ends = StepEnds { ahead, behind };
        self.taken.insert(level, ends);
        Ok(ends)
    }

    /// The pair of `level` and the one below.
    fn pair(&mut self, level: i32) -> Result<StepPair, F::Error> {
        Ok(StepPair { middle: self.difference.middle, wide: self.at(level)?, narrow: self.at(level - 1)? })
    }

    /// Whether the function stands at `level` where it does in the middle.
    fn is_flat(&mut self, level: i32) -> Result<bool, F::Error> {
        Ok(self.at(level)?.is_flat(self.difference.middle))
    }

    /// The slope over `level`, when its pair shows one that explains every shorter step taken.
    fn slope(&mut self, level: i32) -> Result<Option<f64>, F::Error> {
        let pair = self.pair(level)?;
        let slope = pair.wide.rise() / (2.0 * self.step(level));
        Ok((pair.has_slope(self.reads) && self.explains(slope, level, pair.wide)).then_some(slope))
    }

    /// The slope over `level` when the pair above confirms it.
    fn confirmed_slope(&mut self, level: i32) -> Result<Option<f64>, F::Error> {
        let slope = self.slope(level)?;
        let is_confirmed = slope.is_some() && self.pair(level + 1)?.confirms(self.reads);
        Ok(slope.filter(|_| is_confirmed))
    }

    /// Whether `slope` is by how much every step taken below `level`, where the function is `ends`, moves it, to the part a confirming
    /// slope may differ by of what the function does at `level`.
    fn explains(&self, slope: f64, level: i32, ends: StepEnds) -> bool {
        let middle = self.difference.middle;
        let part = CentralDifference::SHRINK * CentralDifference::AGREES * ends.rise().abs().max(ends.bend(middle));
        let rounding = CentralDifference::ROUNDINGS * f64::EPSILON * middle.abs().max(ends.magnitude()) + self.reads;
        self.taken.range(..level).all(|(shorter, ends)| (ends.rise() - 2.0 * self.step(*shorter) * slope).abs() <= part + rounding)
    }

    /// What the levels from 0 down to the shortest tell.
    fn shorter_steps(&mut self) -> Result<ShorterSteps, F::Error> {
        let mut pairs = Vec::new();
        for shrunk in 0..CentralDifference::SHORTER {
            pairs.push(self.pair(-shrunk)?);
        }
        for (position, shrunk) in (0..CentralDifference::SHORTER).enumerate() {
            let slope = if self.settles(&pairs, position) { self.slope(-shrunk)? } else { None };
            if let Some(slope) = slope {
                return Ok(ShorterSteps::Slope(slope));
            }
            if position > 0 && pairs[position].has_corner(self.reads) && pairs[position - 1].has_corner(self.reads) {
                return Ok(ShorterSteps::NoSlope);
            }
        }
        if let Some(slope) = self.slope_beside_a_cube()? {
            return Ok(ShorterSteps::Slope(slope));
        }
        Ok(if StepPair::jump(&pairs, self.reads) { ShorterSteps::NoSlope } else { ShorterSteps::Unresolved })
    }

    /// Whether the slope of the pair at `position` may be the derivative: the slopes of `pairs` came together from each to the next up to
    /// it and the pair after it confirms it, or every one of the pairs after it does. The second is of a function with a corner beside the
    /// middle, as a clamp that the longer steps cross: what they show comes together in no order. A corner in the middle sets the shorter
    /// pairs apart as it does the longer.
    fn settles(&self, pairs: &[StepPair], position: usize) -> bool {
        let came_together = pairs[..=position].windows(2).all(|two| two[1].apart(self.reads) <= two[0].apart(self.reads));
        let mut after = pairs[position + 1..].iter().map(|next| next.confirms(self.reads));
        if came_together { after.next().unwrap_or(true) } else { after.len() > 0 && after.all(|confirms| confirms) }
    }

    /// The slope of a function whose cube hides it at every shorter step, as `x^3` at 0 hides the slope 0. The slope over a step is the
    /// derivative and a part that falls by 64 with the step; what the last three leave without that part is the derivative when both
    /// pairs of them leave the same.
    fn slope_beside_a_cube(&mut self) -> Result<Option<f64>, F::Error> {
        let shortest = -CentralDifference::SHORTER;
        let (before, last) = (self.pair(shortest + 2)?, self.pair(shortest + 1)?);
        if !before.is_finite() || !last.is_finite() || last.narrow.rise() == 0.0 || !last.has_no_corner(self.reads) {
            return Ok(None);
        }
        let over = |ends: StepEnds, level: i32| ends.rise() / (2.0 * self.step(level));
        let (long, middle, short) = (over(before.wide, shortest + 2), over(last.wide, shortest + 1), over(last.narrow, shortest));
        let left = |wide: f64, narrow: f64| (64.0 * narrow - wide) / 63.0;
        let (first, second) = (left(long, middle), left(middle, short));
        let rounding = CentralDifference::ROUNDINGS * f64::EPSILON * long.abs();
        let falls = middle != 0.0 && long.abs() >= StepPair::FALLS * middle.abs();
        Ok((falls && (second - first).abs() <= CentralDifference::AGREES * second.abs() + rounding).then_some(second))
    }

    /// Whether a step [`CentralDifference::SHORTER`] levels under the shortest would still tell a slope: the function moves plainly over the
    /// shortest, and by far more than the rounding of what it reads, `reads`, moves it there. A param that is not 0 is itself read with a
    /// rounding that forbids it. One that is 0 has no such rounding, and no size either: its first step may be of any length.
    fn still_moves(&mut self, reads: &[ReadRise]) -> Result<bool, F::Error> {
        let pair = self.pair(1 - CentralDifference::SHORTER)?;
        let rise = pair.narrow.rise().abs();
        let is_plain = pair.is_finite() && rise > 0.0 && rise >= CentralDifference::RESOLVED * pair.unit();
        // the rounding of one that stands still and moves nothing alone is not known
        let is_told = !reads.iter().any(|read| read.rise == 0.0 && read.is_still());
        let under = rise / CentralDifference::SHRINK.powi(CentralDifference::SHORTER);
        Ok(is_plain && is_told && reads.iter().map(ReadRise::rounding).sum::<f64>() <= CentralDifference::AGREES * under)
    }

    /// The slope of a function that the shorter steps leave open.
    fn slope_over_longer_steps(&mut self) -> Result<Option<f64>, F::Error> {
        if let Some(slope) = self.longer_steps()? {
            return Ok(Some(slope));
        }
        if self.is_flat(CentralDifference::LONGER - 1)? && self.is_flat(CentralDifference::LONGER)? {
            return Ok(Some(0.0));
        }
        self.lengthened_steps(CentralDifference::LONGER)
    }

    /// The slope over the shortest level above 0, within the scale of the param, that has one.
    fn longer_steps(&mut self) -> Result<Option<f64>, F::Error> {
        for level in 1..CentralDifference::LONGER {
            if let Some(slope) = self.confirmed_slope(level)? {
                return Ok(Some(slope));
            }
        }
        Ok(None)
    }

    /// The slope over the shortest level from `from` that has one, however long beside the scale of the param. It is given up once the
    /// function moved plainly over a few levels and showed none.
    fn lengthened_steps(&mut self, from: i32) -> Result<Option<f64>, F::Error> {
        let mut plain = 0;
        for level in from..from + CentralDifference::LENGTHENED {
            let pair = self.pair(level)?;
            if !pair.is_finite() {
                return Ok(None);
            }
            if let Some(slope) = self.confirmed_slope(level)? {
                return Ok(Some(slope));
            }
            plain += i32::from(pair.is_resolved());
            if plain == CentralDifference::PLAIN {
                return Ok(None);
            }
        }
        Ok(None)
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

    /// How many times shorter each step is than the next longer one.
    pub const SHRINK: f64 = 8.0;

    /// How many times the first step is shrunk at most.
    pub const SHORTER: i32 = 4;

    /// How many times the first step is lengthened within the scale of what moves.
    pub const LONGER: i32 = 6;

    /// How many more times it is lengthened at most for a function that shows nothing but rounding within that scale.
    const LENGTHENED: i32 = 16;

    /// From how many first steps a function is differenced at most, each [`SHORTER`](Self::SHORTER) levels under the one before.
    const SHORTENED: i32 = 4;

    /// Over how many of those levels a function may move plainly and show no slope before it is given up: at the first of them one that
    /// loses digits inside still stands on its stairs.
    const PLAIN: i32 = 4;

    /// Two slopes that differ by this part agree: the bend, over the first step, of a function whose slope changes by its own size
    /// over the scale of what moves.
    pub const AGREES: f64 = Self::RELATIVE_STEP;

    /// A rise of this many roundings of the values is told to the part two slopes may differ by.
    const RESOLVED: f64 = 1.0 / Self::AGREES;

    /// How many roundings a rise or a bend may be off by: 16 in each of the four values it is made of.
    const ROUNDINGS: f64 = 64.0;

    /// The derivative of `function`, or `None` where it has none or one that no step tells: it jumps, has a corner, is not finite, is
    /// steeper than the shortest step resolves, or curves before it moves by more than its rounding.
    ///
    /// The steps are the first, the next shorter and the shortest, and the others only when these do not settle it. A step may then be longer
    /// than the scale. A smooth function gives the difference over the first step but where it is steep, loses digits or hardly moves. One
    /// that stands flat at the first two steps has the derivative 0 unless a quarter of the scale shows it creep. The values that a quarter
    /// of the scale leaves still are differenced after the others, by steps of their own size.
    ///
    /// A corner or a jump nearer a still value than about 1e-7 of its size may be told as one it stands on, and there is then none: the
    /// shortest of its steps is 2.4e-10 of it.
    pub fn slope<F: MovedFunction>(&self, function: &mut F) -> Result<Option<f64>, F::Error> {
        let mut left: Vec<(usize, MovedRead)> = function.reads().into_iter().enumerate().filter(|(_, read)| read.motion != 0.0).collect();
        let (mut step, mut sum) = (self.step, 0.0);
        let mut passed: Vec<(f64, Vec<(usize, MovedRead)>)> = Vec::new();
        loop {
            let (still, moving): (Vec<_>, Vec<_>) = left.into_iter().partition(|(_, read)| read.is_still(Self::quarter(step)));
            let along = CentralDifference { step, middle: self.middle };
            if !moving.is_empty() {
                let Some(slope) = along.slope_along(function, &moving)? else { return Ok(None) };
                sum += slope;
                for (first, before) in &passed {
                    if !self.passes_beside(function, (*first, before), (step, &moving))? {
                        return Ok(None);
                    }
                }
                passed.push((step, moving));
            }
            if still.is_empty() {
                break;
            }
            let longer = still.iter().map(|(_, read)| read.own_step()).fold(f64::INFINITY, f64::min);
            if !(longer.is_finite() && longer > step) {
                return Ok(None);
            }
            step = longer;
            left = still;
        }
        Ok(Some(sum))
    }

    /// Whether the slope along the values `still`, whose step is `step`, passes smoothly where the values `before`, whose step is `first`, are
    /// moved. On a corner of both, as that of `max(0, min(a, b))` where both are 0, it is another on one side however little they move, until
    /// that is less than the still ones move: where it falls hangs on the step of these. What a smooth function changes falls with the step of
    /// `before` alone, and what a corner away from here changes ends before it.
    fn passes_beside<F: MovedFunction>(&self, function: &mut F, (first, before): (f64, &[(usize, MovedRead)]), (step, still): (f64, &[(usize, MovedRead)])) -> Result<bool, F::Error> {
        let short = step / Self::SHRINK.powi(Self::SHORTER);
        let here = self.slope_beside(function, &[], (short, still))?;
        for side in [first, -first] {
            if self.turns_beside(function, (side, before), (short, still), here)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether the slope along `still` over `short`, which is `here`, turns on the side of `side`, the first step of the values `before` there.
    fn turns_beside<F: MovedFunction>(&self, function: &mut F, (side, before): (f64, &[(usize, MovedRead)]), (short, still): (f64, &[(usize, MovedRead)]), here: (f64, f64)) -> Result<bool, F::Error> {
        // halfway, by ratio, between the 1 of what stays and the 8 of what falls with the step
        let halfway = Self::SHRINK.sqrt();
        let mut last: Option<f64> = None;
        for level in (-Self::SHORTER * Self::SHORTENED..=Self::LONGER).rev() {
            let beside = side * Self::SHRINK.powi(level);
            if before.iter().all(|(_, read)| read.is_still(beside)) {
                break;
            }
            let moved = Self::moves(before, beside);
            let there = self.slope_beside(function, &moved, (short, still))?;
            let far = (there.0 - here.0).abs();
            if !far.is_finite() {
                // where it cannot be called that far, the step tells nothing
                continue;
            }
            if far <= here.1.max(there.1) + Self::SHRINK * Self::AGREES * here.0.abs().max(there.0.abs()) {
                return Ok(false);
            }
            if last.is_some_and(|last| far * halfway <= last) {
                let longer = self.slope_beside(function, &moved, (short * Self::SHRINK, still))?.0 - here.0;
                return Ok(longer.abs() * halfway <= far);
            }
            last = Some(far);
        }
        Ok(last.is_some())
    }

    /// The slope along the values `still` over `step`, with the changes `moved` made of others, and how far rounding may move it.
    fn slope_beside<F: MovedFunction>(&self, function: &mut F, moved: &[(usize, f64)], (step, still): (f64, &[(usize, MovedRead)])) -> Result<(f64, f64), F::Error> {
        let ahead = function.moved(&[moved, &Self::moves(still, step)].concat())?;
        let behind = function.moved(&[moved, &Self::moves(still, -step)].concat())?;
        Ok(((ahead - behind) / (2.0 * step), Self::ROUNDINGS * f64::EPSILON * ahead.abs().max(behind.abs()) / step))
    }

    /// Whether some of `reads` is left still by every step of the param within its scale, and so is moved by one of its own.
    pub fn leaves_still(&self, reads: &[MovedRead]) -> bool {
        reads.iter().any(|read| read.is_still(Self::quarter(self.step)))
    }

    /// The changes of the values `along` over `step` of the param.
    fn moves(along: &[(usize, MovedRead)], step: f64) -> Vec<(usize, f64)> {
        along.iter().map(|(position, read)| (*position, step * read.motion)).collect()
    }

    /// The longest step taken within the scale whose first step is `step`: a quarter of it.
    fn quarter(step: f64) -> f64 {
        step * Self::SHRINK.powi(Self::LONGER)
    }

    /// The derivative along the values `along`, the others held.
    fn slope_along<F: MovedFunction>(&self, function: &mut F, along: &[(usize, MovedRead)]) -> Result<Option<f64>, F::Error> {
        for shortened in 0..Self::SHORTENED {
            let shorter = CentralDifference { step: self.step / Self::SHRINK.powi(Self::SHORTER * shortened), middle: self.middle };
            if let FoundSlope::Settled(slope) = shorter.found_slope(function, along)? {
                return Ok(slope);
            }
        }
        Ok(None)
    }

    /// What the steps around the first one of this difference tell.
    fn found_slope<F: MovedFunction>(&self, function: &mut F, along: &[(usize, MovedRead)]) -> Result<FoundSlope, F::Error> {
        let mut search = StepSearch { difference: *self, function, along, taken: BTreeMap::new(), reads: 0.0 };
        if search.is_flat(0)? && search.is_flat(-1)? {
            let creeps = search.at(Self::LONGER)?.is_faint(self.middle);
            return Ok(FoundSlope::Settled(if creeps { search.lengthened_steps(Self::LONGER + 1)? } else { Some(0.0) }));
        }
        if search.pair(0)?.has_slope(0.0) {
            search.at(-Self::SHORTER)?;
            if let Some(slope) = search.slope(0)? {
                return Ok(FoundSlope::Settled(Some(slope)));
            }
        }
        let rises = search.rises(search.step(-Self::SHORTER))?;
        search.reads = ReadRise::rounding_of(&rises);
        match search.shorter_steps()? {
            ShorterSteps::Slope(slope) => Ok(FoundSlope::Settled(Some(slope))),
            ShorterSteps::NoSlope => Ok(FoundSlope::Settled(None)),
            ShorterSteps::Unresolved => {
                let slope = search.slope_over_longer_steps()?;
                let still_moves = slope.is_none() && search.still_moves(&rises)?;
                Ok(if still_moves { FoundSlope::StillMoves } else { FoundSlope::Settled(slope) })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use super::{CentralDifference, MovedFunction, MovedRead};

    /// A function written by hand and the values it reads.
    struct WrittenFunction<F, const N: usize> {
        /// The function.
        function: F,
        /// The values.
        reads: [MovedRead; N],
    }

    impl<F: Fn([f64; N]) -> f64, const N: usize> MovedFunction for WrittenFunction<F, N> {
        type Error = Infallible;

        fn reads(&self) -> Vec<MovedRead> {
            self.reads.to_vec()
        }

        fn moved(&mut self, moves: &[(usize, f64)]) -> Result<f64, Infallible> {
            let mut values = self.reads.map(|read| read.value);
            moves.iter().for_each(|(position, change)| values[*position] += change);
            Ok((self.function)(values))
        }
    }

    /// Functions written by hand, differenced along values that all move by the step.
    struct Written;

    impl Written {
        /// The derivative of `function` at `values`, each moving by 1 per unit, over `scale`.
        fn slope<const N: usize>(function: impl Fn([f64; N]) -> f64, values: [f64; N], scale: f64) -> Option<f64> {
            Written::moved(function, values, [1.0; N], scale)
        }

        /// The derivative of `function` at `values`, each moving by its one of `motions` per unit, over `scale`.
        fn moved<const N: usize>(function: impl Fn([f64; N]) -> f64, values: [f64; N], motions: [f64; N], scale: f64) -> Option<f64> {
            Written::held(function, std::array::from_fn(|k| MovedRead { value: values[k], motion: motions[k], tolerance: 0.0 }), scale)
        }

        /// The derivative of `function` at `reads` over `scale`.
        fn held<const N: usize>(function: impl Fn([f64; N]) -> f64, reads: [MovedRead; N], scale: f64) -> Option<f64> {
            let difference = CentralDifference { step: CentralDifference::RELATIVE_STEP * scale, middle: function(reads.map(|read| read.value)) };
            difference.slope(&mut WrittenFunction { function, reads }).unwrap_or_else(|never| match never {})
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
    fn a_jump_does_not_hide_where_the_shortest_step_no_longer_reaches_it() {
        // both values move by under their rounding at the shortest step, where their sum stands still
        let (values, motions) = ([-69.10789848015276_f64, -213.73471159064712], [2.0928106461023005e-4, -2.6318602525798515e-4]);
        let height = |[a, b]: [f64; 2]| if a + b >= values[0] + values[1] { 2.463 } else { 0.0 };
        assert_eq!(Written::moved(height, values, motions, 1.0), None);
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
            // the slope is exp(x); those of the pair may part by 1e-6 and those of the next by 8e-6; ten times that leaves room for how
            // the roundings fall
            assert!((found - x.exp()).abs() <= 10.0 * CentralDifference::SHRINK * CentralDifference::AGREES, "{found:e} at {x:e}");
        }
    }

    #[test]
    fn stairs_give_their_slope_or_none() {
        // 1 + x keeps x to 2.2e-16, 7 % of the first step at 3e-9. A slope may differ by one part from what its pair confirms and by one
        // from the shorter steps it explains.
        let right = 2.0 * CentralDifference::SHRINK * CentralDifference::AGREES;
        for x in [3e-9, 3e-8] {
            let slopes = [
                (Written::slope(|[x]: [f64; 1]| x.exp() - 1.0, [x], x), 1.0),
                (Written::slope(|[x]: [f64; 1]| (1.0 + x).sqrt() - 1.0, [x], x), 0.5),
                (Written::slope(|[x]: [f64; 1]| (1.0 + x).ln(), [x], x), 1.0),
            ];
            for (slope, expected) in slopes {
                assert!(slope.is_none_or(|slope| (slope - expected).abs() <= right * expected), "{slope:?} at {x:e}");
            }
        }
        // the spacing of `f32` is 6e-8 to 1.2e-7 of a value
        for x in [0.7, 1.3, 2.0, 3.7].into_iter().chain((1..300).map(|k| 0.013 * f64::from(k))) {
            let slope = Written::slope(|[x]: [f64; 1]| f64::from(x as f32), [x], x);
            assert!(slope.is_none_or(|slope| (slope - 1.0).abs() <= right), "{slope:?} at {x:e}");
        }
    }

    #[test]
    fn a_slope_beside_a_large_value_is_told_at_a_longer_step() {
        // 5 x adds 5e-9 to 1: over the first step it moves it by 45 roundings
        let found = Written::slope(|[x]: [f64; 1]| 1.0 + 5.0 * x, [1e-9], 1e-9).expect("a line");
        assert!((found - 5.0).abs() <= 5.0 * CentralDifference::AGREES, "{found:e}");
        // the value hides these corners at the first steps
        assert_eq!(Written::slope(|[x]: [f64; 1]| 1.0 + x.max(1e-9), [1e-9], 1e-9), None);
        assert_eq!(Written::slope(|[x]: [f64; 1]| 5.0 + (x - 1e-9).abs(), [1e-9], 1e-9), None);
    }

    #[test]
    fn a_read_small_beside_the_function_has_its_slope_beyond_the_scale() {
        // as a regulator whose sensed node is still at 1e-12: a quarter of the scale moves 1.5 by about 1600 of its roundings
        for x in [1e-9, 1e-12, 1e-15] {
            let found = Written::slope(|[x]: [f64; 1]| 1.5 - x, [x], x).unwrap_or_else(|| panic!("no slope at {x:e}"));
            assert!((found + 1.0).abs() <= CentralDifference::AGREES, "{found:e} at {x:e}");
        }
        // a corner at the value, at 0, just above, and nearer than the step has to reach; and a jump there
        assert_eq!(Written::slope(|[x]: [f64; 1]| 1.5 + (x - 1e-12).abs(), [1e-12], 1e-12), None);
        assert_eq!(Written::slope(|[x]: [f64; 1]| 1.5 - x.max(0.0), [1e-12], 1e-12), None);
        assert_eq!(Written::slope(|[x]: [f64; 1]| 1.5 - x.min(3e-12), [1e-12], 1e-12), None);
        assert_eq!(Written::slope(|[x]: [f64; 1]| 1.5 - x.min(1e-10), [1e-12], 1e-12), None);
        assert_eq!(Written::slope(|[x]: [f64; 1]| if x > 1e-11 { 1.4 - x } else { 1.5 - x }, [1e-12], 1e-12), None);
    }

    #[test]
    fn a_still_value_is_differenced_by_steps_of_its_own_size() {
        // over a quarter of the scale 0.6 moves by 2.6e-15, 24 of its roundings: the slope is 38 at 0.6
        let found = Written::slope(|[v]: [f64; 1]| (38.0 * (v - 0.6)).exp(), [0.6], 1e-14).expect("a node that stands still");
        assert!((found - 38.0).abs() <= 38.0 * CentralDifference::AGREES, "{found:e}");
        // the gain of an amplifier, `(rest - drain) / swing / asked - 1`: -4.36e-4 / 1e-3 / 10 = -0.0436, alone and beside a value of another
        // output of the same call that the param moves plainly
        let gain = |drain: f64| (1.415343 - drain) / 1e-3 / 10.0 - 1.0;
        let alone = Written::moved(|[drain]: [f64; 1]| gain(drain), [1.404546], [4.36e-4], 1e-12);
        let beside = Written::moved(|[drain, _]: [f64; 2]| gain(drain), [1.404546, 0.62], [4.36e-4, 1.3675e9], 1e-12);
        // the output is flat over the first two steps of the param, and over a quarter of it: at 3e-7 the drain moves by under a rounding
        let flat = Written::moved(|[drain]: [f64; 1]| gain(drain), [1.404546], [3e-7], 1e-12).map(|slope| slope * 4.36e-4 / 3e-7);
        for found in [alone, beside, flat] {
            let found = found.expect("a node that stands still");
            assert!((found + 0.0436).abs() <= 0.0436 * CentralDifference::SHRINK * CentralDifference::AGREES, "{found:e}");
        }
        // where the other value enters, the two slopes add up
        let line = Written::moved(|[still, moving]: [f64; 2]| still - moving, [1.5, 1e-12], [100.0, 1.0], 1e-12).expect("a line");
        assert!((line - 99.0).abs() <= 1e-3, "{line:e}");
    }

    #[test]
    fn a_still_value_on_a_corner_or_a_jump_has_no_slope() {
        let corner = |a: f64| 1.0 + (a - 1.5).max(0.0);
        let jump = |a: f64| if a > 1.5 { 1.0 + 1e-9 } else { 1.0 };
        // from a motion of a tenth of a rounding over a quarter of the scale to one of 1e5 of them
        for motion in [1e-4, 1e-2, 1.0, 50.0] {
            for function in [&corner as &dyn Fn(f64) -> f64, &jump] {
                assert_eq!(Written::moved(|[a]: [f64; 1]| function(a), [1.5], [motion], 1e-12), None, "alone, {motion:e}");
                assert_eq!(Written::moved(|[a, _]: [f64; 2]| function(a), [1.5, 0.62], [motion, 1e9], 1e-12), None, "beside, {motion:e}");
                assert_eq!(Written::moved(|[a, b]: [f64; 2]| function(a) + b, [1.5, 0.62], [motion, 1e9], 1e-12), None, "beside one that enters, {motion:e}");
            }
        }
        // a jump beside the value, between the first step and the shortest and on either side: its own side is flat, or it is refused
        for part in [3e-7, 3e-8, 3e-9, 3e-10] {
            for level in [1.5 * (1.0 + part), 1.5 * (1.0 - part)] {
                let found = Written::moved(|[a]: [f64; 1]| if a > level { 2.0 } else { 1.0 }, [1.5], [1.0], 1e-12);
                assert!(found.is_none_or(|slope| slope == 0.0), "{found:?} at {part:e}");
            }
        }
    }

    #[test]
    fn still_values_move_together() {
        let pair = |function: fn(f64, f64) -> f64, motions: [f64; 2]| Written::moved(|[a, b]: [f64; 2]| 1.0 + function(a, b), [1.5, 1.5], motions, 1e-12);
        let clamp = |a: f64, b: f64| (a - 1.5).min(b - 1.5).max(0.0);
        // two matched nodes: each stands on a corner alone, and together they never part
        let larger = pair(f64::max, [100.0, 100.0]).expect("the larger of two that move alike");
        assert!((larger - 100.0).abs() <= 100.0 * CentralDifference::SHRINK * CentralDifference::AGREES, "{larger:e}");
        assert_eq!(pair(|a, b| (a - b).abs(), [100.0, 100.0]), Some(0.0));
        // moving apart they have a corner, and one that is flat along each alone has one along both
        assert_eq!(pair(f64::max, [100.0, 50.0]), None);
        assert_eq!(pair(clamp, [100.0, 100.0]), None);
        // the same where one of the two is not still
        assert_eq!(pair(f64::max, [100.0, 1e9]), None);
        assert_eq!(pair(clamp, [100.0, 1e9]), None);
        // and where a slope along either hides it
        for motions in [[100.0, 1e9], [-100.0, -1e9]] {
            let beside = |other: fn(f64, f64) -> f64| Written::moved(|[a, b]: [f64; 2]| 1.0 + clamp(a, b) + other(a, b), [1.5, 1.5], motions, 1e-12);
            assert_eq!(beside(|a, _| 3.0 * a), None);
            assert_eq!(beside(|_, b| 3.0 * b), None);
        }
        // a slope of one that the other changes smoothly is no corner: 1.5^2 * 100 + 2 * 1.5 * 1.5 * 1e9
        let product = pair(|a, b| a * b * b, [100.0, 1e9]).expect("a product");
        assert!((product / (225.0 + 4.5e9) - 1.0).abs() <= CentralDifference::SHRINK * CentralDifference::AGREES, "{product:e}");
        // nor is one the other changes at a corner of its own, near for a param of 0 whose scale is a guess: a duty times a rail
        let duty = Written::moved(|[rail, kd]: [f64; 2]| rail * (0.3 - 1e-3 * kd).clamp(0.0, 0.9), [15.0, 0.0], [1e-9, 1.0], 1e9).expect("inside the clamp");
        assert!((duty / -0.015 - 1.0).abs() <= CentralDifference::SHRINK * CentralDifference::AGREES, "{duty:e}");
        // one that does not move is held, on a corner too
        let held = pair(|a, b| a + (b - 1.5).max(0.0), [100.0, 0.0]).expect("a line");
        assert!((held - 100.0).abs() <= 1e-3, "{held:e}");
        // two motions 1e12 apart have a step each
        let apart = pair(|a, b| a + 3.0 * b, [100.0, 1e-10]).expect("a sum");
        assert!((apart - 100.0).abs() <= 1e-3, "{apart:e}");
        assert_eq!(pair(|a, b| a + (b - 1.5).max(0.0), [100.0, 1e-10]), None);
    }

    #[test]
    fn a_still_value_at_zero_is_measured_by_its_tolerance() {
        // a node a solver holds to 1e-6 V, at 0 and at a residue of 1e-17 V, which 1e-6 of the param moves by 1e-22 V
        for value in [0.0, 1e-17] {
            let node = |tolerance: f64| [MovedRead { value, motion: 1e-10, tolerance }];
            let found = Written::held(|[v]: [f64; 1]| 1.0 + 100.0 * v, node(1e-6), 1e-6).unwrap_or_else(|| panic!("no slope at {value:e}"));
            assert!((found - 1e-8).abs() <= 1e-8 * CentralDifference::SHRINK * CentralDifference::AGREES, "{found:e}");
            assert_eq!(Written::held(|[v]: [f64; 1]| 1.0 + 100.0 * v.max(value), node(1e-6), 1e-6), None);
        }
    }

    #[test]
    fn a_clamp_beside_the_middle_is_no_corner_however_long_the_first_step() {
        // the duty of a controller, `(sum - kd * rise).clamp(0, 0.9)` at `kd = 0`, which nothing gives a scale: it is clamped from
        // `kd = 6.6e-3 / 1.85e-3 = 3.56` on. The slope is `d(sum) - rise`.
        let duty = |[kd, sum, output]: [f64; 3]| (sum - kd * (output - 7.388059e-7)).clamp(0.0, 0.9);
        let (values, motions) = ([0.0, 6.598145e-3, 1.854438e-3], [1.0, 2.414021e-10, -2.414021e-7]);
        let expected = 2.414021e-10 - (1.854438e-3 - 7.388059e-7);
        for scale in [1.0, 1e3, 1e6, 1e7, 6.2e7, 3e8, 1e9, 1e12] {
            let found = Written::moved(duty, values, motions, scale).unwrap_or_else(|| panic!("no slope over {scale:e}"));
            assert!((found - expected).abs() <= CentralDifference::SHRINK * CentralDifference::AGREES * expected.abs(), "{found:e} over {scale:e}");
        }
        // on the clamp it is a corner, over every scale
        for scale in [1.0, 1e3, 1e6, 6.2e7, 1e9, 1e12] {
            assert_eq!(Written::moved(duty, [0.0, 0.0, 1.854438e-3], [1.0, 0.0, 0.0], scale), None, "over {scale:e}");
        }
    }
    #[test]
    fn a_value_beside_a_small_param_does_not_jump_by_a_rounding() {
        // the value a controller keeps of an output that a param of 1e-6 moves by -m: over the shortest steps it moves by none, one or two
        // of its roundings, which at these values are the same over all of them
        for (value, motion) in [(0.903589482001783, -0.32490224124962225), (0.4652806719047098, -0.8445713798611112), (0.35136399733432944, -0.3053253908133885)] {
            for scale in [1e-6, 1e-5] {
                let found = Written::moved(|[x]: [f64; 1]| x, [value], [motion], scale).unwrap_or_else(|| panic!("no slope at {value} over {scale:e}"));
                assert!((found - motion).abs() <= CentralDifference::SHRINK * CentralDifference::AGREES * motion.abs(), "{found:e} is not {motion:e}");
            }
        }
        // a jump of 1e-9 of it is told
        let jumps = |[x]: [f64; 1]| if x > 0.903589482001783 { x + 1e-9 } else { x };
        assert_eq!(Written::moved(jumps, [0.903589482001783], [-0.32490224124962225], 1e-6), None);
    }
}
