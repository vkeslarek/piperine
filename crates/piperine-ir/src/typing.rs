//! The typing rules of the digital value forms (ir-rust phase B): the type an operator, a cast or
//! a method gives its operands' types, or `None` when the operands do not fit it. `Ir::check`
//! names a form whose recorded type differs from this one, and the structural printer writes a
//! type only where it does.
//!
//! The M1 forms keep their own rules in `check.rs` and `print.rs` while every operand is `f64`
//! or `bool`: these rules apply once an operand is an integer, or for the operators M1 does not
//! have.

use crate::model::{BinaryOp, Carrier, ValueMethod, TypeData, ModelTypeKind, PresencePart, ReprForm, UnaryOp, ValueType};

/// Checks value-form operand types and derives their result types.
pub(crate) struct Typing;

impl Typing {
    /// A type outside the M1 pair `f64`, `bool`: an operand that selects these rules.
    pub(crate) fn digital(t: &ValueType) -> bool {
        t.is_integer() || t.is_other_float()
    }

    /// A float of any width or an integer type.
    fn numeric(t: &ValueType) -> bool {
        t.is_float() || t.is_integer()
    }

    /// A type a carrier can hold: `bool`, a float, an integer type or an enum (its tag is its `Repr`
    /// layout, §2).
    pub(crate) fn scalar(t: &ValueType) -> bool {
        matches!(t, ValueType::Bool | ValueType::Enum(_)) || t.is_float() || t.is_integer()
    }

    /// A scalar, tuple, array or struct accepted as a laid-out value (§2).
    pub(crate) fn laid_out(t: &ValueType) -> bool {
        Typing::scalar(t) || matches!(t, ValueType::Text | ValueType::Unit | ValueType::Tuple(_) | ValueType::Array(..) | ValueType::Struct(_))
    }

    /// The type of a read of a carrier holding `held`: the value (a carrier always holds one, §3.3.4).
    pub(crate) fn read_of(held: &ValueType) -> ValueType {
        held.clone()
    }

    /// The type of a read of the whole carrier `carrier`: its value, or the array of its elements' values when it is
    /// an array of carriers.
    pub(crate) fn read_of_carrier(carrier: &Carrier) -> ValueType {
        match carrier.count {
            Some(count) => ValueType::Array(Box::new(carrier.value_type.clone()), count),
            None => Typing::read_of(&carrier.value_type),
        }
    }

    /// The operators M1 does not have: they are typed by these rules whatever their operands.
    pub(crate) fn digital_op(op: BinaryOp) -> bool {
        matches!(op, BinaryOp::Rem | BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor | BinaryOp::Shl | BinaryOp::Shr)
    }

    /// The binary operator's result type, or `None` if its operand types do not fit.
    pub(crate) fn binary(op: BinaryOp, l: &ValueType, r: &ValueType) -> Option<ValueType> {
        let (lb, rb) = (l, r);
        let same = lb == rb;
        let base = match op {
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div if same && Typing::numeric(lb) => lb.clone(),
            BinaryOp::Rem if same && (lb.is_integer() || lb.is_float()) => lb.clone(),
            BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor if same && (lb.is_integer() || *lb == ValueType::Bool) => lb.clone(),
            BinaryOp::Shl | BinaryOp::Shr if lb.is_integer() && rb.is_integer() => lb.clone(),
            BinaryOp::LessThan | BinaryOp::LessEqual | BinaryOp::GreaterThan | BinaryOp::GreaterEqual if same && (Typing::numeric(lb) || matches!(lb, ValueType::Enum(_) | ValueType::Text)) => ValueType::Bool,
            // two `str` of the design's table are equal when their indexes are: the table holds each text once. Their order is
            // that of the texts (§1.2.9), which the back end reads in the table
            BinaryOp::Eq | BinaryOp::Ne if same && (Typing::scalar(lb) || *lb == ValueType::Text) => ValueType::Bool,
            // `&&` and `||` decide control: their operands are plain `bool`.
            BinaryOp::And | BinaryOp::Or if *l == ValueType::Bool && *r == ValueType::Bool => ValueType::Bool,
            _ => return None,
        };
        Some(base)
    }

    /// `target op= value` (§1.5.12): Rust has a compound form for the arithmetic, bitwise and
    /// shift operators only, never for a comparison or `&&`/`||`. The type is what `op` gives the
    /// two types; the assignment holds when it is the target's own.
    pub(crate) fn compound(op: BinaryOp, target: &ValueType, value: &ValueType) -> Option<ValueType> {
        let has_compound_form = matches!(
            op,
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Rem | BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor | BinaryOp::Shl | BinaryOp::Shr
        );
        if has_compound_form { Typing::binary(op, target, value) } else { None }
    }

