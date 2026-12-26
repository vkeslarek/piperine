//! The const evaluator over the number widths:
//! `f32`, `f16`, `f128` and the integers wider than 64 bits. A value of one of these types folds
//! to the value it has at run time: `f32` is Rust's `f32` (the generated code computes with it),
//! `f16` and `f128` are the library `piperine-numbers` (the generated code embeds the same files)
//! and a wide integer is a [`DynamicInteger`] (modulo `2^N`, §1 rule 6). A float of one of the
//! three formats is held as `Constant::FloatBits`, read by the type of its position; a wide
//! integer is `Constant::Wide`, a handle into this evaluator's arena that the elaborator copies
//! into the IR in the same order (`Elaboration::sync_wides`), so the handles are the IR's.
//!
//! Every entry returns `None` when the types involved are not number widths, so the evaluator's
//! own arms (`f64`, integers up to 64 bits) run unchanged for them.

use super::{Bindings, CompositeKind, Width};
use crate::pom::DeclarationId;
use crate::types::{ConstTerm, Nominal};
use super::control::{ControlArgument, FnValue};
use std::cmp::Ordering;

use piperine_ir::{TypeConstant, IrReal, ValueMethod, WideData, WideId};
use piperine_numbers::convert::NumberConversion;
use piperine_numbers::decimal::DecimalText;
use piperine_numbers::format::BinaryFormat;
use piperine_numbers::half::Float16;
use piperine_numbers::quad::Float128;

use super::floats::Ieee754;
use piperine_numbers::dynamic::DynamicInteger;
use super::{ConstEval, ConstFault};
use super::operator_plan::OperatorImplementation;
use crate::msl::lexer::NumberLiteral;
use crate::pom::{BinaryOperator, BodyExpressionId, LiteralKind, SyntaxUnaryOperator};
use crate::types::{FloatText, CalleeMethod, CheckedType};

impl ConstEval<'_, '_> {
    /// The wide constants made since the last call, in handle order: the elaborator copies them
    /// into the IR so a handle of the evaluator is the IR's (`Elaboration::sync_wides`).
    pub(in crate::elaboration) fn take_new_wides(&mut self) -> Vec<WideData> {
        let fresh = self.wides[self.wides_taken..].to_vec();
        self.wides_taken = self.wides.len();
        fresh
    }

    /// The wide constant of the value `value`: a handle into the arena (a repeated value reuses its handle).
    pub(in crate::elaboration) fn wide_constant(&mut self, value: &DynamicInteger) -> TypeConstant {
        let limbs = value.canonical_limbs();
        if let Some(known) = self.wide_handles.get(&limbs) {
            return TypeConstant::Wide(WideId(*known));
        }
        let handle = self.wides.len() as u32;
        self.wide_handles.insert(limbs.clone(), handle);
        self.wides.push(WideData { limbs });
        TypeConstant::Wide(WideId(handle))
    }

    /// The integer `constant` of the expression `at` as an index or a position (§1.5.25): an integer of any width, a wide one
    /// saturated into an `i128`, so an index past the length of any array is out of range whatever its width. `None` for a
    /// constant that is no integer.
    pub(super) fn saturated_integer(&self, at: BodyExpressionId, constant: TypeConstant) -> Option<i128> {
        let TypeConstant::Wide(_) = constant else {
            return match constant {
                TypeConstant::Integer(value) => Some(value),
                _ => None,
            };
        };
        let ty = self.typed(at)?;
        let integer = self.integer_of(&ty, constant)?;
        let (width, signed) = ty.integer_shape()?;
        let negative = integer.compare(&DynamicInteger::from_i128(width, signed, 0)) == Ordering::Less;
        Some(integer.to_i128().unwrap_or(if negative { i128::MIN } else { i128::MAX }))
    }

    /// The wide integer `constant` of the type `ty` when it fits 128 bits: `Ok` of a non-negative value, `Err` of a negative
    /// one; `None` for a constant that is no integer or is out of both ranges.
    pub(crate) fn wide_value(&self, ty: &CheckedType, constant: TypeConstant) -> Option<Result<u128, i128>> {
        let integer = self.integer_of(ty, constant)?;
        let (width, signed) = ty.integer_shape()?;
        let negative = integer.compare(&DynamicInteger::from_i128(width, signed, 0)) == Ordering::Less;
        let limbs = integer.canonical_limbs();
        let fill = if negative { u64::MAX } else { 0 };
        let limb = |at: usize| limbs.get(at).copied().unwrap_or(fill);
        let low = u128::from(limb(0)) | (u128::from(limb(1)) << 64);
        let beyond = limbs.iter().skip(2).all(|upper| *upper == fill);
        match (beyond, negative) {
            (false, _) => None,
            (true, false) => Some(Ok(low)),
            (true, true) => ((low as i128) < 0).then_some(Err(low as i128)),
        }
    }

    /// The integer `constant` is, read at the type `ty`.
    pub(super) fn integer_of(&self, ty: &CheckedType, constant: TypeConstant) -> Option<DynamicInteger> {
        let (width, signed) = ty.integer_shape()?;
        match constant {
            TypeConstant::Integer(value) => Some(DynamicInteger::from_i128(width, signed, value)),
            TypeConstant::Wide(id) => self.wides.get(id.index()).map(|data| DynamicInteger::from_pattern(width, signed, &data.limbs)),
            _ => None,
        }
    }

    /// The constant of an integer of type `ty`: a handle when wider than 64 bits.
    pub(super) fn integer_constant(&mut self, value: &DynamicInteger) -> TypeConstant {
        match value.to_i128() {
            Some(small) if value.width() <= 64 => TypeConstant::Integer(small),
            _ => self.wide_constant(value),
        }
    }

    /// The bit pattern of the float `constant` of format `ty`.
    pub(super) fn float_pattern(constant: TypeConstant) -> Option<u128> {
        match constant {
            TypeConstant::FloatBits(bits) => Some(bits),
            TypeConstant::Real(real) => Some(u128::from(real.get().to_bits())),
            _ => None,
        }
    }

