//! `x.encode()` and `T::decode(levels)` on a value or a type of a `T: Repr` parameter (part I §2, H.8 rule `Repr`),
//! lowered per instance: the receiver's type is the one the substitution gives `T`, so the levels are written out for it.
//!
//! `bool` is one level, an unsigned or signed integer of `N` bits is `N` levels, least significant first, and a type
//! with a hand-written `impl Repr` is the call of its own `encode` and `decode`. Any other layout (`f64`, a signed
//! `decode`, a derived struct, enum, tuple or array) is `Expr::LevelCast` between the type and `[bool; WIDTH]`.

use super::ValueLowering;
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, LevelPart, IrOrigin, ValueType};

use super::compound::Pair;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::functions::variants::Half;
use crate::refusal::forms::AnalogForm;
use crate::pom::{BodyArgument, DeclarationId, BodyExpressionId, FileId, BodyExpressionKind, LanguageItem, PomResolution};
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
            let (function, ret) = self.functions().request_instance(item, arguments, Half::Whole)?;
            return Some(self.emit(Expression::Call { function, arguments: vec![argument] }, ret, origin));
        }
        // an `Option` is laid out from its packed value, as a carrier holds it (§2 table)
        let value = match self.stored_type(ty) {
            Some(stored) => self.lower_stored(scope, recv, &stored)?,
            None => self.lower_expression(scope, recv)?,
        };
        match ty {
            CheckedType::Bool => Some(self.emit(Expression::Array(vec![value]), ValueType::Array(Box::new(ValueType::Bool), 1), origin)),
            CheckedType::UnsignedInteger(bits) if *bits <= 64 => {
                let integer = self.type_of(value);
                let levels: Vec<LoweredExpr> = (0..u128::from(*bits)).map(|k| self.level_of_bit(value, &integer, k, &origin)).collect();
                Some(self.emit(Expression::Array(levels), ValueType::Array(Box::new(ValueType::Bool), u64::from(*bits)), origin))
            }
            _ => {
                // §2 rule 3: a derived layout (`f64`, struct, enum, tuple, array) is its levels, read as `[bool; WIDTH]`;
                // every level pattern is such an array, so the `Option` of the cast is always `Some` and its value is taken
                let Some(levels) = result.filter(|result| matches!(result, CheckedType::Array(_, Length::Fixed(_)))) else {
                    self.refuse(scope.values.file, span, AnalogForm::EncodeOnValueWhoseLevelCountIs);
                    return None;
                };
                self.level_cast_pair(value, &levels, span, scope.values.file, origin).map(|pair| pair.value)
            }
        }
    }

    /// `Expr::LevelCast` of the lowered `operand` to the type `to`, as the pair an `Option<to>` is in value code: the
    /// flag and the payload are the two halves of one cast, `None` for a tag that names no variant of an enum `to`
    /// (§22.1.3). `None` after a diagnostic.
    pub(super) fn level_cast_pair(&mut self, operand: LoweredExpr, to: &CheckedType, span: crate::msl::Span, file: FileId, origin: IrOrigin) -> Option<Pair> {
        let Some(target) = self.stored_type(to) else {
            self.refuse(file, span, AnalogForm::LevelCastToTypeThatHasNo);
            return None;
        };
        let tags = match to {
            CheckedType::Enum(Nominal { declaration: decl, .. }) => self.state.types.enum_tag(*decl).map(|tag| tag.discriminants.clone()),
            _ => None,
        };
        let packed = self.emit(Expression::LevelCast { expression: operand, to: target.clone(), tags }, ValueType::Option(Box::new(target.clone())), origin.clone());
        let is = self.emit(Expression::OptionPart { option: packed, part: LevelPart::Is }, ValueType::Bool, origin.clone());
        let val = self.emit(Expression::OptionPart { option: packed, part: LevelPart::Value }, target, origin);
        Some(Pair { is, value: val, literal: None })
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

    /// `T::decode(levels)` of a type parameter `T` (a path call the checker typed as `Option<T>` with no callee): the
    /// pair of the value the levels give. `None` when `expr` is no such call, with no diagnostic.
    pub(super) fn lower_parameter_decode(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, callee: BodyExpressionId, args: &[BodyArgument], origin: &IrOrigin) -> Option<Option<Pair>> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return None };
        let segments = self.state.design.path_node(*path).segments.clone();
        let [owner, member] = segments.as_slice() else { return None };
        let PomResolution::Declaration(parameter) = owner.resolution else { return None };
        if !self.state.design.language_items().names(member.resolution, LanguageItem::ReprDecode) || self.state.constants.substitution().get(parameter).is_none() {
            return None;
        }
        let typed = self.typed(expr)?;
        let target = typed.optional_payload(self.state.design)?.clone();
        let span = self.state.design.expression_node(expr).span;
        let [levels] = args else { return None };
        Some(self.decode_levels(scope, levels.value, &target, span, origin))
    }

    /// `Type::decode(levels)` of a built-in or a derived type, whose `decode` has no body (§2 rule 8): the pair of the value the
    /// levels give. `None` when `expr` is no such call, with no diagnostic.
    pub(super) fn lower_engine_decode(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, args: &[BodyArgument], origin: &IrOrigin) -> Option<Option<Pair>> {
        let Some(crate::types::Callee::Function(function)) = self.state.types.callee(expr) else { return None };
        if !self.is_engine_repr_function(function, LanguageItem::ReprDecode) {
            return None;
        }
        let typed = self.typed(expr)?;
        let target = typed.optional_payload(self.state.design)?.clone();
        let span = self.state.design.expression_node(expr).span;
        let [levels] = args else { return None };
        Some(self.decode_levels(scope, levels.value, &target, span, origin))
    }

    /// Emits the presence and payload of decoded levels, using a hand-written representation when present.
    /// Returns `None` when decoding cannot be lowered.
    fn decode_levels(&mut self, scope: &mut ElaboratorScope, levels: BodyExpressionId, target: &CheckedType, span: crate::msl::Span, origin: &IrOrigin) -> Option<Pair> {
        if let Some(owner) = self.state.impls.hand_written_repr(target).map(|entry| entry.declaration) {
            let item: DeclarationId = self.state.impls.library_item(owner, LanguageItem::ReprDecode)?;
            let arguments = self.hand_written_arguments(owner, target)?;
            let first = self.lower_expression(scope, levels)?;
            let (presence, is_ty) = self.functions().request_instance(item, arguments.clone(), Half::Presence)?;
            let (payload, val_ty) = self.functions().request_instance(item, arguments, Half::Payload)?;
            let second = self.lower_expression(scope, levels)?;
            let is = self.emit(Expression::Call { function: presence, arguments: vec![first] }, is_ty, origin.clone());
            let val = self.emit(Expression::Call { function: payload, arguments: vec![second] }, val_ty, origin.clone());
            return Some(Pair { is, value: val, literal: None });
        }
        let whole = self.lower_expression(scope, levels)?;
        let present = self.emit(Expression::Bool(true), ValueType::Bool, origin.clone());
        let index = |this: &mut Self, k: u128| {
            let at = this.emit(Expression::Integer(k as i128), ValueType::UnsignedInteger(32), origin.clone());
            this.emit(Expression::Index { expression: whole, index: at }, ValueType::Bool, origin.clone())
        };
        match target {
            CheckedType::Bool => {
                let val = index(self, 0);
                Some(Pair { is: present, value: val, literal: Some(true) })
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
                Some(Pair { is: present, value: sum, literal: Some(true) })
            }
            // §2 rule 9: a signed integer or a derived layout is the levels reinterpreted under the type
            _ => self.level_cast_pair(whole, target, span, scope.values.file, origin.clone()),
        }
    }
}
