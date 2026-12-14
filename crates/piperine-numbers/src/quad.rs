//! `Float128`: IEEE 754 binary128 (`f128`) stored as its `u128` bits.
//!
//! Every operation is exact limb arithmetic rounded once by [`BinaryFormat::QUAD`], so it is the
//! correctly rounded result, which is stronger than H.2 rule 6's one-ulp bound. Comparisons are
//! IEEE 754: NaN is unordered and unequal, and `-0.0 == 0.0`. The transcendental methods are the
//! last part of this file: each evaluates an interval that contains the exact value and lets
//! [`ZivRounding`] raise the precision until both bounds round to one binary128 pattern, so the result is the
//! correctly rounded one (H.2). Special values follow IEEE 754-2019 section 9.2 and H.2 rule 7.

use super::arithmetic::IeeeArithmetic;
use super::constants::ReferenceConstants;
use super::elementary::ElementaryFunctions;
use super::format::BinaryFormat;
use super::limbs::{Limbs, ToLimbs};
use super::power::ExactPower;
use super::precision::{Interval, MultiPrecision};
use super::reduction::ArgumentReduction;
use super::ziv::ZivRounding;
use core::cmp::Ordering;
use core::ops::{Add, Div, Mul, Neg, Rem, Sub};

/// A binary128 value, held as its 128 bits.
#[derive(Clone, Copy, Debug)]
pub struct Float128(u128);

impl Float128 {
    /// The canonical quiet NaN.
    pub const NAN: Float128 = Float128(0x7FFF_8000_0000_0000_0000_0000_0000_0000);
    /// Positive infinity.
    pub const INFINITY: Float128 = Float128(0x7FFF_0000_0000_0000_0000_0000_0000_0000);
    /// Negative infinity.
    pub const NEGATIVE_INFINITY: Float128 = Float128(0xFFFF_0000_0000_0000_0000_0000_0000_0000);
    /// Positive zero.
    pub const ZERO: Float128 = Float128(0);
    /// Negative zero.
    pub const NEGATIVE_ZERO: Float128 = Float128(1u128 << 127);
    /// One.
    pub const ONE: Float128 = Float128(0x3FFF_0000_0000_0000_0000_0000_0000_0000);

    /// The value with the given bit pattern.
    pub const fn from_bits(bits: u128) -> Self {
        Float128(bits)
    }

    /// The bit pattern.
    pub const fn to_bits(self) -> u128 {
        self.0
    }

    /// The exact operations of the format.
    pub(crate) fn arithmetic() -> IeeeArithmetic {
        IeeeArithmetic::new(BinaryFormat::QUAD)
    }

    /// Whether the sign bit is set (NaN and zeros included).
    pub fn is_sign_negative(self) -> bool {
        BinaryFormat::QUAD.is_negative(self.0)
    }

    /// Whether the value is NaN.
    pub fn is_nan(self) -> bool {
        Self::arithmetic().is_nan(self.0)
    }

    /// Whether the value is neither infinite nor NaN.
    pub fn is_finite(self) -> bool {
        Self::arithmetic().is_finite(self.0)
    }

    /// Whether the value is an infinity.
    pub fn is_infinite(self) -> bool {
        Self::arithmetic().is_infinite(self.0)
    }

    /// Whether the value is a zero of either sign.
    pub fn is_zero(self) -> bool {
        Self::arithmetic().is_zero(self.0)
    }

    /// `|x|`.
    pub fn abs(self) -> Self {
        Float128(Self::arithmetic().absolute(self.0))
    }

    /// The square root, correctly rounded (NaN below zero, `-0` for `-0`).
    pub fn sqrt(self) -> Self {
        Float128(Self::arithmetic().square_root(self.0))
    }

    /// The greatest integer not above the value.
    pub fn floor(self) -> Self {
        Float128(Self::arithmetic().floor(self.0))
    }

    /// The least integer not below the value.
    pub fn ceil(self) -> Self {
        Float128(Self::arithmetic().ceiling(self.0))
    }

    /// The nearest integer, a tie going away from zero.
    pub fn round(self) -> Self {
        Float128(Self::arithmetic().round_half_away(self.0))
    }