    /// The constant of the float of `ty` with bit pattern `pattern`.
    fn float_constant(ty: &CheckedType, pattern: u128) -> TypeConstant {
        match ty {
            CheckedType::F64 => TypeConstant::Real(IrReal::new(f64::from_bits(pattern as u64))),
            _ => TypeConstant::FloatBits(pattern),
        }
    }

    /// A constant-evaluation panic attributed to the expression that caused it.
    fn panic(expr: BodyExpressionId, what: &str) -> ConstFault {
        ConstFault::Panic { expression: expr, what: what.to_string() }
    }

    /// A literal of a number width: a float read in its own format from its text (A.8 rule 8,
    /// never through `f64`), an integer wider than 64 bits.
    pub(super) fn number_literal(&mut self, expr: BodyExpressionId, kind: &LiteralKind) -> Option<Result<TypeConstant, ConstFault>> {
        let ty = self.typed(expr)?;
        if let Some(format) = FloatText::format(&ty).filter(|_| ty.is_other_float()) {
            return Some(self.float_literal(expr, kind, format));
        }
        let (width, signed) = ty.integer_shape().filter(|(width, _)| *width > 64)?;
        let LiteralKind::Integer(text) = kind else { return None };
        let value = NumberLiteral::new(text).integer_value()?;
        let integer = DynamicInteger::from_pattern(width, signed, &[value as u64, (value >> 64) as u64]);
        Some(Ok(self.wide_constant(&integer)))
    }

    /// The float literal `kind` of `format`: from its decimal text, or, with an SI suffix, from the
    /// `f64` the suffix scaled.
    fn float_literal(&self, expr: BodyExpressionId, kind: &LiteralKind, format: BinaryFormat) -> Result<TypeConstant, ConstFault> {
        let nearest = match kind {
            LiteralKind::Float { value, raw } if !NumberLiteral::new(raw).float_suffix().is_empty() && !NumberLiteral::new(raw).has_single_suffix() => {
                Some(NumberConversion::float_to_float(BinaryFormat::DOUBLE, u128::from(value.to_bits()), format))
            }
            LiteralKind::Float { raw, .. } => DecimalText::nearest(&Self::digits(raw), format),
            LiteralKind::Integer(text) => DecimalText::nearest(&Self::digits(text), format),
            _ => None,
        };
        nearest.map(TypeConstant::FloatBits).ok_or_else(|| ConstFault::without_row(expr, "a float literal"))
    }

    /// The text of a number literal without its underscores and its `f32`/`f64` suffix.
    fn digits(text: &str) -> String {
        NumberLiteral::new(text).plain_digits()
    }

    /// A unary operator over a number width.
    pub(super) fn number_unary(&mut self, expr: BodyExpressionId, op: SyntaxUnaryOperator, operand: BodyExpressionId, value: TypeConstant) -> Option<Result<TypeConstant, ConstFault>> {
        let ty = self.typed(operand)?;
        if !ty.is_number_width() {
            return None;
        }
        if ty.is_other_float() {
            return Some(match (op, Self::float_pattern(value)) {
                (SyntaxUnaryOperator::Neg, Some(pattern)) => Ok(TypeConstant::FloatBits(Self::negated(&ty, pattern))),
                _ => Err(ConstFault::without_row(expr, "this operator on a float")),
            });
        }
        let integer = self.integer_of(&ty, value)?;
        let result = match op {
            SyntaxUnaryOperator::Neg => integer.wrapping_neg(),
            SyntaxUnaryOperator::Not => integer.complement(),
        };
        Some(Ok(self.integer_constant(&result)))
    }

    /// The pattern of `-x` for the float `pattern` of type `ty`: the sign bit flipped (NaN included).
    fn negated(ty: &CheckedType, pattern: u128) -> u128 {
        let sign = FloatText::format(ty).map_or(0, |format| format.sign_bit());
        pattern ^ sign
    }

    /// A binary operator when either operand is a number width.
    pub(super) fn number_binary(&mut self, expr: BodyExpressionId, op: BinaryOperator, (lhs, left): (BodyExpressionId, TypeConstant), (rhs, right): (BodyExpressionId, TypeConstant)) -> Option<Result<TypeConstant, ConstFault>> {
        let ty = self.typed(lhs)?;
        if ty.is_other_float() {
            return Some(self.float_binary(expr, op, &ty, left, right));
        }
        if ty.is_wide_integer() {
            let amount_ty = self.typed(rhs)?;
            return Some(self.integer_binary_wide(expr, op, &ty, left, (&amount_ty, right)));
        }
        None
    }

    /// An operator over two floats of one of the three formats.
    fn float_binary(&self, expr: BodyExpressionId, op: BinaryOperator, ty: &CheckedType, left: TypeConstant, right: TypeConstant) -> Result<TypeConstant, ConstFault> {
        let (Some(a), Some(b)) = (Self::float_pattern(left), Self::float_pattern(right)) else {
            return Err(ConstFault::mistyped(expr, "an operator over a float and another type"));
        };
        match ty {
            CheckedType::F32 => Self::float_operation::<f32>(expr, op, a, b),
            CheckedType::F16 => Self::float_operation::<Float16>(expr, op, a, b),
            _ => Self::float_operation::<Float128>(expr, op, a, b),
        }
    }

