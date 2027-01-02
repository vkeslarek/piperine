//! `GradientSeeds`: how every real param of a design moves with each param a run differentiates by.
//!
//! A param a placement or its own default derives from another is recomputed by a function the design compiled (`Derive`), which gives values and
//! no derivative. Its derivative is a central difference of that function over the table of the session, down the whole chain
//! (`Params::moved`), as `Params::changes` recomputes it for a `set`.
//!
//! What tells a derivative from a jump and from a corner is [`CentralDifference`], the rule of both sub-solvers. What is of this file is
//! the scale of the step: a param whose value is 0 says nothing of its own. A difference
//! cannot see a cast to `f16`, `f32` or `f128`, which gives 0 for a small move; the code says it, and the param is refused.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use piperine_abi::difference::{CentralDifference, OwnFunction};
use piperine_ir::Ir;
use piperine_plan::{DeriveSource, GradientReads};
use piperine_solver::prelude::{GradientParam, ParamTangent};

use super::{FloatLeaf, GradientParams};
use crate::failure::Failure;
use crate::params::{Derive, Params};
use crate::pins::PinPins;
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
    /// Which params a device of the circuit reads.
    pub(crate) pins: &'s dyn PinPins,
}

impl GradientSeeds<'_> {
    /// Each param of `params` with its value and every real that moves with it, for the values the table holds now.
    ///
    /// `P0010` for a param a derived one has no derivative by, at this value of it or because it is a float of another width. A real
    /// that moves and that the build did not differentiate against is an error that names it: its share of the derivative would be left out.
    pub(crate) fn of(&self, params: &GradientParams) -> Result<Vec<GradientParam>, Failure> {
        params.paths().iter().map(|path| self.param(path)).collect()
    }

    /// The seeds of `path`: itself, by 1, then what derives from it. A param no device reads only hands its value to the params
    /// below it, which are seeds of their own: it has no place in the circuit, and is not one.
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
        moves.retain(|moved| self.pins.holds(&moved.label, &moved.param));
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
    /// for a param that holds a float that is no `f64`, or that follows what moves through a cast to one: nothing carries its share of
    /// the derivative.
    fn from(ir: &Ir, table: &Params, path: &ParamPath) -> Result<Vec<DerivedReal>, Failure> {
        let mut reached = BTreeSet::from([(path.instance.as_str(), path.param.as_str())]);
        let mut reals = Vec::new();
        for binding in table.plan().bindings() {
            // a default the host replaced follows nothing any more (§8.1.17)
            if binding.source == DeriveSource::Default && !table.holds_default(&binding.child, &binding.param) {
                continue;
            }
            let mut moving = binding.reads.iter().filter(|read| reached.contains(&(binding.parent.as_str(), read.as_str()))).peekable();
            if moving.peek().is_none() {
                continue;
            }
            if moving.any(|read| binding.rounds(ir, read)) {
                return Err(DerivedReal::refused(&binding.child, &binding.param, path, "through a cast to `f16`, `f32` or `f128`"));
            }
            reached.insert((binding.child.as_str(), binding.param.as_str()));
            for float in FloatLeaf::of(ir, &binding.value_type) {
                let leaf = float.offset.ok_or_else(|| DerivedReal::refused(&binding.child, &binding.param, path, "and holds a float that is no `f64`"))?;
                reals.push(DerivedReal { instance: binding.child.clone(), param: binding.param.clone(), leaf });
            }
        }
        Ok(reals)
    }

    /// `P0010` for the param `param` of `instance`, which derives from `path` in the way `way`.
    fn refused(instance: &str, param: &str, path: &ParamPath, way: &str) -> Failure {
        let message = format!("`{instance}.{param}` is derived from `{}` {way}: the run does not carry its derivative", path.label());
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
    /// The derivative of each real, in their order; `P0010` naming the first that has none.
    fn solve(&self) -> Result<Vec<f64>, Failure> {
        let centre = self.reals_at(self.value)?;
        let known: RefCell<BTreeMap<u64, Vec<f64>>> = RefCell::new(BTreeMap::new());
        let real_at = |real: usize, value: f64| -> Result<f64, Failure> {
            if let Some(reals) = known.borrow().get(&value.to_bits()) {
                return Ok(reals[real]);
            }
            let reals = self.reals_at(value)?;
            let found = reals[real];
            known.borrow_mut().insert(value.to_bits(), reals);
            Ok(found)
        };
        let slope = |at: usize, real: &DerivedReal| -> Result<f64, Failure> {
            let found = RealSlope { value: self.value, middle: centre[at] }.solve(|value| real_at(at, value))?;
            found.ok_or_else(|| self.without_derivative(real))
        };
        self.reals.iter().enumerate().map(|(at, real)| slope(at, real)).collect()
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

/// One real as a function of the param, around the value the param has.
struct RealSlope {
    /// The value of the param.
    value: f64,
    /// The real there.
    middle: f64,
}

impl RealSlope {
    /// The first steps tried around a value of 0, as parts of [`CentralDifference::RELATIVE_STEP`]: a 0 says nothing of the scale the
    /// function changes over, so ever shorter ones, until one is short beside it.
    const SHORTER: [f64; 8] = [1.0, 1e-2, 1e-4, 1e-6, 1e-8, 1e-10, 1e-12, 1e-14];

    /// The derivative of the real `real_at` gives for a value of the param; `None` where it has none. Around a value of 0 it is that of
    /// the longest step that shows one, and 0 only when every step does. A scale whose first step already leaves the values the code takes
    /// is passed over there, but for the shortest.
    fn solve<E>(&self, real_at: impl Fn(f64) -> Result<f64, E>) -> Result<Option<f64>, E> {
        if self.value != 0.0 {
            return self.over(self.value.abs(), &real_at);
        }
        let mut rests = true;
        for (position, scale) in Self::SHORTER.into_iter().enumerate() {
            let step = CentralDifference::RELATIVE_STEP * scale;
            if position + 1 < Self::SHORTER.len() && (real_at(step).is_err() || real_at(-step).is_err()) {
                continue;
            }
            match self.over(scale, &real_at)? {
                Some(slope) if slope != 0.0 => return Ok(Some(slope)),
                found => rests &= found.is_some(),
            }
        }
        Ok(rests.then_some(0.0))
    }

    /// The derivative by differences over `scale`; `None` where they show none.
    fn over<E>(&self, scale: f64, real_at: &impl Fn(f64) -> Result<f64, E>) -> Result<Option<f64>, E> {
        let first = CentralDifference::RELATIVE_STEP * scale;
        let real = |change: f64| match real_at(self.value + change) {
            // the code may refuse a value far from the one the param has: that step then tells nothing
            Err(_) if change.abs() > first => Ok(f64::NAN),
            given => given,
        };
        CentralDifference { step: first, middle: self.middle }.slope(&mut OwnFunction { value: self.value, real })
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use piperine_parity::contract::ToleranceContract;

    use super::*;

    /// A function of one param, differenced as a derived param is.
    struct Written;

    impl Written {
        /// The slope of `function` at `value`, as [`RealSlope::solve`] finds it; `None` where it has none.
        fn slope(function: impl Fn(f64) -> f64, value: f64) -> Option<f64> {
            let solved: Result<Option<f64>, Infallible> = RealSlope { value, middle: function(value) }.solve(|value| Ok(function(value)));
            solved.unwrap_or_else(|never| match never {})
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

    #[test]
    fn a_function_that_refuses_a_value_far_from_the_param_keeps_its_slope() {
        // taken up to `limit` alone: the longest step around 2 reaches 2.52, and around 0 the first ones leave it
        let within = |function: fn(f64) -> f64, value: f64, limit: f64| {
            let real_at = move |x: f64| if x.abs() > limit { Err("too far") } else { Ok(function(x)) };
            RealSlope { value, middle: function(value) }.solve(real_at)
        };
        assert_eq!(within(|_| 1.5, 2.0, 2.4), Ok(Some(0.0)));
        assert_eq!(within(|_| 1.5, 0.0, 1e-9), Ok(Some(0.0)));
        for (value, limit) in [(2.0, 2.4), (0.0, 1e-9)] {
            let slope = within(|x| 3.0 * x, value, limit).expect("no step near the value is refused").expect("a line");
            assert!(ToleranceContract::GRADIENT.holds(3.0, slope), "{slope:e} at {value}");
        }
        assert_eq!(within(|x| 3.0 * x, 2.0, 2.0), Err("too far"), "the first step itself is refused");
    }
}
