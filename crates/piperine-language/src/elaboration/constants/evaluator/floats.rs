//! The floats of the const evaluator: `f64` and `f32` (Rust's own, the platform's routines the generated code calls), `f16` and
//! `f128` (`piperine-numbers`, the library the generated code embeds). One trait states the operations Appendix H.2 gives a
//! float, so the evaluator's dispatch over the four formats is one generic function (`float_row`, Appendix C.2.4) and each
//! implementation is a list of one-line calls to the type's own methods.

use std::ops::{Add, Div, Mul, Neg, Rem, Sub};

use piperine_numbers::arithmetic::NativeFloats;
use piperine_numbers::half::Float16;
use piperine_numbers::quad::Float128;

use piperine_ir::{IrReal, TypeConstant};

use crate::types::CalleeMethod;

/// An IEEE 754 binary float the evaluator folds: `f64`, `f32`, `f16` or `f128`.
pub(in crate::elaboration) trait Ieee754: Copy + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Div<Output = Self> + Rem<Output = Self> + Neg<Output = Self> + PartialOrd {
    /// The value of a bit pattern of the format.
    fn from_pattern(pattern: u128) -> Self;
    /// The bit pattern.
    fn pattern(self) -> u128;
    /// `abs`.
    const ABS: fn(Self) -> Self;
    /// `sqrt`.
    const SQRT: fn(Self) -> Self;
    /// `exp`.
    const EXP: fn(Self) -> Self;
    /// `ln`.
    const LN: fn(Self) -> Self;
    /// `log10`.
    const LOG10: fn(Self) -> Self;
    /// `log2`.
    const LOG2: fn(Self) -> Self;
    /// `sin`.
    const SIN: fn(Self) -> Self;
    /// `cos`.
    const COS: fn(Self) -> Self;
    /// `tan`.
    const TAN: fn(Self) -> Self;
    /// `asin`.
    const ASIN: fn(Self) -> Self;
    /// `acos`.
    const ACOS: fn(Self) -> Self;
    /// `atan`.
    const ATAN: fn(Self) -> Self;
    /// `sinh`.
    const SINH: fn(Self) -> Self;
    /// `cosh`.
    const COSH: fn(Self) -> Self;
    /// `tanh`.
    const TANH: fn(Self) -> Self;
    /// `floor`.
    const FLOOR: fn(Self) -> Self;
    /// `ceil`.
    const CEIL: fn(Self) -> Self;
    /// `round`.
    const ROUND: fn(Self) -> Self;
    /// `trunc`.
    const TRUNC: fn(Self) -> Self;
    /// `fract`.
    const FRACT: fn(Self) -> Self;
    /// `signum`.
    const SIGNUM: fn(Self) -> Self;
    /// `to_degrees`.
    const TO_DEGREES: fn(Self) -> Self;
    /// `to_radians`.
    const TO_RADIANS: fn(Self) -> Self;
    /// `cbrt`.
    const CBRT: fn(Self) -> Self;
    /// `exp_m1`.
    const EXP_M1: fn(Self) -> Self;
    /// `ln_1p`.
    const LN_ONE_PLUS: fn(Self) -> Self;
    /// `powf`.
    const POWF: fn(Self, Self) -> Self;
    /// `atan2`.
    const ATAN2: fn(Self, Self) -> Self;
    /// `min`: the smaller of the two.
    const SMALLER: fn(Self, Self) -> Self;
    /// `max`: the larger of the two.
    const LARGER: fn(Self, Self) -> Self;
    /// `rem_euclid`.
    const REM_EUCLID: fn(Self, Self) -> Self;
    /// `hypot`.
    const HYPOT: fn(Self, Self) -> Self;
    /// `copysign`.
    const COPYSIGN: fn(Self, Self) -> Self;
    /// `div_euclid`.
    const DIV_EUCLID: fn(Self, Self) -> Self;
    /// `mul_add`.
    const MUL_ADD: fn(Self, Self, Self) -> Self;
    /// A row of H.2 with no argument that gives a float; `None` for any other row.
    fn unary(self, method: CalleeMethod) -> Option<Self> {
        let operation = match method {
            CalleeMethod::Abs => Self::ABS,
            CalleeMethod::Sqrt => Self::SQRT,
            CalleeMethod::Exp => Self::EXP,
            CalleeMethod::Ln => Self::LN,
            CalleeMethod::Log10 => Self::LOG10,
            CalleeMethod::Log2 => Self::LOG2,
            CalleeMethod::Sin => Self::SIN,
            CalleeMethod::Cos => Self::COS,
            CalleeMethod::Tan => Self::TAN,
            CalleeMethod::Asin => Self::ASIN,
            CalleeMethod::Acos => Self::ACOS,
            CalleeMethod::Atan => Self::ATAN,
            CalleeMethod::Sinh => Self::SINH,
            CalleeMethod::Cosh => Self::COSH,
            CalleeMethod::Tanh => Self::TANH,
            CalleeMethod::Floor => Self::FLOOR,
            CalleeMethod::Ceil => Self::CEIL,
            CalleeMethod::Round => Self::ROUND,
            CalleeMethod::Trunc => Self::TRUNC,
            CalleeMethod::Fract => Self::FRACT,
            CalleeMethod::Signum => Self::SIGNUM,
            CalleeMethod::ToDegrees => Self::TO_DEGREES,
            CalleeMethod::ToRadians => Self::TO_RADIANS,
            CalleeMethod::Cbrt => Self::CBRT,
            CalleeMethod::ExpM1 => Self::EXP_M1,
            CalleeMethod::Ln1p => Self::LN_ONE_PLUS,
            _ => return None,
        };
        Some(operation(self))
    }
    /// A row of H.2 with one argument of the type that gives a float; `None` for any other row.
    fn binary(self, method: CalleeMethod, other: Self) -> Option<Self> {
        let operation = match method {
            CalleeMethod::Powf => Self::POWF,
            CalleeMethod::Atan2 => Self::ATAN2,
            CalleeMethod::Min => Self::SMALLER,
            CalleeMethod::Max => Self::LARGER,
            CalleeMethod::RemEuclid => Self::REM_EUCLID,
            CalleeMethod::Hypot => Self::HYPOT,
            CalleeMethod::Copysign => Self::COPYSIGN,
            CalleeMethod::DivEuclid => Self::DIV_EUCLID,
            _ => return None,
        };
        Some(operation(self, other))
    }
    /// A row of H.2 with two arguments of the type that gives a float (`mul_add`); `None` for any other row.
    fn ternary(self, method: CalleeMethod, first: Self, second: Self) -> Option<Self> {
        match method {
            CalleeMethod::MulAdd => Some(Self::MUL_ADD(self, first, second)),
            _ => None,
        }
    }
    /// `self.powi(exponent)`.
    fn power_integer(self, exponent: i32) -> Self;
    /// `self.clamp(lowest, highest)`; `None` for crossed or NaN bounds (a panic, §1 rule 11).
    fn clamp(self, lowest: Self, highest: Self) -> Option<Self>;
    /// The value as a panic of the run names it (the runtime's `clamp`).
    fn shown(self) -> String;
    /// Whether the value is NaN.
    fn is_nan(self) -> bool;
    /// Whether the value is finite.
    fn is_finite(self) -> bool;
    /// Whether the value is infinite.
    fn is_infinite(self) -> bool;
    /// The value as the evaluator holds it: the bit pattern of the format, which an `f64` holds as its `IrReal`.
    fn constant(self) -> TypeConstant {
        TypeConstant::FloatBits(self.pattern())
    }
}