    /// `a op b` over the patterns of two values of the float type `T`, with IEEE 754 comparisons.
    fn float_operation<T: Ieee754>(expr: BodyExpressionId, op: BinaryOperator, a: u128, b: u128) -> Result<TypeConstant, ConstFault> {
        let (x, y) = (T::from_pattern(a), T::from_pattern(b));
        let arithmetic = |value: T| Ok(TypeConstant::FloatBits(value.pattern()));
        match op {
            BinaryOperator::Add => arithmetic(x + y),
            BinaryOperator::Sub => arithmetic(x - y),
            BinaryOperator::Mul => arithmetic(x * y),
            BinaryOperator::Div => arithmetic(x / y),
            // §1.5.22: the exact remainder of the division truncated toward zero, with the sign of the dividend
            BinaryOperator::Rem => arithmetic(x % y),
            BinaryOperator::LessThan => Ok(TypeConstant::Bool(x < y)),
            BinaryOperator::LessEqual => Ok(TypeConstant::Bool(x <= y)),
            BinaryOperator::GreaterThan => Ok(TypeConstant::Bool(x > y)),
            BinaryOperator::GreaterEqual => Ok(TypeConstant::Bool(x >= y)),
            BinaryOperator::Eq => Ok(TypeConstant::Bool(x == y)),
            BinaryOperator::Ne => Ok(TypeConstant::Bool(x != y)),
            _ => Err(ConstFault::without_row(expr, "this operator on a float")),
        }
    }

    /// An operator over two integers wider than 64 bits (the shift amount of any integer type).
    fn integer_binary_wide(&mut self, expr: BodyExpressionId, op: BinaryOperator, ty: &CheckedType, left: TypeConstant, (amount_ty, right): (&CheckedType, TypeConstant)) -> Result<TypeConstant, ConstFault> {
        let Some(a) = self.integer_of(ty, left) else { return Err(ConstFault::mistyped(expr, "an integer operator over a non-integer")) };
        if matches!(op, BinaryOperator::Shl | BinaryOperator::Shr) {
            let Some(amount) = self.integer_of(amount_ty, right) else { return Err(ConstFault::mistyped(expr, "a shift by a non-integer")) };
            let Some(count) = amount.shift_amount() else { return Err(Self::negative_shift(expr, op, amount_ty, amount.to_i128())) };
            let shifted = if op == BinaryOperator::Shl { a.shift_left(count) } else { a.shift_right(count) };
            return Ok(self.integer_constant(&shifted));
        }
        let Some(b) = self.integer_of(ty, right) else { return Err(ConstFault::mistyped(expr, "an integer operator over a non-integer")) };
        let ordering = a.compare(&b);
        let result = match op {
            BinaryOperator::LessThan => return Ok(TypeConstant::Bool(ordering == Ordering::Less)),
            BinaryOperator::LessEqual => return Ok(TypeConstant::Bool(ordering != Ordering::Greater)),
            BinaryOperator::GreaterThan => return Ok(TypeConstant::Bool(ordering == Ordering::Greater)),
            BinaryOperator::GreaterEqual => return Ok(TypeConstant::Bool(ordering != Ordering::Less)),
            BinaryOperator::Eq => return Ok(TypeConstant::Bool(ordering == Ordering::Equal)),
            BinaryOperator::Ne => return Ok(TypeConstant::Bool(ordering != Ordering::Equal)),
            BinaryOperator::Add => a.wrapping_add(&b),
            BinaryOperator::Sub => a.wrapping_sub(&b),
            BinaryOperator::Mul => a.wrapping_mul(&b),
            BinaryOperator::Div => a.divide(&b).ok_or_else(|| Self::panic(expr, "an integer division by zero"))?,
            BinaryOperator::Rem => a.remainder(&b).ok_or_else(|| Self::panic(expr, "an integer remainder by zero"))?,
            BinaryOperator::BitAnd => a.and(&b),
            BinaryOperator::BitOr => a.or(&b),
            BinaryOperator::BitXor => a.xor(&b),
            _ => return Err(ConstFault::without_row(expr, "this operator on integers")),
        };
        Ok(self.integer_constant(&result))
    }

    /// A catalogue row applied to a receiver that is a number width.
    pub(super) fn number_method(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, args: &[BodyExpressionId], method: CalleeMethod, receiver: TypeConstant, values: &[TypeConstant]) -> Option<Result<TypeConstant, ConstFault>> {
        let ty = self.typed(recv)?;
        if ty.is_other_float() {
            return Some(self.float_method(expr, &ty, method, receiver, values));
        }
        if ty.is_wide_integer() {
            let arg_types: Vec<CheckedType> = args.iter().filter_map(|arg| self.typed(*arg)).collect();
            return Some(self.integer_method(expr, &ty, method, receiver, values, &arg_types));
        }
        None
    }

    /// An H.2 row over a float of one of the three formats.
    fn float_method(&self, expr: BodyExpressionId, ty: &CheckedType, method: CalleeMethod, receiver: TypeConstant, values: &[TypeConstant]) -> Result<TypeConstant, ConstFault> {
        let Some(pattern) = Self::float_pattern(receiver) else { return Err(ConstFault::mistyped(expr, "a method of a float over a non-float")) };
        let arguments: Vec<u128> = values.iter().filter_map(|value| Self::float_pattern(*value)).collect();
        let powi = || match values {
            [TypeConstant::Integer(exponent)] => i32::try_from(*exponent).ok(),
            _ => None,
        };
        match ty {
            CheckedType::F32 => Self::float_row::<f32>(expr, method, pattern, &arguments, powi()),
            CheckedType::F16 => Self::float_row::<Float16>(expr, method, pattern, &arguments, powi()),
            _ => Self::float_row::<Float128>(expr, method, pattern, &arguments, powi()),
        }
    }

