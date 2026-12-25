//! The number widths as Rust (composite-values phase D): how `f32`, `f16`, `f128` and an integer
//! wider than 64 bits are spelled in generated code. `f32` is Rust's own `f32`; the others are the
//! types of the embedded numeric library (`runtime::Float16`, `runtime::Float128`, `runtime::WideUnsignedInteger<N, L>`,
//! `runtime::WideInteger<N, L>`, with `L = ceil(N/64)` limbs).

use piperine_ir::{Expression, ExpressionId, ValueMethod, ValueType};

use crate::print::expression::{ExpressionPrinter, ExpressionPiece, Precedence};
use crate::error::TranspileError;

/// The Rust spelling of the number-width types.
pub struct NumberTypes;

impl NumberTypes {
    /// The Rust type of `ty`, which is one of the number widths (`f32`, `f16`, `f128`, an integer
    /// over 64 bits); any other type is spelled as the IR spells it (callers dispatch on the
    /// number widths first).
    pub fn spelled(ty: &ValueType) -> String {
        match ty {
            ValueType::F32 => "f32".to_string(),
            ValueType::F16 => "runtime::Float16".to_string(),
            ValueType::F128 => "runtime::Float128".to_string(),
            ValueType::UnsignedInteger(width) if *width > 64 => format!("runtime::WideUnsignedInteger<{width}, {}>", width.div_ceil(64)),
            ValueType::Integer(width) if *width > 64 => format!("runtime::WideInteger<{width}, {}>", width.div_ceil(64)),
            other => other.to_string(),
        }
    }
}

/// What kind of number a value of a type is, for `as` (§1.4.5).
#[derive(Clone, Copy, PartialEq, Eq)]
enum NumberClass {
    /// `f16`, `f32`, `f64`, `f128`.
    Float,
    /// `UnsignedInteger<N>`, `Integer<N>` of any width.
    Integer,
}

impl NumberClass {
    /// The class of `ty`, `None` for a type `as` treats otherwise (a `bool`, an enum).
    fn of(ty: &ValueType) -> Option<NumberClass> {
        match ty {
            ValueType::F64 | ValueType::F32 | ValueType::F16 | ValueType::F128 => Some(NumberClass::Float),
            ValueType::UnsignedInteger(_) | ValueType::Integer(_) => Some(NumberClass::Integer),
            _ => None,
        }
    }
}

