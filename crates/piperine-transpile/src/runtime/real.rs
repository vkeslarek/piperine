//! `RuntimeReal` and `RealDual<N>`: the numbers every analog function of generated code is generic over.
//! `f64` is a `RuntimeReal`; `RealDual<N>` carries a value and its derivatives against the `N`
//! differentiable reads of one function, a fixed array, with the formulas of dual numbers
//! component by component.

use core::ops::{Add, Div, Mul, Neg, Rem, Sub};

use super::control::Panic;
use super::float_width::{PlainFloat, WidthDual, WidthReal};
use super::widths::Convert;
use super::numbers::arithmetic::NativeFloats;

/// `clamp` of a plain `f32` or `f64` (H.2): NaN stays NaN; crossed bounds, or a NaN bound, are the model's panic.
/// Plain code calls this by its path, since Rust's own `clamp` of a float panics with no diagnostic code.
pub trait PlainClamp: Sized {
    /// `self` held in `lo..=hi`.
    fn clamped(self, lo: Self, hi: Self) -> Self;
}

impl PlainClamp for f32 {
    fn clamped(self, lo: f32, hi: f32) -> f32 {
        if !(lo <= hi) {
            Panic::raise(format!("`clamp` with a lower bound {lo:?} above the upper bound {hi:?}, or a NaN bound"));
        }
        f32::clamp(self, lo, hi)
    }
}

impl PlainClamp for f64 {
    fn clamped(self, lo: f64, hi: f64) -> f64 {
        if !(lo <= hi) {
            Panic::raise(format!("`clamp` with a lower bound {lo:?} above the upper bound {hi:?}, or a NaN bound"));
        }
        f64::clamp(self, lo, hi)
    }
}

/// A number analog code computes with: a plain `f64`, or a value with its tangent. It owns no
/// borrow (`'static`), so a function value over it is an `Rc<dyn Fn(R) -> R>` a function can return.
pub trait RuntimeReal:
    'static + Copy + Default + PartialEq + PartialOrd + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Div<Output = Self> + Rem<Output = Self> + Neg<Output = Self>
{
    /// A float of the width `T` in code over this real: `T` itself where it is `f64`, a value with its tangent in that width where it
    /// is a dual number.
    type In<T: PlainFloat>: WidthReal<T>;
    /// A value of the width `T` with no dependence on any read.
    fn held<T: PlainFloat>(value: T) -> Self::In<T>;
    /// `self as T`, the value and its tangent each rounded to `T` (§14.2.3).
    fn narrowed<T: PlainFloat>(self) -> Self::In<T>;
    /// `value as f64`, with its tangent.
    fn widened<T: PlainFloat>(value: Self::In<T>) -> Self;
    /// `value as B` of a value of the width `A`, with its tangent.
    fn between<A: PlainFloat, B: PlainFloat>(value: Self::In<A>) -> Self::In<B>;
    /// A value with no dependence on any read.
    fn constant(v: f64) -> Self;
    /// The value, its tangent dropped.
    fn value(self) -> f64;
    /// `f(self)` for a function the caller evaluated: the value `value` and the tangent `slope · d(self)`.
    fn compose(self, value: f64, slope: f64) -> Self;
    /// The exponential, with its tangent.
    fn exp(self) -> Self;
    /// The natural logarithm, with its tangent.
    fn ln(self) -> Self;
    /// The square root, with its tangent.
    fn sqrt(self) -> Self;
    /// The derivative is `sign(v)`; at exactly zero it is zero.
    fn abs(self) -> Self;
    /// The smaller of the two, the other one when one is NaN; the tangent is that of the one chosen, `self` on a tie.
    fn min(self, other: Self) -> Self;
    /// The larger of the two, the other one when one is NaN; the tangent is that of the one chosen, `self` on a tie.
    fn max(self, other: Self) -> Self;
    /// `self` held in `lo..=hi`, as `self.max(lo).min(hi)`, NaN staying NaN; `lo > hi` or a NaN bound is the
    /// model's panic (`E0105`), raised with the runtime's message. The tangent is that of the bound
    /// when the value is held at it, and of `self` inside.
    fn clamp(self, lo: Self, hi: Self) -> Self;
    /// The largest integer not above the value; its tangent is zero.
    fn floor(self) -> Self;
    /// The sine of the angle in radians, with its tangent.
    fn sin(self) -> Self;
    /// The cosine of the angle in radians, with its tangent.
    fn cos(self) -> Self;
    /// The tangent of the angle in radians, with its derivative.
    fn tan(self) -> Self;
    /// The inverse sine in radians, with its tangent.
    fn asin(self) -> Self;
    /// The inverse cosine in radians, with its tangent.
    fn acos(self) -> Self;
    /// The inverse tangent in radians, with its derivative.
    fn atan(self) -> Self;
    /// `atan2(self, x)`: the angle of the point `(x, self)`; the tangent is `(x·dy − y·dx) / (x² + y²)`.
    fn atan2(self, x: Self) -> Self;
    /// The hyperbolic sine, with its tangent.
    fn sinh(self) -> Self;
    /// The hyperbolic cosine, with its tangent.
    fn cosh(self) -> Self;
    /// The hyperbolic tangent, with its derivative.
    fn tanh(self) -> Self;
    /// `self` to the power `e`; the tangent is `e·x^(e−1)·dx + x^e·ln(x)·de`, a part whose
    /// tangent is zero contributing nothing (a constant exponent never meets `ln` of a negative), and
    /// the first part zero for `e = 0`, where `x^(e−1)` may be infinite.
    fn powf(self, e: Self) -> Self;
    /// `self` to the integer power `n`; the tangent is `n·x^(n−1)·dx`, zero for `n = 0`.
    fn powi(self, n: i32) -> Self;
    /// The base-10 logarithm, with its tangent.
    fn log10(self) -> Self;
    /// The base-2 logarithm, with its tangent.
    fn log2(self) -> Self;
    /// The smallest integer not below the value; its tangent is zero.
    fn ceil(self) -> Self;
    /// The nearest integer, halves away from zero; its tangent is zero.
    fn round(self) -> Self;
    /// The integer part; its tangent is zero.
    fn trunc(self) -> Self;
    /// `self - self.trunc()`; its tangent is the value's own.
    fn fract(self) -> Self;
    /// `1.0` for a positive value or `+0.0`, `-1.0` for a negative or `-0.0`, NaN for NaN, as
    /// Rust's; its tangent is zero.
    fn signum(self) -> Self;
    /// The Euclidean remainder of `self / d`, never negative; the tangent is
    /// `dx − q·dd` with `q = (self − r) / d` the integer quotient, `dx` alone for a constant `d`.
    fn rem_euclid(self, d: Self) -> Self;
    /// `sqrt(self² + o²)`; the tangent is `(x·dx + y·dy) / h`.
    fn hypot(self, o: Self) -> Self;
    /// The magnitude of `self` with the sign of `s`; the tangent is `copysign(1, x) · copysign(1, r) · dx`, `s` adding none.
    fn copysign(self, s: Self) -> Self;
    /// `self · a + b` rounded once; the tangent is `a·dx + x·da + db`.
    fn mul_add(self, a: Self, b: Self) -> Self;
    /// The value times `180 / pi`; the tangent is `dx` times that constant.
    fn to_degrees(self) -> Self;
    /// The value times `pi / 180`; the tangent is `dx` times that constant.
    fn to_radians(self) -> Self;
    /// The integer `q` of `self = d · q + r`, `0 <= r < |d|`, rounded once, NaN for a zero `d`; piecewise constant, so its
    /// tangent is zero.
    fn div_euclid(self, d: Self) -> Self;
    /// The real cube root; the tangent is `dx / (3 · cbrt(x)²)`.
    fn cbrt(self) -> Self;
    /// `exp(x) - 1`, accurate near zero; the tangent is `exp(x) · dx`.
    fn exp_m1(self) -> Self;
    /// `ln(1 + x)`, accurate near zero; the tangent is `dx / (1 + x)`.
    fn ln_1p(self) -> Self;
    /// The value where it and every partial of its tangent are finite, else `0.0` with no tangent.
    fn finite_or_zero(self) -> Self;
    /// Whether the value is NaN, irrespective of its tangent.
    fn is_nan(self) -> bool;
    /// Whether the value is finite, irrespective of its tangent.
    fn is_finite(self) -> bool;
    /// Whether the value is infinite, irrespective of its tangent.
    fn is_infinite(self) -> bool;
}