    /// The integer part toward zero.
    pub fn trunc(self) -> Self {
        Float128(Self::arithmetic().truncate(self.0))
    }

    /// `x - trunc(x)`.
    pub fn fract(self) -> Self {
        Float128(Self::arithmetic().fraction(self.0))
    }

    /// `1` or `-1` by the sign, NaN for NaN.
    pub fn signum(self) -> Self {
        Float128(Self::arithmetic().signum(self.0))
    }

    /// The lesser value; one NaN operand yields the other (H.2 rule 3).
    pub fn min(self, other: Self) -> Self {
        Float128(Self::arithmetic().minimum(self.0, other.0))
    }

    /// The greater value; one NaN operand yields the other (H.2 rule 3).
    pub fn max(self, other: Self) -> Self {
        Float128(Self::arithmetic().maximum(self.0, other.0))
    }

    /// `clamp(lo, hi)`, `None` when `lo > hi` or a bound is NaN (H.2 rule 4).
    pub fn clamp_checked(self, lowest: Self, highest: Self) -> Option<Self> {
        Self::arithmetic().clamp(self.0, lowest.0, highest.0).map(Float128)
    }

    /// The Euclidean remainder rounded once (H.2 rule 9); NaN for a zero divisor.
    pub fn rem_euclid(self, divisor: Self) -> Self {
        Float128(Self::arithmetic().remainder_euclid(self.0, divisor.0))
    }

    /// `sqrt(x^2 + y^2)` without overflow in the squares, correctly rounded (H.2 rule 8).
    pub fn hypot(self, other: Self) -> Self {
        Float128(Self::arithmetic().hypot(self.0, other.0))
    }
}

impl PartialEq for Float128 {
    fn eq(&self, other: &Self) -> bool {
        Self::arithmetic().compare(self.0, other.0) == Some(Ordering::Equal)
    }
}

impl PartialOrd for Float128 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Self::arithmetic().compare(self.0, other.0)
    }
}

impl Add for Float128 {
    type Output = Float128;
    fn add(self, other: Float128) -> Float128 {
        Float128(Self::arithmetic().add(self.0, other.0))
    }
}

impl Sub for Float128 {
    type Output = Float128;
    fn sub(self, other: Float128) -> Float128 {
        Float128(Self::arithmetic().subtract(self.0, other.0))
    }
}

impl Mul for Float128 {
    type Output = Float128;
    fn mul(self, other: Float128) -> Float128 {
        Float128(Self::arithmetic().multiply(self.0, other.0))
    }
}

impl Div for Float128 {
    type Output = Float128;
    fn div(self, other: Float128) -> Float128 {
        Float128(Self::arithmetic().divide(self.0, other.0))
    }
}

impl Rem for Float128 {
    type Output = Float128;
    /// The remainder of the division truncated toward zero, exact, with the sign of the dividend (§1.5.22).
    fn rem(self, other: Float128) -> Float128 {
        Float128(Self::arithmetic().remainder_truncated(self.0, other.0))
    }
}

impl Neg for Float128 {
    type Output = Float128;
    fn neg(self) -> Float128 {
        Float128(Self::arithmetic().negate(self.0))
    }
}

/// Shared plumbing of the transcendental methods.
struct Evaluation;

impl Evaluation {
    /// Bits kept beyond the Ziv precision so each interval is far narrower than it.
    const GUARD_BITS: u32 = 48;

    /// The exact point `x` as an interval carried at `precision` plus the guard bits.
    fn point(x: Float128, precision: u32) -> Option<Interval> {
        Some(Interval::point(MultiPrecision::from_quad_bits(x.to_bits())?, precision + Self::GUARD_BITS))
    }

    /// Runs the Ziv loop; a failure of the loop (never reached) is NaN.
    fn rounded<F>(exact: Option<Float128>, evaluation: F) -> Float128
    where
        F: FnMut(u32) -> Option<Interval>,
    {
        ZivRounding::round(exact, evaluation).unwrap_or(Float128::NAN)
    }

