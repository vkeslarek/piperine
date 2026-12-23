//! The number widths as Rust (composite-values phase D): how `f32`, `f16`, `f128` and an integer
//! wider than 64 bits are spelled in generated code. `f32` is Rust's own `f32`; the others are the
//! types of the embedded numeric library (`runtime::Float16`, `runtime::Float128`, `runtime::WideUnsignedInteger<N, L>`,
//! `runtime::WideInteger<N, L>`, with `L = ceil(N/64)` limbs).

use std::collections::BTreeSet;

use piperine_ir::{Expression, ExpressionId, Ir, ModelTypeKind, ValueType};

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

impl NumberTypes {
    /// Whether any type the design writes is a number width needing the embedded library: `f32`
    /// (its bytes on a pin, `Carried`, and its `as`, `Convert`, live in `runtime/widths.rs`), `f16`,
    /// `f128` or an integer wider than 64 bits, anywhere in a param, local, carrier, stream field,
    /// function or expression, through aggregates.
    pub fn used_by(ir: &Ir) -> bool {
        let mut seen = BTreeSet::new();
        let mut types: Vec<&ValueType> = ir.expression_types().collect();
        for body in ir.bodies() {
            types.extend(body.params().iter().map(|param| &param.value_type));
            types.extend(body.locals().iter().chain(body.drive_locals()).map(|local| &local.value_type));
            types.extend(body.carriers().iter().map(|carrier| &carrier.value_type));
            types.extend(body.streams().iter().flat_map(|stream| stream.fields.iter().map(|field| &field.value_type)));
            types.extend(body.reactions().iter().flat_map(|reaction| reaction.locals.iter().map(|local| &local.value_type)));
        }
        types.into_iter().any(|ty| Self::within(ir, ty, &mut seen))
    }

    /// Whether `ty` is, or holds through tuples, arrays, options and the fields of arena types
    /// (each walked once through `seen`), a type that needs the embedded library.
    fn within(ir: &Ir, ty: &ValueType, seen: &mut BTreeSet<usize>) -> bool {
        match ty {
            ValueType::F32 | ValueType::F16 | ValueType::F128 => true,
            ValueType::UnsignedInteger(width) | ValueType::Integer(width) => *width > 64,
            ValueType::Tuple(parts) => parts.iter().any(|part| Self::within(ir, part, seen)),
            ValueType::Array(element, _) => Self::within(ir, element, seen),
            ValueType::Fn(params, ret) => params.iter().chain(std::iter::once(&**ret)).any(|part| Self::within(ir, part, seen)),
            ValueType::Struct(id) | ValueType::Enum(id) if seen.insert(id.index()) => match &ir.type_data(*id).kind {
                ModelTypeKind::Struct { fields, .. } => fields.iter().any(|(_, field)| Self::within(ir, field, seen)),
                ModelTypeKind::Enum { variants, .. } => variants.iter().any(|variant| variant.fields.iter().any(|(_, field)| Self::within(ir, field, seen))),
            },
            ValueType::Struct(_) | ValueType::Enum(_) | ValueType::F64 | ValueType::Bool | ValueType::Unit | ValueType::Text => false,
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
        let text = match (self.ir.expression(e), ty) {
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
        };
        Ok(ExpressionPiece::new(text, Precedence::Atom))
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
    /// code the tangent of a differentiable source is dropped, as an integer cast drops it (QD4).
    pub(super) fn number_cast(&self, e: ExpressionId, expr: ExpressionId, to: &ValueType) -> Result<Option<ExpressionPiece>, TranspileError> {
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
                    (ValueType::Enum(_), false) => format!("{path}::from_u64((({operand}) as i64) as u64)"),
                    (ValueType::Enum(_), true) => format!("{path}::from_i64(({operand}) as i64)"),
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
