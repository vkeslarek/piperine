//! Whether what a function writes has one derivative along a whole motion, or another on each side of the solution: it stands on a corner or
//! on a jump (§23.3).
//!
//! The partials a function declares are those of the side its comparisons take where it stands, and say nothing of the other. They are read
//! again a little to either side along the motion: over a corner they stay apart however near the two sides are, and where the function is
//! smooth they come together as the distance falls. A jump leaves a part of the rise between the sides that no partial explains, of one
//! height at every distance. Partials carry no cancellation, so both are told at one distance far shorter than a difference of values needs,
//! and another distance is asked only where the first one shows something.
//!
//! What the motion does not move cannot part the sides, nor can two values that meet and move alike.

use std::collections::HashMap;

use piperine_abi::difference::CentralDifference;

use super::{FunctionMotion, InstanceMotion, MovedBits, MovingReal};
use crate::device::cell::RealCell;
use crate::device::plan::FnPlan;
use crate::error::AnalogError;

/// What a function gives with some of its reads moved: its writes and its partials; `None` where the device refuses the values.
type MovedCall = Option<(Vec<Vec<u8>>, Vec<f64>)>;

/// The calls of one function to the sides of a solution, by what was moved.
#[derive(Clone, Debug, Default)]
pub(super) struct SideCalls(HashMap<MovedBits, MovedCall>);

/// Two derivatives where one was asked.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::device) struct SideDifference {
    /// How far they are apart, per unit of the param; infinite where a side has none.
    pub(in crate::device) apart: f64,
    /// What stands on the corner or the jump, in words.
    pub(in crate::device) why: String,
}

/// One written real near the solution.
#[derive(Clone, Copy, Debug)]
struct Side {
    /// Its value.
    value: f64,
    /// Its derivative along the motion.
    derivative: f64,
    /// The sum of the magnitudes of the parts of the derivative.
    size: f64,
}

impl Side {
    /// Where the device gives nothing.
    const REFUSED: Side = Side { value: f64::NAN, derivative: f64::NAN, size: f64::NAN };

    /// Whether every number is finite.
    fn is_finite(&self) -> bool {
        self.value.is_finite() && self.derivative.is_finite() && self.size.is_finite()
    }
}

/// The written real at one distance to either side.
#[derive(Clone, Copy, Debug)]
struct Sides {
    /// The change of the param that leads there.
    step: f64,
    /// The derivative at the solution.
    middle: f64,
    /// Ahead.
    ahead: Side,
    /// Behind.
    behind: Side,
    /// A change of the value under this is nothing.
    level: f64,
}

impl Sides {
    /// Whether both sides have numbers.
    fn is_finite(&self) -> bool {
        self.ahead.is_finite() && self.behind.is_finite()
    }

    /// How far the derivatives there and at the solution are apart; infinite where a side has none.
    fn apart(&self) -> f64 {
        if !self.is_finite() {
            return f64::INFINITY;
        }
        let (ahead, behind) = (self.ahead.derivative, self.behind.derivative);
        (ahead - behind).abs().max((ahead - self.middle).abs()).max((behind - self.middle).abs())
    }

    /// Whether they are apart by more than two slopes that agree may be.
    fn part(&self) -> bool {
        self.apart() > CentralDifference::AGREES * self.ahead.size.max(self.behind.size).max(self.middle.abs())
    }

    /// The part of the rise between the sides that their derivatives do not explain.
    fn height(&self) -> f64 {
        self.ahead.value - self.behind.value - self.step * (self.ahead.derivative + self.behind.derivative)
    }

    /// Whether that part is more than a rounding makes.
    fn jumps(&self) -> bool {
        self.is_finite() && self.height().abs() > self.level
    }

    /// Whether the sides `nearer` show the corner these do: a curve's come together with the distance.
    fn is_corner_with(&self, nearer: &Sides) -> bool {
        self.part() && nearer.part() && self.is_finite() && nearer.apart() >= 0.5 * self.apart()
    }

    /// Whether the sides `nearer` show the jump these do: one height at both distances, to an eighth of it.
    fn is_jump_with(&self, nearer: &Sides) -> bool {
        self.jumps() && nearer.jumps() && (nearer.height() - self.height()).abs() <= 0.125 * self.height().abs()
    }
}