    /// The H.2 row `method` of the float type `T` over its receiver and arguments: the one path of every float format, `f64`
    /// included, so a row at elaboration calls the routine the run calls (Appendix C.2.4).
    pub(super) fn float_row<T: Ieee754>(expr: BodyExpressionId, method: CalleeMethod, pattern: u128, arguments: &[u128], exponent: Option<i32>) -> Result<TypeConstant, ConstFault> {
        let CalleeMethod::Numeric(method) = method else { return Err(ConstFault::without_row(expr, "this method of a float")) };
        let x = T::from_pattern(pattern);
        let float = |value: T| Ok(value.constant());
        match (method, arguments) {
            (ValueMethod::IsNan, []) => Ok(TypeConstant::Bool(x.is_nan())),
            (ValueMethod::IsFinite, []) => Ok(TypeConstant::Bool(x.is_finite())),
            (ValueMethod::IsInfinite, []) => Ok(TypeConstant::Bool(x.is_infinite())),
            (ValueMethod::Powi, []) => exponent.map_or_else(|| Err(ConstFault::without_row(expr, "`powi` by a non-constant exponent")), |e| float(x.power_integer(e))),
            (ValueMethod::Clamp, [low, high]) => {
                let (low, high) = (T::from_pattern(*low), T::from_pattern(*high));
                x.clamp(low, high).map_or_else(|| Err(ConstFault::crossed_float_clamp(expr, &low.shown(), &high.shown())), float)
            },
            (_, []) => x.unary(method).map_or_else(|| Err(ConstFault::without_row(expr, "this method of a float")), float),
            (_, [first, second]) => x.ternary(method, T::from_pattern(*first), T::from_pattern(*second)).map_or_else(|| Err(ConstFault::without_row(expr, "this method of a float")), float),
            (_, [other]) => x.binary(method, T::from_pattern(*other)).map_or_else(|| Err(ConstFault::without_row(expr, "this method of a float")), float),
            _ => Err(ConstFault::without_row(expr, "this method of a float")),
        }
    }

    /// An H.1 row over an integer wider than 64 bits.
    fn integer_method(&mut self, expr: BodyExpressionId, ty: &CheckedType, method: CalleeMethod, receiver: TypeConstant, values: &[TypeConstant], arg_types: &[CheckedType]) -> Result<TypeConstant, ConstFault> {
        let Some(x) = self.integer_of(ty, receiver) else { return Err(ConstFault::mistyped(expr, "a method of an integer over a non-integer")) };
        let same: Vec<DynamicInteger> = values.iter().filter_map(|value| self.integer_of(ty, *value)).collect();
        let result = match (method, same.as_slice()) {
            (CalleeMethod::Numeric(ValueMethod::Pow), _) => {
                let exponent = values.first().zip(arg_types.first()).and_then(|(value, ty)| self.integer_of(ty, *value)).and_then(|e| e.shift_amount());
                x.power(exponent.ok_or_else(|| ConstFault::mistyped(expr, "`pow` by a non-constant exponent"))?)
            }
            (CalleeMethod::Numeric(ValueMethod::Min), [y]) => x.minimum(y),
            (CalleeMethod::Numeric(ValueMethod::Max), [y]) => x.maximum(y),
            (CalleeMethod::Numeric(ValueMethod::Clamp), [low, high]) => x.clamp(low, high).ok_or_else(|| ConstFault::crossed_clamp(expr, &low.to_decimal_string(), &high.to_decimal_string()))?,
            (CalleeMethod::Numeric(ValueMethod::RemEuclid), [d]) => x.remainder_euclid(d).ok_or_else(|| Self::panic(expr, "a `rem_euclid` by zero"))?,
            (CalleeMethod::Numeric(ValueMethod::Abs), []) => x.absolute(),
            (CalleeMethod::Numeric(ValueMethod::Signum), []) => x.signum(),
            (CalleeMethod::Numeric(ValueMethod::AbsDiff), [y]) => x.abs_diff(y),
            (CalleeMethod::WrappingAdd, [y]) => x.wrapping_add(y),
            (CalleeMethod::WrappingSub, [y]) => x.wrapping_sub(y),
            (CalleeMethod::WrappingMul, [y]) => x.wrapping_mul(y),
            (CalleeMethod::Numeric(ValueMethod::LeadingZeros), []) => return Ok(Self::count(x.leading_zeros())),
            (CalleeMethod::Numeric(ValueMethod::TrailingZeros), []) => return Ok(Self::count(x.trailing_zeros())),
            (CalleeMethod::Numeric(ValueMethod::CountOnes), []) => return Ok(Self::count(x.count_ones())),
            (CalleeMethod::Numeric(ValueMethod::RotateLeft | ValueMethod::RotateRight), _) => {
                let amount = values.first().zip(arg_types.first()).and_then(|(value, ty)| self.integer_of(ty, *value)).and_then(|n| n.shift_amount());
                let amount = amount.ok_or_else(|| ConstFault::without_row(expr, "this method of an integer"))?;
                if method == CalleeMethod::Numeric(ValueMethod::RotateLeft) { x.rotate_left(amount) } else { x.rotate_right(amount) }
            }
            (CalleeMethod::Numeric(ValueMethod::DivEuclid), [d]) => x.divide_euclid(d).ok_or_else(|| Self::panic(expr, "a `div_euclid` by zero"))?,
            (CalleeMethod::Numeric(ValueMethod::SaturatingAdd), [y]) => x.saturating_add(y),
            (CalleeMethod::Numeric(ValueMethod::SaturatingSub), [y]) => x.saturating_sub(y),
            (CalleeMethod::Numeric(ValueMethod::SaturatingMul), [y]) => x.saturating_mul(y),
            _ => return Err(ConstFault::without_row(expr, "this method of an integer")),
        };
        Ok(self.integer_constant(&result))
    }

    /// A count of bits as the constant of a `u32`.
    fn count(bits: u32) -> TypeConstant {
        TypeConstant::Integer(i128::from(bits))
    }

    /// `operand as target` when either type is a number width: every pair rounded, wrapped or
    /// clamped once from the source (§1.4.5), never through an intermediate format.
    pub(super) fn number_cast(&mut self, expr: BodyExpressionId, source: &CheckedType, value: TypeConstant) -> Option<Result<TypeConstant, ConstFault>> {
        let target = self.typed(expr)?;
        if !source.is_number_width() && !target.is_number_width() {
            return None;
        }
        Some(self.cast_number(expr, source, &target, value))
    }