impl RuntimeReal for f64 {
    type In<T: PlainFloat> = T;

    fn held<T: PlainFloat>(value: T) -> T {
        value
    }

    fn narrowed<T: PlainFloat>(self) -> T {
        Convert::float_to_float::<f64, T>(self)
    }

    fn widened<T: PlainFloat>(value: T) -> f64 {
        Convert::float_to_float::<T, f64>(value)
    }

    fn between<A: PlainFloat, B: PlainFloat>(value: A) -> B {
        Convert::float_to_float::<A, B>(value)
    }

    fn constant(v: f64) -> f64 {
        v
    }

    fn value(self) -> f64 {
        self
    }

    fn compose(self, value: f64, _slope: f64) -> f64 {
        value
    }

    fn exp(self) -> f64 {
        f64::exp(self)
    }

    fn ln(self) -> f64 {
        f64::ln(self)
    }

    fn sqrt(self) -> f64 {
        f64::sqrt(self)
    }

    fn abs(self) -> f64 {
        f64::abs(self)
    }

    fn min(self, other: f64) -> f64 {
        NativeFloats::minimum_f64(self, other)
    }

    fn max(self, other: f64) -> f64 {
        NativeFloats::maximum_f64(self, other)
    }

    fn clamp(self, lo: f64, hi: f64) -> f64 {
        PlainClamp::clamped(self, lo, hi)
    }

    fn floor(self) -> f64 {
        f64::floor(self)
    }

    fn sin(self) -> f64 {
        f64::sin(self)
    }

    fn cos(self) -> f64 {
        f64::cos(self)
    }

    fn tan(self) -> f64 {
        f64::tan(self)
    }

    fn asin(self) -> f64 {
        f64::asin(self)
    }

    fn acos(self) -> f64 {
        f64::acos(self)
    }

    fn atan(self) -> f64 {
        f64::atan(self)
    }

    fn atan2(self, x: f64) -> f64 {
        f64::atan2(self, x)
    }

    fn sinh(self) -> f64 {
        f64::sinh(self)
    }

    fn cosh(self) -> f64 {
        f64::cosh(self)
    }

    fn tanh(self) -> f64 {
        f64::tanh(self)
    }

    fn powf(self, e: f64) -> f64 {
        f64::powf(self, e)
    }

    fn powi(self, n: i32) -> f64 {
        f64::powi(self, n)
    }

    fn log10(self) -> f64 {
        f64::log10(self)
    }

    fn log2(self) -> f64 {
        f64::log2(self)
    }

    fn ceil(self) -> f64 {
        f64::ceil(self)
    }

    fn round(self) -> f64 {
        f64::round(self)
    }

    fn trunc(self) -> f64 {
        f64::trunc(self)
    }

    fn fract(self) -> f64 {
        f64::fract(self)
    }

    fn signum(self) -> f64 {
        f64::signum(self)
    }

    fn rem_euclid(self, d: f64) -> f64 {
        f64::rem_euclid(self, d)
    }

    fn hypot(self, o: f64) -> f64 {
        f64::hypot(self, o)
    }

    fn copysign(self, s: f64) -> f64 {
        f64::copysign(self, s)
    }

    fn mul_add(self, a: f64, b: f64) -> f64 {
        f64::mul_add(self, a, b)
    }

    fn to_degrees(self) -> f64 {
        f64::to_degrees(self)
    }

    fn to_radians(self) -> f64 {
        f64::to_radians(self)
    }

    fn div_euclid(self, d: f64) -> f64 {
        NativeFloats::div_euclid_f64(self, d)
    }

    fn cbrt(self) -> f64 {
        f64::cbrt(self)
    }

    fn exp_m1(self) -> f64 {
        f64::exp_m1(self)
    }

    fn ln_1p(self) -> f64 {
        f64::ln_1p(self)
    }

    fn finite_or_zero(self) -> f64 {
        if f64::is_finite(self) { self } else { 0.0 }
    }

    fn is_nan(self) -> bool {
        f64::is_nan(self)
    }

    fn is_finite(self) -> bool {
        f64::is_finite(self)
    }

