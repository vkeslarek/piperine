//! [`DualRules`]: the rules of the dual numbers of the generated code (`runtime/real.rs`, `runtime/float_width.rs`), written as
//! IR, so that a written partial is the number a pass of dual numbers gives (derivatives design 6.2). A sum, a product, a
//! quotient and a remainder multiply their tangents out; every function of one argument, and each of the two parts of a
//! function of two, holds a tangent that is 0 at 0 (`sqrt(0)` has an infinite slope and, for a tangent 0, a derivative 0);
//! `min`, `max` and `clamp` take the tangent of the value chosen.

use crate::ids::ExpressionId;
use crate::model::{BinaryOp, Expression, IrOrigin, Terminal, ValueMethod, ValueType};

use super::forward::Rereads;
use super::rules::TangentRules;
use super::{Differentiation, NotDifferentiable, ReadColumn, Variable};

/// The rules of the written partials.
pub(super) struct DualRules;

/// A call of a method with its slopes to write: one of two arguments, `whole` the form itself.
struct MethodCall<'a> {
    /// The method called.
    method: ValueMethod,
    /// Its receiver.
    receiver: ExpressionId,
    /// Its arguments.
    arguments: &'a [ExpressionId],
    /// The form of the call, whose value a slope may read.
    whole: ExpressionId,
}

impl TangentRules for DualRules {
    fn read(&self, variable: Variable, kind: &Expression) -> Option<Option<f64>> {
        let Variable::Read(column) = variable else { return None };
        let own = |read: ReadColumn| Some((column == read).then_some(1.0));
        match kind {
            Expression::Probe { plus, minus } => {
                let pin = |end: Terminal| matches!(end, Terminal::Node(node) if column == ReadColumn::Node(node));
                Some(match (pin(*plus), pin(*minus)) {
                    (true, false) => Some(1.0),
                    (false, true) => Some(-1.0),
                    _ => None,
                })
            }
            Expression::Flow { branch } => own(ReadColumn::Flow(*branch)),
            Expression::Limit { site, .. } => own(ReadColumn::Limit(*site)),
            Expression::History(site) => own(ReadColumn::History(*site)),
            Expression::Noise(source) => own(ReadColumn::Noise(*source)),
            Expression::Stimulus { site, .. } => own(ReadColumn::Stimulus(*site)),
            _ => None,
        }
    }