    /// The unary operator's result type, or `None` if its operand type does not fit.
    pub(crate) fn unary(op: UnaryOp, t: &ValueType) -> Option<ValueType> {
        let base = t;
        let fits = match op {
            UnaryOp::Neg => Typing::numeric(base),
            UnaryOp::Not => base.is_integer() || *base == ValueType::Bool,
        };
        fits.then(|| base.clone())
    }

    /// `t as to`: among integer and float types, from `bool` or an enum to an integer type (an
    /// enum without fields gives its discriminant, §1.3.7), or from any type to itself (the value, §1.4.5).
    pub(crate) fn cast(t: &ValueType, to: &ValueType) -> Option<ValueType> {
        let from = t;
        let fits = from == to || Typing::numeric(to) && (Typing::numeric(from) || (matches!(from, ValueType::Bool | ValueType::Enum(_)) && to.is_integer()));
        fits.then(|| to.clone())
    }

    /// How many levels a scalar value has (§2): 1 for `bool` and the width for integers and floats;
    /// `None` for other types.
    pub(crate) fn levels(t: &ValueType) -> Option<u32> {
        match t {
            ValueType::Bool => Some(1),
            ValueType::F64 => Some(64),
            ValueType::F32 => Some(32),
            ValueType::F16 => Some(16),
            ValueType::F128 => Some(128),
            ValueType::UnsignedInteger(n) | ValueType::Integer(n) => Some(*n),
            _ => None,
        }
    }

    /// How many levels a value of this type has in the type arena `types` (§2 table): the scalars as
    /// `levels`, a tuple, an array and a struct from their parts, an enum its tag then
    /// its widest payload, a struct or an enum whose `Repr` the author wrote the `WIDTH` of that `Repr`. `None` for an unsupported layout, invalid type reference or overflow.
    pub(crate) fn levels_in(t: &ValueType, types: &[TypeData]) -> Option<u32> {
        let sum = |parts: &[ValueType]| parts.iter().try_fold(0u32, |total, part| total.checked_add(Typing::levels_in(part, types)?));
        if let ValueType::Struct(id) | ValueType::Enum(id) = t
            && let ReprForm::HandWritten { width, .. } = types.get(id.index())?.repr
        {
            return Some(width);
        }
        match t {
            // `()` adds no level (§2)
            ValueType::Unit => Some(0),
            ValueType::Tuple(parts) => sum(parts),
            ValueType::Array(element, length) => u32::try_from(*length).ok()?.checked_mul(Typing::levels_in(element, types)?),
            ValueType::Struct(id) => match &types.get(id.index())?.kind {
                ModelTypeKind::Struct { fields, .. } => sum(&fields.iter().map(|(_, value_type)| value_type.clone()).collect::<Vec<_>>()),
                ModelTypeKind::Enum { .. } => None,
            },
            ValueType::Enum(id) => match &types.get(id.index())?.kind {
                ModelTypeKind::Enum { tag_levels, variants } => {
                    let widest = variants.iter().map(|v| sum(&v.fields.iter().map(|(_, value_type)| value_type.clone()).collect::<Vec<_>>())).try_fold(0u32, |widest, payload| Some(widest.max(payload?)))?;
                    tag_levels.checked_add(widest)
                }
                ModelTypeKind::Struct { .. } => None,
            },
            other => Typing::levels(other),
        }
    }

    /// `same(a, b)`: two values of one type that has a `Repr` layout, compared level by level (a `Logic` included); a
    /// plain `bool` (§22.1.4).
    pub(crate) fn same(a: &ValueType, b: &ValueType) -> Option<ValueType> {
        let fits = Typing::laid_out(a) && a == b;
        fits.then_some(ValueType::Bool)
    }

    /// One read of `cast::<A, B>(value)` (§22.1.3 rule 3), when `to` has the level count of the value's type: whether the
    /// levels name a value (`bool`), or that value (`to`).
    pub(crate) fn level_cast(value: &ValueType, to: &ValueType, part: PresencePart, types: &[TypeData]) -> Option<ValueType> {
        let fits = Typing::laid_out(to) && Typing::levels_in(value, types).is_some() && Typing::levels_in(value, types) == Typing::levels_in(to, types);
        fits.then(|| match part {
            PresencePart::Present => ValueType::Bool,
            PresencePart::Value => to.clone(),
        })
    }

    /// The value method's result type, or `None` if the receiver or argument types do not fit.
    pub(crate) fn method(method: ValueMethod, receiver: &ValueType, args: &[&ValueType]) -> Option<ValueType> {
        let fits = args.len() == Typing::arity(method) && Typing::operands_fit(method, receiver, args);
        fits.then(|| Typing::result_of(method, receiver))
    }