    /// The conversion of `value` of type `source` to `target`.
    fn cast_number(&mut self, expr: BodyExpressionId, source: &CheckedType, target: &CheckedType, value: TypeConstant) -> Result<TypeConstant, ConstFault> {
        let refused = || ConstFault::without_row(expr, "this cast");
        if let Some(from) = FloatText::format(source) {
            let pattern = Self::float_pattern(value).ok_or_else(refused)?;
            if let Some(to) = FloatText::format(target) {
                return Ok(Self::float_constant(target, NumberConversion::float_to_float(from, pattern, to)));
            }
            let (width, signed) = target.integer_shape().ok_or_else(refused)?;
            let integer = DynamicInteger::from_float(width, signed, from, pattern);
            return Ok(self.integer_constant(&integer));
        }
        let integer = match (source, value) {
            (CheckedType::Bool, TypeConstant::Bool(flag)) => {
                let (width, signed) = target.integer_shape().unwrap_or((1, false));
                DynamicInteger::from_i128(width, signed, i128::from(flag))
            }
            // an enum without fields converts to its discriminant
            (_, TypeConstant::Integer(discriminant)) if source.integer_shape().is_none() => DynamicInteger::from_i128(128, true, discriminant),
            (_, constant) => self.integer_of(source, constant).ok_or_else(refused)?,
        };
        if let Some(to) = FloatText::format(target) {
            return Ok(Self::float_constant(target, integer.to_float(to)));
        }
        let (width, signed) = target.integer_shape().ok_or_else(refused)?;
        let converted = integer.convert(width, signed);
        Ok(self.integer_constant(&converted))
    }

    /// A literal as the constant it is: a number of its type's width, a bool, a real.
    pub(super) fn literal(&mut self, expr: BodyExpressionId, kind: &LiteralKind) -> Result<TypeConstant, ConstFault> {
        let known = |value: TypeConstant| Ok(value);
        if let Some(open) = self.width_left_open(expr) {
            return open;
        }
        self.literal_in_instance_range(expr, kind)?;
        if let Some(number) = self.number_literal(expr, kind) {
            return number;
        }
        match kind {
            LiteralKind::Float { value, .. } => known(TypeConstant::Real(IrReal::new(*value))),
            LiteralKind::Bool(b) => known(TypeConstant::Bool(*b)),
            LiteralKind::Integer(text) if NumberLiteral::new(text).has_double_suffix() => {
                let digits = NumberLiteral::new(text).plain_digits();
                match digits.parse::<f64>() {
                    Ok(value) => known(TypeConstant::Real(IrReal::new(value))),
                    Err(_) => Err(ConstFault::internal(expr, "an integer literal the check gave no type")),
                }
            }
            LiteralKind::Integer(text) => match (self.width(expr), NumberLiteral::new(text).integer_value()) {
                // An `i8` literal `128` is the operand of a unary `-` (the checker allowed it): it
                // wraps to -128 here and the minus wraps it back.
                (Some(width), Some(value)) => known(width.wrap(value as i128)),
                _ => Err(ConstFault::internal(expr, "an integer literal the check gave no type")),
            },
            LiteralKind::Str { .. } => self.literal_text(expr, kind),
        }
    }

    /// What `expr`, a literal or a cast, is where the width of its type is not one this instance gives: the read of the param the width
    /// is over that nothing binds here (`w: UInt<{ n }> = 1`, whose default has a value where `n` has one), or `E0103` for a number
    /// that is no width. `None` for a type whose width is known.
    fn width_left_open(&mut self, expr: BodyExpressionId) -> Option<Result<TypeConstant, ConstFault>> {
        let typed = self.typed(expr)?;
        let (CheckedType::GenericInteger { width, .. } | CheckedType::GenericFloat { width }) = &typed else { return None };
        if let Some(bits) = self.number_of(width) {
            let (family, rule) = match &typed {
                CheckedType::GenericFloat { .. } => ("Float", "a float width is one of 16, 32, 64 and 128"),
                CheckedType::GenericInteger { signed: true, .. } => ("Int", "an integer width is from 1 to 2^32 - 1"),
                _ => ("UInt", "an integer width is from 1 to 2^32 - 1"),
            };
            let message = format!("`{family}<{bits}>` in this instance: {rule} (§1.1)");
            return Some(Err(ConstFault::Coded { expression: expr, code: "E0103", message, label: "not a width" }));
        }
        let param = width.module_params(self.design).into_iter().find(|param| self.frame_params.get(*param).is_none())?;
        let fault = ConstFault::UnboundParam { expression: expr, param };
        Some(if self.probing() { Ok(self.unknown_from(fault)) } else { Err(fault) })
    }

    /// The integer literal `expr` whose type has a width of its generic item (`Int<N>`), judged in the width this instance gives
    /// it: a value beyond it is `E0909` here, as the check judges a literal of a known width (§1.4.9, A.8 rule 8). Any other
    /// literal was judged by the check.
    fn literal_in_instance_range(&self, expr: BodyExpressionId, kind: &LiteralKind) -> Result<(), ConstFault> {
        let LiteralKind::Integer(text) = kind else { return Ok(()) };
        let node = self.design.expression_node(expr);
        let file = self.design.declaration_data(node.owner).file;
        let Some(negated) = self.types.generic_width_literal(file, node.span) else { return Ok(()) };
        let Some(ty) = self.typed(expr) else { return Ok(()) };
        match (NumberLiteral::new(text).integer_value(), ty.literal_max(negated)) {
            (Some(value), Some(max)) if value > max => {
                let message = format!("`{text}` is out of range: an integer literal beyond the range of `{}` in this instance", ty.name(self.design));
                Err(ConstFault::Coded { expression: expr, code: "E0909", message, label: "literal out of range" })
            }
            _ => Ok(()),
        }
    }

