//! The floats of another width than `f64` in code that carries derivatives. `RuntimeReal::In<T>` is a value of the width `T` in the code
//! of a real: `T` itself where the real is `f64`, a [`WidthDual`] where it is a `RealDual<N>`. The tangent of an operation in a width is
//! computed in that width, as the value is (§14.2.3), and a conversion of a value to another width converts its tangent with it.
//!
//! The functions of Appendix H.2 are named by [`FloatFunction`] and [`FloatOperation`], so a width states them once and the rules of
//! their derivatives are written once for every width.

use core::fmt::Debug;
use core::ops::{Add, Div, Mul, Neg, Rem, Sub};

use super::numbers::arithmetic::NativeFloats;
use super::numbers::half::Float16;
use super::numbers::quad::Float128;
use super::real::PlainClamp;
use super::widths::{Convert, FloatRepr};

/// A function of one float (H.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloatFunction {
    /// `e^x`.
    Exp,
    /// The natural logarithm.
    Ln,
    /// The square root.
    Sqrt,
    /// The magnitude.
    Abs,
    /// The largest integer not above the value.
    Floor,
    /// The smallest integer not below the value.
    Ceil,
    /// The nearest integer, halves away from zero.
    Round,
    /// The integer part.
    Trunc,
    /// The value less its integer part.
    Fract,
    /// `1.0` or `-1.0` by the sign, NaN for NaN.
    Signum,
    /// The sine.
    Sin,
    /// The cosine.
    Cos,
    /// The tangent of an angle.
    Tan,
    /// The inverse sine.
    Asin,
    /// The inverse cosine.
    Acos,
    /// The inverse tangent.
    Atan,
    /// The hyperbolic sine.
    Sinh,
    /// The hyperbolic cosine.
    Cosh,
    /// The hyperbolic tangent.
    Tanh,
    /// The base-10 logarithm.
    Log10,
    /// The base-2 logarithm.
    Log2,
    /// The value times `180 / pi`.
    ToDegrees,
    /// The value times `pi / 180`.
    ToRadians,
    /// The cube root.
    Cbrt,
    /// `exp(x) - 1`.
    ExpM1,
    /// `ln(1 + x)`.
    Ln1p,
    /// The value where it is finite, else zero.
    FiniteOrZero,
}

/// A function of two floats of one width (H.2), `x` the receiver and `y` the argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloatOperation {
    /// The smaller of the two.
    Min,
    /// The larger of the two.
    Max,
    /// The angle of the point `(y, x)`.
    Atan2,
    /// `x` to the power `y`.
    Powf,
    /// The remainder of the Euclidean division.
    RemEuclid,
    /// `sqrt(x² + y²)`.
    Hypot,
    /// The magnitude of `x` with the sign of `y`.
    Copysign,
    /// The quotient of the Euclidean division.
    DivEuclid,
}

/// A float of another width than `f64`, with no derivative: `f32`, `f16` or `f128`.
pub trait PlainFloat:
    'static + FloatRepr + Default + Debug + PartialEq + PartialOrd + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Div<Output = Self> + Rem<Output = Self> + Neg<Output = Self>
{
    /// `function(self)`.
    fn evaluated(self, function: FloatFunction) -> Self;
    /// `operation(self, other)`.
    fn combined(self, operation: FloatOperation, other: Self) -> Self;
    /// `self` held in `lowest..=highest`; bounds that cross or a NaN bound are the model's panic (`E0105`).
    fn held_within(self, lowest: Self, highest: Self) -> Self;
    /// `self · factor + addend`, rounded once.
    fn fused(self, factor: Self, addend: Self) -> Self;
    /// `self` to the integer power `exponent`.
    fn raised(self, exponent: i32) -> Self;

    /// `value` rounded to the width.
    fn rounded(value: f64) -> Self {
        Convert::float_to_float::<f64, Self>(value)
    }

    /// Whether the value is finite.
    fn is_finite_value(self) -> bool {
        Convert::float_to_float::<Self, Float128>(self).is_finite()
    }

    /// Whether the sign bit is set, that of a zero included.
    fn has_sign(self) -> bool {
        Self::FORMAT.is_negative(self.to_pattern())
    }
}