impl Ieee754 for f32 {
    const ABS: fn(f32) -> f32 = f32::abs;
    const SQRT: fn(f32) -> f32 = f32::sqrt;
    const EXP: fn(f32) -> f32 = f32::exp;
    const LN: fn(f32) -> f32 = f32::ln;
    const LOG10: fn(f32) -> f32 = f32::log10;
    const LOG2: fn(f32) -> f32 = f32::log2;
    const SIN: fn(f32) -> f32 = f32::sin;
    const COS: fn(f32) -> f32 = f32::cos;
    const TAN: fn(f32) -> f32 = f32::tan;
    const ASIN: fn(f32) -> f32 = f32::asin;
    const ACOS: fn(f32) -> f32 = f32::acos;
    const ATAN: fn(f32) -> f32 = f32::atan;
    const SINH: fn(f32) -> f32 = f32::sinh;
    const COSH: fn(f32) -> f32 = f32::cosh;
    const TANH: fn(f32) -> f32 = f32::tanh;
    const FLOOR: fn(f32) -> f32 = f32::floor;
    const CEIL: fn(f32) -> f32 = f32::ceil;
    const ROUND: fn(f32) -> f32 = f32::round;
    const TRUNC: fn(f32) -> f32 = f32::trunc;
    const FRACT: fn(f32) -> f32 = f32::fract;
    const SIGNUM: fn(f32) -> f32 = f32::signum;
    const TO_DEGREES: fn(f32) -> f32 = f32::to_degrees;
    const TO_RADIANS: fn(f32) -> f32 = f32::to_radians;
    const CBRT: fn(f32) -> f32 = f32::cbrt;
    const EXP_M1: fn(f32) -> f32 = f32::exp_m1;
    const LN_ONE_PLUS: fn(f32) -> f32 = f32::ln_1p;
    const POWF: fn(f32, f32) -> f32 = f32::powf;
    const ATAN2: fn(f32, f32) -> f32 = f32::atan2;
    const SMALLER: fn(f32, f32) -> f32 = NativeFloats::minimum_f32;
    const LARGER: fn(f32, f32) -> f32 = NativeFloats::maximum_f32;
    const REM_EUCLID: fn(f32, f32) -> f32 = f32::rem_euclid;
    const HYPOT: fn(f32, f32) -> f32 = f32::hypot;
    const COPYSIGN: fn(f32, f32) -> f32 = f32::copysign;
    const DIV_EUCLID: fn(f32, f32) -> f32 = NativeFloats::div_euclid_f32;
    const MUL_ADD: fn(f32, f32, f32) -> f32 = f32::mul_add;
    fn from_pattern(pattern: u128) -> f32 {
        f32::from_bits(pattern as u32)
    }
    fn pattern(self) -> u128 {
        u128::from(self.to_bits())
    }
    fn power_integer(self, exponent: i32) -> f32 {
        self.powi(exponent)
    }
    fn clamp(self, lowest: f32, highest: f32) -> Option<f32> {
        (!(lowest.is_nan() || highest.is_nan() || lowest > highest)).then(|| f32::clamp(self, lowest, highest))
    }
    fn shown(self) -> String {
        format!("{self:?}")
    }
    fn is_nan(self) -> bool {
        f32::is_nan(self)
    }
    fn is_finite(self) -> bool {
        f32::is_finite(self)
    }
    fn is_infinite(self) -> bool {
        f32::is_infinite(self)
    }
}