    fn is_infinite(self) -> bool {
        f64::is_infinite(self)
    }
}

/// A value and its tangent: `d[i]` is the derivative against differentiable read `i`. Two of them
/// compare by value alone, as a real does (§1.5.23): the tangent is not part of the number.
#[derive(Clone, Copy, Debug)]
pub struct RealDual<const N: usize> {
    /// The computed real value.
    pub value: f64,
    /// Its derivatives against the function's differentiable reads, in slot order.
    pub derivatives: [f64; N],
}

impl<const N: usize> PartialEq for RealDual<N> {
    /// Equal when the values are, tangents aside.
    fn eq(&self, other: &RealDual<N>) -> bool {
        self.value == other.value
    }
}

impl<const N: usize> PartialOrd for RealDual<N> {
    /// Ordered by value, tangents aside.
    fn partial_cmp(&self, other: &RealDual<N>) -> Option<core::cmp::Ordering> {
        self.value.partial_cmp(&other.value)
    }
}

impl<const N: usize> Default for RealDual<N> {
    /// Zero, with a zero tangent.
    fn default() -> RealDual<N> {
        RealDual { value: 0.0, derivatives: [0.0; N] }
    }
}

impl<const N: usize> RealDual<N> {
    /// The read in `slot`: derivative 1 against itself, 0 against the rest.
    pub fn seeded(value: f64, slot: usize) -> RealDual<N> {
        let mut derivatives = [0.0; N];
        derivatives[slot] = 1.0;
        RealDual { value, derivatives }
    }

    /// The read in `slot` of a function whose reads are differentiated `N` at a time: seeded in its place when `slot` is of the
    /// group `group`, a constant in every other group.
    pub fn seeded_in_group(value: f64, slot: usize, group: usize) -> RealDual<N> {
        if slot / N == group { Self::seeded(value, slot % N) } else { RealDual { value, derivatives: [0.0; N] } }
    }

    /// `f(v)` with derivative `scale · d`, an entry whose tangent is zero contributing nothing: `sqrt(0)` of a constant has
    /// the infinite slope `scale` and still the derivative zero.
    fn chain(self, v: f64, scale: f64) -> RealDual<N> {
        let mut d = self.derivatives;
        for x in &mut d {
            *x = if *x == 0.0 { 0.0 } else { scale * *x };
        }
        RealDual { value: v, derivatives: d }
    }

    /// `a·self.d + b·other.d`, entry by entry, an entry whose tangent is zero contributing
    /// nothing: `inf·0` and `NaN·0` of a constant operand do not reach the result.
    fn combine_known(self, a: f64, other: RealDual<N>, b: f64) -> [f64; N] {
        let mut d = [0.0; N];
        for (i, x) in d.iter_mut().enumerate() {
            let left = if self.derivatives[i] == 0.0 { 0.0 } else { a * self.derivatives[i] };
            let right = if other.derivatives[i] == 0.0 { 0.0 } else { b * other.derivatives[i] };
            *x = left + right;
        }
        d
    }

    /// `a·self.d + b·other.d`, entry by entry.
    fn combine(self, a: f64, other: RealDual<N>, b: f64) -> [f64; N] {
        let mut d = [0.0; N];
        for (i, x) in d.iter_mut().enumerate() {
            *x = a * self.derivatives[i] + b * other.derivatives[i];
        }
        d
    }
}

impl<const N: usize> RuntimeReal for RealDual<N> {
    type In<T: PlainFloat> = WidthDual<T, N>;

    fn held<T: PlainFloat>(value: T) -> WidthDual<T, N> {
        WidthDual::constant(value)
    }

    fn narrowed<T: PlainFloat>(self) -> WidthDual<T, N> {
        WidthDual { value: Convert::float_to_float::<f64, T>(self.value), derivatives: self.derivatives.map(Convert::float_to_float::<f64, T>) }
    }

    fn widened<T: PlainFloat>(value: WidthDual<T, N>) -> RealDual<N> {
        RealDual { value: Convert::float_to_float::<T, f64>(value.value), derivatives: value.derivatives.map(Convert::float_to_float::<T, f64>) }
    }

    fn between<A: PlainFloat, B: PlainFloat>(value: WidthDual<A, N>) -> WidthDual<B, N> {
        WidthDual { value: Convert::float_to_float::<A, B>(value.value), derivatives: value.derivatives.map(Convert::float_to_float::<A, B>) }
    }

    fn constant(v: f64) -> RealDual<N> {
        RealDual { value: v, derivatives: [0.0; N] }
    }

    fn value(self) -> f64 {
        self.value
    }

    fn compose(self, value: f64, slope: f64) -> RealDual<N> {
        self.chain(value, slope)
    }

    fn exp(self) -> RealDual<N> {
        let e = self.value.exp();
        self.chain(e, e)
    }

    fn ln(self) -> RealDual<N> {
        self.chain(self.value.ln(), 1.0 / self.value)
    }

    fn sqrt(self) -> RealDual<N> {
        let s = self.value.sqrt();
        self.chain(s, 0.5 / s)
    }

    fn abs(self) -> RealDual<N> {
        let sign = if self.value > 0.0 {
            1.0
        } else if self.value < 0.0 {
            -1.0
        } else {
            0.0
        };
        self.chain(self.value.abs(), sign)
    }

    fn min(self, other: RealDual<N>) -> RealDual<N> {
        // the other operand of a NaN, and `-0.0` below `+0.0` (H.2 rule 3); the tangent is `self`'s on any other tie
        if other.value.is_nan() || self.value < other.value || (self.value == other.value && (self.value.is_sign_negative() || !other.value.is_sign_negative())) { self } else { other }
    }

    fn max(self, other: RealDual<N>) -> RealDual<N> {
        if other.value.is_nan() || self.value > other.value || (self.value == other.value && (!self.value.is_sign_negative() || other.value.is_sign_negative())) { self } else { other }
    }

    fn clamp(self, lo: RealDual<N>, hi: RealDual<N>) -> RealDual<N> {
        if !(lo.value <= hi.value) {
            Panic::raise(format!("`clamp` with a lower bound {:?} above the upper bound {:?}, or a NaN bound", lo.value, hi.value));
        }
        // H.1 rule 3 and H.2 rule 4, with the tangent of the side taken: `dlo` below, `dhi` above, `dx` inside (a NaN value stays)
        if self.value < lo.value {
            lo
        } else if self.value > hi.value {
            hi
        } else {
            self
        }
    }