impl PlainFloat for f32 {
    fn evaluated(self, function: FloatFunction) -> f32 {
        match function {
            FloatFunction::Exp => self.exp(),
            FloatFunction::Ln => self.ln(),
            FloatFunction::Sqrt => self.sqrt(),
            FloatFunction::Abs => self.abs(),
            FloatFunction::Floor => self.floor(),
            FloatFunction::Ceil => self.ceil(),
            FloatFunction::Round => self.round(),
            FloatFunction::Trunc => self.trunc(),
            FloatFunction::Fract => self.fract(),
            FloatFunction::Signum => self.signum(),
            FloatFunction::Sin => self.sin(),
            FloatFunction::Cos => self.cos(),
            FloatFunction::Tan => self.tan(),
            FloatFunction::Asin => self.asin(),
            FloatFunction::Acos => self.acos(),
            FloatFunction::Atan => self.atan(),
            FloatFunction::Sinh => self.sinh(),
            FloatFunction::Cosh => self.cosh(),
            FloatFunction::Tanh => self.tanh(),
            FloatFunction::Log10 => self.log10(),
            FloatFunction::Log2 => self.log2(),
            FloatFunction::ToDegrees => self.to_degrees(),
            FloatFunction::ToRadians => self.to_radians(),
            FloatFunction::Cbrt => self.cbrt(),
            FloatFunction::ExpM1 => self.exp_m1(),
            FloatFunction::Ln1p => self.ln_1p(),
            FloatFunction::FiniteOrZero => {
                if self.is_finite() {
                    self
                } else {
                    0.0
                }
            }
        }
    }

    fn combined(self, operation: FloatOperation, other: f32) -> f32 {
        match operation {
            FloatOperation::Min => NativeFloats::minimum_f32(self, other),
            FloatOperation::Max => NativeFloats::maximum_f32(self, other),
            FloatOperation::Atan2 => self.atan2(other),
            FloatOperation::Powf => self.powf(other),
            FloatOperation::RemEuclid => self.rem_euclid(other),
            FloatOperation::Hypot => self.hypot(other),
            FloatOperation::Copysign => self.copysign(other),
            FloatOperation::DivEuclid => NativeFloats::div_euclid_f32(self, other),
        }
    }

    fn held_within(self, lowest: f32, highest: f32) -> f32 {
        PlainClamp::clamped(self, lowest, highest)
    }

    fn fused(self, factor: f32, addend: f32) -> f32 {
        self.mul_add(factor, addend)
    }

    fn raised(self, exponent: i32) -> f32 {
        self.powi(exponent)
    }
}

impl PlainFloat for Float16 {
    fn evaluated(self, function: FloatFunction) -> Float16 {
        match function {
            FloatFunction::Exp => self.exp(),
            FloatFunction::Ln => self.ln(),
            FloatFunction::Sqrt => self.sqrt(),
            FloatFunction::Abs => self.abs(),
            FloatFunction::Floor => self.floor(),
            FloatFunction::Ceil => self.ceil(),
            FloatFunction::Round => self.round(),
            FloatFunction::Trunc => self.trunc(),
            FloatFunction::Fract => self.fract(),
            FloatFunction::Signum => self.signum(),
            FloatFunction::Sin => self.sin(),
            FloatFunction::Cos => self.cos(),
            FloatFunction::Tan => self.tan(),
            FloatFunction::Asin => self.asin(),
            FloatFunction::Acos => self.acos(),
            FloatFunction::Atan => self.atan(),
            FloatFunction::Sinh => self.sinh(),
            FloatFunction::Cosh => self.cosh(),
            FloatFunction::Tanh => self.tanh(),
            FloatFunction::Log10 => self.log10(),
            FloatFunction::Log2 => self.log2(),
            FloatFunction::ToDegrees => self.to_degrees(),
            FloatFunction::ToRadians => self.to_radians(),
            FloatFunction::Cbrt => self.cbrt(),
            FloatFunction::ExpM1 => self.exp_m1(),
            FloatFunction::Ln1p => self.ln_1p(),
            FloatFunction::FiniteOrZero => {
                if self.is_finite() {
                    self
                } else {
                    Float16::default()
                }
            }
        }
    }

    fn combined(self, operation: FloatOperation, other: Float16) -> Float16 {
        match operation {
            FloatOperation::Min => self.min(other),
            FloatOperation::Max => self.max(other),
            FloatOperation::Atan2 => self.atan2(other),
            FloatOperation::Powf => self.powf(other),
            FloatOperation::RemEuclid => self.rem_euclid(other),
            FloatOperation::Hypot => self.hypot(other),
            FloatOperation::Copysign => self.copysign(other),
            FloatOperation::DivEuclid => self.div_euclid(other),
        }
    }