impl Ieee754 for f64 {
    const ABS: fn(f64) -> f64 = f64::abs;
    const SQRT: fn(f64) -> f64 = f64::sqrt;
    const EXP: fn(f64) -> f64 = f64::exp;
    const LN: fn(f64) -> f64 = f64::ln;
    const LOG10: fn(f64) -> f64 = f64::log10;
    const LOG2: fn(f64) -> f64 = f64::log2;
    const SIN: fn(f64) -> f64 = f64::sin;
    const COS: fn(f64) -> f64 = f64::cos;
    const TAN: fn(f64) -> f64 = f64::tan;
    const ASIN: fn(f64) -> f64 = f64::asin;
    const ACOS: fn(f64) -> f64 = f64::acos;
    const ATAN: fn(f64) -> f64 = f64::atan;
    const SINH: fn(f64) -> f64 = f64::sinh;
    const COSH: fn(f64) -> f64 = f64::cosh;
    const TANH: fn(f64) -> f64 = f64::tanh;
    const FLOOR: fn(f64) -> f64 = f64::floor;
    const CEIL: fn(f64) -> f64 = f64::ceil;
    const ROUND: fn(f64) -> f64 = f64::round;
    const TRUNC: fn(f64) -> f64 = f64::trunc;
    const FRACT: fn(f64) -> f64 = f64::fract;
    const SIGNUM: fn(f64) -> f64 = f64::signum;
    const TO_DEGREES: fn(f64) -> f64 = f64::to_degrees;
    const TO_RADIANS: fn(f64) -> f64 = f64::to_radians;
    const CBRT: fn(f64) -> f64 = f64::cbrt;
    const EXP_M1: fn(f64) -> f64 = f64::exp_m1;
    const LN_ONE_PLUS: fn(f64) -> f64 = f64::ln_1p;
    const POWF: fn(f64, f64) -> f64 = f64::powf;
    const ATAN2: fn(f64, f64) -> f64 = f64::atan2;
    const SMALLER: fn(f64, f64) -> f64 = NativeFloats::minimum_f64;
    const LARGER: fn(f64, f64) -> f64 = NativeFloats::maximum_f64;
    const REM_EUCLID: fn(f64, f64) -> f64 = f64::rem_euclid;
    const HYPOT: fn(f64, f64) -> f64 = f64::hypot;
    const COPYSIGN: fn(f64, f64) -> f64 = f64::copysign;
    const DIV_EUCLID: fn(f64, f64) -> f64 = NativeFloats::div_euclid_f64;
    const MUL_ADD: fn(f64, f64, f64) -> f64 = f64::mul_add;
    fn from_pattern(pattern: u128) -> f64 {
        f64::from_bits(pattern as u64)
    }
    fn pattern(self) -> u128 {
        u128::from(self.to_bits())
    }
    fn power_integer(self, exponent: i32) -> f64 {
        self.powi(exponent)
    }
    fn clamp(self, lowest: f64, highest: f64) -> Option<f64> {
        (!(lowest.is_nan() || highest.is_nan() || lowest > highest)).then(|| f64::clamp(self, lowest, highest))
    }
    fn shown(self) -> String {
        format!("{self:?}")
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
    fn constant(self) -> TypeConstant {
        TypeConstant::Real(IrReal::new(self))
    }
}

impl Ieee754 for Float16 {
    const ABS: fn(Float16) -> Float16 = Float16::abs;
    const SQRT: fn(Float16) -> Float16 = Float16::sqrt;
    const EXP: fn(Float16) -> Float16 = Float16::exp;
    const LN: fn(Float16) -> Float16 = Float16::ln;
    const LOG10: fn(Float16) -> Float16 = Float16::log10;
    const LOG2: fn(Float16) -> Float16 = Float16::log2;
    const SIN: fn(Float16) -> Float16 = Float16::sin;
    const COS: fn(Float16) -> Float16 = Float16::cos;
    const TAN: fn(Float16) -> Float16 = Float16::tan;
    const ASIN: fn(Float16) -> Float16 = Float16::asin;
    const ACOS: fn(Float16) -> Float16 = Float16::acos;
    const ATAN: fn(Float16) -> Float16 = Float16::atan;
    const SINH: fn(Float16) -> Float16 = Float16::sinh;
    const COSH: fn(Float16) -> Float16 = Float16::cosh;
    const TANH: fn(Float16) -> Float16 = Float16::tanh;
    const FLOOR: fn(Float16) -> Float16 = Float16::floor;
    const CEIL: fn(Float16) -> Float16 = Float16::ceil;
    const ROUND: fn(Float16) -> Float16 = Float16::round;
    const TRUNC: fn(Float16) -> Float16 = Float16::trunc;
    const FRACT: fn(Float16) -> Float16 = Float16::fract;
    const SIGNUM: fn(Float16) -> Float16 = Float16::signum;
    const TO_DEGREES: fn(Float16) -> Float16 = Float16::to_degrees;
    const TO_RADIANS: fn(Float16) -> Float16 = Float16::to_radians;
    const CBRT: fn(Float16) -> Float16 = Float16::cbrt;
    const EXP_M1: fn(Float16) -> Float16 = Float16::exp_m1;
    const LN_ONE_PLUS: fn(Float16) -> Float16 = Float16::ln_1p;
    const POWF: fn(Float16, Float16) -> Float16 = Float16::powf;
    const ATAN2: fn(Float16, Float16) -> Float16 = Float16::atan2;
    const SMALLER: fn(Float16, Float16) -> Float16 = Float16::min;
    const LARGER: fn(Float16, Float16) -> Float16 = Float16::max;
    const REM_EUCLID: fn(Float16, Float16) -> Float16 = Float16::rem_euclid;
    const HYPOT: fn(Float16, Float16) -> Float16 = Float16::hypot;
    const COPYSIGN: fn(Float16, Float16) -> Float16 = Float16::copysign;
    const DIV_EUCLID: fn(Float16, Float16) -> Float16 = Float16::div_euclid;
    const MUL_ADD: fn(Float16, Float16, Float16) -> Float16 = Float16::mul_add;
    fn from_pattern(pattern: u128) -> Float16 {
        Float16::from_bits(pattern as u16)
    }
    fn pattern(self) -> u128 {
        u128::from(self.to_bits())
    }
    fn power_integer(self, exponent: i32) -> Float16 {
        self.powi(exponent)
    }
    fn clamp(self, lowest: Float16, highest: Float16) -> Option<Float16> {
        self.clamp_checked(lowest, highest)
    }
    fn shown(self) -> String {
        format!("{:?}", self.to_f32())
    }
    fn is_nan(self) -> bool {
        Float16::is_nan(self)
    }
    fn is_finite(self) -> bool {
        Float16::is_finite(self)
    }
    fn is_infinite(self) -> bool {
        Float16::is_infinite(self)
    }
}

impl Ieee754 for Float128 {
    const ABS: fn(Float128) -> Float128 = Float128::abs;
    const SQRT: fn(Float128) -> Float128 = Float128::sqrt;
    const EXP: fn(Float128) -> Float128 = Float128::exp;
    const LN: fn(Float128) -> Float128 = Float128::ln;
    const LOG10: fn(Float128) -> Float128 = Float128::log10;
    const LOG2: fn(Float128) -> Float128 = Float128::log2;
    const SIN: fn(Float128) -> Float128 = Float128::sin;
    const COS: fn(Float128) -> Float128 = Float128::cos;
    const TAN: fn(Float128) -> Float128 = Float128::tan;
    const ASIN: fn(Float128) -> Float128 = Float128::asin;
    const ACOS: fn(Float128) -> Float128 = Float128::acos;
    const ATAN: fn(Float128) -> Float128 = Float128::atan;
    const SINH: fn(Float128) -> Float128 = Float128::sinh;
    const COSH: fn(Float128) -> Float128 = Float128::cosh;
    const TANH: fn(Float128) -> Float128 = Float128::tanh;
    const FLOOR: fn(Float128) -> Float128 = Float128::floor;
    const CEIL: fn(Float128) -> Float128 = Float128::ceil;
    const ROUND: fn(Float128) -> Float128 = Float128::round;
    const TRUNC: fn(Float128) -> Float128 = Float128::trunc;
    const FRACT: fn(Float128) -> Float128 = Float128::fract;
    const SIGNUM: fn(Float128) -> Float128 = Float128::signum;
    const TO_DEGREES: fn(Float128) -> Float128 = Float128::to_degrees;
    const TO_RADIANS: fn(Float128) -> Float128 = Float128::to_radians;
    const CBRT: fn(Float128) -> Float128 = Float128::cbrt;
    const EXP_M1: fn(Float128) -> Float128 = Float128::exp_m1;
    const LN_ONE_PLUS: fn(Float128) -> Float128 = Float128::ln_1p;
    const POWF: fn(Float128, Float128) -> Float128 = Float128::powf;
    const ATAN2: fn(Float128, Float128) -> Float128 = Float128::atan2;
    const SMALLER: fn(Float128, Float128) -> Float128 = Float128::min;
    const LARGER: fn(Float128, Float128) -> Float128 = Float128::max;
    const REM_EUCLID: fn(Float128, Float128) -> Float128 = Float128::rem_euclid;
    const HYPOT: fn(Float128, Float128) -> Float128 = Float128::hypot;
    const COPYSIGN: fn(Float128, Float128) -> Float128 = Float128::copysign;
    const DIV_EUCLID: fn(Float128, Float128) -> Float128 = Float128::div_euclid;
    const MUL_ADD: fn(Float128, Float128, Float128) -> Float128 = Float128::mul_add;
    fn from_pattern(pattern: u128) -> Float128 {
        Float128::from_bits(pattern)
    }
    fn pattern(self) -> u128 {
        self.to_bits()
    }
    fn power_integer(self, exponent: i32) -> Float128 {
        self.powi(exponent)
    }
    fn clamp(self, lowest: Float128, highest: Float128) -> Option<Float128> {
        self.clamp_checked(lowest, highest)
    }
    fn shown(self) -> String {
        format!("0x{:x}", self.to_bits())
    }
    fn is_nan(self) -> bool {
        Float128::is_nan(self)
    }
    fn is_finite(self) -> bool {
        Float128::is_finite(self)
    }
    fn is_infinite(self) -> bool {
        Float128::is_infinite(self)
    }
}
