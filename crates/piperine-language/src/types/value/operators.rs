//! Operators that are the function of a trait (Appendix H.10): `a & b`, `a | b`, `a ^ b`, `!a`,
//! `a << k`, `a >> k`, `a == b` and `a != b` on a struct or an enum are the function of the one
//! `impl` of the operator trait whose type is the left operand's and whose `Rhs` is the right
//! operand's, and take the `Out` that `impl` gives. When none exists the operator is `E0180`. The
//! built-in operand types keep the §1.5 rules and never reach this module.

use crate::msl::Span;
use crate::pom::{BodyArgument, BinaryOperator, BodyExpressionId, DeclarationId, FileId, LanguageItem, PomResolution};

use super::ExpressionTyping;
use crate::types::CheckedType;

/// An operator whose meaning on a library type is a trait function (H.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OperatorTrait {
    /// `a & b`.
    BitAnd,
    /// `a | b`.
    BitOr,
    /// `a ^ b`.
    BitXor,
    /// `!a`.
    Not,
    /// `a << k`.
    Shl,
    /// `a >> k`.
    Shr,
    /// `a == b`.
    Eq,
    /// `a != b`.
    Ne,
}

impl OperatorTrait {
    /// The trait of a binary operator, `None` for an operator no trait names (§1.5, H.10 rule 5).
    pub(super) fn of_binary(op: BinaryOperator) -> Option<OperatorTrait> {
        match op {
            BinaryOperator::BitAnd => Some(Self::BitAnd),
            BinaryOperator::BitOr => Some(Self::BitOr),
            BinaryOperator::BitXor => Some(Self::BitXor),
            BinaryOperator::Shl => Some(Self::Shl),
            BinaryOperator::Shr => Some(Self::Shr),
            BinaryOperator::Eq => Some(Self::Eq),
            BinaryOperator::Ne => Some(Self::Ne),
            _ => None,
        }
    }

    /// The library trait of the operator (H.10), whose name messages give.
    fn trait_item(self) -> LanguageItem {
        match self {
            Self::BitAnd => LanguageItem::BitAnd,
            Self::BitOr => LanguageItem::BitOr,
            Self::BitXor => LanguageItem::BitXor,
            Self::Not => LanguageItem::Not,
            Self::Shl => LanguageItem::Shl,
            Self::Shr => LanguageItem::Shr,
            Self::Eq | Self::Ne => LanguageItem::PartialEq,
        }
    }

    /// The trait function the operator calls, as a library item (`BitAnd::bitand`).
    fn function_item(self) -> LanguageItem {
        match self {
            Self::BitAnd => LanguageItem::BitAndFunction,
            Self::BitOr => LanguageItem::BitOrFunction,
            Self::BitXor => LanguageItem::BitXorFunction,
            Self::Not => LanguageItem::NotFunction,
            Self::Shl => LanguageItem::ShlFunction,
            Self::Shr => LanguageItem::ShrFunction,
            Self::Eq => LanguageItem::EqualFunction,
            Self::Ne => LanguageItem::NotEqualFunction,
        }
    }

    /// The operator as written, for messages.
    fn symbol(self) -> &'static str {
        match self {
            Self::BitAnd => "&",
            Self::BitOr => "|",
            Self::BitXor => "^",
            Self::Not => "!",
            Self::Shl => "<<",
            Self::Shr => ">>",
            Self::Eq => "==",
            Self::Ne => "!=",
        }
    }
}

impl ExpressionTyping<'_, '_> {
    /// Whether an operator on a value of `ty` is a trait function: `ty` is a struct or an enum.
    pub(super) fn takes_operator_traits(ty: &CheckedType) -> bool {
        matches!(ty, CheckedType::Struct(_) | CheckedType::Enum(_))
    }

    /// Whether a project's own `impl` of the trait of `operator` is written for `ty`.
    pub(super) fn has_operator_impl(&self, operator: OperatorTrait, ty: &CheckedType) -> bool {
        !self.state.traits.library_functions(operator.function_item(), ty).is_empty()
    }