    fn held_within(self, lowest: Float16, highest: Float16) -> Float16 {
        self.clamp(lowest, highest)
    }

    fn fused(self, factor: Float16, addend: Float16) -> Float16 {
        self.mul_add(factor, addend)
    }

    fn raised(self, exponent: i32) -> Float16 {
        self.powi(exponent)
    }
}

impl PlainFloat for Float128 {
    fn evaluated(self, function: FloatFunction) -> Float128 {
        match function {
            FloatFunction::Exp => self.exp(),
            FloatFunction::Ln => self.ln(),
            FloatFunction::Sqrt => self.sqrt(),
            FloatFunction::Abs => self.abs(),
            FloatFunction::Floor => self.floor(),
            FloatFunction::Ceil => self.ceil(),
            FloatFunction::Round => self.round(),
            FloatFunction::Trunc => self.trunc(),
            FloatFunction::Fract => self.fract(),
            FloatFunction::Signum => self.signum(),
            FloatFunction::Sin => self.sin(),
            FloatFunction::Cos => self.cos(),
            FloatFunction::Tan => self.tan(),
            FloatFunction::Asin => self.asin(),
            FloatFunction::Acos => self.acos(),
            FloatFunction::Atan => self.atan(),
            FloatFunction::Sinh => self.sinh(),
            FloatFunction::Cosh => self.cosh(),
            FloatFunction::Tanh => self.tanh(),
            FloatFunction::Log10 => self.log10(),
            FloatFunction::Log2 => self.log2(),
            FloatFunction::ToDegrees => self.to_degrees(),
            FloatFunction::ToRadians => self.to_radians(),
            FloatFunction::Cbrt => self.cbrt(),
            FloatFunction::ExpM1 => self.exp_m1(),
            FloatFunction::Ln1p => self.ln_1p(),
            FloatFunction::FiniteOrZero => {
                if self.is_finite() {
                    self
                } else {
                    Float128::default()
                }
            }
        }
    }

    fn combined(self, operation: FloatOperation, other: Float128) -> Float128 {
        match operation {
            FloatOperation::Min => self.min(other),
            FloatOperation::Max => self.max(other),
            FloatOperation::Atan2 => self.atan2(other),
            FloatOperation::Powf => self.powf(other),
            FloatOperation::RemEuclid => self.rem_euclid(other),
            FloatOperation::Hypot => self.hypot(other),
            FloatOperation::Copysign => self.copysign(other),
            FloatOperation::DivEuclid => self.div_euclid(other),
        }
    }

    fn held_within(self, lowest: Float128, highest: Float128) -> Float128 {
        self.clamp(lowest, highest)
    }

    fn fused(self, factor: Float128, addend: Float128) -> Float128 {
        self.mul_add(factor, addend)
    }

    fn raised(self, exponent: i32) -> Float128 {
        self.powi(exponent)
    }
}

/// A value of the width `T` in the code of a real: `T` itself, or a value with its tangent.
pub trait WidthReal<T: PlainFloat>:
    'static + Copy + Default + Debug + PartialEq + PartialOrd + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Div<Output = Self> + Rem<Output = Self> + Neg<Output = Self>
{
    /// The value, its tangent dropped.
    fn plain(self) -> T;
    /// `function(self)`, with its tangent.
    fn of_one(self, function: FloatFunction) -> Self;
    /// `operation(self, other)`, with its tangent.
    fn of_two(self, operation: FloatOperation, other: Self) -> Self;
    /// `self` held in `lowest..=highest`, with the tangent of the bound where it is held at one.
    fn within(self, lowest: Self, highest: Self) -> Self;
    /// `self · factor + addend`, with its tangent.
    fn multiplied_and_added(self, factor: Self, addend: Self) -> Self;
    /// `self` to the integer power `exponent`, with its tangent.
    fn to_the(self, exponent: i32) -> Self;
}

impl<T: PlainFloat> WidthReal<T> for T {
    fn plain(self) -> T {
        self
    }

    fn of_one(self, function: FloatFunction) -> T {
        self.evaluated(function)
    }

    fn of_two(self, operation: FloatOperation, other: T) -> T {
        self.combined(operation, other)
    }

    fn within(self, lowest: T, highest: T) -> T {
        self.held_within(lowest, highest)
    }