    /// The integer `value` as a binary128.
    fn integer(negative: bool, value: u64) -> Float128 {
        Float128::from_bits(super::format::BinaryFormat::QUAD.round(negative, &value.to_limbs(), 0, false))
    }

    /// `(sin, cos)` of the remainder of `x` modulo pi/2 and the quadrant, as intervals at `precision` plus the guard bits.
    fn circle(x: Float128, precision: u32) -> Option<(u8, Interval, Interval)> {
        let reduced = ArgumentReduction::quarter_turns(x, precision + Self::GUARD_BITS)?;
        let (sine, cosine) = ElementaryFunctions::sin_cos(&reduced.remainder)?;
        Some((reduced.quadrant, sine, cosine))
    }

    /// `(sinh, cosh)` of a finite `|x|` as intervals: the series up to 2, `(e^x -+ e^-x) / 2` beyond.
    fn hyperbolic(magnitude: Float128, precision: u32) -> Option<(Interval, Interval)> {
        let x = Self::point(magnitude, precision)?;
        if magnitude <= Evaluation::integer(false, 2) {
            return ElementaryFunctions::sinh_cosh_small(&x);
        }
        let exponential = ElementaryFunctions::exp(&x)?;
        let reciprocal = Interval::integer(false, 1, exponential.precision()).divide(&exponential)?;
        Some((exponential.subtract(&reciprocal).scaled(-1), exponential.add(&reciprocal).scaled(-1)))
    }

    /// `pi / 2` as an interval carried at `precision` plus the guard bits.
    fn half_pi(precision: u32) -> Interval {
        ReferenceConstants::pi(precision + Self::GUARD_BITS).scaled(-1).with_precision(precision + Self::GUARD_BITS)
    }

    /// `pi` as an interval carried at `precision` plus the guard bits.
    fn pi(precision: u32) -> Interval {
        ReferenceConstants::pi(precision + Self::GUARD_BITS).with_precision(precision + Self::GUARD_BITS)
    }

    /// `log_base(x)` as `ln x / ln base` for a finite positive `x`, with the exact case supplied.
    fn logarithm(x: Float128, exact: Option<Float128>, divisor: fn(u32) -> Interval) -> Float128 {
        Self::rounded(exact, |precision| {
            let argument = Self::point(x, precision)?;
            ElementaryFunctions::ln(&argument)?.divide(&divisor(precision + Self::GUARD_BITS))
        })
    }

    /// `Some(k)` when `x` is `2^k` exactly.
    fn power_of_two(x: Float128) -> Option<i64> {
        let (negative, significand, exponent) = super::format::BinaryFormat::QUAD.decode(x.to_bits())?;
        (!negative && significand != 0 && significand.is_power_of_two()).then(|| exponent + i64::from(significand.trailing_zeros()))
    }

    /// `Some(k)` when `x` is `10^k` exactly (`k` from 0 to 48: `10^k = 2^k 5^k` and `5^k` fits 113 bits).
    fn power_of_ten(x: Float128) -> Option<u64> {
        let (negative, significand, exponent) = super::format::BinaryFormat::QUAD.decode(x.to_bits())?;
        if negative || significand == 0 || exponent + i64::from(significand.trailing_zeros()) < 0 {
            return None;
        }
        let integer = if exponent >= 0 { significand.to_limbs().shifted_left(exponent as u64) } else { significand.to_limbs().shifted_right((-exponent) as u64) };
        let mut power = 1u64.to_limbs();
        for k in 0..=48u64 {
            if power.compare_magnitude(&integer) == core::cmp::Ordering::Equal {
                return Some(k);
            }
            power = power.times_small_plus(10, 0);
        }
        None
    }
}

impl Float128 {
    /// The magnitude below which `exp_m1` and `ln_1p` are the argument itself, rounded: `2^-120`, whose first neglected term
    /// is under `2^-121` of the result, below half a unit in the last place.
    const SMALL_ARGUMENT: Float128 = Float128((16383u128 - 120) << 112);

    /// The magnitude of `self` with the sign bit of `sign`, NaN included (H.2 rule 12).
    pub fn copysign(self, sign: Self) -> Self {
        Float128(Self::arithmetic().copysign(self.0, sign.0))
    }

