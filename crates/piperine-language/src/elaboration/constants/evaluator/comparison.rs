//! Comparison of composite constants: equality, order and the operators that read them (§3.3).

use std::cmp::Ordering;
use piperine_ir::{TypeConstant};
use piperine_numbers::half::Float16;
use piperine_numbers::quad::Float128;
use super::floats::Ieee754;
use super::{CompositeKind, ConstEval, ConstFault};
use crate::pom::{BinaryOperator, BodyExpressionId};
use crate::types::CheckedType;
use crate::elaboration::value::compound::EnumLayout;
use super::control::ControlArgument;
use super::dispatch::AssociatedItem;
use super::operator_plan::EqualityPlan;

impl ConstEval<'_, '_> {
    /// The order of the scalars `a` and `b`, values of `own` when it is known, as their type orders them (§1.5.23): a float of any
    /// width by IEEE 754 (`-0.0 == 0.0`, a NaN ordered against nothing, the inner `None`), an integer by its value, `false` before
    /// `true`. An `f64`, a `bool` and a narrow integer carry their format; a float of another width and a wide integer are read by
    /// `own`. The outer `None`: the two cannot be read at one known type.
    pub(in crate::elaboration) fn scalar_order(&self, own: Option<&CheckedType>, a: TypeConstant, b: TypeConstant) -> Option<Option<Ordering>> {
        match (a, b) {
            (TypeConstant::Real(x), TypeConstant::Real(y)) => Some(x.get().partial_cmp(&y.get())),
            (TypeConstant::Bool(x), TypeConstant::Bool(y)) => Some(Some(x.cmp(&y))),
            (TypeConstant::Integer(x), TypeConstant::Integer(y)) => Some(Some(x.cmp(&y))),
            (TypeConstant::FloatBits(_), TypeConstant::FloatBits(_)) => self.float_order(own?, a, b),
            (TypeConstant::Integer(_) | TypeConstant::Wide(_), TypeConstant::Integer(_) | TypeConstant::Wide(_)) => {
                let own = own?;
                Some(Some(self.integer_of(own, a)?.compare(&self.integer_of(own, b)?)))
            }
            _ => None,
        }
    }

    /// The order of the scalars `a` and `b` of `scalar_order`, a fault at `expr` when they cannot be read at one type.
    fn known_scalar_order(&self, expr: BodyExpressionId, own: Option<&CheckedType>, a: TypeConstant, b: TypeConstant) -> Result<Option<Ordering>, ConstFault> {
        self.scalar_order(own, a, b).ok_or_else(|| ConstFault::internal(expr, "two scalars compared with no type that reads them both"))
    }

    /// Whether the scalar `value` is the constant `named` of a pattern, a value of `own` when it is known, as the type compares them
    /// (a float pattern `0.0` matches `-0.0`, and no NaN); `None` when they cannot be read at one type.
    pub(in crate::elaboration) fn scalar_equal(&self, own: Option<&CheckedType>, value: TypeConstant, named: TypeConstant) -> Option<bool> {
        Some(self.scalar_order(own, value, named)? == Some(Ordering::Equal))
    }

    /// Whether `subject` is in the range pattern of the bounds `low` and `high` it has (`high` included when `inclusive`), values of
    /// `own` when it is known, each bound compared as the type orders them: a NaN is in no range. `None` when a bound cannot be read
    /// at the subject's type.
    pub(in crate::elaboration) fn in_pattern_range(&self, own: Option<&CheckedType>, subject: TypeConstant, (low, high): (Option<TypeConstant>, Option<TypeConstant>), inclusive: bool) -> Option<bool> {
        let above = match low {
            Some(low) => self.scalar_order(own, subject, low)?.is_some_and(Ordering::is_ge),
            None => true,
        };
        let below = match high {
            Some(high) => self.scalar_order(own, subject, high)?.is_some_and(|order| if inclusive { order.is_le() } else { order.is_lt() }),
            None => true,
        };
        Some(above && below)
    }