    fn multiplied_and_added(self, factor: T, addend: T) -> T {
        self.fused(factor, addend)
    }

    fn to_the(self, exponent: i32) -> T {
        self.raised(exponent)
    }
}

/// A value of the width `T` and its tangent in that width: `derivatives[i]` is the derivative against differentiable read `i`. Two of
/// them compare by value alone, as two `RealDual` do.
#[derive(Clone, Copy, Debug)]
pub struct WidthDual<T, const N: usize> {
    /// The computed value.
    pub value: T,
    /// Its derivatives against the function's differentiable reads, in slot order.
    pub derivatives: [T; N],
}

impl<T: PlainFloat, const N: usize> WidthDual<T, N> {
    /// The value `value` with no dependence on any read.
    pub fn constant(value: T) -> WidthDual<T, N> {
        WidthDual { value, derivatives: [T::default(); N] }
    }

    /// The value `value` with the tangent `slope · d(self)`, an entry whose tangent is zero contributing nothing.
    fn chain(self, value: T, slope: T) -> WidthDual<T, N> {
        let zero = T::default();
        WidthDual { value, derivatives: self.derivatives.map(|x| if x == zero { zero } else { slope * x }) }
    }

    /// `a · d(self) + b · d(other)`, entry by entry, an entry whose tangent is zero contributing nothing.
    fn sum(self, a: T, other: WidthDual<T, N>, b: T) -> [T; N] {
        let zero = T::default();
        core::array::from_fn(|i| {
            let left = if self.derivatives[i] == zero { zero } else { a * self.derivatives[i] };
            let right = if other.derivatives[i] == zero { zero } else { b * other.derivatives[i] };
            left + right
        })
    }

    /// The derivative of `function` at the value, `result` the value it gives.
    fn slope(self, function: FloatFunction, result: T) -> T {
        let (x, zero, one) = (self.value, T::default(), T::rounded(1.0));
        let logarithm = |base: f64| one / (x * T::rounded(base).evaluated(FloatFunction::Ln));
        match function {
            FloatFunction::Exp => result,
            FloatFunction::Ln => one / x,
            FloatFunction::Sqrt => T::rounded(0.5) / result,
            FloatFunction::Abs if x > zero => one,
            FloatFunction::Abs if x < zero => -one,
            FloatFunction::Abs | FloatFunction::Floor | FloatFunction::Ceil | FloatFunction::Round | FloatFunction::Trunc | FloatFunction::Signum => zero,
            FloatFunction::Fract | FloatFunction::FiniteOrZero => one,
            FloatFunction::Sin => x.evaluated(FloatFunction::Cos),
            FloatFunction::Cos => -x.evaluated(FloatFunction::Sin),
            FloatFunction::Tan => one + result * result,
            FloatFunction::Asin => one / (one - x * x).evaluated(FloatFunction::Sqrt),
            FloatFunction::Acos => -one / (one - x * x).evaluated(FloatFunction::Sqrt),
            FloatFunction::Atan => one / (one + x * x),
            FloatFunction::Sinh => x.evaluated(FloatFunction::Cosh),
            FloatFunction::Cosh => x.evaluated(FloatFunction::Sinh),
            FloatFunction::Tanh => one - result * result,
            FloatFunction::Log10 => logarithm(10.0),
            FloatFunction::Log2 => logarithm(2.0),
            FloatFunction::ToDegrees | FloatFunction::ToRadians => one.evaluated(function),
            FloatFunction::Cbrt => one / (T::rounded(3.0) * result * result),
            FloatFunction::ExpM1 => x.evaluated(FloatFunction::Exp),
            FloatFunction::Ln1p => one / (one + x),
        }
    }

    /// Whether `min` (or `max`, as `wanted` says) of the two is `self`: the other operand of a NaN, `-0.0` below `+0.0` (H.2 rule 3),
    /// and `self` on any other tie.
    fn is_chosen(self, wanted: FloatOperation, other: WidthDual<T, N>) -> bool {
        let (x, y) = (self.value, other.value);
        let (before, tie) = if wanted == FloatOperation::Min { (x < y, x.has_sign() || !y.has_sign()) } else { (x > y, !x.has_sign() || y.has_sign()) };
        y.partial_cmp(&y).is_none() || before || (x == y && tie)
    }