    /// `self * a + b` rounded once (H.2 rule 12).
    pub fn mul_add(self, a: Self, b: Self) -> Self {
        Float128(Self::arithmetic().multiply_add(self.0, a.0, b.0))
    }

    /// The integer `q` of `self = d * q + r`, `0 <= r < |d|`, rounded once; NaN for a zero `d` (H.2 rule 14).
    pub fn div_euclid(self, divisor: Self) -> Self {
        Float128(Self::arithmetic().quotient_euclid(self.0, divisor.0))
    }

    /// The real cube root, correctly rounded (H.2 rule 13).
    pub fn cbrt(self) -> Self {
        Float128(Self::arithmetic().cube_root(self.0))
    }

    /// `180 / pi` correctly rounded to binary128.
    pub fn degrees_per_radian() -> Float128 {
        Evaluation::rounded(None, |precision| Interval::integer(false, 180, precision + Evaluation::GUARD_BITS).divide(&Evaluation::pi(precision)))
    }

    /// `pi / 180` correctly rounded to binary128.
    pub fn radians_per_degree() -> Float128 {
        Evaluation::rounded(None, |precision| Evaluation::pi(precision).divide(&Interval::integer(false, 180, precision + Evaluation::GUARD_BITS)))
    }

    /// The value times `180 / pi`, the constant correctly rounded to `f128` (H.2 rule 13).
    pub fn to_degrees(self) -> Self {
        self * Self::degrees_per_radian()
    }

    /// The value times `pi / 180`, the constant correctly rounded to `f128` (H.2 rule 13).
    pub fn to_radians(self) -> Self {
        self * Self::radians_per_degree()
    }

    /// `e^x - 1`, correctly rounded and accurate near zero (H.2 rule 13).
    pub fn exp_m1(self) -> Float128 {
        if self.is_nan() || self.is_zero() {
            return self;
        }
        if self.is_infinite() {
            return if self.is_sign_negative() { -Float128::ONE } else { self };
        }
        if self >= Evaluation::integer(false, 11_357) {
            return Float128::INFINITY;
        }
        // `e^x` is under `2^-184` of 1 here, which rounds the difference to `-1`.
        if self <= -Evaluation::integer(false, 128) {
            return -Float128::ONE;
        }
        if self.abs() < Self::SMALL_ARGUMENT {
            return self;
        }
        Evaluation::rounded(None, |precision| {
            let exponential = ElementaryFunctions::exp(&Evaluation::point(self, precision)?)?;
            Some(exponential.subtract(&Interval::integer(false, 1, exponential.precision())))
        })
    }

    /// `ln(1 + x)`, correctly rounded and accurate near zero (`-inf` at `-1`, NaN below, H.2 rule 13).
    pub fn ln_1p(self) -> Float128 {
        let minus_one = -Float128::ONE;
        if self.is_nan() || self.is_zero() || self == Float128::INFINITY {
            return self;
        }
        if self < minus_one {
            return Float128::NAN;
        }
        if self == minus_one {
            return Float128::NEGATIVE_INFINITY;
        }
        if self.abs() < Self::SMALL_ARGUMENT {
            return self;
        }
        Evaluation::rounded(None, |precision| {
            let argument = Evaluation::point(self, precision)?;
            ElementaryFunctions::ln(&Interval::integer(false, 1, argument.precision()).add(&argument))
        })
    }
}

impl Float128 {
    /// Whether the value is an integer, and whether that integer is odd.
    fn integer_parity(self) -> Option<bool> {
        let (_, significand, exponent) = super::format::BinaryFormat::QUAD.decode(self.to_bits())?;
        if significand == 0 {
            return Some(false);
        }
        let low = i64::from(significand.trailing_zeros());
        if exponent + low < 0 {
            return None;
        }
        Some(exponent + low == 0)
    }