    /// The `f64` of a value, or the fault of an ill-typed read (the type checker rules it out).
    pub(super) fn real(expr: BodyExpressionId, value: TypeConstant) -> Result<f64, ConstFault> {
        match value {
            TypeConstant::Real(r) => Ok(r.get()),
            TypeConstant::Bool(_) => Err(ConstFault::mistyped(expr, "a `bool` where an `f64` is required")),
            TypeConstant::Integer(_) => Err(ConstFault::mistyped(expr, "an integer where an `f64` is required")),
            TypeConstant::Aggregate(_) => Err(ConstFault::mistyped(expr, "a composite value where an `f64` is required")),
            TypeConstant::FloatBits(_) | TypeConstant::Wide(_) => Err(ConstFault::mistyped(expr, "a number-width value where an `f64` is required")),
        }
    }

    /// Extracts a boolean constant, refusing other constant kinds at `expr`.
    pub(super) fn boolean(expr: BodyExpressionId, value: TypeConstant) -> Result<bool, ConstFault> {
        match value {
            TypeConstant::Bool(b) => Ok(b),
            TypeConstant::Real(_) => Err(ConstFault::mistyped(expr, "an `f64` where a `bool` is required")),
            TypeConstant::Integer(_) => Err(ConstFault::mistyped(expr, "an integer where a `bool` is required")),
            TypeConstant::Aggregate(_) => Err(ConstFault::mistyped(expr, "a composite value where a `bool` is required")),
            TypeConstant::FloatBits(_) | TypeConstant::Wide(_) => Err(ConstFault::mistyped(expr, "a number-width value where a `bool` is required")),
        }
    }

    /// A unary operator over `operand`, wrapped to the width of an integer result. One a written `impl Neg` or `impl Not` gives
    /// is that function run over the operand, as `binary` runs a written binary operator.
    pub(super) fn unary(&mut self, expr: BodyExpressionId, op: SyntaxUnaryOperator, operand: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        match self.operator_implementation(expr, operand) {
            Some(OperatorImplementation::Written) => return self.method(expr, operand, &[], bindings),
            Some(OperatorImplementation::Missing) => return Err(ConstFault::internal(expr, "the checker met this bound with an impl the instance does not have")),
            Some(OperatorImplementation::Structural) | None => {}
        }
        let value = self.fold(operand, bindings)?;
        if let Some(number) = self.number_unary(expr, op, operand, value) {
            return number;
        }
        if let (TypeConstant::Integer(v), Some(width)) = (value, self.width(expr)) {
            return match op {
                SyntaxUnaryOperator::Neg => Ok(width.wrap(v.wrapping_neg())),
                SyntaxUnaryOperator::Not => Ok(width.wrap(!v)),
            };
        }
        match op {
            SyntaxUnaryOperator::Neg => Ok(TypeConstant::Real(IrReal::new(-Self::real(operand, value)?))),
            SyntaxUnaryOperator::Not => Ok(TypeConstant::Bool(!Self::boolean(operand, value)?)),
        }
    }

    /// A binary operator over `lhs` and `rhs`: `&&` and `||` stop at a left operand that decides.
    pub(super) fn binary(&mut self, expr: BodyExpressionId, op: BinaryOperator, lhs: BodyExpressionId, rhs: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        // two `str` compare by their texts (§1.2.9)
        if matches!(self.typed(lhs), Some(CheckedType::Str)) {
            return self.text_comparison(expr, op, (lhs, rhs), bindings);
        }
        // an operator a written `impl` gives, or a bound gives and the instance picks the `impl` of, is that function run over its
        // operands, which the call evaluates, each once, as a method call does (§1.5.18); `&&` and `||` give it the right operand as a
        // closure. One no impl and no derive gives is refused by name, never read as the structural operator
        match self.operator_implementation(expr, lhs) {
            Some(OperatorImplementation::Written) => {
                return match self.operator_function(expr, lhs) {
                    Some(function) if matches!(op, BinaryOperator::And | BinaryOperator::Or) => self.logical_impl(expr, function, lhs, rhs, bindings),
                    _ => self.method(expr, lhs, &[rhs], bindings),
                };
            }
            Some(OperatorImplementation::Missing) => return Err(ConstFault::internal(expr, "the checker met this bound with an impl the instance does not have")),
            Some(OperatorImplementation::Structural) | None => {}
        }
        let left = match self.fold(lhs, bindings) {
            Ok(left) => left,
            // a left operand of `&&` or `||` the probe does not know: either side may be the value (`open_branches.rs`)
            Err(fault) if matches!(op, BinaryOperator::And | BinaryOperator::Or) && self.opens_branch(&fault) => return self.either_side(expr, op, fault, rhs, bindings),
            // the right operand is read as well: a param it reads decides with the left one (`open_branches.rs`)
            Err(fault) if self.opens_branch(&fault) => {
                self.read_as_well(rhs, bindings);
                return Err(fault);
            }
            Err(fault) => return Err(fault),
        };
        // `&&` and `||` short-circuit on the left operand, as in the source: the right side is not read.
        match op {
            BinaryOperator::And if !Self::boolean(lhs, left)? => return Ok(TypeConstant::Bool(false)),
            BinaryOperator::Or if Self::boolean(lhs, left)? => return Ok(TypeConstant::Bool(true)),
            _ => {}
        }
        // the right operand of `&&` and `||` is the closure `|| rhs` (H.10): its `return` and `?` leave it alone
        let right = if matches!(op, BinaryOperator::And | BinaryOperator::Or) {
            let closure = FnValue::Closure { site: rhs, params: Vec::new(), body: rhs, captured: self.locals.clone(), made: self.made_here(bindings) };
            self.apply_value(expr, closure, Vec::new(), bindings)?
        } else {
            self.fold(rhs, bindings)?
        };
        if self.composite_of(left).is_some() || self.composite_of(right).is_some() {
            return self.composite_binary(expr, op, lhs, left, right);
        }
        self.known_binary(expr, op, (lhs, left), (rhs, right))
    }