    /// `self` to the power `exponent`: `e·x^(e−1)·dx + x^e·ln(x)·de`, the first part zero for `e = 0`.
    fn power(self, exponent: WidthDual<T, N>) -> WidthDual<T, N> {
        let (x, e, zero) = (self.value, exponent.value, T::default());
        let value = x.combined(FloatOperation::Powf, e);
        let slope = if e == zero { zero } else { e * x.combined(FloatOperation::Powf, e - T::rounded(1.0)) };
        // `x^e ln x` goes to 0 with `x^e`, where `0 * ln 0` is NaN
        let by_exponent = if value == zero { zero } else { value * x.evaluated(FloatFunction::Ln) };
        WidthDual { value, derivatives: self.sum(slope, exponent, by_exponent) }
    }
}

impl<T: PlainFloat, const N: usize> WidthReal<T> for WidthDual<T, N> {
    fn plain(self) -> T {
        self.value
    }

    fn of_one(self, function: FloatFunction) -> WidthDual<T, N> {
        if function == FloatFunction::FiniteOrZero {
            let finite = self.value.is_finite_value() && self.derivatives.iter().all(|partial| partial.is_finite_value());
            return if finite { self } else { WidthDual::constant(T::default()) };
        }
        let result = self.value.evaluated(function);
        self.chain(result, self.slope(function, result))
    }

    fn of_two(self, operation: FloatOperation, other: WidthDual<T, N>) -> WidthDual<T, N> {
        let (x, y, one) = (self.value, other.value, T::rounded(1.0));
        let value = x.combined(operation, y);
        match operation {
            FloatOperation::Min | FloatOperation::Max => {
                if self.is_chosen(operation, other) {
                    self
                } else {
                    other
                }
            }
            FloatOperation::Atan2 => {
                let norm = y * y + x * x;
                WidthDual { value, derivatives: self.sum(y / norm, other, -x / norm) }
            }
            FloatOperation::Powf => self.power(other),
            FloatOperation::RemEuclid => WidthDual { value, derivatives: self.sum(one, other, -((x - value) / y)) },
            FloatOperation::Hypot => WidthDual { value, derivatives: self.sum(x / value, other, y / value) },
            FloatOperation::Copysign => self.chain(value, one.combined(operation, x) * one.combined(operation, value)),
            // the quotient is piecewise constant
            FloatOperation::DivEuclid => WidthDual::constant(value),
        }
    }

    fn within(self, lowest: WidthDual<T, N>, highest: WidthDual<T, N>) -> WidthDual<T, N> {
        // the bounds are checked where the value is held
        let _ = self.value.held_within(lowest.value, highest.value);
        if self.value < lowest.value {
            lowest
        } else if self.value > highest.value {
            highest
        } else {
            self
        }
    }

    fn multiplied_and_added(self, factor: WidthDual<T, N>, addend: WidthDual<T, N>) -> WidthDual<T, N> {
        let product = self.sum(factor.value, factor, self.value);
        WidthDual { value: self.value.fused(factor.value, addend.value), derivatives: core::array::from_fn(|i| product[i] + addend.derivatives[i]) }
    }

    fn to_the(self, exponent: i32) -> WidthDual<T, N> {
        let slope = if exponent == 0 { T::default() } else { T::rounded(f64::from(exponent)) * self.value.raised(exponent - 1) };
        self.chain(self.value.raised(exponent), slope)
    }
}

impl<T: PlainFloat, const N: usize> Default for WidthDual<T, N> {
    /// Zero, with a zero tangent.
    fn default() -> WidthDual<T, N> {
        WidthDual::constant(T::default())
    }
}

impl<T: PlainFloat, const N: usize> PartialEq for WidthDual<T, N> {
    /// Equal when the values are, tangents aside.
    fn eq(&self, other: &WidthDual<T, N>) -> bool {
        self.value == other.value
    }
}

impl<T: PlainFloat, const N: usize> PartialOrd for WidthDual<T, N> {
    /// Ordered by value, tangents aside.
    fn partial_cmp(&self, other: &WidthDual<T, N>) -> Option<core::cmp::Ordering> {
        self.value.partial_cmp(&other.value)
    }
}

impl<T: PlainFloat, const N: usize> Add for WidthDual<T, N> {
    type Output = WidthDual<T, N>;
    fn add(self, rhs: WidthDual<T, N>) -> WidthDual<T, N> {
        WidthDual { value: self.value + rhs.value, derivatives: core::array::from_fn(|i| self.derivatives[i] + rhs.derivatives[i]) }
    }
}