    /// `e^x`, correctly rounded.
    pub fn exp(self) -> Float128 {
        if self.is_nan() {
            return Float128::NAN;
        }
        if self.is_infinite() {
            return if self.is_sign_negative() { Float128::ZERO } else { Float128::INFINITY };
        }
        if self.is_zero() {
            return Float128::ONE;
        }
        let eleven_thousand = Evaluation::integer(false, 11_357);
        if self >= eleven_thousand {
            return Float128::INFINITY;
        }
        if self <= -Evaluation::integer(false, 11_434) {
            return Float128::ZERO;
        }
        Evaluation::rounded(None, |precision| ElementaryFunctions::exp(&Evaluation::point(self, precision)?))
    }

    /// The natural logarithm, correctly rounded (NaN below zero, `-inf` at zero).
    pub fn ln(self) -> Float128 {
        match self.logarithm_domain() {
            Some(result) => result,
            None if self == Float128::ONE => Float128::ZERO,
            None => Evaluation::rounded(None, |precision| ElementaryFunctions::ln(&Evaluation::point(self, precision)?)),
        }
    }

    /// The special values of every logarithm: NaN, a negative, zero and infinity.
    fn logarithm_domain(self) -> Option<Float128> {
        if self.is_nan() || (self.is_sign_negative() && !self.is_zero()) {
            return Some(Float128::NAN);
        }
        if self.is_zero() {
            return Some(Float128::NEGATIVE_INFINITY);
        }
        self.is_infinite().then_some(Float128::INFINITY)
    }

    /// The base-2 logarithm, correctly rounded.
    pub fn log2(self) -> Float128 {
        if let Some(result) = self.logarithm_domain() {
            return result;
        }
        let exact = Evaluation::power_of_two(self).map(|k| Evaluation::integer(k < 0, k.unsigned_abs()));
        Evaluation::logarithm(self, exact, ReferenceConstants::ln_two)
    }

    /// The base-10 logarithm, correctly rounded.
    pub fn log10(self) -> Float128 {
        if let Some(result) = self.logarithm_domain() {
            return result;
        }
        let exact = Evaluation::power_of_ten(self).map(|k| Evaluation::integer(false, k));
        Evaluation::logarithm(self, exact, ReferenceConstants::ln_ten)
    }
}

impl Float128 {
    /// `self` raised to `exponent`, correctly rounded, with the special cases of C's `pow` (and
    /// Rust's `powf`): `x^0 = 1` and `1^y = 1` even for NaN, a negative base with a non-integer
    /// exponent is NaN (H.2 rule 7), signed zeros and infinities by IEEE 754 section 9.2.1.
    pub fn powf(self, exponent: Float128) -> Float128 {
        if exponent.is_zero() || self == Float128::ONE {
            return Float128::ONE;
        }
        if self.is_nan() || exponent.is_nan() {
            return Float128::NAN;
        }
        let parity = exponent.integer_parity();
        let odd = parity == Some(true);
        let negative_result = self.is_sign_negative() && odd;
        if self.is_zero() || self.is_infinite() || exponent.is_infinite() {
            return self.power_of_extreme(exponent, odd, negative_result);
        }
        if self.is_sign_negative() && parity.is_none() {
            return Float128::NAN;
        }
        let magnitude = self.abs();
        let exact = ExactPower::of(magnitude, exponent);
        let result = Evaluation::rounded(exact, |precision| {
            let logarithm = ElementaryFunctions::ln(&Evaluation::point(magnitude, precision)?)?;
            ElementaryFunctions::exp(&logarithm.multiply(&Evaluation::point(exponent, precision)?))
        });
        if negative_result { -result } else { result }
    }

    /// `self^exponent` when the base is a zero or an infinity or the exponent is infinite.
    fn power_of_extreme(self, exponent: Float128, odd: bool, negative_result: bool) -> Float128 {
        let exponent_negative = exponent.is_sign_negative();
        if self.is_zero() {
            let magnitude = if exponent_negative { Float128::INFINITY } else { Float128::ZERO };
            return if negative_result { -magnitude } else { magnitude };
        }
        if self.is_infinite() {
            let magnitude = if exponent_negative { Float128::ZERO } else { Float128::INFINITY };
            return if self.is_sign_negative() && odd { -magnitude } else { magnitude };
        }
        let size = self.abs();
        if size == Float128::ONE {
            return Float128::ONE;
        }
        let grows = (size > Float128::ONE) != exponent_negative;
        if grows { Float128::INFINITY } else { Float128::ZERO }
    }

