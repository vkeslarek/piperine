//! Comparison of composite constants: equality, order and the operators that read them (§3.3).

use std::cmp::Ordering;
use piperine_ir::{TypeConstant};
use super::{CompositeKind, ConstEval, ConstFault};
use crate::refusal::forms::{ConstantForm};
use crate::pom::{BinaryOperator, BodyExpressionId};
use crate::types::Callee;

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

    /// `a op b` over two operands one of which is a composite: `==`, `!=`, `<`, `<=`, `>`, `>=`.
    pub(super) fn composite_binary(&self, expr: BodyExpressionId, op: BinaryOperator, a: TypeConstant, b: TypeConstant) -> Result<TypeConstant, ConstFault> {
        let holds = |value: bool| Ok(TypeConstant::Bool(value));
        // an operator the checker resolved to the function of a written `impl` is that function's value, which a const context does
        // not run yet (T197): it is refused, never read as the structural comparison of its operands
        if matches!(self.types.callee(expr), Some(Callee::Method(_) | Callee::Bound { .. })) {
            return Err(ConstFault::refused(expr, ConstantForm::OperatorOtherThanComparisonOnCompositeValue));
        }
        match op {
            BinaryOperator::Eq | BinaryOperator::Ne => holds(self.equal(a, b) == (op == BinaryOperator::Eq)),
            BinaryOperator::LessThan | BinaryOperator::LessEqual | BinaryOperator::GreaterThan | BinaryOperator::GreaterEqual => match self.ordering(a, b) {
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
}