    /// `lhs || rhs` or `lhs && rhs` whose left operand the probe does not know (`cause`): the param it reads decides, and the
    /// right operand runs as on the path where the left does not decide; the value is the one both sides give, else unknown.
    fn either_side(&mut self, expr: BodyExpressionId, op: BinaryOperator, cause: ConstFault, rhs: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        self.decided_by(&cause);
        let decided = TypeConstant::Bool(op == BinaryOperator::Or);
        let closure = FnValue::Closure { site: rhs, params: Vec::new(), body: rhs, captured: self.locals.clone(), made: self.made_here(bindings) };
        match self.apply_value(expr, closure, Vec::new(), bindings) {
            Ok(right) if right == decided => Ok(decided),
            Ok(_) => Ok(self.unknown_from(cause)),
            Err(fault) if self.opens_branch(&fault) => {
                self.decided_by(&fault);
                Ok(self.unknown_from(cause))
            }
            Err(fault) => Err(fault),
        }
    }

    /// `lhs || rhs` or `lhs && rhs` of the `impl` function `function`: its body over the left operand and the closure `|| rhs`, which
    /// reads what the operator's locals hold where it is written, so the right operand runs only where the `impl` calls it (H.10).
    fn logical_impl(&mut self, expr: BodyExpressionId, function: DeclarationId, lhs: BodyExpressionId, rhs: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let receiver = ControlArgument { value: self.fold(lhs, bindings)? };
        let closure = FnValue::Closure { site: rhs, params: Vec::new(), body: rhs, captured: self.locals.clone(), made: self.made_here(bindings) };
        let closure = self.function_constant(closure);
        self.apply_function(expr, function, vec![receiver, ControlArgument { value: closure }])
    }

    /// An operator over two operands, `(expression, value)` each.
    pub(super) fn known_binary(&mut self, expr: BodyExpressionId, op: BinaryOperator, (lhs, left): (BodyExpressionId, TypeConstant), (rhs, right): (BodyExpressionId, TypeConstant)) -> Result<TypeConstant, ConstFault> {
        if let Some(number) = self.number_binary(expr, op, (lhs, left), (rhs, right)) {
            return number;
        }
        // a shift amount of any width saturates (§1.5.20): past the width of the shifted value it gives the mathematical result
        if matches!(op, BinaryOperator::Shl | BinaryOperator::Shr)
            && let (TypeConstant::Integer(a), TypeConstant::Wide(_)) = (left, right)
            && let Some(amount) = self.saturated_integer(rhs, right)
        {
            return self.integer_binary(expr, op, a, (rhs, amount));
        }
        if let (TypeConstant::Integer(a), TypeConstant::Integer(b)) = (left, right) {
            return self.integer_binary(expr, op, a, (rhs, b));
        }
        let real = |value: f64| Ok(TypeConstant::Real(IrReal::new(value)));
        match op {
            BinaryOperator::And | BinaryOperator::Or => Ok(TypeConstant::Bool(Self::boolean(rhs, right)?)),
            BinaryOperator::BitAnd | BinaryOperator::BitOr | BinaryOperator::BitXor => {
                let (a, b) = (Self::boolean(lhs, left)?, Self::boolean(rhs, right)?);
                Ok(TypeConstant::Bool(match op {
                    BinaryOperator::BitAnd => a & b,
                    BinaryOperator::BitOr => a | b,
                    _ => a ^ b,
                }))
            }
            BinaryOperator::Eq | BinaryOperator::Ne => {
                let equal = match (left, right) {
                    (TypeConstant::Real(a), TypeConstant::Real(b)) => a.get() == b.get(),
                    (TypeConstant::Bool(a), TypeConstant::Bool(b)) => a == b,
                    _ => return Err(ConstFault::mistyped(expr, "a comparison of an `f64` and a `bool`")),
                };
                Ok(TypeConstant::Bool(equal == (op == BinaryOperator::Eq)))
            }
            _ => {
                let (a, b) = (Self::real(lhs, left)?, Self::real(rhs, right)?);
                match op {
                    BinaryOperator::Add => real(a + b),
                    BinaryOperator::Sub => real(a - b),
                    BinaryOperator::Mul => real(a * b),
                    BinaryOperator::Div => real(a / b),
                    // §1.5.22: the remainder of the division truncated toward zero, with the sign of the dividend (Rust's `%`)
                    BinaryOperator::Rem => real(a % b),
                    BinaryOperator::LessThan => Ok(TypeConstant::Bool(a < b)),
                    BinaryOperator::LessEqual => Ok(TypeConstant::Bool(a <= b)),
                    BinaryOperator::GreaterThan => Ok(TypeConstant::Bool(a > b)),
                    BinaryOperator::GreaterEqual => Ok(TypeConstant::Bool(a >= b)),
                    _ => Err(ConstFault::without_row(expr, "this operator")),
                }
            }
        }
    }

    /// The panic of a shift by the negative amount `amount` of type `amount_ty` at `expr` (§1.5.20): its message names the shift as
    /// the run's does (`a shift by a negative amount: `<<` by Int<8> -1`), so a required evaluation and a run say the same.
    pub(super) fn negative_shift(expr: BodyExpressionId, op: BinaryOperator, amount_ty: &CheckedType, amount: Option<i128>) -> ConstFault {
        let operator = if op == BinaryOperator::Shl { "<<" } else { ">>" };
        let width = match amount_ty {
            CheckedType::Integer(bits) => format!("Int<{bits}>"),
            other => format!("{other:?}"),
        };
        let amount = amount.map_or_else(|| "below -2^127".to_string(), |value| value.to_string());
        Self::panic(expr, &format!("a shift by a negative amount: `{operator}` by {width} {amount}"))
    }

