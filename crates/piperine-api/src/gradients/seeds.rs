//! `GradientSeeds`: how every real param of a design moves with each param a run differentiates by.
//!
//! A param a placement derives from another is recomputed by a function the design compiled (`Derive`), which gives values and
//! no derivative. Its derivative is a central difference of that function over the table of the session, down the whole chain
//! (`Params::moved`), as `Params::changes` recomputes it for a `set`.
//!
//! A difference with steps `h` and `h / 2` gives two slopes and two bends (`f(x + h) - 2 f(x) + f(x - h)`). Where the function is
//! smooth the slopes agree, to an error that falls with `h^2`, and the bends are as 4 to 1. At a corner the bends are as 2 to 1
//! and at a jump as 1 to 1, though a central difference still gives a number there: the mean of two slopes, or a height over
//! `h`. That number is refused, with the name of the derived param. A step too long for the function (a param whose value is 0
//! says nothing of its scale) shows as slopes that disagree, and a shorter one is tried; where the param hardly moves the real, a
//! longer one.

use std::collections::BTreeSet;

use piperine_ir::Ir;
use piperine_plan::GradientReads;
use piperine_solver::prelude::{GradientParam, ParamTangent};

use super::{FloatLeaf, GradientParams};
use crate::failure::Failure;
use crate::params::{Derive, Params};
use crate::session::ParamPath;

/// What the seeds of a run are read from.
pub(crate) struct GradientSeeds<'s> {
    /// The design.
    pub(crate) ir: &'s Ir,
    /// The value of every param now.
    pub(crate) table: &'s Params,
    /// What recomputes a derived param.
    pub(crate) derive: &'s dyn Derive,
    /// What the build of the design differentiates against.
    pub(crate) reads: &'s GradientReads,
}

impl GradientSeeds<'_> {
    /// Each param of `params` with its value and every real that moves with it, for the values the table holds now.
    ///
    /// `P0010` for a param a derived one has no derivative by, at this value of it or because it is a float of another width. A real that moves and that the build did not
    /// differentiate against is an error that names it: its share of the derivative would be left out.
    pub(crate) fn of(&self, params: &GradientParams) -> Result<Vec<GradientParam>, Failure> {
        params.paths().iter().map(|path| self.param(path)).collect()
    }

    /// The seeds of `path`: itself, by 1, then what derives from it.
    fn param(&self, path: &ParamPath) -> Result<GradientParam, Failure> {
        let value = self.table.get(&path.instance, &path.param).ok_or_else(|| Failure::Backend(format!("`{}` has a gradient and holds no number", path.label())))?;
        let mut moves = vec![ParamTangent { label: path.instance.clone(), param: path.param.clone(), leaf: 0, value: 1.0 }];
        let reals = DerivedReal::from(self.ir, self.table, path)?;
        if !reals.is_empty() {
            let slopes = DerivedSlopes { seeds: self, path, value, reals: &reals }.solve()?;
            let moving = reals.iter().zip(slopes).filter(|(_, slope)| *slope != 0.0);
            moves.extend(moving.map(|(real, value)| ParamTangent { label: real.instance.clone(), param: real.param.clone(), leaf: real.leaf, value }));
        }
        moves.iter().try_for_each(|moved| self.require_read(path, moved))?;
        Ok(GradientParam { name: path.label(), value, moves })
    }

    /// An error naming `moved`, which moves with `path`, when the build has no partial by it.
    fn require_read(&self, path: &ParamPath, moved: &ParamTangent) -> Result<(), Failure> {
        let place = self.ir.instance_at(&moved.label).and_then(|instance| {
            let index = instance.body().params().iter().position(|param| param.name == moved.param)?;
            Some((instance.body().id(), index as u32))
        });
        if place.is_some_and(|(body, param)| self.reads.body(body).params.contains(&param)) {
            return Ok(());
        }
        let message = format!("`{}.{}` moves with `{}`, and the design was not built with a derivative by it: the gradient would leave out its share", moved.label, moved.param, path.label());
        Err(Failure::Backend(message))
    }
}

/// One real of a param that derives from another.
struct DerivedReal {
    /// The path of the instance.
    instance: String,
    /// The name of the param.
    param: String,
    /// Where the real is in the param's bytes.
    leaf: u32,
}