impl InstanceMotion<'_> {
    /// The farther distance a value is looked at from, as a part of its size.
    const REACH: f64 = CentralDifference::RELATIVE_STEP / 64.0;

    /// The same as a part of the tolerance its solver holds it to: a node near 0 is known no closer.
    const REACH_OF_TOLERANCE: f64 = 1e-4;

    /// How many times nearer each next distance is.
    const NEARER: f64 = 64.0;

    /// How many distances are looked at.
    const DISTANCES: usize = 3;

    /// The part of the change of the param a jump is spread over, to weigh it as a derivative.
    const SPREAD: f64 = 1e-3;

    /// How far apart the derivatives on the two sides of the real at `byte` of write `write` of function `function` are, along the reads that
    /// have a declared partial or whose missing one is a true 0; `None` where it has one derivative. Along any other read the function is
    /// differenced ([`derivative`](Self::derivative)), which finds a corner itself.
    pub(in crate::device) fn side_difference(&mut self, function: usize, write: usize, byte: usize) -> Result<Option<SideDifference>, AnalogError> {
        let plan = &self.instance.functions[function];
        let mut motion = match self.functions[function].take() {
            Some(motion) => motion,
            None => self.function_motion(function)?,
        };
        let declared = motion.declared.get(&(write, byte));
        let open = self.undeclared(plan, &motion, write, declared);
        let middle = declared.map_or(0.0, |declared| declared.sum);
        let along: Vec<usize> = (0..motion.moving.len()).filter(|position| !open.contains(position)).collect();
        let found = self.side_difference_along(plan, &mut motion, &along, ((write, byte), middle));
        self.functions[function] = Some(motion);
        found
    }

    /// [`side_difference`](Self::side_difference) along the reals `left` of `motion`, each at a distance of its own size: those that the change of the param
    /// that moves another plainly leaves within their rounding are looked at after it, by a longer change.
    fn side_difference_along(&self, plan: &FnPlan, motion: &mut FunctionMotion, along: &[usize], (place, middle): ((usize, usize), f64)) -> Result<Option<SideDifference>, AnalogError> {
        let mut left: Vec<(usize, f64)> = along.iter().map(|position| (*position, self.own_reach(plan, &motion.moving[*position]))).collect();
        let mut step = Self::REACH * self.motion.scale;
        while step.is_finite() && step > 0.0 && !left.is_empty() {
            let (still, moving): (Vec<_>, Vec<_>) = left.into_iter().partition(|(_, own)| *own > 10.0 * step);
            let group: Vec<usize> = moving.into_iter().map(|(position, _)| position).collect();
            if let Some(apart) = self.apart_over(plan, motion, (&group, step), (place, middle))? {
                let names = self.names(plan, group.iter().map(|position| &motion.moving[*position]));
                let why = format!("instance `{}`: function `{}` ({}) stands on a corner or a jump along {names}: its derivative on one side is not that on the other", self.instance.path, plan.name, plan.origin);
                return Ok(Some(SideDifference { apart, why }));
            }
            step = still.iter().map(|(_, own)| *own).fold(f64::INFINITY, f64::min);
            left = still;
        }
        Ok(None)
    }

    /// The change of the param that moves `real` as far as it is looked at from.
    fn own_reach(&self, plan: &FnPlan, real: &MovingReal) -> f64 {
        let size = RealCell::read(&self.reads.bytes_of(plan)[Self::place_of(plan, real)..]).abs();
        (Self::REACH * size).max(Self::REACH_OF_TOLERANCE * self.tolerance(plan, real.read)) / real.motion.abs()
    }

    /// How far apart the sides are with the reals `group` moved by `step` of the param and less; `None` where they come together.
    fn apart_over(&self, plan: &FnPlan, motion: &mut FunctionMotion, (group, step): (&[usize], f64), real: ((usize, usize), f64)) -> Result<Option<f64>, AnalogError> {
        if group.is_empty() {
            return Ok(None);
        }
        let mut farther = self.sides(plan, motion, (group, step), real)?;
        if !farther.part() && !farther.jumps() {
            return Ok(None);
        }
        for distance in 1..Self::DISTANCES {
            let nearer = self.sides(plan, motion, (group, step / Self::NEARER.powi(distance as i32)), real)?;
            if farther.is_corner_with(&nearer) || (distance + 1 == Self::DISTANCES && !nearer.is_finite()) {
                return Ok(Some(nearer.apart()));
            }
            if farther.is_jump_with(&nearer) {
                return Ok(Some(nearer.height().abs() / (Self::SPREAD * self.motion.scale)));
            }
            farther = nearer;
        }
        Ok(None)
    }

    /// The real at `place`, whose derivative at the solution is `middle`, with the reals `group` moved by `step` of the param to either side.
    fn sides(&self, plan: &FnPlan, motion: &mut FunctionMotion, (group, step): (&[usize], f64), (place, middle): ((usize, usize), f64)) -> Result<Sides, AnalogError> {
        let (ahead, ahead_level) = self.side(plan, motion, (group, step), place);
        let (behind, behind_level) = self.side(plan, motion, (group, -step), place);
        Ok(Sides { step, middle, ahead, behind, level: CentralDifference::AGREES * ahead_level.max(behind_level) })
    }

    /// One side, and the magnitude of what the value is made of there: its own, and each read times its partial.
    fn side(&self, plan: &FnPlan, motion: &mut FunctionMotion, (group, step): (&[usize], f64), (write, byte): (usize, usize)) -> (Side, f64) {
        let moves: Vec<(usize, f64)> = group.iter().map(|position| (*position, step * motion.moving[*position].motion)).collect();
        let key: MovedBits = moves.iter().map(|(position, change)| (*position, change.to_bits())).collect();
        let FunctionMotion { moving, sides, .. } = motion;
        let called = sides.0.entry(key).or_insert_with(|| self.moved_call(plan, moving, &moves));
        let Some((writes, partials)) = called else { return (Side::REFUSED, 0.0) };
        let value = RealCell::read(&writes[write][byte..]);
        let mut side = Side { value, derivative: 0.0, size: 0.0 };
        let (input, mut carried) = (self.reads.bytes_of(plan), 0.0);
        for (place, partial) in plan.partial_places.iter().zip(partials).filter(|(place, _)| (place.write, place.write_byte) == (write, byte)) {
            let Some(real) = moving.iter().find(|real| (real.read, real.byte) == (place.read, place.read_byte)) else { continue };
            let part = *partial * real.motion;
            side.derivative += part;
            side.size += part.abs();
            carried += (*partial * RealCell::read(&input[Self::place_of(plan, real)..])).abs();
        }
        (side, value.abs() + carried.max(side.size * self.motion.scale))
    }

    /// `plan` with each real of `moving` that `moves` names moved by the number beside it, and its partials against all of `moving`. What the
    /// device refuses is `None`: that side has no value.
    fn moved_call(&self, plan: &FnPlan, moving: &[MovingReal], moves: &[(usize, f64)]) -> MovedCall {
        let mut input = self.reads.bytes_of(plan);
        for (position, change) in moves {
            let at = Self::place_of(plan, &moving[*position]);
            let cell = &mut input[at..at + RealCell::WIDTH];
            let value = RealCell::read(cell) + change;
            cell.copy_from_slice(&value.to_le_bytes());
        }
        let is_wanted = |read: usize, byte: usize| moving.iter().any(|real| (real.read, real.byte) == (read, byte));
        let seed: Vec<u8> = plan.partial_places.iter().map(|place| u8::from(is_wanted(place.read, place.read_byte))).collect();
        self.call(plan, &input, Some(&seed)).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A law of one real, by its value and its derivative.
    struct Law;

    impl Law {
        /// The sides of `law` at `step` around `at`, whose derivative there is `middle`.
        fn sides(law: impl Fn(f64) -> (f64, f64), (at, middle): (f64, f64), step: f64) -> Sides {
            let side = |at: f64| {
                let (value, derivative) = law(at);
                Side { value, derivative, size: derivative.abs() }
            };
            Sides { step, middle, ahead: side(at + step), behind: side(at - step), level: 1e-6 * law(at).0.abs() }
        }
    }

    #[test]
    fn a_corner_stays_and_a_curve_comes_together() {
        let corner = |x: f64| ((x - 2.0).abs() + 1.0, if x > 2.0 { 1.0 } else { -1.0 });
        let [far, near] = [1e-8, 1e-8 / 64.0].map(|step| Law::sides(corner, (2.0, 0.0), step));
        assert!(far.is_corner_with(&near) && !far.jumps());
        assert_eq!(near.apart(), 2.0);
        // steep, and no corner
        let steep = |x: f64| ((1e4 * x).exp(), 1e4 * (1e4 * x).exp());
        let [far, near] = [1e-8, 1e-8 / 64.0].map(|step| Law::sides(steep, (0.0, 1e4), step));
        assert!(far.part() && !far.is_corner_with(&near) && !far.is_jump_with(&near));
    }

    #[test]
    fn a_jump_keeps_its_height_and_a_smooth_seam_has_none() {
        let jump = |x: f64| (if x > 2.0 { x + 0.5 } else { x }, 1.0);
        let [far, near] = [1e-8, 1e-8 / 64.0].map(|step| Law::sides(jump, (2.0, 1.0), step));
        assert!(!far.part() && far.is_jump_with(&near));
        assert!((near.height() - 0.5).abs() < 1e-12);
        let seam = |x: f64| if x > 2.0 { (x * x, 2.0 * x) } else { (4.0 * x - 4.0, 4.0) };
        let far = Law::sides(seam, (2.0, 4.0), 1e-8);
        assert!(!far.part() && !far.jumps());
    }

    #[test]
    fn a_side_with_no_number_is_apart_from_the_other() {
        let edge = |x: f64| (x.powf(1.5), 1.5 * x.sqrt());
        assert_eq!(Law::sides(edge, (0.0, 0.0), 1e-8).apart(), f64::INFINITY);
    }
}