impl ExpressionPrinter<'_> {
    /// Whether `ty` is one of the number widths this file prints: `f32`, `f16`, `f128` or an
    /// integer over 64 bits.
    pub(crate) fn is_number_width(ty: &ValueType) -> bool {
        ty.is_other_float() || ty.is_wide_integer()
    }

    /// The wide integer type `ty` as the path its associated functions are called through:
    /// `runtime::WideUnsignedInteger::<200, 4>`.
    pub(super) fn wide_path(&self, ty: &ValueType, e: ExpressionId) -> Result<String, TranspileError> {
        match ty {
            ValueType::UnsignedInteger(width) if *width > 64 => Ok(format!("runtime::WideUnsignedInteger::<{width}, {}>", width.div_ceil(64))),
            ValueType::Integer(width) if *width > 64 => Ok(format!("runtime::WideInteger::<{width}, {}>", width.div_ceil(64))),
            other => Err(self.unsupported(e, &format!("a wide integer of type {other}"))),
        }
    }

    /// A literal of a number width: `Expr::FloatBits` and `Expr::Wide` by the type of their
    /// position, and an `Expr::Int` of an integer wider than 64 bits.
    pub(super) fn number_literal(&self, e: ExpressionId) -> Result<ExpressionPiece, TranspileError> {
        let ty = self.ir.expression_type(e);
        let plain = self.plain_number_literal(e, ty)?;
        let text = if self.carries_a_width(ty) { Self::held(ty, &plain) } else { plain };
        Ok(ExpressionPiece::new(text, Precedence::Atom))
    }

    /// The literal `e` of the number width `ty` as a value of the width alone.
    fn plain_number_literal(&self, e: ExpressionId, ty: &ValueType) -> Result<String, TranspileError> {
        Ok(match (self.ir.expression(e), ty) {
            (Expression::FloatBits(bits), ValueType::F32) => format!("f32::from_bits(0x{bits:x}_u32)"),
            (Expression::FloatBits(bits), ValueType::F16) => format!("runtime::Float16::from_bits(0x{bits:x}_u16)"),
            (Expression::FloatBits(bits), ValueType::F128) => format!("runtime::Float128::from_bits(0x{bits:x}_u128)"),
            (Expression::Wide(id), _) => {
                let limbs: Vec<String> = self.ir.wide(*id).limbs.iter().map(|limb| format!("0x{limb:x}_u64")).collect();
                format!("{}::from_limbs(&[{}])", self.wide_path(ty, e)?, limbs.join(", "))
            }
            (Expression::Integer(value), ValueType::UnsignedInteger(_)) => format!("{}::from_u128({value}_u128)", self.wide_path(ty, e)?),
            (Expression::Integer(value), ValueType::Integer(_)) => format!("{}::from_i128({value}_i128)", self.wide_path(ty, e)?),
            (_, other) => return Err(self.unsupported(e, &format!("a literal of type {other}"))),
        })
    }

    /// Whether a value of `ty` is a float of another width in the code of a real, `R::In<T>`, which carries a tangent (§14.2.3).
    pub(crate) fn carries_a_width(&self, ty: &ValueType) -> bool {
        !self.plain && ty.is_other_float()
    }

    /// `source`, a value of the float width `ty` with no tangent, in the code of the real `R`.
    pub(crate) fn held(ty: &ValueType, source: &str) -> String {
        format!("R::held::<{}>({source})", NumberTypes::spelled(ty))
    }

    /// The function `name` (H.2, a variant of `runtime::FloatFunction`) of `receiver`, a float of another width in the code of a real.
    pub(super) fn width_function(&self, receiver: ExpressionId, name: &str) -> Result<ExpressionPiece, TranspileError> {
        let width = NumberTypes::spelled(self.ir.expression_type(receiver));
        Ok(ExpressionPiece::new(format!("runtime::WidthReal::<{width}>::of_one({}, runtime::FloatFunction::{name})", self.expression(receiver)?), Precedence::Atom))
    }

    /// `receiver.method(args)` where `receiver` is a float of another width in the code of a real: the value and its tangent, both
    /// computed in the width.
    pub(super) fn width_method(&self, method: ValueMethod, receiver: ExpressionId, args: &[ExpressionId]) -> Result<ExpressionPiece, TranspileError> {
        let owner = format!("runtime::WidthReal::<{}>", NumberTypes::spelled(self.ir.expression_type(receiver)));
        let text = match (method, args) {
            (ValueMethod::Powi, [exponent]) => {
                let exponent = match self.ir.expression(*exponent) {
                    Expression::Integer(value) => format!("{value}_i32"),
                    _ => format!("{}.get() as i32", self.piece(*exponent)?.at(Precedence::Atom)),
                };
                format!("{owner}::to_the({}, {exponent})", self.expression(receiver)?)
            }
            (ValueMethod::IsNan | ValueMethod::IsFinite | ValueMethod::IsInfinite, []) => format!("{owner}::plain({}).{}()", self.expression(receiver)?, method.name()),
            (_, []) => return self.width_function(receiver, &format!("{method:?}")),
            (ValueMethod::Clamp, [lowest, highest]) => format!("{owner}::within({}, {}, {})", self.expression(receiver)?, self.expression(*lowest)?, self.expression(*highest)?),
            (ValueMethod::MulAdd, [factor, addend]) => format!("{owner}::multiplied_and_added({}, {}, {})", self.expression(receiver)?, self.expression(*factor)?, self.expression(*addend)?),
            (_, [other]) => format!("{owner}::of_two({}, runtime::FloatOperation::{method:?}, {})", self.expression(receiver)?, self.expression(*other)?),
            _ => return Err(self.unsupported(receiver, &format!("the method `{}` of a float", method.name()))),
        };
        Ok(ExpressionPiece::new(text, Precedence::Atom))
    }

    /// `expr as to` in the code of a real where a side is a float of another width: the tangent goes with the value, rounded to the
    /// target (§14.2.3), and a cast to an integer drops it. `None` for any other cast.
    fn width_cast(&self, e: ExpressionId, expr: ExpressionId, to: &ValueType) -> Result<Option<ExpressionPiece>, TranspileError> {
        let from = self.ir.expression_type(expr);
        if !self.carries_a_width(from) && !self.carries_a_width(to) {
            return Ok(None);
        }
        if from == to {
            return Ok(Some(self.piece(expr)?));
        }
        let operand = self.piece(expr)?.at(Precedence::Low);
        let text = match (from.is_float(), to.is_float()) {
            (true, true) if *from == ValueType::F64 => format!("R::narrowed::<{}>({operand})", NumberTypes::spelled(to)),
            (true, true) if *to == ValueType::F64 => format!("R::widened::<{}>({operand})", NumberTypes::spelled(from)),
            (true, true) => format!("R::between::<{}, {}>({operand})", NumberTypes::spelled(from), NumberTypes::spelled(to)),
            (false, true) if from.is_integer() => Self::held(to, &format!("runtime::Convert::integer_to_float::<{}, {}>({operand})", self.convert_type(from, e)?, NumberTypes::spelled(to))),
            (true, false) if to.is_integer() => {
                let width = NumberTypes::spelled(from);
                format!("runtime::Convert::float_to_integer::<{width}, {}>(runtime::WidthReal::<{width}>::plain({operand}))", self.convert_type(to, e)?)
            }
            _ => return Err(self.unsupported(e, &format!("a cast from {from} to {to}"))),
        };
        Ok(Some(ExpressionPiece::new(text, Precedence::Atom)))
    }

    /// The value of a number-width param nobody wrote: zero.
    pub(super) fn number_zero(ty: &ValueType) -> Option<String> {
        match ty {
            ValueType::F32 => Some("0.0_f32".to_string()),
            ValueType::F16 => Some("runtime::Float16::from_bits(0)".to_string()),
            ValueType::F128 => Some("runtime::Float128::from_bits(0)".to_string()),
            ValueType::UnsignedInteger(width) if *width > 64 => Some(format!("runtime::WideUnsignedInteger::<{width}, {}>::ZERO", width.div_ceil(64))),
            ValueType::Integer(width) if *width > 64 => Some(format!("runtime::WideInteger::<{width}, {}>::ZERO", width.div_ceil(64))),
            _ => None,
        }
    }

    /// `expr as to` when either side is a number width, through `runtime::Convert` (each result
    /// rounded, wrapped or clamped once from its source); `None` when neither is. In `analog`
    /// code a cast between floats carries the tangent (`width_cast`) and one to an integer drops it.
    pub(super) fn number_cast(&self, e: ExpressionId, expr: ExpressionId, to: &ValueType) -> Result<Option<ExpressionPiece>, TranspileError> {
        if let Some(piece) = self.width_cast(e, expr, to)? {
            return Ok(Some(piece));
        }
        let from = self.ir.expression_type(expr);
        if !Self::is_number_width(from) && !Self::is_number_width(to) {
            return Ok(None);
        }
        // an argument of a call needs no parentheses; a method receiver does
        let operand = if *from == ValueType::F64 && !self.plain { format!("{}.value()", self.piece(expr)?.at(Precedence::Atom)) } else { self.piece(expr)?.at(Precedence::Low) };
        let converted = match (NumberClass::of(from), NumberClass::of(to)) {
            (Some(NumberClass::Float), Some(NumberClass::Float)) => format!("runtime::Convert::float_to_float::<{}, {}>({operand})", self.convert_type(from, e)?, self.convert_type(to, e)?),
            (Some(NumberClass::Integer), Some(NumberClass::Float)) => format!("runtime::Convert::integer_to_float::<{}, {}>({operand})", self.convert_type(from, e)?, self.convert_type(to, e)?),
            (Some(NumberClass::Float), Some(NumberClass::Integer)) => format!("runtime::Convert::float_to_integer::<{}, {}>({operand})", self.convert_type(from, e)?, self.convert_type(to, e)?),
            (Some(NumberClass::Integer), Some(NumberClass::Integer)) => format!("runtime::Convert::integer_to_integer::<{}, {}>({operand})", self.convert_type(from, e)?, self.convert_type(to, e)?),
            // a `bool` or an enum without fields to a wide integer (the narrow targets are the caller's)
            (None, Some(NumberClass::Integer)) => {
                let path = self.wide_path(to, e)?;
                let signed = matches!(to, ValueType::Integer(_));
                match (from, signed) {
                    (ValueType::Bool, false) => format!("{path}::from_u64(u64::from({operand}))"),
                    (ValueType::Bool, true) => format!("{path}::from_i64(i64::from({operand}))"),
                    (ValueType::Enum(_), false) => format!("{path}::from_u128((({operand}) as i128) as u128)"),
                    (ValueType::Enum(_), true) => format!("{path}::from_i128(({operand}) as i128)"),
                    (other, _) => return Err(self.unsupported(e, &format!("a cast from {other} to {to}"))),
                }
            }
            _ => return Err(self.unsupported(e, &format!("a cast from {from} to {to}"))),
        };
        let text = if *to == ValueType::F64 && !self.plain { format!("R::constant({converted})") } else { converted };
        Ok(Some(ExpressionPiece::new(text, Precedence::Atom)))
    }

    /// The Rust type `runtime::Convert` is instantiated with: the plain `f64` for a real, whatever the
    /// code's own real is.
    fn convert_type(&self, ty: &ValueType, e: ExpressionId) -> Result<String, TranspileError> {
        match ty {
            ValueType::F64 => Ok("f64".to_string()),
            other => self.rust_type(other, &self.path).map_err(|_| self.unsupported(e, &format!("the type {other}"))),
        }
    }

    /// The printed exponent of `pow` on a wide integer: the library takes a `u32`, the IR's
    /// exponent is an `runtime::UnsignedInteger<32>`.
    pub(super) fn wide_exponent(&self, exponent: ExpressionId) -> Result<String, TranspileError> {
        Ok(format!("{}.get() as u32", self.piece(exponent)?.at(Precedence::Atom)))
    }
}