impl<T: PlainFloat, const N: usize> Sub for WidthDual<T, N> {
    type Output = WidthDual<T, N>;
    fn sub(self, rhs: WidthDual<T, N>) -> WidthDual<T, N> {
        WidthDual { value: self.value - rhs.value, derivatives: core::array::from_fn(|i| self.derivatives[i] - rhs.derivatives[i]) }
    }
}

impl<T: PlainFloat, const N: usize> Mul for WidthDual<T, N> {
    type Output = WidthDual<T, N>;
    fn mul(self, rhs: WidthDual<T, N>) -> WidthDual<T, N> {
        WidthDual { value: self.value * rhs.value, derivatives: self.sum(rhs.value, rhs, self.value) }
    }
}

impl<T: PlainFloat, const N: usize> Div for WidthDual<T, N> {
    type Output = WidthDual<T, N>;
    fn div(self, rhs: WidthDual<T, N>) -> WidthDual<T, N> {
        let value = self.value / rhs.value;
        WidthDual { value, derivatives: self.sum(T::rounded(1.0) / rhs.value, rhs, -value / rhs.value) }
    }
}

impl<T: PlainFloat, const N: usize> Rem for WidthDual<T, N> {
    type Output = WidthDual<T, N>;
    /// The remainder of the division truncated toward zero: `a - b * trunc(a / b)`, so the tangent is `da - db * trunc(a / b)`.
    fn rem(self, rhs: WidthDual<T, N>) -> WidthDual<T, N> {
        let quotient = (self.value / rhs.value).evaluated(FloatFunction::Trunc);
        WidthDual { value: self.value % rhs.value, derivatives: self.sum(T::rounded(1.0), rhs, -quotient) }
    }
}

impl<T: PlainFloat, const N: usize> Neg for WidthDual<T, N> {
    type Output = WidthDual<T, N>;
    fn neg(self) -> WidthDual<T, N> {
        WidthDual { value: -self.value, derivatives: self.derivatives.map(|x| -x) }
    }
}

#[cfg(test)]
mod tests {
    use super::super::real::{RealDual, RuntimeReal};
    use super::{Float16, Float128, FloatFunction, FloatOperation, PlainFloat, WidthDual, WidthReal};

    /// The rules of one width against differences of its own functions.
    struct WidthCheck;

    impl WidthCheck {
        /// The functions with a slope at 0.3 that is not a step.
        const SMOOTH: [FloatFunction; 21] = [
            FloatFunction::Exp,
            FloatFunction::Ln,
            FloatFunction::Sqrt,
            FloatFunction::Abs,
            FloatFunction::Fract,
            FloatFunction::Sin,
            FloatFunction::Cos,
            FloatFunction::Tan,
            FloatFunction::Asin,
            FloatFunction::Acos,
            FloatFunction::Atan,
            FloatFunction::Sinh,
            FloatFunction::Cosh,
            FloatFunction::Tanh,
            FloatFunction::Log10,
            FloatFunction::Log2,
            FloatFunction::ToDegrees,
            FloatFunction::ToRadians,
            FloatFunction::Cbrt,
            FloatFunction::ExpM1,
            FloatFunction::Ln1p,
        ];

        /// `value` as an `f64`.
        fn real<T: PlainFloat>(value: T) -> f64 {
            super::Convert::float_to_float::<T, f64>(value)
        }

        /// The derivative of `function` at `x` by a central difference in `f128`.
        fn difference(function: impl Fn(Float128) -> Float128, x: f64) -> f64 {
            let (at, step) = (Float128::rounded(x), Float128::rounded(1e-9));
            Self::real((function(at + step) - function(at - step)) / (step + step))
        }

