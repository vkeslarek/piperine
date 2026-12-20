//! Comparison of composite constants: equality, order and the operators that read them (§3.3).

use std::cmp::Ordering;
use piperine_ir::{TypeConstant};
use piperine_numbers::half::Float16;
use piperine_numbers::quad::Float128;
use super::floats::Ieee754;
use super::{CompositeKind, ConstEval, ConstFault};
use crate::refusal::forms::{ConstantForm};
use crate::pom::{BinaryOperator, BodyExpressionId};
use crate::types::CheckedType;
use crate::elaboration::value::compound::EnumLayout;
use super::control::ControlArgument;
use super::dispatch::AssociatedItem;
use super::operator_plan::EqualityPlan;

impl ConstEval<'_, '_> {
    /// Whether `a` and `b` are equal under the derived `==` (H.8 rule 2): the same variant and equal
    /// parts, field by field.
    pub(super) fn equal(&self, a: TypeConstant, b: TypeConstant) -> bool {
        match (self.composite_of(a), self.composite_of(b)) {
            (Some(x), Some(y)) => x.kind == y.kind && x.parts.len() == y.parts.len() && x.parts.iter().zip(&y.parts).all(|(p, q)| self.equal(*p, *q)),
            (None, None) => match (a, b) {
                (TypeConstant::Real(p), TypeConstant::Real(q)) => p.get() == q.get(),
                (p, q) => p == q,
            },
            _ => false,
        }
    }

    /// The order of `a` and `b` under the derived `PartialOrd` (H.8 rule 3, §1.5.23): fields in
    /// declaration order, a variant by its position then its fields, `None` below every `Some`.
    /// `None` is unordered (a NaN).
    pub(super) fn ordering(&self, a: TypeConstant, b: TypeConstant) -> Option<Ordering> {
        match (self.composite_of(a), self.composite_of(b)) {
            (Some(x), Some(y)) => {
                let by_kind = match (x.kind, y.kind) {
                    (CompositeKind::Variant(p), CompositeKind::Variant(q)) => p.cmp(&q),
                    (CompositeKind::Option, CompositeKind::Option) => x.parts.len().cmp(&y.parts.len()),
                    _ => Ordering::Equal,
                };
                if by_kind != Ordering::Equal {
                    return Some(by_kind);
                }
                for (p, q) in x.parts.iter().zip(&y.parts) {
                    match self.ordering(*p, *q) {
                        Some(Ordering::Equal) => {}
                        other => return other,
                    }
                }
                Some(x.parts.len().cmp(&y.parts.len()))
            }
            (None, None) => Self::order(a, b).or_else(|| match (a, b) {
                (TypeConstant::Bool(p), TypeConstant::Bool(q)) => Some(p.cmp(&q)),
                _ => None,
            }),
            _ => None,
        }
    }

    /// `a op b` over two operands one of which is a composite: `==`, `!=`, `<`, `<=`, `>`, `>=`. The left operand `lhs` gives the type
    /// whose parts a derived `==` compares, each through its own impl (H.8 rule 2).
    pub(super) fn composite_binary(&mut self, expr: BodyExpressionId, op: BinaryOperator, lhs: BodyExpressionId, a: TypeConstant, b: TypeConstant) -> Result<TypeConstant, ConstFault> {
        let holds = |value: bool| Ok(TypeConstant::Bool(value));
        match op {
            BinaryOperator::Eq | BinaryOperator::Ne => {
                let equal = match self.typed(lhs) {
                    Some(own) => self.equal_by_plan(expr, &own, a, b)?,
                    None => self.equal(a, b),
                };
                holds(equal == (op == BinaryOperator::Eq))
            }
            BinaryOperator::LessThan | BinaryOperator::LessEqual | BinaryOperator::GreaterThan | BinaryOperator::GreaterEqual => match self.ordering_of(self.typed(lhs).as_ref(), a, b) {
                None => holds(false),
                Some(order) => holds(match op {
                    BinaryOperator::LessThan => order.is_lt(),
                    BinaryOperator::LessEqual => order.is_le(),
                    BinaryOperator::GreaterThan => order.is_gt(),
                    _ => order.is_ge(),
                }),
            },
            _ => Err(ConstFault::refused(expr, ConstantForm::OperatorOtherThanComparisonOnCompositeValue)),
        }
    }

    /// Whether `a` and `b`, values of `own`, are equal as `own` compares them: through the whole type's written `impl`, part by part
    /// when some part compares by one, else structurally.
    fn equal_by_plan(&mut self, expr: BodyExpressionId, own: &CheckedType, a: TypeConstant, b: TypeConstant) -> Result<bool, ConstFault> {
        match self.equality_plan(own) {
            EqualityPlan::Structural => self.structural_equal(expr, own, a, b),
            EqualityPlan::Written(written) => self.written_equal(expr, written, a, b),
            EqualityPlan::Parts => self.equal_parts(expr, own, a, b),
        }
    }