    fn floor(self) -> RealDual<N> {
        RealDual { value: self.value.floor(), derivatives: [0.0; N] }
    }

    fn sin(self) -> RealDual<N> {
        self.chain(self.value.sin(), self.value.cos())
    }

    fn cos(self) -> RealDual<N> {
        self.chain(self.value.cos(), -self.value.sin())
    }

    fn tan(self) -> RealDual<N> {
        let t = self.value.tan();
        self.chain(t, 1.0 + t * t)
    }

    fn asin(self) -> RealDual<N> {
        self.chain(self.value.asin(), 1.0 / (1.0 - self.value * self.value).sqrt())
    }

    fn acos(self) -> RealDual<N> {
        self.chain(self.value.acos(), -1.0 / (1.0 - self.value * self.value).sqrt())
    }

    fn atan(self) -> RealDual<N> {
        self.chain(self.value.atan(), 1.0 / (1.0 + self.value * self.value))
    }

    fn atan2(self, x: RealDual<N>) -> RealDual<N> {
        let r2 = x.value * x.value + self.value * self.value;
        RealDual { value: self.value.atan2(x.value), derivatives: self.combine_known(x.value / r2, x, -self.value / r2) }
    }

    fn sinh(self) -> RealDual<N> {
        self.chain(self.value.sinh(), self.value.cosh())
    }

    fn cosh(self) -> RealDual<N> {
        self.chain(self.value.cosh(), self.value.sinh())
    }

    fn tanh(self) -> RealDual<N> {
        let t = self.value.tanh();
        self.chain(t, 1.0 - t * t)
    }

    fn powf(self, e: RealDual<N>) -> RealDual<N> {
        let p = self.value.powf(e.value);
        let scale = if e.value == 0.0 { 0.0 } else { e.value * self.value.powf(e.value - 1.0) };
        // `x^e ln x` goes to 0 with `x^e`, where `0 * ln 0` is NaN
        let by_exponent = if p == 0.0 { 0.0 } else { p * self.value.ln() };
        RealDual { value: p, derivatives: self.combine_known(scale, e, by_exponent) }
    }

    fn powi(self, n: i32) -> RealDual<N> {
        let scale = if n == 0 { 0.0 } else { f64::from(n) * self.value.powi(n - 1) };
        self.chain(self.value.powi(n), scale)
    }

    fn log10(self) -> RealDual<N> {
        self.chain(self.value.log10(), 1.0 / (self.value * core::f64::consts::LN_10))
    }

    fn log2(self) -> RealDual<N> {
        self.chain(self.value.log2(), 1.0 / (self.value * core::f64::consts::LN_2))
    }

    fn ceil(self) -> RealDual<N> {
        RealDual { value: self.value.ceil(), derivatives: [0.0; N] }
    }

    fn round(self) -> RealDual<N> {
        RealDual { value: self.value.round(), derivatives: [0.0; N] }
    }

    fn trunc(self) -> RealDual<N> {
        RealDual { value: self.value.trunc(), derivatives: [0.0; N] }
    }

    fn fract(self) -> RealDual<N> {
        self.chain(self.value.fract(), 1.0)
    }

    fn signum(self) -> RealDual<N> {
        RealDual { value: self.value.signum(), derivatives: [0.0; N] }
    }

    fn rem_euclid(self, d: RealDual<N>) -> RealDual<N> {
        let r = self.value.rem_euclid(d.value);
        let q = (self.value - r) / d.value;
        RealDual { value: r, derivatives: self.combine_known(1.0, d, -q) }
    }

    fn hypot(self, o: RealDual<N>) -> RealDual<N> {
        let h = self.value.hypot(o.value);
        RealDual { value: h, derivatives: self.combine_known(self.value / h, o, o.value / h) }
    }

    fn copysign(self, s: RealDual<N>) -> RealDual<N> {
        let r = self.value.copysign(s.value);
        self.chain(r, 1.0f64.copysign(self.value) * 1.0f64.copysign(r))
    }

    fn mul_add(self, a: RealDual<N>, b: RealDual<N>) -> RealDual<N> {
        let mut derivatives = self.combine_known(a.value, a, self.value);
        for (slot, tangent) in derivatives.iter_mut().zip(b.derivatives) {
            *slot += tangent;
        }
        RealDual { value: self.value.mul_add(a.value, b.value), derivatives }
    }

    fn to_degrees(self) -> RealDual<N> {
        self.chain(self.value.to_degrees(), 180.0 / core::f64::consts::PI)
    }

    fn to_radians(self) -> RealDual<N> {
        self.chain(self.value.to_radians(), core::f64::consts::PI / 180.0)
    }

    fn div_euclid(self, d: RealDual<N>) -> RealDual<N> {
        RealDual { value: NativeFloats::div_euclid_f64(self.value, d.value), derivatives: [0.0; N] }
    }

    fn cbrt(self) -> RealDual<N> {
        let c = self.value.cbrt();
        self.chain(c, 1.0 / (3.0 * c * c))
    }

    fn exp_m1(self) -> RealDual<N> {
        self.chain(self.value.exp_m1(), self.value.exp())
    }

    fn ln_1p(self) -> RealDual<N> {
        self.chain(self.value.ln_1p(), 1.0 / (1.0 + self.value))
    }

    fn finite_or_zero(self) -> RealDual<N> {
        if self.value.is_finite() && self.derivatives.iter().all(|partial| partial.is_finite()) { self } else { RealDual::constant(0.0) }
    }

    fn is_nan(self) -> bool {
        self.value.is_nan()
    }

    fn is_finite(self) -> bool {
        self.value.is_finite()
    }

    fn is_infinite(self) -> bool {
        self.value.is_infinite()
    }
}

impl<const N: usize> Add for RealDual<N> {
    type Output = RealDual<N>;
    fn add(self, rhs: RealDual<N>) -> RealDual<N> {
        RealDual { value: self.value + rhs.value, derivatives: self.combine(1.0, rhs, 1.0) }
    }
}

impl<const N: usize> Sub for RealDual<N> {
    type Output = RealDual<N>;
    fn sub(self, rhs: RealDual<N>) -> RealDual<N> {
        RealDual { value: self.value - rhs.value, derivatives: self.combine(1.0, rhs, -1.0) }
    }
}

