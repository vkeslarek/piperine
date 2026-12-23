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
    /// A row of H.2 with no argument that gives a float; `None` for any other row.
    fn unary(self, method: CalleeMethod) -> Option<Self>;
    /// A row of H.2 with one argument of the type that gives a float; `None` for any other row.
    fn binary(self, method: CalleeMethod, other: Self) -> Option<Self>;
    /// A row of H.2 with two arguments of the type that gives a float (`mul_add`); `None` for any other row.
    fn ternary(self, method: CalleeMethod, first: Self, second: Self) -> Option<Self>;
    /// `self.powi(exponent)`.
    fn power_integer(self, exponent: i32) -> Self;
    /// `self.clamp(lowest, highest)`; `None` for crossed or NaN bounds (a panic, §1 rule 11).
    fn clamp(self, lowest: Self, highest: Self) -> Option<Self>;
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
    fn from_pattern(pattern: u128) -> f32 {
        f32::from_bits(pattern as u32)
    }
    fn pattern(self) -> u128 {
        u128::from(self.to_bits())
    }
    fn unary(self, method: CalleeMethod) -> Option<f32> {
        Some(match method {
            CalleeMethod::Abs => self.abs(),
            CalleeMethod::Sqrt => self.sqrt(),
            CalleeMethod::Exp => self.exp(),
            CalleeMethod::Ln => self.ln(),
            CalleeMethod::Log10 => self.log10(),
            CalleeMethod::Log2 => self.log2(),
            CalleeMethod::Sin => self.sin(),
            CalleeMethod::Cos => self.cos(),
            CalleeMethod::Tan => self.tan(),
            CalleeMethod::Asin => self.asin(),
            CalleeMethod::Acos => self.acos(),
            CalleeMethod::Atan => self.atan(),
            CalleeMethod::Sinh => self.sinh(),
            CalleeMethod::Cosh => self.cosh(),
            CalleeMethod::Tanh => self.tanh(),
            CalleeMethod::Floor => self.floor(),
            CalleeMethod::Ceil => self.ceil(),
            CalleeMethod::Round => self.round(),
            CalleeMethod::Trunc => self.trunc(),
            CalleeMethod::Fract => self.fract(),
            CalleeMethod::Signum => self.signum(),
            CalleeMethod::ToDegrees => self.to_degrees(),
            CalleeMethod::ToRadians => self.to_radians(),
            CalleeMethod::Cbrt => self.cbrt(),
            CalleeMethod::ExpM1 => self.exp_m1(),
            CalleeMethod::Ln1p => self.ln_1p(),
            _ => return None,
        })
    }
    fn binary(self, method: CalleeMethod, other: f32) -> Option<f32> {
        Some(match method {
            CalleeMethod::Powf => self.powf(other),
            CalleeMethod::Atan2 => self.atan2(other),
            CalleeMethod::Min => NativeFloats::minimum_f32(self, other),
            CalleeMethod::Max => NativeFloats::maximum_f32(self, other),
            CalleeMethod::RemEuclid => self.rem_euclid(other),
            CalleeMethod::Hypot => self.hypot(other),
            CalleeMethod::Copysign => self.copysign(other),
            CalleeMethod::DivEuclid => NativeFloats::div_euclid_f32(self, other),
            _ => return None,
        })
    }
    fn ternary(self, method: CalleeMethod, first: f32, second: f32) -> Option<f32> {
        match method {
            CalleeMethod::MulAdd => Some(self.mul_add(first, second)),
            _ => None,
        }
    }
    fn power_integer(self, exponent: i32) -> f32 {
        self.powi(exponent)
    }
    fn clamp(self, lowest: f32, highest: f32) -> Option<f32> {
        (!(lowest.is_nan() || highest.is_nan() || lowest > highest)).then(|| f32::clamp(self, lowest, highest))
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
    fn from_pattern(pattern: u128) -> f64 {
        f64::from_bits(pattern as u64)
    }
    fn pattern(self) -> u128 {
        u128::from(self.to_bits())
    }
    fn unary(self, method: CalleeMethod) -> Option<f64> {
        Some(match method {
            CalleeMethod::Abs => self.abs(),
            CalleeMethod::Sqrt => self.sqrt(),
            CalleeMethod::Exp => self.exp(),
            CalleeMethod::Ln => self.ln(),
            CalleeMethod::Log10 => self.log10(),
            CalleeMethod::Log2 => self.log2(),
            CalleeMethod::Sin => self.sin(),
            CalleeMethod::Cos => self.cos(),
            CalleeMethod::Tan => self.tan(),
            CalleeMethod::Asin => self.asin(),
            CalleeMethod::Acos => self.acos(),
            CalleeMethod::Atan => self.atan(),
            CalleeMethod::Sinh => self.sinh(),
            CalleeMethod::Cosh => self.cosh(),
            CalleeMethod::Tanh => self.tanh(),
            CalleeMethod::Floor => self.floor(),
            CalleeMethod::Ceil => self.ceil(),
            CalleeMethod::Round => self.round(),
            CalleeMethod::Trunc => self.trunc(),
            CalleeMethod::Fract => self.fract(),
            CalleeMethod::Signum => self.signum(),
            CalleeMethod::ToDegrees => self.to_degrees(),
            CalleeMethod::ToRadians => self.to_radians(),
            CalleeMethod::Cbrt => self.cbrt(),
            CalleeMethod::ExpM1 => self.exp_m1(),
            CalleeMethod::Ln1p => self.ln_1p(),
            _ => return None,
        })
    }
    fn binary(self, method: CalleeMethod, other: f64) -> Option<f64> {
        Some(match method {
            CalleeMethod::Powf => self.powf(other),
            CalleeMethod::Atan2 => self.atan2(other),
            CalleeMethod::Min => NativeFloats::minimum_f64(self, other),
            CalleeMethod::Max => NativeFloats::maximum_f64(self, other),
            CalleeMethod::RemEuclid => self.rem_euclid(other),
            CalleeMethod::Hypot => self.hypot(other),
            CalleeMethod::Copysign => self.copysign(other),
            CalleeMethod::DivEuclid => NativeFloats::div_euclid_f64(self, other),
            _ => return None,
        })
    }
    fn ternary(self, method: CalleeMethod, first: f64, second: f64) -> Option<f64> {
        match method {
            CalleeMethod::MulAdd => Some(self.mul_add(first, second)),
            _ => None,
        }
    }
    fn power_integer(self, exponent: i32) -> f64 {
        self.powi(exponent)
    }
    fn clamp(self, lowest: f64, highest: f64) -> Option<f64> {
        (!(lowest.is_nan() || highest.is_nan() || lowest > highest)).then(|| f64::clamp(self, lowest, highest))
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
    fn from_pattern(pattern: u128) -> Float16 {
        Float16::from_bits(pattern as u16)
    }
    fn pattern(self) -> u128 {
        u128::from(self.to_bits())
    }
    fn unary(self, method: CalleeMethod) -> Option<Float16> {
        Some(match method {
            CalleeMethod::Abs => self.abs(),
            CalleeMethod::Sqrt => self.sqrt(),
            CalleeMethod::Exp => self.exp(),
            CalleeMethod::Ln => self.ln(),
            CalleeMethod::Log10 => self.log10(),
            CalleeMethod::Log2 => self.log2(),
            CalleeMethod::Sin => self.sin(),
            CalleeMethod::Cos => self.cos(),
            CalleeMethod::Tan => self.tan(),
            CalleeMethod::Asin => self.asin(),
            CalleeMethod::Acos => self.acos(),
            CalleeMethod::Atan => self.atan(),
            CalleeMethod::Sinh => self.sinh(),
            CalleeMethod::Cosh => self.cosh(),
            CalleeMethod::Tanh => self.tanh(),
            CalleeMethod::Floor => self.floor(),
            CalleeMethod::Ceil => self.ceil(),
            CalleeMethod::Round => self.round(),
            CalleeMethod::Trunc => self.trunc(),
            CalleeMethod::Fract => self.fract(),
            CalleeMethod::Signum => self.signum(),
            CalleeMethod::ToDegrees => self.to_degrees(),
            CalleeMethod::ToRadians => self.to_radians(),
            CalleeMethod::Cbrt => self.cbrt(),
            CalleeMethod::ExpM1 => self.exp_m1(),
            CalleeMethod::Ln1p => self.ln_1p(),
            _ => return None,
        })
    }
    fn binary(self, method: CalleeMethod, other: Float16) -> Option<Float16> {
        Some(match method {
            CalleeMethod::Powf => self.powf(other),
            CalleeMethod::Atan2 => self.atan2(other),
            CalleeMethod::Min => self.min(other),
            CalleeMethod::Max => self.max(other),
            CalleeMethod::RemEuclid => self.rem_euclid(other),
            CalleeMethod::Hypot => self.hypot(other),
            CalleeMethod::Copysign => self.copysign(other),
            CalleeMethod::DivEuclid => self.div_euclid(other),
            _ => return None,
        })
    }
    fn ternary(self, method: CalleeMethod, first: Float16, second: Float16) -> Option<Float16> {
        match method {
            CalleeMethod::MulAdd => Some(self.mul_add(first, second)),
            _ => None,
        }
    }
    fn power_integer(self, exponent: i32) -> Float16 {
        self.powi(exponent)
    }
    fn clamp(self, lowest: Float16, highest: Float16) -> Option<Float16> {
        self.clamp_checked(lowest, highest)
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
    fn from_pattern(pattern: u128) -> Float128 {
        Float128::from_bits(pattern)
    }
    fn pattern(self) -> u128 {
        self.to_bits()
    }
    fn unary(self, method: CalleeMethod) -> Option<Float128> {
        Some(match method {
            CalleeMethod::Abs => self.abs(),
            CalleeMethod::Sqrt => self.sqrt(),
            CalleeMethod::Exp => self.exp(),
            CalleeMethod::Ln => self.ln(),
            CalleeMethod::Log10 => self.log10(),
            CalleeMethod::Log2 => self.log2(),
            CalleeMethod::Sin => self.sin(),
            CalleeMethod::Cos => self.cos(),
            CalleeMethod::Tan => self.tan(),
            CalleeMethod::Asin => self.asin(),
            CalleeMethod::Acos => self.acos(),
            CalleeMethod::Atan => self.atan(),
            CalleeMethod::Sinh => self.sinh(),
            CalleeMethod::Cosh => self.cosh(),
            CalleeMethod::Tanh => self.tanh(),
            CalleeMethod::Floor => self.floor(),
            CalleeMethod::Ceil => self.ceil(),
            CalleeMethod::Round => self.round(),
            CalleeMethod::Trunc => self.trunc(),
            CalleeMethod::Fract => self.fract(),
            CalleeMethod::Signum => self.signum(),
            CalleeMethod::ToDegrees => self.to_degrees(),
            CalleeMethod::ToRadians => self.to_radians(),
            CalleeMethod::Cbrt => self.cbrt(),
            CalleeMethod::ExpM1 => self.exp_m1(),
            CalleeMethod::Ln1p => self.ln_1p(),
            _ => return None,
        })
    }
    fn binary(self, method: CalleeMethod, other: Float128) -> Option<Float128> {
        Some(match method {
            CalleeMethod::Powf => self.powf(other),
            CalleeMethod::Atan2 => self.atan2(other),
            CalleeMethod::Min => self.min(other),
            CalleeMethod::Max => self.max(other),
            CalleeMethod::RemEuclid => self.rem_euclid(other),
            CalleeMethod::Hypot => self.hypot(other),
            CalleeMethod::Copysign => self.copysign(other),
            CalleeMethod::DivEuclid => self.div_euclid(other),
            _ => return None,
        })
    }
    fn ternary(self, method: CalleeMethod, first: Float128, second: Float128) -> Option<Float128> {
        match method {
            CalleeMethod::MulAdd => Some(self.mul_add(first, second)),
            _ => None,
        }
    }
    fn power_integer(self, exponent: i32) -> Float128 {
        self.powi(exponent)
    }
    fn clamp(self, lowest: Float128, highest: Float128) -> Option<Float128> {
        self.clamp_checked(lowest, highest)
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