    /// The type of `whole`, `lhs op rhs` (or `op lhs` when `rhs` is `None`), where `lhs` has the type
    /// `lhs_ty`: the result of the one `impl` function of the trait for `lhs_ty` and the type of `rhs`,
    /// recorded as the call `whole` makes. `E0180` when no `impl` serves the two operand types; `None`
    /// after a diagnostic.
    pub(super) fn operator_call(&mut self, whole: BodyExpressionId, operator: OperatorTrait, lhs: BodyExpressionId, lhs_ty: &CheckedType, rhs: Option<BodyExpressionId>) -> Option<CheckedType> {
        let file = self.file_of_expression(whole);
        let span = self.state.design.expression_node(whole).span;
        let table = std::rc::Rc::clone(&self.state.traits);
        let candidates = table.library_functions(operator.function_item(), lhs_ty);
        let chosen = match (candidates.as_slice(), rhs) {
            ([only], _) => Some(*only),
            ([], _) => None,
            (several, Some(rhs)) => {
                let rhs_ty = self.infer(rhs);
                let given: Vec<CheckedType> = rhs_ty.into_iter().collect();
                let accepting = if given.is_empty() { Vec::new() } else { self.fitting(&given, several, |this, given, function: &DeclarationId| this.accepts_arguments(*function, lhs_ty, given)) };
                // two `impl`s that take the right operand (a float literal whose width nothing fixed): neither is chosen
                if accepting.len() > 1 {
                    self.two_operator_impls(span, file, operator, lhs_ty, &accepting);
                    return None;
                }
                accepting.first().copied()
            }
            (_, None) => None,
        };
        let Some(function) = chosen else {
            self.operator_refused(file, span, operator, lhs_ty, rhs, candidates.is_empty());
            return None;
        };
        let args: Vec<BodyArgument> = rhs.map(|value| BodyArgument { name: None, forward: false, value, resolution: PomResolution::Unresolved, span: self.state.design.expression_node(value).span }).into_iter().collect();
        self.method_call_of(whole, lhs, lhs_ty, function, &args)
    }

    /// `E0181`: the `accepting` `impl`s of the operator's trait for `lhs_ty` each take the right operand, whose type nothing
    /// fixed (§1.4.4): each is named by its right operand's type.
    fn two_operator_impls(&mut self, span: Span, file: FileId, operator: OperatorTrait, lhs_ty: &CheckedType, accepting: &[DeclarationId]) {
        let trait_name = self.state.design.language_items().declaration(operator.trait_item()).and_then(|decl| self.state.design.declaration_data(decl).name.as_ref()).map_or_else(|| format!("{:?}", operator.trait_item()), |name| name.text.clone());
        let signatures: Vec<Vec<CheckedType>> = accepting.iter().filter_map(|function| self.declared_signature(*function)).map(|(params, _)| params).collect();
        let named: Vec<String> = signatures.iter().filter_map(|params| params.get(1)).map(|rhs| format!("`{trait_name}<{}>`", rhs.name(self.state.design))).collect();
        let message = format!("the impls {} of `{}` each take the right operand of `{}`, whose type nothing fixes: the operator is ambiguous (§1.4.4)", named.join(" and "), lhs_ty.source_name(self.state.design), operator.symbol());
        self.coded(file, "E0181", span, message, "more than one `impl` takes it");
    }

    /// `E0180`: no `impl` of the operator's trait serves the operands. `missing` is true when the left type has
    /// no `impl` of the trait at all, false when it has some for other right operands.
    fn operator_refused(&mut self, file: FileId, span: Span, operator: OperatorTrait, lhs_ty: &CheckedType, rhs: Option<BodyExpressionId>, missing: bool) {
        let name = lhs_ty.source_name(self.state.design);
        let trait_name = self.state.design.language_items().declaration(operator.trait_item()).and_then(|decl| self.state.design.declaration_data(decl).name.as_ref()).map_or_else(|| format!("{:?}", operator.trait_item()), |name| name.text.clone());
        let message = if missing {
            format!("mismatched types: `{name}` has no `{trait_name}`, so `{}` does not apply to it (Appendix H.10 rule 1)", operator.symbol())
        } else {
            let found = rhs.and_then(|rhs| self.infer(rhs)).map_or_else(|| "the right operand".to_string(), |ty| ty.source_name(self.state.design));
            format!("mismatched types: no `impl {trait_name}` of `{name}` takes `{found}` as its right operand (Appendix H.10 rule 1)")
        };
        self.coded(file, "E0180", span, message, "an operator no `impl` gives");
        if let Some(rhs) = rhs {
            self.infer(rhs);
        }
    }
}