    /// `a op b` over two operands one of which is a composite: `==`, `!=`, `<`, `<=`, `>`, `>=`. The left operand `lhs` gives the type
    /// whose parts a derived `==` compares, each through its own impl (H.8 rule 2).
    pub(super) fn composite_binary(&mut self, expr: BodyExpressionId, op: BinaryOperator, lhs: BodyExpressionId, a: TypeConstant, b: TypeConstant) -> Result<TypeConstant, ConstFault> {
        let holds = |value: bool| Ok(TypeConstant::Bool(value));
        let own = self.typed(lhs);
        match op {
            BinaryOperator::Eq | BinaryOperator::Ne => {
                let equal = self.equal_as(expr, own.as_ref(), a, b)?;
                holds(equal == (op == BinaryOperator::Eq))
            }
            BinaryOperator::LessThan | BinaryOperator::LessEqual | BinaryOperator::GreaterThan | BinaryOperator::GreaterEqual => match self.ordering_of(expr, own.as_ref(), a, b)? {
                None => holds(false),
                Some(order) => holds(match op {
                    BinaryOperator::LessThan => order.is_lt(),
                    BinaryOperator::LessEqual => order.is_le(),
                    BinaryOperator::GreaterThan => order.is_gt(),
                    _ => order.is_ge(),
                }),
            },
            _ => Err(ConstFault::mistyped(expr, "an operator other than a comparison on a composite value")),
        }
    }

    /// Whether `a` and `b`, values of `own` when it is known, are equal as `own` compares them (H.8 rule 2): through the whole type's
    /// written `impl`, part by part when some part compares by one, else structurally. The one equality of the evaluator.
    pub(super) fn equal_as(&mut self, expr: BodyExpressionId, own: Option<&CheckedType>, a: TypeConstant, b: TypeConstant) -> Result<bool, ConstFault> {
        match own.map(|own| self.equality_plan(own)) {
            Some(EqualityPlan::Written(written)) => self.written_equal(expr, written, a, b),
            Some(EqualityPlan::Parts) | Some(EqualityPlan::Structural) | None => self.equal_parts(expr, own, a, b),
        }
    }

    /// The `bool` the written `eq` `written` gives for `a` and `b`.
    fn written_equal(&mut self, expr: BodyExpressionId, written: AssociatedItem, a: TypeConstant, b: TypeConstant) -> Result<bool, ConstFault> {
        let arguments = [a, b].map(|value| ControlArgument { value: value }).into();
        let outer = self.set_substitution(written.substitution);
        let result = self.apply_function(expr, written.item, arguments);
        self.set_substitution(outer);
        match result? {
            TypeConstant::Bool(equal) => Ok(equal),
            _ => Err(ConstFault::internal(expr, "the `eq` of a written `impl PartialEq` gave no `bool`")),
        }
    }