impl DerivedReal {
    /// Every real of every param of the design that `path` reaches down the derive plan, a parent before its children. `P0010`
    /// for a param that holds a float that is no `f64`: nothing carries its share of the derivative.
    fn from(ir: &Ir, table: &Params, path: &ParamPath) -> Result<Vec<DerivedReal>, Failure> {
        let mut reached = BTreeSet::from([(path.instance.as_str(), path.param.as_str())]);
        let mut reals = Vec::new();
        for binding in table.plan().bindings() {
            if !binding.reads.iter().any(|read| reached.contains(&(binding.parent.as_str(), read.as_str()))) {
                continue;
            }
            reached.insert((binding.child.as_str(), binding.param.as_str()));
            for float in FloatLeaf::of(ir, &binding.value_type) {
                let leaf = float.offset.ok_or_else(|| DerivedReal::not_carried(&binding.child, &binding.param, path))?;
                reals.push(DerivedReal { instance: binding.child.clone(), param: binding.param.clone(), leaf });
            }
        }
        Ok(reals)
    }

    /// `P0010` for the param `param` of `instance`, which derives from `path` and holds a float that is no `f64`.
    fn not_carried(instance: &str, param: &str, path: &ParamPath) -> Failure {
        let message = format!("`{instance}.{param}` is derived from `{}` and holds a float that is no `f64`: the run does not carry its derivative", path.label());
        Failure::Host { code: "P0010", message }
    }
}

/// The derivatives of the reals that derive from one param, found by difference.
struct DerivedSlopes<'a> {
    /// The table and the compiled functions.
    seeds: &'a GradientSeeds<'a>,
    /// The param that moves.
    path: &'a ParamPath,
    /// Its value.
    value: f64,
    /// The reals that derive from it.
    reals: &'a [DerivedReal],
}

impl DerivedSlopes<'_> {
    /// The steps tried around a value that is not 0, as parts of the first: longer ones where the reals hardly move, then shorter
    /// ones where the function bends within the first.
    const TRIES: [f64; 5] = [1.0, 1e2, 1e4, 1e-2, 1e-4];

    /// The steps tried around a value of 0, which says nothing of the scale of the param.
    const TRIES_AT_ZERO: [f64; 8] = [1.0, 1e-2, 1e-4, 1e-6, 1e-8, 1e-10, 1e-12, 1e-14];

    /// The steps to try around `value`, in order. The first is the cube root of the rounding of an `f64`, relative to the value,
    /// where a central difference loses least to both of its errors.
    fn steps(value: f64) -> Vec<f64> {
        let (scale, tries) = if value == 0.0 { (1.0, Self::TRIES_AT_ZERO.as_slice()) } else { (value.abs(), Self::TRIES.as_slice()) };
        tries.iter().map(|part| f64::EPSILON.cbrt() * scale * part).collect()
    }

    /// The derivative of each real, in their order; `P0010` naming the first that has none.
    fn solve(&self) -> Result<Vec<f64>, Failure> {
        let centre = self.reals_at(self.value)?;
        let mut found: Vec<RealSlope> = centre.iter().map(|_| RealSlope::default()).collect();
        for (attempt, step) in Self::steps(self.value).into_iter().enumerate() {
            let (long, short) = (self.pair(step)?, self.pair(0.5 * step)?);
            for (at, slope) in found.iter_mut().enumerate().filter(|(_, slope)| !slope.is_resolved()) {
                slope.take(centre[at], long.of(at), short.of(at), attempt == 0);
            }
            if found.iter().all(RealSlope::is_resolved) {
                break;
            }
        }
        found.iter().zip(self.reals).map(|(slope, real)| slope.derivative().ok_or_else(|| self.without_derivative(real))).collect()
    }

    /// The reals with the param `step` above its value and `step` under it.
    fn pair(&self, step: f64) -> Result<RealPair, Failure> {
        let (above, under) = (self.value + step, self.value - step);
        Ok(RealPair { width: above - under, above: self.reals_at(above)?, under: self.reals_at(under)? })
    }

    /// The value of each real with the param at `value`.
    fn reals_at(&self, value: f64) -> Result<Vec<f64>, Failure> {
        let (table, derive) = (self.seeds.table, self.seeds.derive);
        let changes = table.moved(&self.path.instance, &self.path.param, value, derive)?;
        let held = |real: &DerivedReal| {
            let changed = changes.iter().find(|change| change.instance == real.instance && change.param == real.param);
            let bytes = changed.cloned().or_else(|| table.standing(&real.instance, &real.param)).and_then(|change| change.bytes)?;
            let at = real.leaf as usize;
            bytes.get(at..at + 8)?.try_into().ok().map(f64::from_le_bytes)
        };
        let missing = |real: &DerivedReal| Failure::Backend(format!("`{}.{}` derives from `{}` and holds no bytes", real.instance, real.param, self.path.label()));
        self.reals.iter().map(|real| held(real).ok_or_else(|| missing(real))).collect()
    }

    /// `P0010` for `real`, which jumps or has a corner where the param is.
    fn without_derivative(&self, real: &DerivedReal) -> Failure {
        let message = format!("`{}.{}` is derived from `{}` and has no derivative by it at the value {:e}: it jumps, has a corner, is not finite there or moves too little to be told from its rounding", real.instance, real.param, self.path.label(), self.value);
        Failure::Host { code: "P0010", message }
    }
}