impl<const N: usize> Mul for RealDual<N> {
    type Output = RealDual<N>;
    fn mul(self, rhs: RealDual<N>) -> RealDual<N> {
        RealDual { value: self.value * rhs.value, derivatives: self.combine(rhs.value, rhs, self.value) }
    }
}

impl<const N: usize> Div for RealDual<N> {
    type Output = RealDual<N>;
    fn div(self, rhs: RealDual<N>) -> RealDual<N> {
        let q = self.value / rhs.value;
        RealDual { value: q, derivatives: self.combine(1.0 / rhs.value, rhs, -q / rhs.value) }
    }
}

impl<const N: usize> Rem for RealDual<N> {
    type Output = RealDual<N>;
    /// The remainder of the division truncated toward zero (§1.5.22): `a - b * trunc(a / b)`, so the
    /// tangent is `da - db * trunc(a / b)`.
    fn rem(self, rhs: RealDual<N>) -> RealDual<N> {
        RealDual { value: self.value % rhs.value, derivatives: self.combine(1.0, rhs, -(self.value / rhs.value).trunc()) }
    }
}

impl<const N: usize> Neg for RealDual<N> {
    type Output = RealDual<N>;
    fn neg(self) -> RealDual<N> {
        self.chain(-self.value, -1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::{RealDual, RuntimeReal};

    /// The fixed points the dual numbers are checked at.
    struct SamplePoints;

    impl SamplePoints {
        /// 200 points in (-8, 8), from a fixed linear congruential sequence.
        fn points() -> Vec<f64> {
            let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
            (0..200)
                .map(|_| {
                    state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                    ((state >> 11) as f64 / (1u64 << 53) as f64) * 16.0 - 8.0
                })
                .collect()
        }
    }

    /// The dual-number arithmetic oracle: tolerant comparison and seeded operand pairs, and one
    /// expression written once over `Real`.
    struct DualCheck;

    impl DualCheck {
        /// Equal to a relative `1e-12`, with an absolute floor of `1e-12` below magnitude one.
        fn close(a: f64, b: f64) -> bool {
            (a - b).abs() <= 1e-12 * a.abs().max(b.abs()).max(1.0)
        }

        /// `x` seeded in slot 0 and `y` in slot 1 of two.
        fn pair(x: f64, y: f64) -> (RealDual<2>, RealDual<2>) {
            (RealDual::<2>::seeded(x, 0), RealDual::<2>::seeded(y, 1))
        }

        /// One expression written once over `Real`.
        fn diode<R: RuntimeReal>(v: R, is: R, nvt: R) -> R {
            is * ((v / nvt).exp() - R::constant(1.0)) + (v * v).sqrt().ln().abs() - -v
        }
    }

    /// The sample operand pairs of the rule tests.
    const POINTS: [(f64, f64); 3] = [(0.5, 2.0), (1.7, -0.3), (3.0, 4.5)];

    #[test]
    fn add_and_sub_follow_the_sum_rule() {
        for (x, y) in POINTS {
            let (a, b) = DualCheck::pair(x, y);
            let s = a + b;
            assert_eq!((s.value, s.derivatives), (x + y, [1.0, 1.0]));
            let t = a - b;
            assert_eq!((t.value, t.derivatives), (x - y, [1.0, -1.0]));
        }
    }

    #[test]
    fn mul_follows_the_product_rule() {
        for (x, y) in POINTS {
            let (a, b) = DualCheck::pair(x, y);
            let p = a * b;
            assert!(DualCheck::close(p.value, x * y));
            assert!(DualCheck::close(p.derivatives[0], y) && DualCheck::close(p.derivatives[1], x));
        }
    }

    #[test]
    fn div_follows_the_quotient_rule() {
        for (x, y) in POINTS {
            let (a, b) = DualCheck::pair(x, y);
            let q = a / b;
            assert!(DualCheck::close(q.value, x / y));
            assert!(DualCheck::close(q.derivatives[0], 1.0 / y) && DualCheck::close(q.derivatives[1], -x / (y * y)));
        }
    }

    #[test]
    fn neg_flips_value_and_tangent() {
        for (x, _) in POINTS {
            let n = -RealDual::<1>::seeded(x, 0);
            assert_eq!((n.value, n.derivatives), (-x, [-1.0]));
        }
    }

    #[test]
    fn exp_ln_sqrt_have_their_analytic_derivatives() {
        for (x, _) in POINTS {
            let a = RealDual::<1>::seeded(x, 0);
            let e = a.exp();
            assert!(DualCheck::close(e.value, x.exp()) && DualCheck::close(e.derivatives[0], x.exp()));
            let l = a.ln();
            assert!(DualCheck::close(l.value, x.ln()) && DualCheck::close(l.derivatives[0], 1.0 / x));
            let s = a.sqrt();
            assert!(DualCheck::close(s.value, x.sqrt()) && DualCheck::close(s.derivatives[0], 0.5 / x.sqrt()));
        }
    }

    #[test]
    fn the_chain_rule_composes() {
        // d/dx exp(x * x) = 2x exp(x^2)
        for (x, _) in POINTS {
            let a = RealDual::<1>::seeded(x, 0);
            let r = (a * a).exp();
            assert!(DualCheck::close(r.derivatives[0], 2.0 * x * (x * x).exp()));
        }
    }

    #[test]
    fn a_constant_among_seeded_keeps_the_tangent_of_the_seeded() {
        let x = RealDual::<2>::seeded(3.0, 1);
        let r = RealDual::<2>::constant(2.0) * x;
        assert_eq!((r.value, r.derivatives), (6.0, [0.0, 2.0]));
    }

    #[test]
    fn abs_has_the_derivative_of_sign() {
        for x in [0.5, 1.7, 3.0] {
            let pos = RealDual::<1>::seeded(x, 0).abs();
            assert_eq!((pos.value, pos.derivatives), (x, [1.0]));
            let neg = RealDual::<1>::seeded(-x, 0).abs();
            assert_eq!((neg.value, neg.derivatives), (x, [-1.0]));
        }
        assert_eq!(RealDual::<1>::seeded(0.0, 0).abs().derivatives, [0.0]);
    }

    #[test]
    fn min_max_clamp_and_floor_carry_the_tangent_of_the_value_chosen() {
        let (x, lo, hi) = (RealDual::<3>::seeded(0.4, 0), RealDual::<3>::seeded(0.0, 1), RealDual::<3>::seeded(1.0, 2));
        // inside the bounds the tangent is the value's
        let inside = x.clamp(lo, hi);
        assert_eq!((inside.value, inside.derivatives), (0.4, [1.0, 0.0, 0.0]));
        // below the low bound, the bound's; above the high bound, the bound's
        let below = RealDual::<3>::seeded(-2.0, 0).clamp(lo, hi);
        assert_eq!((below.value, below.derivatives), (0.0, [0.0, 1.0, 0.0]));
        let above = RealDual::<3>::seeded(5.0, 0).clamp(lo, hi);
        assert_eq!((above.value, above.derivatives), (1.0, [0.0, 0.0, 1.0]));
        // a tie keeps `self`
        let tie = RealDual::<3>::seeded(1.0, 0).min(hi);
        assert_eq!(tie.derivatives, [1.0, 0.0, 0.0]);
        assert_eq!(RealDual::<3>::seeded(0.0, 0).max(lo).derivatives, [1.0, 0.0, 0.0]);
        // floor has no tangent
        let f = RealDual::<3>::seeded(2.7, 0).floor();
        assert_eq!((f.value, f.derivatives), (2.0, [0.0; 3]));
        // the plain real is the standard library's
        for v in SamplePoints::points() {
            assert_eq!(RuntimeReal::clamp(v, -1.0, 2.0).to_bits(), f64::clamp(v, -1.0, 2.0).to_bits());
            assert_eq!(RuntimeReal::floor(v).to_bits(), v.floor().to_bits());
            assert_eq!(RuntimeReal::min(v, 1.0).to_bits(), v.min(1.0).to_bits());
            assert_eq!(RuntimeReal::max(v, 1.0).to_bits(), v.max(1.0).to_bits());
        }
    }

    #[test]
    fn min_and_max_over_the_dual_choose_as_over_the_plain_real() {
        // H.2 rule 3 is one rule at both reals: a NaN gives the other operand with its tangent, and `-0.0` is below `+0.0`
        let values = [f64::NAN, f64::NEG_INFINITY, -1.5, -0.0, 0.0, 2.0, f64::INFINITY];
        for (x, y) in values.into_iter().flat_map(|x| values.map(|y| (x, y))) {
            let (first, second) = (RealDual::<2>::seeded(x, 0), RealDual::<2>::seeded(y, 1));
            for (dual, plain) in [(first.min(second), RuntimeReal::min(x, y)), (first.max(second), RuntimeReal::max(x, y))] {
                assert!(dual.value.to_bits() == plain.to_bits() || (dual.value.is_nan() && plain.is_nan()), "{x} and {y}: {} over the dual, {plain} over f64", dual.value);
                if x.is_nan() != y.is_nan() {
                    assert_eq!(dual.derivatives, if x.is_nan() { [0.0, 1.0] } else { [1.0, 0.0] }, "{x} and {y}: the tangent of the one that is a number");
                }
            }
        }
    }

    #[test]
    fn f64_is_a_real() {
        for x in SamplePoints::points() {
            let (is, nvt) = (1e-14, 0.025852);
            let generic = DualCheck::diode(x, is, nvt);
            let plain = is * ((x / nvt).exp() - 1.0) + (x * x).sqrt().ln().abs() - -x;
            assert_eq!(generic.to_bits(), plain.to_bits(), "at {x}");
            assert_eq!(<f64 as RuntimeReal>::constant(x).to_bits(), x.to_bits());
            assert_eq!(RuntimeReal::value(x).to_bits(), x.to_bits());
            // the value of the dual instantiation is the plain one, bit for bit
            let dual = DualCheck::diode(RealDual::<1>::seeded(x, 0), RealDual::constant(is), RealDual::constant(nvt));
            assert_eq!(dual.value().to_bits(), plain.to_bits(), "at {x}");
        }
    }

    /// The rows of Appendix H.2 by their MSL name, once over `Real` and once over Rust's `f64`.
    struct Rows;

    impl Rows {
        /// Every row that returns a number.
        const NAMES: [&'static str; 24] = [
            "sin", "cos", "tan", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "powf", "powi", "log10", "log2", "ceil", "round", "trunc",
            "fract", "signum", "rem_euclid", "hypot", "floor", "abs", "sqrt",
        ];

        fn real<R: RuntimeReal>(name: &str, x: R, y: R, n: i32) -> R {
            match name {
                "sin" => x.sin(),
                "cos" => x.cos(),
                "tan" => x.tan(),
                "asin" => x.asin(),
                "acos" => x.acos(),
                "atan" => x.atan(),
                "atan2" => x.atan2(y),
                "sinh" => x.sinh(),
                "cosh" => x.cosh(),
                "tanh" => x.tanh(),
                "powf" => x.powf(y),
                "powi" => x.powi(n),
                "log10" => x.log10(),
                "log2" => x.log2(),
                "ceil" => x.ceil(),
                "round" => x.round(),
                "trunc" => x.trunc(),
                "fract" => x.fract(),
                "signum" => x.signum(),
                "rem_euclid" => x.rem_euclid(y),
                "hypot" => x.hypot(y),
                "floor" => x.floor(),
                "abs" => x.abs(),
                "sqrt" => x.sqrt(),
                other => panic!("no row {other}"),
            }
        }

        /// Rust's own method of the row on plain `f64`.
        fn rust(name: &str, x: f64, y: f64, n: i32) -> f64 {
            match name {
                "sin" => f64::sin(x),
                "cos" => f64::cos(x),
                "tan" => f64::tan(x),
                "asin" => f64::asin(x),
                "acos" => f64::acos(x),
                "atan" => f64::atan(x),
                "atan2" => f64::atan2(x, y),
                "sinh" => f64::sinh(x),
                "cosh" => f64::cosh(x),
                "tanh" => f64::tanh(x),
                "powf" => f64::powf(x, y),
                "powi" => f64::powi(x, n),
                "log10" => f64::log10(x),
                "log2" => f64::log2(x),
                "ceil" => f64::ceil(x),
                "round" => f64::round(x),
                "trunc" => f64::trunc(x),
                "fract" => f64::fract(x),
                "signum" => f64::signum(x),
                "rem_euclid" => f64::rem_euclid(x, y),
                "hypot" => f64::hypot(x, y),
                "floor" => f64::floor(x),
                "abs" => f64::abs(x),
                "sqrt" => f64::sqrt(x),
                other => panic!("no row {other}"),
            }
        }

        /// The bits equal, or both NaN.
        fn same(a: f64, b: f64) -> bool {
            a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
        }
    }

    #[test]
    fn each_row_has_the_value_of_rusts_method() {
        let xs = SamplePoints::points();
        for (k, &x) in xs.iter().enumerate() {
            let y = xs[(k + 1) % xs.len()];
            for name in Rows::NAMES {
                for n in [-3, 0, 2, 5] {
                    let want = Rows::rust(name, x, y, n);
                    // the plain real, and the dual's value, in the domain and outside it (NaN rows)
                    let plain = Rows::real::<f64>(name, x, y, n);
                    assert!(Rows::same(plain, want), "{name}({x}, {y}, {n}) on f64: {plain} vs {want}");
                    let dual = Rows::real(name, RealDual::<2>::seeded(x, 0), RealDual::<2>::seeded(y, 1), n).value;
                    assert!(Rows::same(dual, want), "{name}({x}, {y}, {n}) on Dual: {dual} vs {want}");
                }
            }
        }
        // is_nan, is_finite and is_infinite of a finite value, NaN and both infinities
        for (v, nan, finite, infinite) in [(1.5, false, true, false), (f64::NAN, true, false, false), (f64::INFINITY, false, false, true), (f64::NEG_INFINITY, false, false, true)] {
            assert_eq!((RuntimeReal::is_nan(v), RuntimeReal::is_finite(v), RuntimeReal::is_infinite(v)), (nan, finite, infinite), "f64 {v}");
            let d = RealDual::<1>::seeded(v, 0);
            assert_eq!((d.is_nan(), d.is_finite(), d.is_infinite()), (nan, finite, infinite), "Dual {v}");
        }
    }

    #[test]
    fn a_power_of_exponent_zero_has_no_tangent_against_its_base() {
        // `x^0` is 1 everywhere; `0 · 0^(-1)` is NaN, and so is `0 · x^(-1)` where `x^(-1)` overflows
        for x in [0.0, -0.0, 1e-310, 0.7, -2.0] {
            let base = RealDual::<2>::seeded(x, 0);
            let integer = base.powi(0);
            assert_eq!((integer.value, integer.derivatives), (1.0, [0.0, 0.0]), "powi at {x}");
            let real = base.powf(RealDual::constant(0.0));
            assert_eq!((real.value, real.derivatives), (1.0, [0.0, 0.0]), "powf at {x}");
        }
        // an exponent that moves keeps its own part: `ln(x) · x^0`
        let moving = RealDual::<2>::seeded(0.5, 0).powf(RealDual::<2>::seeded(0.0, 1));
        assert_eq!((moving.value, moving.derivatives), (1.0, [0.0, 0.5f64.ln()]));
        // the other exponents at 0: 1, 2 and the infinite slopes of 0.5 and -1
        for (exponent, slope) in [(1.0, 1.0), (2.0, 0.0), (0.5, f64::INFINITY), (-1.0, f64::NEG_INFINITY)] {
            assert_eq!(RealDual::<1>::seeded(0.0, 0).powf(RealDual::constant(exponent)).derivatives, [slope], "0 to the {exponent}");
        }
    }

    #[test]
    fn a_power_of_base_zero_has_no_tangent_against_a_moving_exponent() {
        // `x^y` at `x = 0` is 0 for every `y > 0`; `0^y ln 0` is `0 * -inf`, NaN
        for exponent in [1.0, 2.2, 7.0] {
            let power = RealDual::<2>::seeded(0.0, 0).powf(RealDual::<2>::seeded(exponent, 1));
            let slope = if exponent == 1.0 { 1.0 } else { 0.0 };
            assert_eq!((power.value, power.derivatives), (0.0, [slope, 0.0]), "0 to the {exponent}");
        }
    }

    #[test]
    fn the_differentiable_rows_agree_with_finite_differences() {
        // Central differences with step H. The truncation error is H²/6 times the third
        // derivative and the rounding error is about ε·|f|/H; for the arguments below the
        // third derivative is under 1e3 and |f| under 1e2, so both stay under 1e-9. Every
        // partial agrees with the quotient to BOUND, relative to 1 + |partial|.
        const H: f64 = 1e-6;
        const BOUND: f64 = 1e-6;
        let one = |xs: &[f64]| xs.iter().map(|&x| (x, 0.0)).collect::<Vec<_>>();
        let rows: [(&str, Vec<(f64, f64)>); 15] = [
            ("sin", one(&[-2.5, -0.7, 0.3, 1.9])),
            ("cos", one(&[-2.5, -0.7, 0.3, 1.9])),
            ("tan", one(&[-1.2, -0.4, 0.3, 1.1])),
            ("asin", one(&[-0.8, -0.3, 0.2, 0.7])),
            ("acos", one(&[-0.8, -0.3, 0.2, 0.7])),
            ("atan", one(&[-2.5, -0.7, 0.3, 1.9])),
            ("sinh", one(&[-2.5, -0.7, 0.3, 1.9])),
            ("cosh", one(&[-2.5, -0.7, 0.3, 1.9])),
            ("tanh", one(&[-2.5, -0.7, 0.3, 1.9])),
            ("log10", one(&[0.3, 1.7, 4.2])),
            ("log2", one(&[0.3, 1.7, 4.2])),
            ("atan2", vec![(0.7, 1.3), (-1.1, 0.4), (2.0, -0.9)]),
            ("powf", vec![(1.7, 2.3), (0.4, -1.2), (3.1, 0.5)]),
            ("hypot", vec![(0.7, 1.3), (-1.1, 0.4), (2.0, -0.9)]),
            ("powi", one(&[-1.9, 0.6, 2.4])),
        ];
        for (name, points) in &rows {
            let exponents = if *name == "powi" { vec![3, -2, 0, 1] } else { vec![0] };
            for n in exponents {
                for &(x, y) in points {
                    let at = |x: f64, y: f64| Rows::real::<f64>(name, x, y, n);
                    let out = Rows::real(name, RealDual::<2>::seeded(x, 0), RealDual::<2>::seeded(y, 1), n);
                    let fd = [(at(x + H, y) - at(x - H, y)) / (2.0 * H), (at(x, y + H) - at(x, y - H)) / (2.0 * H)];
                    // a one-argument row does not depend on `y`: its second partial is zero
                    let want = if matches!(*name, "atan2" | "powf" | "hypot") { fd } else { [fd[0], 0.0] };
                    for (i, (got, want)) in out.derivatives.iter().zip(want).enumerate() {
                        assert!((got - want).abs() <= BOUND * (1.0 + got.abs()), "{name}({x}, {y}, n = {n}) d[{i}]: {got} vs finite difference {want}");
                    }
                }
            }
        }
        // a constant exponent meets no `ln` of a negative base: d/dx x^3 at -2 is 3 * 4 = 12
        let cube = RealDual::<1>::seeded(-2.0, 0).powf(RealDual::constant(3.0));
        assert_eq!((cube.value, cube.derivatives), (-8.0, [12.0]));
    }

    #[test]
    fn the_piecewise_rows_have_derivative_zero_or_one() {
        for x in [-2.7, -0.4, 0.3, 1.5, 2.2] {
            let a = RealDual::<2>::seeded(x, 0);
            // floor, ceil, round, trunc and signum are constant between their jumps: tangent 0
            for name in ["floor", "ceil", "round", "trunc", "signum"] {
                let out = Rows::real(name, a, RealDual::constant(0.0), 0);
                assert_eq!(out.derivatives, [0.0, 0.0], "{name}({x})");
            }
            // fract and rem_euclid by a constant move one for one with the receiver
            assert_eq!(a.fract().derivatives, [1.0, 0.0], "fract({x})");
            assert_eq!(a.rem_euclid(RealDual::constant(3.0)).derivatives, [1.0, 0.0], "rem_euclid({x}, 3)");
        }
        // the divisor of rem_euclid enters with minus the integer quotient: 7.5 = 3 * 2 + 1.5
        // and -7.5 = -4 * 2 + 0.5
        let up = RealDual::<2>::seeded(7.5, 0).rem_euclid(RealDual::seeded(2.0, 1));
        assert_eq!((up.value, up.derivatives), (1.5, [1.0, -3.0]));
        let down = RealDual::<2>::seeded(-7.5, 0).rem_euclid(RealDual::seeded(2.0, 1));
        assert_eq!((down.value, down.derivatives), (0.5, [1.0, 4.0]));
    }

    #[test]
    fn the_surveyed_methods_have_the_tangents_of_appendix_h() {
        let (x, y) = (RealDual::<2>::seeded(0.75, 0), RealDual::<2>::seeded(-1.5, 1));
        let copy = x.copysign(y);
        assert_eq!((copy.value, copy.derivatives), (-0.75, [-1.0, 0.0]));
        let fused = x.mul_add(y, RealDual::constant(2.0));
        assert_eq!((fused.value, fused.derivatives), (0.875, [-1.5, 0.75]));
        assert_eq!(x.to_degrees().derivatives[0], 180.0 / core::f64::consts::PI);
        assert_eq!(x.to_radians().derivatives[0], core::f64::consts::PI / 180.0);
        assert_eq!(RealDual::<2>::seeded(7.5, 0).div_euclid(RealDual::seeded(2.0, 1)).derivatives, [0.0, 0.0]);
        for point in SamplePoints::points() {
            let seeded = RealDual::<1>::seeded(point, 0);
            let step = 1e-6;
            let central = |f: fn(f64) -> f64| (f(point + step) - f(point - step)) / (2.0 * step);
            let near = |tangent: f64, difference: f64| (tangent - difference).abs() <= 1e-5 * tangent.abs().max(1.0);
            if point.abs() > 0.05 {
                assert!(near(seeded.cbrt().derivatives[0], central(f64::cbrt)), "cbrt at {point}");
            }
            assert!(near(seeded.exp_m1().derivatives[0], central(f64::exp_m1)), "exp_m1 at {point}");
            if point > -0.9 {
                assert!(near(seeded.ln_1p().derivatives[0], central(f64::ln_1p)), "ln_1p at {point}");
            }
        }
    }

    #[test]
    fn a_finite_value_stays_and_any_other_is_zero_with_no_tangent() {
        for (point, kept) in [(2.5, 2.5), (-0.0, -0.0), (f64::NAN, 0.0), (f64::INFINITY, 0.0), (f64::NEG_INFINITY, 0.0)] {
            assert_eq!(RuntimeReal::finite_or_zero(point).to_bits(), f64::to_bits(kept), "{point}");
        }
        let finite = RealDual::<2>::seeded(2.5, 1).finite_or_zero();
        assert_eq!((finite.value, finite.derivatives), (2.5, [0.0, 1.0]));
        let overflowed = RealDual::<2>::seeded(1.0e3, 0).exp().finite_or_zero();
        assert_eq!((overflowed.value, overflowed.derivatives), (0.0, [0.0, 0.0]));
        // the square root at zero has a value and no finite tangent
        let vertical = RealDual::<2>::seeded(0.0, 0).sqrt().finite_or_zero();
        assert_eq!((vertical.value, vertical.derivatives), (0.0, [0.0, 0.0]));
    }

    #[test]
    fn a_native_float_div_euclid_is_the_exact_quotient() {
        assert_eq!(RuntimeReal::div_euclid(-7.5f64, 2.0), -4.0);
        assert_eq!(RuntimeReal::div_euclid(7.5f64, -2.0), -3.0);
        assert!(RuntimeReal::div_euclid(1.0f64, 0.0).is_nan());
    }

    /// A constant reaches a function at a point of infinite slope without a derivative: `sqrt(0)` of a param is `0` with every
    /// partial zero, not NaN; the read itself keeps the infinite one.
    #[test]
    fn a_constant_at_an_infinite_slope_has_no_derivative() {
        let of_constant = RealDual::<2>::constant(0.0).sqrt();
        assert_eq!((of_constant.value, of_constant.derivatives), (0.0, [0.0, 0.0]));
        let of_read = RealDual::<2>::seeded(0.0, 0).sqrt();
        assert_eq!((of_read.value, of_read.derivatives), (0.0, [f64::INFINITY, 0.0]));
    }
}