    /// `self` raised to an `i32`, correctly rounded; the same values as `powf` of that integer.
    pub fn powi(self, exponent: i32) -> Float128 {
        self.powf(Evaluation::integer(exponent < 0, u64::from(exponent.unsigned_abs())))
    }
}

impl Float128 {
    /// The sine, correctly rounded (NaN for an infinity).
    pub fn sin(self) -> Float128 {
        if self.is_nan() || self.is_infinite() {
            return Float128::NAN;
        }
        if self.is_zero() {
            return self;
        }
        Evaluation::rounded(None, |precision| {
            let (quadrant, sine, cosine) = Evaluation::circle(self, precision)?;
            Some(match quadrant {
                0 => sine,
                1 => cosine,
                2 => sine.negated(),
                _ => cosine.negated(),
            })
        })
    }

    /// The cosine, correctly rounded (NaN for an infinity).
    pub fn cos(self) -> Float128 {
        if self.is_nan() || self.is_infinite() {
            return Float128::NAN;
        }
        if self.is_zero() {
            return Float128::ONE;
        }
        Evaluation::rounded(None, |precision| {
            let (quadrant, sine, cosine) = Evaluation::circle(self, precision)?;
            Some(match quadrant {
                0 => cosine,
                1 => sine.negated(),
                2 => cosine.negated(),
                _ => sine,
            })
        })
    }

    /// The tangent, correctly rounded (NaN for an infinity).
    pub fn tan(self) -> Float128 {
        if self.is_nan() || self.is_infinite() {
            return Float128::NAN;
        }
        if self.is_zero() {
            return self;
        }
        Evaluation::rounded(None, |precision| {
            let (quadrant, sine, cosine) = Evaluation::circle(self, precision)?;
            if quadrant % 2 == 0 { sine.divide(&cosine) } else { Some(cosine.divide(&sine)?.negated()) }
        })
    }
}

impl Float128 {
    /// The arcsine, correctly rounded (NaN outside `[-1, 1]`): `2 atan(x / (1 + sqrt(1 - x^2)))`.
    pub fn asin(self) -> Float128 {
        if self.is_nan() || self.abs() > Float128::ONE {
            return Float128::NAN;
        }
        if self.is_zero() {
            return self;
        }
        let negative = self.is_sign_negative();
        let result = Evaluation::rounded(None, |precision| {
            if self.abs() == Float128::ONE {
                return Some(Evaluation::half_pi(precision));
            }
            let x = Evaluation::point(self.abs(), precision)?;
            let one = Interval::integer(false, 1, precision + Evaluation::GUARD_BITS);
            // 1 - x^2 as (1 - x)(1 + x): both factors are exact for a binary128 x.
            let root = one.subtract(&x).multiply(&one.add(&x)).square_root()?;
            Some(ElementaryFunctions::atan(&x.divide(&one.add(&root))?)?.scaled(1))
        });
        if negative { -result } else { result }
    }

    /// The arccosine, correctly rounded (NaN outside `[-1, 1]`): `2 atan(sqrt((1 - x) / (1 + x)))`.
    pub fn acos(self) -> Float128 {
        if self.is_nan() || self.abs() > Float128::ONE {
            return Float128::NAN;
        }
        if self == Float128::ONE {
            return Float128::ZERO;
        }
        Evaluation::rounded(None, |precision| {
            if self == -Float128::ONE {
                return Some(Evaluation::pi(precision));
            }
            let x = Evaluation::point(self, precision)?;
            let one = Interval::integer(false, 1, precision + Evaluation::GUARD_BITS);
            let ratio = one.subtract(&x).divide(&one.add(&x))?;
            Some(ElementaryFunctions::atan(&ratio.square_root()?)?.scaled(1))
        })
    }