    /// Whether `a` and `b`, values of `own` when it is known, are equal part by part, each part as its own type compares it (H.8
    /// rule 2): the same variant and equal parts, a scalar as its type compares it.
    fn equal_parts(&mut self, expr: BodyExpressionId, own: Option<&CheckedType>, a: TypeConstant, b: TypeConstant) -> Result<bool, ConstFault> {
        self.read_compared(expr, [a, b])?;
        let (first, second) = match (self.composite_of(a).cloned(), self.composite_of(b).cloned()) {
            (Some(first), Some(second)) => (first, second),
            (None, None) => return Ok(self.known_scalar_order(expr, own, a, b)? == Some(Ordering::Equal)),
            _ => return Ok(false),
        };
        if first.kind != second.kind || first.parts.len() != second.parts.len() {
            return Ok(false);
        }
        let types = self.part_types(own, first.kind, first.parts.len());
        for (at, (left, right)) in first.parts.iter().zip(&second.parts).enumerate() {
            if !self.equal_as(expr, types.get(at), *left, *right)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether `values`, compared at `expr`, are values: neither an unknown nor hardware, whose value the run alone reads.
    fn read_compared(&self, expr: BodyExpressionId, values: [TypeConstant; 2]) -> Result<(), ConstFault> {
        values.into_iter().try_for_each(|value| {
            self.read_known(expr, value)?;
            match self.composite_of(value).map(|composite| composite.kind) {
                Some(CompositeKind::Node(_)) => Err(ConstFault::Dynamic { expression: expr, what: "the value of a signal".to_string() }),
                _ => Ok(()),
            }
        })
    }

    /// The order of `a` and `b`, values of `own` when it is known, under the derived `PartialOrd` (H.8 rule 3, §1.5.23): field by
    /// field, each part as its own type orders it, the first difference deciding; a variant by its position then its fields, `None`
    /// below every `Some`. `None` is unordered (a NaN). The one order of the evaluator.
    pub(super) fn ordering_of(&self, expr: BodyExpressionId, own: Option<&CheckedType>, a: TypeConstant, b: TypeConstant) -> Result<Option<Ordering>, ConstFault> {
        self.read_compared(expr, [a, b])?;
        let (first, second) = match (self.composite_of(a), self.composite_of(b)) {
            (Some(first), Some(second)) => (first, second),
            (None, None) => return self.known_scalar_order(expr, own, a, b),
            _ => return Ok(None),
        };
        let by_kind = match (first.kind, second.kind) {
            (CompositeKind::Variant(p), CompositeKind::Variant(q)) => p.cmp(&q),
            _ => Ordering::Equal,
        };
        if by_kind != Ordering::Equal {
            return Ok(Some(by_kind));
        }
        let types = self.part_types(own, first.kind, first.parts.len());
        for (at, (left, right)) in first.parts.iter().zip(&second.parts).enumerate() {
            match self.ordering_of(expr, types.get(at), *left, *right)? {
                Some(Ordering::Equal) => {}
                other => return Ok(other),
            }
        }
        Ok(Some(first.parts.len().cmp(&second.parts.len())))
    }

    /// The IEEE 754 order of `a` and `b` when `own` is a float of the narrow or the wide format (the outer `None` otherwise); the
    /// inner `None` is a NaN, which orders against nothing.
    fn float_order(&self, own: &CheckedType, a: TypeConstant, b: TypeConstant) -> Option<Option<Ordering>> {
        if !own.is_other_float() {
            return None;
        }
        let (x, y) = (Self::float_pattern(a)?, Self::float_pattern(b)?);
        Some(match own {
            CheckedType::F32 => f32::from_pattern(x).partial_cmp(&f32::from_pattern(y)),
            CheckedType::F16 => Float16::from_pattern(x).partial_cmp(&Float16::from_pattern(y)),
            _ => Float128::from_pattern(x).partial_cmp(&Float128::from_pattern(y)),
        })
    }

    /// The types of the `count` parts of a composite of `kind` that is a value of `own`; none when `own` is not known.
    fn part_types(&self, own: Option<&CheckedType>, kind: CompositeKind, count: usize) -> Vec<CheckedType> {
        let Some(own) = own else { return Vec::new() };
        match (own, kind) {
            (CheckedType::Enum(nominal), CompositeKind::Variant(tag)) => {
                let variant = self.variants_of(nominal.declaration).into_iter().find(|variant| EnumLayout::variant_tag(self.design, *variant) == Some(tag as i128));
                variant.map(|variant| self.types.instance_fields(variant, nominal).into_iter().map(|field| field.value_type).collect()).unwrap_or_default()
            }
            (CheckedType::Array(element, _) | CheckedType::Range { element, .. } | CheckedType::Iterator { element, .. }, _) => vec![(**element).clone(); count],
            _ => self.equality_parts(own),
        }
    }
}