    fn negated(&self, differentiation: &mut Differentiation<'_>, inner: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if differentiation.is_zero(inner) {
            return inner;
        }
        let negative = differentiation.constant(-1.0, origin);
        self.chained(differentiation, negative, inner, origin)
    }

    fn quotient(&self, differentiation: &mut Differentiation<'_>, (whole, _, divisor): (ExpressionId, ExpressionId, ExpressionId), (a, b): (ExpressionId, ExpressionId), origin: &IrOrigin) -> ExpressionId {
        // (1.0 / b)·da + (-q / b)·db
        let left = if differentiation.is_zero(a) {
            a
        } else {
            let one = differentiation.one(origin);
            let read = differentiation.again(divisor);
            let factor = differentiation.quotient(one, read, origin);
            differentiation.product(factor, a, origin)
        };
        let right = if differentiation.is_zero(b) {
            b
        } else {
            let value = differentiation.again(whole);
            let negated = differentiation.negate(value, origin);
            let read = differentiation.again(divisor);
            let factor = differentiation.quotient(negated, read, origin);
            differentiation.product(factor, b, origin)
        };
        differentiation.sum(left, right, origin)
    }

    fn remainder(&self, differentiation: &mut Differentiation<'_>, (dividend, divisor): (ExpressionId, ExpressionId), (a, b): (ExpressionId, ExpressionId), origin: &IrOrigin) -> ExpressionId {
        // da + (-(a / b).trunc())·db
        if differentiation.is_zero(b) {
            return a;
        }
        let (dividend, divisor) = (differentiation.again(dividend), differentiation.again(divisor));
        let ratio = differentiation.quotient(dividend, divisor, origin);
        let integer = differentiation.method_of(ValueMethod::Trunc, ratio, &[], origin);
        let negated = differentiation.negate(integer, origin);
        let right = differentiation.product(negated, b, origin);
        differentiation.sum(a, right, origin)
    }

    fn method(&self, differentiation: &mut Differentiation<'_>, method: ValueMethod, receiver: ExpressionId, arguments: &[ExpressionId], whole: ExpressionId, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let tangents: Vec<ExpressionId> = std::iter::once(receiver).chain(arguments.iter().copied()).map(|operand| differentiation.scalar(operand)).collect::<Result<_, _>>()?;
        if tangents.iter().all(|tangent| differentiation.is_zero(*tangent)) {
            return Ok(differentiation.zero(origin));
        }
        Ok(match method {
            ValueMethod::Atan2 | ValueMethod::Powf | ValueMethod::Hypot | ValueMethod::RemEuclid | ValueMethod::MulAdd => self.of_two(differentiation, &MethodCall { method, receiver, arguments, whole }, &tangents, origin),
            ValueMethod::Min | ValueMethod::Max => self.chosen(differentiation, method, receiver, arguments[0], (tangents[0], tangents[1]), origin),
            // the rule of `clamp` is that of `ddx`: the tangent of the side taken
            ValueMethod::Clamp => differentiation.method(method, receiver, arguments, whole, origin)?,
            ValueMethod::FiniteOrZero => self.finite(differentiation, receiver, tangents[0], origin),
            ValueMethod::Floor | ValueMethod::Ceil | ValueMethod::Round | ValueMethod::Trunc | ValueMethod::Signum | ValueMethod::DivEuclid => differentiation.zero(origin),
            ValueMethod::AbsDiff | ValueMethod::LeadingZeros | ValueMethod::TrailingZeros | ValueMethod::CountOnes | ValueMethod::RotateLeft | ValueMethod::RotateRight | ValueMethod::Pow | ValueMethod::SaturatingAdd | ValueMethod::SaturatingSub | ValueMethod::SaturatingMul | ValueMethod::AddOverflows | ValueMethod::SubOverflows | ValueMethod::MulOverflows | ValueMethod::IsNan | ValueMethod::IsFinite | ValueMethod::IsInfinite => differentiation.zero(origin),
            one_argument => {
                let moved = tangents[0];
                if differentiation.is_zero(moved) {
                    return Ok(moved);
                }
                let slope = self.slope(differentiation, one_argument, receiver, arguments, whole, origin)?;
                self.chained(differentiation, slope, moved, origin)
            }
        })
    }

    fn chained(&self, differentiation: &mut Differentiation<'_>, slope: ExpressionId, moved: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        let product = differentiation.product(slope, moved, origin);
        // a tangent known here is not 0 and needs no test
        if differentiation.literal(moved).is_some() {
            return product;
        }
        let read = differentiation.again(moved);
        let zero = differentiation.zero(origin);
        let still = differentiation.add_expression(Expression::Binary { operator: BinaryOp::Eq, left: read, right: zero }, ValueType::Bool, origin);
        let nothing = differentiation.zero(origin);
        let width = differentiation.width.clone();
        differentiation.add_expression(Expression::If { condition: still, then: nothing, otherwise: product }, width, origin)
    }

    fn rereads(&self, kind: &Expression, types: &[ValueType], moves: &[bool]) -> Rereads {
        let any = moves.contains(&true);
        let at = |index: usize| moves.get(index).copied().unwrap_or(false);
        let all = vec![any; moves.len()];
        let read = |whole: bool| Rereads { moves: any, operands: all.clone(), whole };
        match kind {
            // the zero test reads the tangent of the operand: an operand that moves is bound with it
            Expression::Unary { .. } => read(false),
            Expression::Method { method, .. } => match method {
                ValueMethod::Floor | ValueMethod::Ceil | ValueMethod::Round | ValueMethod::Trunc | ValueMethod::Signum | ValueMethod::DivEuclid => Rereads { moves: false, operands: vec![false; moves.len()], whole: false },
                ValueMethod::Exp | ValueMethod::Sqrt | ValueMethod::Tan | ValueMethod::Tanh | ValueMethod::Cbrt | ValueMethod::Hypot => read(any),
                ValueMethod::Powf | ValueMethod::RemEuclid => read(at(1)),
                ValueMethod::Copysign => read(at(0)),
                _ => read(false),
            },
            _ => Rereads::of(kind, types, moves),
        }
    }
}