    /// The arctangent, correctly rounded.
    pub fn atan(self) -> Float128 {
        if self.is_nan() {
            return Float128::NAN;
        }
        if self.is_zero() {
            return self;
        }
        let negative = self.is_sign_negative();
        let result = Evaluation::rounded(None, |precision| {
            if self.is_infinite() {
                return Some(Evaluation::half_pi(precision));
            }
            ElementaryFunctions::atan(&Evaluation::point(self.abs(), precision)?)
        });
        if negative { -result } else { result }
    }

    /// `self.atan2(x)`: the angle of the point `(x, self)` from `-pi` to `pi` (H.2 rule 8), with the
    /// signed zeros and infinities of IEEE 754 section 9.2.1.
    pub fn atan2(self, x: Float128) -> Float128 {
        if self.is_nan() || x.is_nan() {
            return Float128::NAN;
        }
        let negative = self.is_sign_negative();
        let signed = |magnitude: Float128| if negative { -magnitude } else { magnitude };
        let left = x.is_sign_negative();
        if self.is_zero() {
            return if left { signed(Evaluation::rounded(None, |precision| Some(Evaluation::pi(precision)))) } else { self };
        }
        if self.is_infinite() {
            let angle = Evaluation::rounded(None, |precision| {
                let pi = Evaluation::pi(precision);
                Some(match (x.is_infinite(), left) {
                    (false, _) => pi.scaled(-1),
                    (true, false) => pi.scaled(-2),
                    (true, true) => pi.scaled(-2).multiply(&Interval::integer(false, 3, pi.precision())),
                })
            });
            return signed(angle);
        }
        if x.is_infinite() {
            return if left { signed(Evaluation::rounded(None, |precision| Some(Evaluation::pi(precision)))) } else { signed(Float128::ZERO) };
        }
        if x.is_zero() {
            return signed(Evaluation::rounded(None, |precision| Some(Evaluation::half_pi(precision))));
        }
        let result = Evaluation::rounded(None, |precision| {
            let quotient = Evaluation::point(self.abs(), precision)?.divide(&Evaluation::point(x.abs(), precision)?)?;
            let angle = ElementaryFunctions::atan(&quotient)?;
            Some(if left { Evaluation::pi(precision).subtract(&angle) } else { angle })
        });
        signed(result)
    }
}

impl Float128 {
    /// The magnitude beyond which `sinh`, `cosh` and `tanh` have overflowed or saturated.
    const HYPERBOLIC_LIMIT: u64 = 12_000;

    /// The hyperbolic sine, correctly rounded.
    pub fn sinh(self) -> Float128 {
        if self.is_nan() || self.is_zero() || self.is_infinite() {
            return self;
        }
        let negative = self.is_sign_negative();
        let result = if self.abs() > Evaluation::integer(false, Self::HYPERBOLIC_LIMIT) {
            Float128::INFINITY
        } else {
            Evaluation::rounded(None, |precision| Some(Evaluation::hyperbolic(self.abs(), precision)?.0))
        };
        if negative { -result } else { result }
    }

    /// The hyperbolic cosine, correctly rounded.
    pub fn cosh(self) -> Float128 {
        if self.is_nan() {
            return self;
        }
        if self.is_zero() {
            return Float128::ONE;
        }
        if self.is_infinite() || self.abs() > Evaluation::integer(false, Self::HYPERBOLIC_LIMIT) {
            return Float128::INFINITY;
        }
        Evaluation::rounded(None, |precision| Some(Evaluation::hyperbolic(self.abs(), precision)?.1))
    }

    /// The hyperbolic tangent, correctly rounded (`+-1` once it saturates).
    pub fn tanh(self) -> Float128 {
        if self.is_nan() || self.is_zero() {
            return self;
        }
        let negative = self.is_sign_negative();
        let result = if self.is_infinite() || self.abs() > Evaluation::integer(false, Self::HYPERBOLIC_LIMIT) {
            Float128::ONE
        } else {
            Evaluation::rounded(None, |precision| {
                let (sine, cosine) = Evaluation::hyperbolic(self.abs(), precision)?;
                sine.divide(&cosine)
            })
        };
        if negative { -result } else { result }
    }
}