    /// An operator over two integers. The operands have the result's type, a shift amount (`rhs`, the expression, and its
    /// value) any integer type; the result wraps to the type the checker gave `expr`.
    pub(super) fn integer_binary(&self, expr: BodyExpressionId, op: BinaryOperator, a: i128, (rhs, b): (BodyExpressionId, i128)) -> Result<TypeConstant, ConstFault> {
        let compare = |holds: bool| Ok(TypeConstant::Bool(holds));
        match op {
            BinaryOperator::LessThan => return compare(a < b),
            BinaryOperator::LessEqual => return compare(a <= b),
            BinaryOperator::GreaterThan => return compare(a > b),
            BinaryOperator::GreaterEqual => return compare(a >= b),
            BinaryOperator::Eq => return compare(a == b),
            BinaryOperator::Ne => return compare(a != b),
            _ => {}
        }
        let Some(width) = self.width(expr) else {
            return Err(ConstFault::mistyped(expr, "an integer operator outside an integer type"));
        };
        let panic = |what: &str| Err(ConstFault::Panic { expression: expr, what: what.to_string() });
        let value = match op {
            BinaryOperator::Add => a.wrapping_add(b),
            BinaryOperator::Sub => a.wrapping_sub(b),
            BinaryOperator::Mul => a.wrapping_mul(b),
            BinaryOperator::Div if b == 0 => return panic("an integer division by zero"),
            BinaryOperator::Rem if b == 0 => return panic("an integer remainder by zero"),
            BinaryOperator::Div => a.wrapping_div(b),
            BinaryOperator::Rem => a.wrapping_rem(b),
            BinaryOperator::BitAnd => a & b,
            BinaryOperator::BitOr => a | b,
            BinaryOperator::BitXor => a ^ b,
            BinaryOperator::Shl | BinaryOperator::Shr if b < 0 => return Err(Self::negative_shift(expr, op, &self.typed(rhs).unwrap_or(CheckedType::Integer(width.bits)), Some(b))),
            // G5: a shift by the width or more is the mathematical result truncated to the width.
            BinaryOperator::Shl if b >= i128::from(width.bits) => 0,
            BinaryOperator::Shr if b >= i128::from(width.bits) => {
                if a < 0 {
                    -1
                } else {
                    0
                }
            }
            BinaryOperator::Shl => a << b,
            // `a` is held sign-extended, so `>>` is arithmetic for a signed type and logical for
            // an unsigned one (whose value is never negative).
            BinaryOperator::Shr => a >> b,
            _ => return Err(ConstFault::without_row(expr, "this operator on integers")),
        };
        Ok(width.wrap(value))
    }

    /// The type of `expr` in the instance being evaluated, a width no fold of its tokens reads (`UInt<{two() * N}>`)
    /// evaluated by the rule of a const argument.
    pub(in crate::elaboration) fn settled_type(&mut self, expr: BodyExpressionId) -> Result<Option<CheckedType>, ConstFault> {
        let typed = self.typed(expr);
        let Some(CheckedType::GenericInteger { signed, width: ConstTerm::Expression(width) }) = &typed else { return Ok(typed) };
        let (signed, width) = (*signed, *width);
        let bits = match self.const_argument(width)? {
            ConstTerm::Value(count) => u32::try_from(count).ok().filter(|bits| *bits > 0),
            _ => None,
        };
        Ok(match bits {
            Some(bits) if signed => Some(CheckedType::Integer(bits)),
            Some(bits) => Some(CheckedType::UnsignedInteger(bits)),
            None => typed,
        })
    }

    /// `operand as T`: among the integer types by truncation and sign extension (§1 rule 1),
    /// from `f64` saturating with NaN as 0 (G4), from `bool` as 0 or 1; to `f64` exactly as the
    /// compiled code converts.
    pub(super) fn cast(&mut self, expr: BodyExpressionId, operand: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        if let Some(open) = self.width_left_open(expr) {
            return open;
        }
        let value = self.fold(operand, bindings)?;
        // a type to the same type is the value: a definition, not an impl (§1.4.5), whatever the type is
        if let (Some(from), Some(to)) = (self.typed(operand), self.typed(expr))
            && from == to
        {
            return Ok(value);
        }
        // An enum value is folded to its variant's position (held with its parts when a variant has fields); `as` reads its discriminant (§1.3.7).
        let value = match value {
            TypeConstant::Aggregate(_) => match self.composite_of(value).map(|c| c.kind) {
                Some(CompositeKind::Variant(position)) => TypeConstant::Integer(i128::from(position)),
                _ => return Err(ConstFault::mistyped(expr, "a cast of a composite value")),
            },
            other => other,
        };
        let value = match (self.typed(operand), value) {
            (Some(CheckedType::Enum(Nominal { declaration: decl, .. })), TypeConstant::Integer(position)) => match self.types.enum_tag(decl).and_then(|t| t.discriminants.get(position as usize)) {
                Some(discriminant) => TypeConstant::Integer(*discriminant),
                None => return Err(ConstFault::mistyped(expr, "a cast of a variant outside its enum")),
            },
            (_, value) => value,
        };
        if let Some(source) = self.typed(operand)
            && let Some(number) = self.number_cast(expr, &source, value)
        {
            return number;
        }
        let converted = match (self.settled_type(expr)?, value) {
            (Some(CheckedType::F64), TypeConstant::Integer(v)) => TypeConstant::Real(IrReal::new(v as f64)),
            (Some(CheckedType::F64), TypeConstant::Real(r)) => TypeConstant::Real(r),
            (Some(to), value) => match (Width::of(&to), value) {
                (Some(width), TypeConstant::Integer(v)) => width.wrap(v),
                (Some(width), TypeConstant::Real(r)) => width.saturate(r.get()),
                (Some(width), TypeConstant::Bool(b)) => width.wrap(i128::from(b)),
                (None, _) | (Some(_), TypeConstant::Aggregate(_) | TypeConstant::FloatBits(_) | TypeConstant::Wide(_)) => return Err(ConstFault::without_row(expr, "this cast")),
            },
            (None, _) => return Err(ConstFault::internal(expr, "a cast the check gave no type")),
        };
        Ok(converted)
    }
}