/// Every real with the param moved up and down by one step.
struct RealPair {
    /// The distance of the two values of the param, as they were rounded.
    width: f64,
    /// The reals at the higher value.
    above: Vec<f64>,
    /// The reals at the lower value.
    under: Vec<f64>,
}

impl RealPair {
    /// The two values of the real at `at`.
    fn of(&self, at: usize) -> StepDifference {
        StepDifference { width: self.width, above: self.above[at], under: self.under[at] }
    }
}

/// One real at two values of the param.
#[derive(Clone, Copy)]
struct StepDifference {
    /// The distance of the two values of the param.
    width: f64,
    /// The real at the higher value.
    above: f64,
    /// The real at the lower value.
    under: f64,
}

impl StepDifference {
    /// The rise from the lower value to the higher.
    fn rise(self) -> f64 {
        self.above - self.under
    }

    /// The slope over the two.
    fn slope(self) -> f64 {
        self.rise() / self.width
    }

    /// How far the two stand from a line through `centre`.
    fn bend(self, centre: f64) -> f64 {
        ((self.above - centre) - (centre - self.under)).abs()
    }

    /// The largest rounding of the values read, `centre` among them.
    fn rounding(self, centre: f64) -> f64 {
        f64::EPSILON * self.above.abs().max(self.under.abs()).max(centre.abs())
    }
}

/// The derivative of one real as the tries find it.
#[derive(Default)]
struct RealSlope {
    /// The slope of the try whose rise stands furthest over the rounding, and by how many roundings it does.
    best: Option<(f64, f64)>,
    /// The largest slope any try saw.
    largest: f64,
    /// The slope of the last try, when the function is smooth over it.
    last: Option<f64>,
}

impl RealSlope {
    /// Two slopes that differ by less than this part of the rise agree. The shorter step is then off by a third of it.
    const AGREES: f64 = 1e-6;

    /// A bend under this many roundings is one of rounding.
    const NOISE: f64 = 64.0;

    /// A rise under this many roundings has too few digits left for a derivative.
    const RESOLVED: f64 = 1e5;

    /// Takes the differences over `long` and over `short`, half as wide, around `centre`. `is_first` for the first try, whose
    /// rise alone may drown in the rounding: a shorter one may hide a corner there.
    fn take(&mut self, centre: f64, long: StepDifference, short: StepDifference, is_first: bool) {
        self.last = None;
        let slope = short.slope();
        if !(long.slope().is_finite() && slope.is_finite() && centre.is_finite()) {
            return;
        }
        self.largest = self.largest.max(slope.abs()).max(long.slope().abs());
        let rounding = short.rounding(centre).max(long.rounding(centre)).max(f64::MIN_POSITIVE);
        let rise = short.rise().abs();
        let is_straight = short.bend(centre) <= Self::NOISE * rounding;
        let is_smooth = if is_straight { is_first || rise >= Self::RESOLVED * rounding } else { long.bend(centre) > 3.0 * short.bend(centre) };
        if !is_smooth {
            return;
        }
        self.last = Some(slope);
        let apart = (long.slope() - slope).abs() * short.width;
        let clear = rise / rounding;
        if apart <= Self::AGREES * rise + Self::NOISE * rounding && self.best.is_none_or(|(_, before)| clear > before) {
            self.best = Some((slope, clear));
        }
    }

