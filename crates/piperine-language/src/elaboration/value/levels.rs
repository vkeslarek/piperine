//! `x.encode()` and `T::decode(levels)` on a value or a type of a `T: Repr` parameter (part I §2, H.8 rule `Repr`),
//! lowered per instance: the receiver's type is the one the substitution gives `T`, so the levels are written out for it.
//!
//! `bool` is one level, an unsigned or signed integer of `N` bits is `N` levels, least significant first, and a type
//! with a hand-written `impl Repr` is the call of its own `encode` and `decode`. Any other layout (`f64`, a signed
//! `decode`, a derived struct, enum, tuple or array) is `Expr::LevelCast` between the type and `[bool; WIDTH]`.

use super::ValueLowering;
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, PresencePart, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{DeclarationId, BodyExpressionId, FileId, BodyExpressionKind, LanguageItem, PomResolution};
use crate::types::{Length, Nominal, CheckedType};

impl ValueLowering<'_, '_, '_> {
    /// `x.encode()` where the checker typed no method (a `T: Repr` parameter): the levels of the receiver. `None` when
    /// the call is no such encode, with no diagnostic; after a diagnostic when it is one and cannot be lowered.
    pub(super) fn lower_parameter_encode(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, recv: BodyExpressionId, name: &str, origin: IrOrigin) -> Option<Option<LoweredExpr>> {
        if !self.state.design.is_library_name(name, LanguageItem::ReprEncode) {
            return None;
        }
        let span = self.state.design.expression_node(expr).span;
        let Some(ty) = self.typed(recv) else { return None };
        let result = self.typed(expr);
        Some(self.encode_levels(scope, recv, &ty, result, span, origin))
    }

    /// The levels of `recv` (of type `ty`) as the `result` type `[bool; WIDTH]` the checker gave the call.
    pub(super) fn encode_levels(&mut self, scope: &mut ElaboratorScope, recv: BodyExpressionId, ty: &CheckedType, result: Option<CheckedType>, span: crate::msl::Span, origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(owner) = self.state.impls.hand_written_repr(ty).map(|entry| entry.declaration) {
            let item = self.state.impls.library_item(owner, LanguageItem::ReprEncode)?;
            let arguments = self.hand_written_arguments(owner, ty)?;
            let argument = self.lower_expression(scope, recv)?;
            let (function, ret) = self.functions().request_instance(item, arguments)?;
            return Some(self.emit(Expression::Call { function, arguments: vec![argument] }, ret, origin));
        }
        let value = self.lower_expression(scope, recv)?;
        match ty {
            CheckedType::Bool => Some(self.emit(Expression::Array(vec![value]), ValueType::Array(Box::new(ValueType::Bool), 1), origin)),
            CheckedType::UnsignedInteger(bits) if *bits <= 64 => {
                let integer = self.type_of(value);
                let mut statements = Vec::new();
                let value = self.read_once(scope, &mut statements, "encoded", value, &origin);
                let levels: Vec<LoweredExpr> = (0..u128::from(*bits)).map(|k| self.level_of_bit(value, &integer, k, &origin)).collect();
                let encoded = self.emit(Expression::Array(levels), ValueType::Array(Box::new(ValueType::Bool), u64::from(*bits)), origin.clone());
                Some(self.after(statements, encoded, &origin))
            }
            _ => {
                // §2 rule 3: a derived layout (`f64`, struct, enum, tuple, array) is its levels, read as `[bool; WIDTH]`;
                // every level pattern is such an array, so the cast always gives a value, which is taken
                let Some(levels) = result.filter(|result| matches!(result, CheckedType::Array(_, Length::Fixed(_)))) else {
                    self.broken_invariant(scope.values.file, span, "`encode` on a value whose level count is not known where it is lowered reached lowering");
                    return None;
                };
                self.level_cast(value, &levels, PresencePart::Value, (span, scope.values.file), origin)
            }
        }
    }

    /// `Expr::LevelCast` of the lowered `operand` to the type `to`, the `part` of it: whether the levels name a value of `to`
    /// (`false` for a tag that names no variant of an enum `to`, §22.1.3), or that value. `None` after a diagnostic.
    fn level_cast(&mut self, operand: LoweredExpr, to: &CheckedType, part: PresencePart, (span, file): (crate::msl::Span, FileId), origin: IrOrigin) -> Option<LoweredExpr> {
        let Some(target) = self.value_type(to) else {
            self.broken_invariant(file, span, "a level cast to a type that has no value type in the IR reached lowering");
            return None;
        };
        let tags = match to {
            CheckedType::Enum(Nominal { declaration: decl, .. }) => self.state.types.enum_tag(*decl).map(|tag| tag.discriminants.clone()),
            _ => None,
        };
        let ty = match part {
            PresencePart::Present => ValueType::Bool,
            PresencePart::Value => target.clone(),
        };
        Some(self.emit(Expression::LevelCast { expression: operand, to: target, tags, part }, ty, origin))
    }

    /// Level `k` of the integer `value`: `((value >> k) & 1) != 0`.
    fn level_of_bit(&mut self, value: LoweredExpr, integer: &ValueType, k: u128, origin: &IrOrigin) -> LoweredExpr {
        let shift = self.emit(Expression::Integer(k as i128), integer.clone(), origin.clone());
        let shifted = self.emit(Expression::Binary { operator: BinaryOp::Shr, left: value, right: shift }, integer.clone(), origin.clone());
        let one = self.emit(Expression::Integer(1), integer.clone(), origin.clone());
        let bit = self.emit(Expression::Binary { operator: BinaryOp::BitAnd, left: shifted, right: one }, integer.clone(), origin.clone());
        let zero = self.emit(Expression::Integer(0), integer.clone(), origin.clone());
        self.emit(Expression::Binary { operator: BinaryOp::Ne, left: bit, right: zero }, ValueType::Bool, origin.clone())
    }

    /// `T::decode(levels)` of a `T: Repr` parameter, or `Type::decode(levels)` of a built-in or a derived type: the `T?` (`ty`)
    /// the levels give. `None` when `expr` is no such call, with no diagnostic.
    pub(super) fn lower_decode(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, ty: &ValueType, origin: &IrOrigin) -> Option<Option<LoweredExpr>> {
        let BodyExpressionKind::Call { callee, arguments, .. } = self.state.design.expression_node(expr).kind.clone() else { return None };
        if !self.is_parameter_decode(expr, callee) && !self.is_engine_decode(expr) {
            return None;
        }
        let target = self.decoded_type(expr)?;
        let span = self.state.design.expression_node(expr).span;
        let [levels] = arguments.as_slice() else { return None };
        Some(self.decode_levels(scope, levels.value, &target, ty, span, origin))
    }

    /// Whether the call `expr` of `callee` is `T::decode(levels)` of a type parameter `T` (a path call the checker typed as `T?`
    /// with no callee), whose instance gives `T` a type.
    fn is_parameter_decode(&self, expr: BodyExpressionId, callee: BodyExpressionId) -> bool {
        if self.state.types.callee(expr).is_some() {
            return false;
        }
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return false };
        let segments = &self.state.design.path_node(*path).segments;
        let [owner, member] = segments.as_slice() else { return false };
        let PomResolution::Declaration(parameter) = owner.resolution else { return false };
        self.state.design.language_items().names(member.resolution, LanguageItem::ReprDecode) && self.state.constants.substitution().get(parameter).is_some()
    }

    /// Whether `expr` calls the `decode` of a built-in or a derived type, which has no body (§2 rule 8).
    fn is_engine_decode(&self, expr: BodyExpressionId) -> bool {
        matches!(self.state.types.callee(expr), Some(crate::types::Callee::Function(function)) if self.is_engine_repr_function(function, LanguageItem::ReprDecode))
    }

    /// The type a `decode` call gives `Some` of: the payload of the `T?` the checker typed `expr` as, in the instance being lowered.
    fn decoded_type(&self, expr: BodyExpressionId) -> Option<CheckedType> {
        let CheckedType::Enum(nominal) = self.typed(expr)? else { return None };
        match nominal.arguments.first()? {
            crate::types::GenericValue::Type(payload) => Some(payload.clone()),
            _ => None,
        }
    }

    /// The `T?` (`ty`) the levels `levels` give for the type `target`: the call of a hand-written `decode`, the integer the
    /// levels weigh, or the level cast to `target`. `None` after a diagnostic.
    fn decode_levels(&mut self, scope: &mut ElaboratorScope, levels: BodyExpressionId, target: &CheckedType, ty: &ValueType, span: crate::msl::Span, origin: &IrOrigin) -> Option<LoweredExpr> {
        if let Some(owner) = self.state.impls.hand_written_repr(target).map(|entry| entry.declaration) {
            let item: DeclarationId = self.state.impls.library_item(owner, LanguageItem::ReprDecode)?;
            let arguments = self.hand_written_arguments(owner, target)?;
            let argument = self.lower_expression(scope, levels)?;
            let (function, result) = self.functions().request_instance(item, arguments)?;
            return Some(self.emit(Expression::Call { function, arguments: vec![argument] }, result, origin.clone()));
        }
        let whole = self.lower_expression(scope, levels)?;
        let mut statements = Vec::new();
        let whole = if matches!(target, CheckedType::Bool) { whole } else { self.read_once(scope, &mut statements, "levels", whole, origin) };
        let index = |this: &mut Self, k: u128| {
            let at = this.emit(Expression::Integer(k as i128), ValueType::UnsignedInteger(32), origin.clone());
            this.emit(Expression::Index { expression: whole, index: at }, ValueType::Bool, origin.clone())
        };
        let decoded = match target {
            CheckedType::Bool => {
                let value = index(self, 0);
                self.option_value(ty, Some(value), origin.clone())
            }
            CheckedType::UnsignedInteger(bits) if *bits <= 64 => {
                let integer = ValueType::UnsignedInteger(u32::from(*bits));
                let mut sum = self.emit(Expression::Integer(0), integer.clone(), origin.clone());
                for k in 0..u128::from(*bits) {
                    let cond = index(self, k);
                    let weight = self.emit(Expression::Integer(1_i128 << k), integer.clone(), origin.clone());
                    let none = self.emit(Expression::Integer(0), integer.clone(), origin.clone());
                    let term = self.emit(Expression::If { condition: cond, then: weight, otherwise: none }, integer.clone(), origin.clone());
                    sum = self.emit(Expression::Binary { operator: BinaryOp::Add, left: sum, right: term }, integer.clone(), origin.clone());
                }
                self.option_value(ty, Some(sum), origin.clone())
            }
            // §2 rule 9: a signed integer or a derived layout is the levels reinterpreted under the type
            _ => {
                let place = (span, scope.values.file);
                let present = self.level_cast(whole, target, PresencePart::Present, place, origin.clone())?;
                let value = self.level_cast(whole, target, PresencePart::Value, place, origin.clone())?;
                self.option_when(ty, present, value, origin.clone())
            }
        }?;
        Some(self.after(statements, decoded, origin))
    }
}