impl DualRules {
    /// The slope of the function `method` of one argument, the tangent of which is `slope · d(receiver)`.
    fn slope(&self, differentiation: &mut Differentiation<'_>, method: ValueMethod, receiver: ExpressionId, arguments: &[ExpressionId], whole: ExpressionId, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        Ok(match method {
            ValueMethod::Exp => differentiation.again(whole),
            ValueMethod::Ln | ValueMethod::Sqrt | ValueMethod::Cbrt | ValueMethod::Ln1p => self.reciprocal_slope(differentiation, method, receiver, whole, origin),
            ValueMethod::Sin | ValueMethod::Cos | ValueMethod::Tan | ValueMethod::Sinh | ValueMethod::Cosh | ValueMethod::Tanh | ValueMethod::Asin | ValueMethod::Acos | ValueMethod::Atan => self.angle_slope(differentiation, method, receiver, whole, origin),
            ValueMethod::Log10 | ValueMethod::Log2 => self.logarithm_slope(differentiation, method, receiver, origin),
            ValueMethod::ExpM1 => differentiation.method_again(ValueMethod::Exp, receiver, &[], origin),
            ValueMethod::Fract => differentiation.one(origin),
            ValueMethod::ToDegrees | ValueMethod::ToRadians => {
                if differentiation.width == ValueType::F64 {
                    differentiation.constant(if method == ValueMethod::ToDegrees { 180.0 / std::f64::consts::PI } else { std::f64::consts::PI / 180.0 }, origin)
                } else {
                    let one = differentiation.one(origin);
                    differentiation.method_of(method, one, &[], origin)
                }
            }
            ValueMethod::Abs => self.magnitude_slope(differentiation, receiver, origin),
            ValueMethod::Copysign => {
                let one = differentiation.one(origin);
                let of_receiver = differentiation.method_again(ValueMethod::Copysign, one, &[receiver], origin);
                let of_result = differentiation.method_again(ValueMethod::Copysign, one, &[whole], origin);
                differentiation.product(of_receiver, of_result, origin)
            }
            ValueMethod::Powi => self.integer_power_slope(differentiation, receiver, arguments[0], origin),
            _ => return Err(NotDifferentiable { form: Differentiation::METHOD_WITHOUT_A_SLOPE, origin: origin.clone(), pass: None }),
        })
    }

    /// The slope of `ln`, `sqrt`, `cbrt` or `ln_1p`, each a quotient.
    fn reciprocal_slope(&self, differentiation: &mut Differentiation<'_>, method: ValueMethod, receiver: ExpressionId, whole: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        match method {
            ValueMethod::Ln => {
                let (one, read) = (differentiation.one(origin), differentiation.again(receiver));
                differentiation.quotient(one, read, origin)
            }
            ValueMethod::Sqrt => {
                let (half, root) = (differentiation.constant(0.5, origin), differentiation.again(whole));
                differentiation.quotient(half, root, origin)
            }
            ValueMethod::Cbrt => {
                let three = differentiation.constant(3.0, origin);
                let tripled = differentiation.product_with(three, whole, origin);
                let denominator = differentiation.product_with(tripled, whole, origin);
                let one = differentiation.one(origin);
                differentiation.quotient(one, denominator, origin)
            }
            // `ln_1p`
            _ => {
                let (one, read) = (differentiation.one(origin), differentiation.again(receiver));
                let denominator = differentiation.sum(one, read, origin);
                let above = differentiation.one(origin);
                differentiation.quotient(above, denominator, origin)
            }
        }
    }

    /// The slope of `log10` or `log2`.
    fn logarithm_slope(&self, differentiation: &mut Differentiation<'_>, method: ValueMethod, receiver: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        let (base, logarithm) = if method == ValueMethod::Log10 { (10.0, std::f64::consts::LN_10) } else { (2.0, std::f64::consts::LN_2) };
        let scale = if differentiation.width == ValueType::F64 {
            differentiation.constant(logarithm, origin)
        } else {
            let base = differentiation.constant(base, origin);
            differentiation.method_of(ValueMethod::Ln, base, &[], origin)
        };
        let denominator = differentiation.product_of(receiver, scale, origin);
        let one = differentiation.one(origin);
        differentiation.quotient(one, denominator, origin)
    }

    /// The slope of `abs`: the sign of the receiver, 0 at 0.
    fn magnitude_slope(&self, differentiation: &mut Differentiation<'_>, receiver: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        let above = self.compared_with_zero(differentiation, BinaryOp::GreaterThan, receiver, origin);
        let below = self.compared_with_zero(differentiation, BinaryOp::LessThan, receiver, origin);
        let (one, negative, zero) = (differentiation.one(origin), differentiation.constant(-1.0, origin), differentiation.zero(origin));
        let width = differentiation.width.clone();
        let rest = differentiation.add_expression(Expression::If { condition: below, then: negative, otherwise: zero }, width.clone(), origin);
        differentiation.add_expression(Expression::If { condition: above, then: one, otherwise: rest }, width, origin)
    }

    /// The slope of `powi`, 0 for the exponent 0.
    fn integer_power_slope(&self, differentiation: &mut Differentiation<'_>, receiver: ExpressionId, exponent: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if differentiation.constant_exponent(exponent) == Some(0.0) {
            return differentiation.zero(origin);
        }
        let exponent_type = differentiation.type_of(exponent);
        let one = differentiation.add_expression(Expression::Integer(1), exponent_type.clone(), origin);
        let read = differentiation.again(exponent);
        let lowered = differentiation.add_expression(Expression::Binary { operator: BinaryOp::Sub, left: read, right: one }, exponent_type.clone(), origin);
        let base = differentiation.again(receiver);
        let reduced = differentiation.method_of(ValueMethod::Powi, base, &[lowered], origin);
        let read = differentiation.again(exponent);
        let width = differentiation.width.clone();
        let factor = differentiation.add_expression(Expression::Cast { expression: read, to: width.clone() }, width, origin);
        let scaled = differentiation.product(factor, reduced, origin);
        if differentiation.constant_exponent(exponent).is_some() {
            return scaled;
        }
        let nothing = differentiation.add_expression(Expression::Integer(0), exponent_type, origin);
        self.unless_zero(differentiation, exponent, nothing, scaled, origin)
    }

    /// The slope of a trigonometric or a hyperbolic function, or of an inverse of one.
    fn angle_slope(&self, differentiation: &mut Differentiation<'_>, method: ValueMethod, receiver: ExpressionId, whole: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        match method {
            ValueMethod::Sin => differentiation.method_again(ValueMethod::Cos, receiver, &[], origin),
            ValueMethod::Cos => {
                let sine = differentiation.method_again(ValueMethod::Sin, receiver, &[], origin);
                differentiation.negate(sine, origin)
            }
            ValueMethod::Sinh => differentiation.method_again(ValueMethod::Cosh, receiver, &[], origin),
            ValueMethod::Cosh => differentiation.method_again(ValueMethod::Sinh, receiver, &[], origin),
            ValueMethod::Tan | ValueMethod::Tanh => {
                let square = differentiation.square(whole, origin);
                let one = differentiation.one(origin);
                if method == ValueMethod::Tan { differentiation.sum(one, square, origin) } else { differentiation.difference(one, square, origin) }
            }
            ValueMethod::Asin | ValueMethod::Acos => {
                let square = differentiation.square(receiver, origin);
                let one = differentiation.one(origin);
                let gap = differentiation.difference(one, square, origin);
                let root = differentiation.method_of(ValueMethod::Sqrt, gap, &[], origin);
                let above = differentiation.constant(if method == ValueMethod::Asin { 1.0 } else { -1.0 }, origin);
                differentiation.quotient(above, root, origin)
            }
            // `atan`
            _ => {
                let square = differentiation.square(receiver, origin);
                let one = differentiation.one(origin);
                let norm = differentiation.sum(one, square, origin);
                let above = differentiation.one(origin);
                differentiation.quotient(above, norm, origin)
            }
        }
    }

    /// The two parts `a·da + b·db` of a function of two arguments, a part whose tangent is 0 contributing nothing; the addend of
    /// `mul_add` adds its tangent.
    fn of_two(&self, differentiation: &mut Differentiation<'_>, call: &MethodCall<'_>, tangents: &[ExpressionId], origin: &IrOrigin) -> ExpressionId {
        let (d_receiver, d_other) = (tangents[0], tangents[1]);
        let left = if differentiation.is_zero(d_receiver) {
            d_receiver
        } else {
            let factor = self.receiver_factor(differentiation, call, origin);
            self.chained(differentiation, factor, d_receiver, origin)
        };
        let right = if differentiation.is_zero(d_other) {
            d_other
        } else {
            let factor = self.other_factor(differentiation, call, origin);
            self.chained(differentiation, factor, d_other, origin)
        };
        let sum = differentiation.sum(left, right, origin);
        match (call.method, tangents.get(2)) {
            (ValueMethod::MulAdd, Some(addend)) => differentiation.sum(sum, *addend, origin),
            _ => sum,
        }
    }

    /// The factor `a` of the receiver's tangent in a function of two arguments.
    fn receiver_factor(&self, differentiation: &mut Differentiation<'_>, call: &MethodCall<'_>, origin: &IrOrigin) -> ExpressionId {
        let (receiver, other) = (call.receiver, call.arguments[0]);
        match call.method {
            // x / (x² + y²) of `y.atan2(x)`
            ValueMethod::Atan2 => {
                let norm = self.norm(differentiation, receiver, other, origin);
                let x = differentiation.again(other);
                differentiation.quotient(x, norm, origin)
            }
            ValueMethod::Powf => self.power_slope(differentiation, receiver, other, origin),
            ValueMethod::Hypot => {
                let (x, h) = (differentiation.again(receiver), differentiation.again(call.whole));
                differentiation.quotient(x, h, origin)
            }
            ValueMethod::MulAdd => differentiation.again(other),
            // 1.0 · dx
            _ => differentiation.one(origin),
        }
    }

    /// The factor `b` of the second operand's tangent in a function of two arguments.
    fn other_factor(&self, differentiation: &mut Differentiation<'_>, call: &MethodCall<'_>, origin: &IrOrigin) -> ExpressionId {
        let (receiver, other) = (call.receiver, call.arguments[0]);
        match call.method {
            // -y / (x² + y²)
            ValueMethod::Atan2 => {
                let norm = self.norm(differentiation, receiver, other, origin);
                let y = differentiation.again(receiver);
                let negated = differentiation.negate(y, origin);
                differentiation.quotient(negated, norm, origin)
            }
            // x^e · ln(x)
            ValueMethod::Powf => {
                let logarithm = differentiation.method_again(ValueMethod::Ln, receiver, &[], origin);
                let power = differentiation.again(call.whole);
                differentiation.product(power, logarithm, origin)
            }
            ValueMethod::Hypot => {
                let (y, h) = (differentiation.again(other), differentiation.again(call.whole));
                differentiation.quotient(y, h, origin)
            }
            ValueMethod::MulAdd => differentiation.again(receiver),
            // -((x - r) / d)
            _ => {
                let (x, r) = (differentiation.again(receiver), differentiation.again(call.whole));
                let difference = differentiation.difference(x, r, origin);
                let divisor = differentiation.again(other);
                let quotient = differentiation.quotient(difference, divisor, origin);
                differentiation.negate(quotient, origin)
            }
        }
    }

    /// `x·x + y·y` of `y.atan2(x)`.
    fn norm(&self, differentiation: &mut Differentiation<'_>, receiver: ExpressionId, other: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        let (x, y) = (differentiation.square(other, origin), differentiation.square(receiver, origin));
        differentiation.sum(x, y, origin)
    }

    /// `0.0` where `e == 0`, else `e · x^(e − 1)`.
    fn power_slope(&self, differentiation: &mut Differentiation<'_>, base: ExpressionId, exponent: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if differentiation.constant_exponent(exponent) == Some(0.0) {
            return differentiation.zero(origin);
        }
        let one = differentiation.one(origin);
        let read = differentiation.again(exponent);
        let lowered = differentiation.difference(read, one, origin);
        let x = differentiation.again(base);
        let reduced = differentiation.method_of(ValueMethod::Powf, x, &[lowered], origin);
        let scaled = differentiation.product_of(exponent, reduced, origin);
        if differentiation.constant_exponent(exponent).is_some() {
            return scaled;
        }
        let exponent_type = differentiation.type_of(exponent);
        let nothing = differentiation.zero_of(&exponent_type, origin);
        self.unless_zero(differentiation, exponent, nothing, scaled, origin)
    }

    /// `slope`, or 0 where `exponent` equals `nothing` in the run.
    fn unless_zero(&self, differentiation: &mut Differentiation<'_>, exponent: ExpressionId, nothing: ExpressionId, slope: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        let read = differentiation.again(exponent);
        let still = differentiation.add_expression(Expression::Binary { operator: BinaryOp::Eq, left: read, right: nothing }, ValueType::Bool, origin);
        let zero = differentiation.zero(origin);
        let width = differentiation.width.clone();
        differentiation.add_expression(Expression::If { condition: still, then: zero, otherwise: slope }, width, origin)
    }

    /// The tangent of the operand `min` (or `max`) returns: the receiver's when the other is NaN, when the receiver comes
    /// first, and on a tie where its zero is the signed one the value takes (H.2 rule 3).
    fn chosen(&self, differentiation: &mut Differentiation<'_>, method: ValueMethod, receiver: ExpressionId, other: ExpressionId, (d_receiver, d_other): (ExpressionId, ExpressionId), origin: &IrOrigin) -> ExpressionId {
        let minimum = method == ValueMethod::Min;
        let read = differentiation.again(other);
        let other_is_nan = differentiation.add_expression(Expression::Method { method: ValueMethod::IsNan, receiver: read, arguments: Vec::new() }, ValueType::Bool, origin);
        let before = differentiation.compared(if minimum { BinaryOp::LessThan } else { BinaryOp::GreaterThan }, receiver, other, origin);
        let tied = differentiation.compared(BinaryOp::Eq, receiver, other, origin);
        let receiver_signed = self.signed(differentiation, receiver, origin);
        let other_signed = self.signed(differentiation, other, origin);
        let (first, second) = if minimum { (receiver_signed, self.not(differentiation, other_signed, origin)) } else { (self.not(differentiation, receiver_signed, origin), other_signed) };
        let takes = self.either(differentiation, BinaryOp::Or, first, second, origin);
        let tie = self.either(differentiation, BinaryOp::And, tied, takes, origin);
        let ordered = self.either(differentiation, BinaryOp::Or, before, tie, origin);
        let condition = self.either(differentiation, BinaryOp::Or, other_is_nan, ordered, origin);
        let width = differentiation.width.clone();
        differentiation.add_expression(Expression::If { condition, then: d_receiver, otherwise: d_other }, width, origin)
    }

    /// Whether the sign bit of `operand` is set, as `1.0.copysign(operand) < 0.0`.
    fn signed(&self, differentiation: &mut Differentiation<'_>, operand: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        let one = differentiation.one(origin);
        let sign = differentiation.method_again(ValueMethod::Copysign, one, &[operand], origin);
        let zero = differentiation.zero(origin);
        differentiation.add_expression(Expression::Binary { operator: BinaryOp::LessThan, left: sign, right: zero }, ValueType::Bool, origin)
    }

    /// `!condition`.
    fn not(&self, differentiation: &mut Differentiation<'_>, condition: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        differentiation.add_expression(Expression::Unary { operator: crate::model::UnaryOp::Not, expression: condition }, ValueType::Bool, origin)
    }

    /// `left && right` or `left || right`.
    fn either(&self, differentiation: &mut Differentiation<'_>, operator: BinaryOp, left: ExpressionId, right: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        differentiation.add_expression(Expression::Binary { operator, left, right }, ValueType::Bool, origin)
    }

    /// `receiver op 0.0`.
    fn compared_with_zero(&self, differentiation: &mut Differentiation<'_>, operator: BinaryOp, receiver: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        let (read, zero) = (differentiation.again(receiver), differentiation.zero(origin));
        differentiation.add_expression(Expression::Binary { operator, left: read, right: zero }, ValueType::Bool, origin)
    }

    /// The tangent of `finite_or_zero`: the operand's, or 0 where the value or the tangent is not finite.
    fn finite(&self, differentiation: &mut Differentiation<'_>, receiver: ExpressionId, moved: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if differentiation.is_zero(moved) {
            return moved;
        }
        let value = differentiation.again(receiver);
        let value_finite = differentiation.add_expression(Expression::Method { method: ValueMethod::IsFinite, receiver: value, arguments: Vec::new() }, ValueType::Bool, origin);
        let tangent = differentiation.again(moved);
        let tangent_finite = differentiation.add_expression(Expression::Method { method: ValueMethod::IsFinite, receiver: tangent, arguments: Vec::new() }, ValueType::Bool, origin);
        let both = self.either(differentiation, BinaryOp::And, value_finite, tangent_finite, origin);
        let zero = differentiation.zero(origin);
        let width = differentiation.width.clone();
        differentiation.add_expression(Expression::If { condition: both, then: moved, otherwise: zero }, width, origin)
    }
}