    /// The `bool` the written `eq` `written` gives for `a` and `b`.
    fn written_equal(&mut self, expr: BodyExpressionId, written: AssociatedItem, a: TypeConstant, b: TypeConstant) -> Result<bool, ConstFault> {
        let arguments = [a, b].map(|value| ControlArgument { value: Some(value), function: None }).into();
        let outer = self.set_substitution(written.substitution);
        let result = self.apply_function(expr, written.item, arguments);
        self.set_substitution(outer);
        match result? {
            TypeConstant::Bool(equal) => Ok(equal),
            _ => Err(ConstFault::internal(expr, "the `eq` of a written `impl PartialEq` gave no `bool`")),
        }
    }

    /// Whether the parts of `a` and `b`, values of `own`, are equal, each as its own type compares them (H.8 rule 2).
    fn equal_parts(&mut self, expr: BodyExpressionId, own: &CheckedType, a: TypeConstant, b: TypeConstant) -> Result<bool, ConstFault> {
        let (Some(first), Some(second)) = (self.composite_of(a).cloned(), self.composite_of(b).cloned()) else { return Ok(self.equal(a, b)) };
        if first.kind != second.kind || first.parts.len() != second.parts.len() {
            return Ok(false);
        }
        let types = self.part_types(own, first.kind, first.parts.len());
        for ((left, right), ty) in first.parts.iter().zip(&second.parts).zip(&types) {
            if !self.equal_by_plan(expr, ty, *left, *right)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether `a` and `b`, values of `own` none of whose parts writes an `impl PartialEq`, are equal part by part, a float of a
    /// narrow or wide format compared as that format compares (`-0.0 == 0.0`, a NaN equal to nothing).
    fn structural_equal(&mut self, expr: BodyExpressionId, own: &CheckedType, a: TypeConstant, b: TypeConstant) -> Result<bool, ConstFault> {
        if self.composite_of(a).is_some() && self.composite_of(b).is_some() {
            return self.equal_parts(expr, own, a, b);
        }
        Ok(match self.float_order(own, a, b) {
            Some(order) => order == Some(Ordering::Equal),
            None => self.equal(a, b),
        })
    }

    /// The order of `a` and `b`, values of `own` when it is known, under the derived `PartialOrd`: field by field, each part as its
    /// own type orders it, the first difference deciding.
    pub(super) fn ordering_of(&self, own: Option<&CheckedType>, a: TypeConstant, b: TypeConstant) -> Option<Ordering> {
        let Some(own) = own else { return self.ordering(a, b) };
        let (Some(first), Some(second)) = (self.composite_of(a), self.composite_of(b)) else {
            return self.float_order(own, a, b).unwrap_or_else(|| self.ordering(a, b));
        };
        let types = self.part_types(own, first.kind, first.parts.len());
        if types.len() < first.parts.len() || types.len() < second.parts.len() {
            return self.ordering(a, b);
        }
        let by_kind = match (first.kind, second.kind) {
            (CompositeKind::Variant(p), CompositeKind::Variant(q)) => p.cmp(&q),
            (CompositeKind::Option, CompositeKind::Option) => first.parts.len().cmp(&second.parts.len()),
            _ => Ordering::Equal,
        };
        if by_kind != Ordering::Equal {
            return Some(by_kind);
        }
        for ((left, right), ty) in first.parts.iter().zip(&second.parts).zip(&types) {
            match self.ordering_of(Some(ty), *left, *right) {
                Some(Ordering::Equal) => {}
                other => return other,
            }
        }
        Some(first.parts.len().cmp(&second.parts.len()))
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

    /// The types of the `count` parts of a composite of `kind` that is a value of `own`.
    fn part_types(&self, own: &CheckedType, kind: CompositeKind, count: usize) -> Vec<CheckedType> {
        match (own, kind) {
            (CheckedType::Enum(nominal), CompositeKind::Variant(tag)) => {
                let variant = self.variants_of(nominal.declaration).into_iter().find(|variant| EnumLayout::variant_tag(self.design, *variant) == Some(tag as i128));
                variant.map(|variant| self.types.instance_fields(variant, nominal).into_iter().map(|field| field.value_type).collect()).unwrap_or_default()
            }
            (CheckedType::Array(element, _), _) => vec![(**element).clone(); count],
            _ => self.equality_parts(own),
        }
    }
}