    /// The number of arguments a value method takes besides its receiver.
    fn arity(method: ValueMethod) -> usize {
        match method {
            ValueMethod::Clamp | ValueMethod::MulAdd => 2,
            ValueMethod::Min
            | ValueMethod::Max
            | ValueMethod::Atan2
            | ValueMethod::Powf
            | ValueMethod::Powi
            | ValueMethod::RemEuclid
            | ValueMethod::Hypot
            | ValueMethod::Pow
            | ValueMethod::SaturatingAdd
            | ValueMethod::SaturatingSub
            | ValueMethod::SaturatingMul
            | ValueMethod::AddOverflows
            | ValueMethod::SubOverflows
            | ValueMethod::MulOverflows
            | ValueMethod::AbsDiff
            | ValueMethod::WrappingAdd
            | ValueMethod::WrappingSub
            | ValueMethod::WrappingMul
            | ValueMethod::RotateLeft
            | ValueMethod::RotateRight
            | ValueMethod::DivEuclid
            | ValueMethod::Copysign => 1,
            _ => 0,
        }
    }

    /// Whether the receiver and the arguments have the types the method asks for.
    fn operands_fit(method: ValueMethod, base: &ValueType, args: &[&ValueType]) -> bool {
        let signed = matches!(base, ValueType::Integer(_));
        let float = base.is_float();
        let same = args.iter().all(|a| *a == base);
        match method {
            ValueMethod::Min | ValueMethod::Max | ValueMethod::Clamp | ValueMethod::RemEuclid | ValueMethod::DivEuclid => Typing::numeric(base) && same,
            ValueMethod::Floor
            | ValueMethod::Sin
            | ValueMethod::Cos
            | ValueMethod::Tan
            | ValueMethod::Asin
            | ValueMethod::Acos
            | ValueMethod::Atan
            | ValueMethod::Sinh
            | ValueMethod::Cosh
            | ValueMethod::Tanh
            | ValueMethod::Log10
            | ValueMethod::Log2
            | ValueMethod::Ceil
            | ValueMethod::Round
            | ValueMethod::Trunc
            | ValueMethod::Fract
            | ValueMethod::IsNan
            | ValueMethod::IsFinite
            | ValueMethod::IsInfinite
            | ValueMethod::ToDegrees
            | ValueMethod::ToRadians
            | ValueMethod::Cbrt
            | ValueMethod::ExpM1
            | ValueMethod::Ln1p
            | ValueMethod::FiniteOrZero => float,
            ValueMethod::Atan2 | ValueMethod::Powf | ValueMethod::Hypot | ValueMethod::Copysign | ValueMethod::MulAdd => float && same,
            ValueMethod::LeadingZeros | ValueMethod::TrailingZeros | ValueMethod::CountOnes => base.is_integer(),
            ValueMethod::RotateLeft | ValueMethod::RotateRight => base.is_integer() && args.iter().all(|a| **a == ValueType::UnsignedInteger(32)),
            ValueMethod::AbsDiff | ValueMethod::WrappingAdd | ValueMethod::WrappingSub | ValueMethod::WrappingMul => base.is_integer() && same,
            ValueMethod::Powi => float && args.iter().all(|a| **a == ValueType::Integer(32)),
            ValueMethod::Signum => float || signed,
            ValueMethod::IntegerAbs => signed,
            ValueMethod::Pow => base.is_integer() && args.iter().all(|a| **a == ValueType::UnsignedInteger(32)),
            ValueMethod::SaturatingAdd | ValueMethod::SaturatingSub | ValueMethod::SaturatingMul | ValueMethod::AddOverflows | ValueMethod::SubOverflows | ValueMethod::MulOverflows => {
                base.is_integer() && same
            }
        }
    }

    /// The type a value method gives for a receiver of type `base`.
    fn result_of(method: ValueMethod, base: &ValueType) -> ValueType {
        match method {
            ValueMethod::LeadingZeros | ValueMethod::TrailingZeros | ValueMethod::CountOnes => ValueType::UnsignedInteger(32),
            ValueMethod::AbsDiff => match base {
                ValueType::Integer(width) => ValueType::UnsignedInteger(*width),
                _ => base.clone(),
            },
            ValueMethod::IsNan | ValueMethod::IsFinite | ValueMethod::IsInfinite | ValueMethod::AddOverflows | ValueMethod::SubOverflows | ValueMethod::MulOverflows => ValueType::Bool,
            _ => base.clone(),
        }
    }
}