    /// Whether a try gave a derivative with enough digits.
    fn is_resolved(&self) -> bool {
        self.best.is_some_and(|(_, clear)| clear >= Self::RESOLVED)
    }

    /// The derivative; `None` when no try gave one. A real no try moved has the derivative 0, and so has one whose slope falls
    /// away with the step (`x^3` at 0); one that moves by a few roundings has a derivative the difference cannot tell.
    fn derivative(&self) -> Option<f64> {
        match (self.best, self.last) {
            (Some((slope, clear)), _) => (clear >= Self::RESOLVED || clear == 0.0).then_some(slope),
            (None, Some(last)) => (last.abs() <= Self::AGREES * self.largest).then_some(0.0),
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use piperine_parity::contract::ToleranceContract;

    use super::*;

    /// A function of one param, differenced as a derived param is.
    struct Written;

    impl Written {
        /// The slope of `function` at `value`, by the tries of [`DerivedSlopes::solve`]; `None` where it has none.
        fn slope(function: impl Fn(f64) -> f64, value: f64) -> Option<f64> {
            let pair = |step: f64| StepDifference { width: (value + step) - (value - step), above: function(value + step), under: function(value - step) };
            let mut slope = RealSlope::default();
            for (attempt, step) in DerivedSlopes::steps(value).into_iter().enumerate() {
                slope.take(function(value), pair(step), pair(0.5 * step), attempt == 0);
                if slope.is_resolved() {
                    break;
                }
            }
            slope.derivative()
        }

        /// Asserts that the slope of `function` at `value` is `expected`, under the contract of a gradient.
        fn assert_slope(function: impl Fn(f64) -> f64, value: f64, expected: f64) {
            let found = Written::slope(function, value).unwrap_or_else(|| panic!("a slope at {value:e}"));
            assert!(ToleranceContract::GRADIENT.holds(expected, found), "{found:e} at {value:e} is not {expected:e}");
        }
    }

    #[test]
    fn a_smooth_function_has_its_slope_at_any_scale() {
        // d(2 x) = 2; d(1 / x) = -1 / x^2; d(x^2) = 2 x
        Written::assert_slope(|x| 2.0 * x, 1e3, 2.0);
        Written::assert_slope(|x| 1.0 / x, 1e-12, -1e24);
        Written::assert_slope(|x| x * x, -3e5, -6e5);
        // an offset 2e5 and 2e8 times the part that moves
        Written::assert_slope(|x| 1e-3 + 5.0 * x, 1e-9, 5.0);
        Written::assert_slope(|x| 1.0 + 5.0 * x, 1e-9, 5.0);
    }

    #[test]
    fn a_param_of_zero_finds_the_scale_of_the_function() {
        // d(x + 1n) = 1; d(exp(x / 1n)) at 0 = 1e9, which overflows at the first steps
        Written::assert_slope(|x| x + 1e-9, 0.0, 1.0);
        Written::assert_slope(|x| (x / 1e-9).exp(), 0.0, 1e9);
    }

    #[test]
    fn a_function_that_does_not_move_has_the_slope_zero() {
        assert_eq!(Written::slope(|_| 7.0, 1e3), Some(0.0));
        assert_eq!(Written::slope(|x| x * x, 0.0), Some(0.0), "the vertex of a parabola: the two sides are equal");
        assert_eq!(Written::slope(|x| x * x * x, 0.0), Some(0.0));
        // a step far from the value: 2.5 is between two whole numbers
        assert_eq!(Written::slope(f64::floor, 2.5), Some(0.0));
    }

    #[test]
    fn a_corner_and_a_jump_have_no_slope() {
        // the mean of the two sides, 1/2, is no derivative of `max(x, 1)` at 1
        assert_eq!(Written::slope(|x| x.max(1.0), 1.0), None);
        assert_eq!(Written::slope(f64::abs, 0.0), None);
        assert_eq!(Written::slope(|x| 5.0 + x.abs(), 0.0), None, "the offset hides the corner in the rounding at the short steps");
        assert_eq!(Written::slope(|x| 1.0 + x.max(1e-9), 1e-9), None, "the offset hides the corner at the first step");
        assert_eq!(Written::slope(f64::floor, 4.0), None);
        assert_eq!(Written::slope(f64::sqrt, 0.0), None, "no value under 0");
    }
}
