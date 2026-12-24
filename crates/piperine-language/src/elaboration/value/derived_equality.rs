//! The derived `==` over parts that compare by a written impl (H.8 rule 2, "field by field"): a struct, a tuple, an array or an enum whose
//! derive holds only because some part has a written `impl PartialEq` compares each part through its own impl, written, derived or
//! intrinsic, as the `Default` of a struct is built part by part. A derive over parts none of which is written stays the one IR
//! `Binary` on two aggregates.

use super::ValueLowering;
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, LevelPart, Local, UnaryOp, ValueType};

use super::compound::EnumLayout;
use crate::elaboration::constants::EqualityPlan;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::functions::variants::Half;
use crate::pom::{BinaryOperator, BodyExpressionId, DeclarationId};
use crate::types::{CheckedType, Length};

/// How a part of a value is read.
#[derive(Clone, Copy)]
enum PartRead {
    /// A field of a struct or of a tuple.
    Field,
    /// A field of the variant at this position of an enum.
    Variant(u32),
    /// An element of an array.
    Element,
}

impl ValueLowering<'_, '_, '_> {
    /// Whether the `==` or `!=` whose left operand is `lhs` compares by parts: its type derives `PartialEq` over a part that a
    /// written impl compares.
    pub(super) fn equality_compares_by_parts(&self, lhs: BodyExpressionId) -> bool {
        self.typed(lhs).is_some_and(|own| matches!(self.state.constants.equality_plan(&own), EqualityPlan::Parts))
    }

    /// `lhs == rhs` or `lhs != rhs` over a type that compares by parts: each part through its own impl, the parts joined by `&&`.
    /// `None` after a diagnostic.
    pub(super) fn lower_equality_by_parts(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, op: BinaryOperator, (lhs, rhs): (BodyExpressionId, BodyExpressionId), origin: IrOrigin) -> Option<LoweredExpr> {
        let own = self.typed(lhs)?;
        // an `Option` is compared from its packed value, as `equal_options` reads its halves
        let stored = self.stored_type(&own)?;
        let (mut left, mut right) = (self.lower_stored(scope, lhs, &stored)?, self.lower_stored(scope, rhs, &stored)?);
        // every part reads the whole operand again: one that acts is held, so it runs once (§1.5.18)
        let mut statements = Vec::new();
        if !scope.digital.no_locals && (self.acts(lhs) || self.acts(rhs)) {
            let span = self.state.design.expression_node(expr).span;
            for side in [&mut left, &mut right] {
                let local = scope.values.locals.len() as u32;
                scope.values.locals.push(Local { name: format!("compared${local}"), value_type: stored.clone(), mutable: false });
                self.bind_let(scope, &mut statements, local, *side, span);
                *side = self.emit(Expression::Local(local), stored.clone(), origin.clone());
            }
        }
        let mut equal = self.equal_values(scope, expr, &own, (left, right), &origin)?;
        if !statements.is_empty() {
            equal = self.emit(Expression::Block { statements, value: Some(equal) }, ValueType::Bool, origin.clone());
        }
        match op {
            BinaryOperator::Ne => Some(self.emit(Expression::Unary { operator: UnaryOp::Not, expression: equal }, ValueType::Bool, origin)),
            _ => Some(equal),
        }
    }

    /// Whether the values `left` and `right` of `own` are equal as `own` compares them: the call of its written `eq`, the
    /// comparison of its parts, or the structural `==` of the value.
    pub(super) fn equal_values(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, own: &CheckedType, (left, right): (LoweredExpr, LoweredExpr), origin: &IrOrigin) -> Option<LoweredExpr> {
        match self.state.constants.equality_plan(own) {
            EqualityPlan::Structural => Some(self.emit(Expression::Binary { operator: BinaryOp::Eq, left, right }, ValueType::Bool, origin.clone())),
            EqualityPlan::Written(written) => {
                let span = self.state.design.expression_node(expr).span;
                let arguments = written.instance_arguments(self.state.design)?;
                let instance = arguments.iter().map(|value| self.functions().concrete_argument(value, scope.values.file, span)).collect::<Option<Vec<_>>>()?;
                let (function, result) = self.functions().request_instance(written.item, instance, Half::Whole)?;
                Some(self.emit(Expression::Call { function, arguments: vec![left, right] }, result, origin.clone()))
            }
            EqualityPlan::Parts => self.equal_parts(scope, expr, own, (left, right), origin),
        }
    }

    /// The parts of `own` compared one by one: the fields of a struct or of a tuple, the elements of an array, the variants of an enum.
    fn equal_parts(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, own: &CheckedType, operands: (LoweredExpr, LoweredExpr), origin: &IrOrigin) -> Option<LoweredExpr> {
        match own {
            CheckedType::Struct(_) | CheckedType::Tuple(_) => {
                let parts = self.state.constants.equality_parts(own);
                self.equal_fields(scope, expr, &parts, operands, PartRead::Field, origin)
            }
            CheckedType::Array(element, Length::Fixed(count)) => {
                let parts = vec![(**element).clone(); *count as usize];
                self.equal_fields(scope, expr, &parts, operands, PartRead::Element, origin)
            }
            CheckedType::Enum(_) if let Some(payload) = own.optional_payload(self.state.design) => self.equal_options(scope, expr, payload, operands, origin),
            CheckedType::Enum(nominal) => {
                let variants = self.state.constants.variants_of(nominal.declaration);
                self.equal_variants(scope, expr, own, &variants, operands, origin)
            }
            _ => {
                self.internal_error("the checker met this bound with an impl the instance does not have");
                None
            }
        }
    }

    /// Two `Option`s, which value code holds as the pair (flag, payload), equal when both are `None`, or both are `Some` and their
    /// payloads are equal as the payload type compares them: the two variants of an enum, with the tag the flag.
    fn equal_options(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, payload: &CheckedType, (left, right): (LoweredExpr, LoweredExpr), origin: &IrOrigin) -> Option<LoweredExpr> {
        let stored = self.stored_type(payload)?;
        let half = |this: &mut Self, option: LoweredExpr, part: LevelPart, ty: ValueType| this.emit(Expression::OptionPart { option, part }, ty, origin.clone());
        let (left_is, right_is) = (half(self, left, LevelPart::Is, ValueType::Bool), half(self, right, LevelPart::Is, ValueType::Bool));
        let (first, second) = (half(self, left, LevelPart::Value, stored.clone()), half(self, right, LevelPart::Value, stored));
        let payloads = self.equal_values(scope, expr, payload, (first, second), origin)?;
        let falls = self.emit(Expression::Bool(false), ValueType::Bool, origin.clone());
        let both_some = self.emit(Expression::If { condition: right_is, then: payloads, otherwise: falls }, ValueType::Bool, origin.clone());
        let right_none = self.emit(Expression::Unary { operator: UnaryOp::Not, expression: right_is }, ValueType::Bool, origin.clone());
        Some(self.emit(Expression::If { condition: left_is, then: both_some, otherwise: right_none }, ValueType::Bool, origin.clone()))
    }

    /// The parts `types` of two values joined by `&&`, each compared as its type compares it, read as `how` says. `true` for none.
    fn equal_fields(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, types: &[CheckedType], (left, right): (LoweredExpr, LoweredExpr), how: PartRead, origin: &IrOrigin) -> Option<LoweredExpr> {
        let mut joined: Option<LoweredExpr> = None;
        for (index, part) in types.iter().enumerate() {
            let stored = self.stored_type(part)?;
            let read = |this: &mut Self, whole: LoweredExpr| match how {
                PartRead::Variant(variant) => this.emit(Expression::VariantField { expression: whole, variant, field: index as u32 }, stored.clone(), origin.clone()),
                PartRead::Field => this.emit(Expression::Field { expression: whole, index: index as u32 }, stored.clone(), origin.clone()),
                PartRead::Element => {
                    let at = this.emit(Expression::Integer(index as i128), ValueType::UnsignedInteger(64), origin.clone());
                    this.emit(Expression::Index { expression: whole, index: at }, stored.clone(), origin.clone())
                }
            };
            let (first, second) = (read(self, left), read(self, right));
            let equal = self.equal_values(scope, expr, part, (first, second), origin)?;
            joined = Some(match joined {
                Some(before) => self.emit(Expression::Binary { operator: BinaryOp::And, left: before, right: equal }, ValueType::Bool, origin.clone()),
                None => equal,
            });
        }
        Some(joined.unwrap_or_else(|| self.emit(Expression::Bool(true), ValueType::Bool, origin.clone())))
    }

    /// Two enum values equal when they are one variant and its fields are equal: an `if` over the variants in turn, so a field is
    /// read only where its variant holds.
    fn equal_variants(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, own: &CheckedType, variants: &[DeclarationId], operands: (LoweredExpr, LoweredExpr), origin: &IrOrigin) -> Option<LoweredExpr> {
        let CheckedType::Enum(nominal) = own else { return None };
        let mut chosen = self.emit(Expression::Bool(false), ValueType::Bool, origin.clone());
        for variant in variants.iter().rev() {
            let position = EnumLayout::variant_tag(self.state.design, *variant)? as u32;
            let types: Vec<CheckedType> = self.state.types.instance_fields(*variant, nominal).into_iter().map(|field| field.value_type).collect();
            let fields = self.equal_fields(scope, expr, &types, operands, PartRead::Variant(position), origin)?;
            let same = self.emit(Expression::IsVariant { expression: operands.1, variant: position }, ValueType::Bool, origin.clone());
            let falls = self.emit(Expression::Bool(false), ValueType::Bool, origin.clone());
            let held = self.emit(Expression::If { condition: same, then: fields, otherwise: falls }, ValueType::Bool, origin.clone());
            let this = self.emit(Expression::IsVariant { expression: operands.0, variant: position }, ValueType::Bool, origin.clone());
            chosen = self.emit(Expression::If { condition: this, then: held, otherwise: chosen }, ValueType::Bool, origin.clone());
        }
        Some(chosen)
    }
}