        /// Checks every rule of the width `T` to the relative `tolerance`, its resolution.
        fn width<T: PlainFloat>(tolerance: f64) {
            let seeded = |value: f64, slot: usize| WidthDual::<T, 2> { value: T::rounded(value), derivatives: core::array::from_fn(|i| T::rounded(if i == slot { 1.0 } else { 0.0 })) };
            let close = |found: T, expected: f64, what: &str| assert!((Self::real(found) - expected).abs() <= tolerance * expected.abs().max(1.0), "{what}: {found:?} is not {expected}");
            let x = seeded(0.3, 0);
            let at = Self::real(x.value);
            for function in Self::SMOOTH {
                close(x.of_one(function).derivatives[0], Self::difference(|v| v.evaluated(function), at), &format!("{function:?}"));
            }
            let y = seeded(0.7, 1);
            let other = Self::real(y.value);
            for operation in [FloatOperation::Min, FloatOperation::Max, FloatOperation::Atan2, FloatOperation::Powf, FloatOperation::RemEuclid, FloatOperation::Hypot, FloatOperation::Copysign] {
                let found = x.of_two(operation, y);
                close(found.derivatives[0], Self::difference(|v| v.combined(operation, Float128::rounded(other)), at), &format!("{operation:?} by x"));
                close(found.derivatives[1], Self::difference(|v| Float128::rounded(at).combined(operation, v), other), &format!("{operation:?} by y"));
            }
            close((x * y).derivatives[0], other, "product");
            close((x / y).derivatives[1], -at / (other * other), "quotient");
            close((-x).derivatives[0], -1.0, "negation");
            close(x.to_the(3).derivatives[0], 3.0 * at * at, "integer power");
            close(x.multiplied_and_added(y, y).derivatives[1], at + 1.0, "fused product");
            close((seeded(2.5, 0) % y).derivatives[1], -3.0, "remainder");
        }
    }

    #[test]
    fn a_power_of_base_zero_of_a_width_has_no_tangent_against_a_moving_exponent() {
        let base = WidthDual::<Float128, 2> { value: Float128::rounded(0.0), derivatives: [Float128::rounded(1.0), Float128::rounded(0.0)] };
        let exponent = WidthDual::<Float128, 2> { value: Float128::rounded(2.2), derivatives: [Float128::rounded(0.0), Float128::rounded(1.0)] };
        let power = base.power(exponent);
        assert_eq!(power.derivatives, [Float128::rounded(0.0); 2]);
    }

    #[test]
    fn every_width_has_the_derivatives_of_its_functions() {
        WidthCheck::width::<Float16>(4e-3);
        WidthCheck::width::<f32>(2e-6);
        WidthCheck::width::<Float128>(1e-12);
    }

    #[test]
    fn a_conversion_carries_the_tangent_rounded_to_the_width() {
        let x = RealDual::<1> { value: 0.1, derivatives: [0.1] };
        let single = x.narrowed::<f32>();
        assert_eq!((single.value, single.derivatives), (0.1_f32, [0.1_f32]));
        let back = RealDual::<1>::widened::<f32>(single);
        assert_eq!((back.value, back.derivatives), (f64::from(0.1_f32), [f64::from(0.1_f32)]));
        let half = RealDual::<1>::between::<f32, Float16>(single);
        assert_eq!((half.value, half.derivatives[0]), (Float16::from_f32(0.1), Float16::from_f32(0.1)));
        // a value that is constant has none, and the code over `f64` holds the width itself
        assert_eq!(RealDual::<1>::held::<f32>(2.0).derivatives, [0.0]);
        let plain: f32 = <f64 as RuntimeReal>::held::<f32>(2.0);
        assert_eq!(plain, <f64 as RuntimeReal>::narrowed::<f32>(2.0));
    }

    #[test]
    fn a_step_and_a_held_value_have_the_tangent_of_what_they_are() {
        let dual = |value: f32, tangent: f32| WidthDual::<f32, 1> { value, derivatives: [tangent] };
        for function in [FloatFunction::Floor, FloatFunction::Ceil, FloatFunction::Round, FloatFunction::Trunc, FloatFunction::Signum] {
            assert_eq!(dual(1.5, 1.0).of_one(function).derivatives, [0.0], "{function:?}");
        }
        assert_eq!(dual(1.5, 1.0).within(dual(2.0, 5.0), dual(3.0, 7.0)).derivatives, [5.0]);
        assert_eq!(dual(3.5, 1.0).within(dual(2.0, 5.0), dual(3.0, 7.0)).derivatives, [7.0]);
        assert_eq!(dual(2.5, 1.0).within(dual(2.0, 5.0), dual(3.0, 7.0)).derivatives, [1.0]);
        assert_eq!(dual(f32::INFINITY, 1.0).of_one(FloatFunction::FiniteOrZero).derivatives, [0.0]);
        assert_eq!(dual(0.0, 0.0).of_one(FloatFunction::Sqrt).derivatives, [0.0], "the infinite slope of a constant is not reached");
    }
}
