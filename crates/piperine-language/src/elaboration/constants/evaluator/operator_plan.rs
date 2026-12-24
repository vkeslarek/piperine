//! What an operator runs for the type it is on (§3.7.8, H.8 rule 2): the function a written `impl` gives it, the structural
//! operator of a derive or of `std`'s `extern "intrinsic"` impls, or nothing, which is refused by name. A derived `==` compares
//! part by part, each part through its own impl: written, derived or intrinsic (H.8 rule 2, "field by field").

use super::ConstEval;
use super::dispatch::AssociatedItem;
use crate::pom::{BinaryOperator, BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, LanguageItem, SyntaxUnaryOperator};
use crate::types::{Callee, CheckedType};

/// What the instance runs for the operator at one expression.
pub(in crate::elaboration) enum OperatorImplementation {
    /// The function of a written `impl`, which a call runs.
    Written,
    /// The structural operator: the type derives the trait or `std`'s impl of it is `extern "intrinsic"`.
    Structural,
    /// No impl and no derive gives the operator for the type: refused by name, never read as the structural one.
    Missing,
}

/// An operator a call writes by the name of its trait's function, `Add::add(a, b)` or `a.add(b)` (H.10 rule 5), and that the instance
/// runs as the engine's own: the operator and its operands.
#[derive(Clone, Copy)]
pub(in crate::elaboration) enum CalledOperator {
    /// `-a` or `!a`.
    Unary(SyntaxUnaryOperator, BodyExpressionId),
    /// `a + b` and the like.
    Binary(BinaryOperator, BodyExpressionId, BodyExpressionId),
}

impl CalledOperator {
    /// The operator the trait function `item` is of, over `operands`; `None` for a function of no operator, or other operands than it
    /// takes. `||` and `&&` are no such function: the impls of `bool` are MSL.
    fn of(item: LanguageItem, operands: &[BodyExpressionId]) -> Option<CalledOperator> {
        match (item, operands) {
            (LanguageItem::NegFunction, [operand]) => Some(CalledOperator::Unary(SyntaxUnaryOperator::Neg, *operand)),
            (LanguageItem::NotFunction, [operand]) => Some(CalledOperator::Unary(SyntaxUnaryOperator::Not, *operand)),
            (_, [left, right]) => Self::binary(item).map(|operator| CalledOperator::Binary(operator, *left, *right)),
            _ => None,
        }
    }

    /// The binary operator the trait function `item` is of.
    fn binary(item: LanguageItem) -> Option<BinaryOperator> {
        Some(match item {
            LanguageItem::AddFunction => BinaryOperator::Add,
            LanguageItem::SubFunction => BinaryOperator::Sub,
            LanguageItem::MulFunction => BinaryOperator::Mul,
            LanguageItem::DivFunction => BinaryOperator::Div,
            LanguageItem::RemFunction => BinaryOperator::Rem,
            LanguageItem::BitAndFunction => BinaryOperator::BitAnd,
            LanguageItem::BitOrFunction => BinaryOperator::BitOr,
            LanguageItem::BitXorFunction => BinaryOperator::BitXor,
            LanguageItem::ShlFunction => BinaryOperator::Shl,
            LanguageItem::ShrFunction => BinaryOperator::Shr,
            LanguageItem::EqualFunction => BinaryOperator::Eq,
            LanguageItem::NotEqualFunction => BinaryOperator::Ne,
            LanguageItem::LessThanFunction => BinaryOperator::LessThan,
            LanguageItem::LessEqualFunction => BinaryOperator::LessEqual,
            LanguageItem::GreaterThanFunction => BinaryOperator::GreaterThan,
            LanguageItem::GreaterEqualFunction => BinaryOperator::GreaterEqual,
            _ => return None,
        })
    }
}

/// How `==` compares two values of one type.
pub(in crate::elaboration) enum EqualityPlan {
    /// Field by field with no part written: the structural comparison of the value.
    Structural,
    /// By the function of a written `impl PartialEq` for the whole type.
    Written(AssociatedItem),
    /// A derive over parts of which some compare by a written impl: each part through its own.
    Parts,
}

impl ConstEval<'_, '_> {
    /// What runs for the operator `expr` whose left operand is `lhs`: `None` when the check resolved it to no call (a built-in
    /// operator); else the function a written `impl` gives, the structural operator, or nothing. An operator through a bound
    /// whose receiver has no type picks no `impl`: it is `Missing`, refused by name, never read as the built-in operator.
    pub(in crate::elaboration) fn operator_implementation(&mut self, expr: BodyExpressionId, lhs: BodyExpressionId) -> Option<OperatorImplementation> {
        let (picked, trait_item) = match self.types.callee(expr)? {
            Callee::Method(function) => (Some(function), None),
            Callee::Bound { item } => {
                let Some(receiver) = self.typed(lhs) else { return Some(OperatorImplementation::Missing) };
                (self.bound_implementation(expr, item, &receiver), Some((item, receiver)))
            }
            _ => return None,
        };
        Some(match picked {
            Some(function) if self.is_intrinsic_function(function) => OperatorImplementation::Structural,
            Some(_) => OperatorImplementation::Written,
            None => match trait_item {
                Some((item, receiver)) if self.has_derived_trait(item, &receiver) => OperatorImplementation::Structural,
                _ => OperatorImplementation::Missing,
            },
        })
    }

    /// The operator the call `expr` writes by its trait's function (`Add::add(a, b)`, `a.add(b)`) when the instance runs the engine's own
    /// for it, whose function has no body to call: an `extern "intrinsic"` one of `std`, or a derive. `None` for any other expression.
    pub(in crate::elaboration) fn called_operator(&mut self, expr: BodyExpressionId) -> Option<CalledOperator> {
        let written: Vec<BodyExpressionId> = match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Call { arguments, .. } => arguments.iter().map(|argument| argument.value).collect(),
            BodyExpressionKind::MethodCall { receiver, arguments, .. } => std::iter::once(*receiver).chain(arguments.iter().map(|argument| argument.value)).collect(),
            _ => return None,
        };
        let (Callee::Method(function) | Callee::Bound { item: function }) = self.types.callee(expr)? else { return None };
        let item = self.design.language_items().item(self.trait_function(function)?)?;
        // the operands in the order of the function's parameters, as the call binds them (§3.2)
        let operands = self.types.binding(expr).map_or(Some(written), |slots| slots.iter().copied().collect())?;
        let operator = CalledOperator::of(item, &operands)?;
        matches!(self.operator_implementation(expr, *operands.first()?), Some(OperatorImplementation::Structural)).then_some(operator)
    }

    /// The function of the trait that `function` is, or that it gives in an `impl` of the trait; `None` for an inherent one.
    fn trait_function(&self, function: DeclarationId) -> Option<DeclarationId> {
        let data = self.design.declaration_data(function);
        let owner = data.parent?;
        if matches!(self.design.declaration_data(owner).kind, DeclarationKind::Trait(_)) {
            return Some(function);
        }
        self.impls.item(self.impls.trait_of_impl(owner)?, &data.name.as_ref()?.text)
    }

    /// The function the operator `expr` whose left operand is `lhs` calls: the `impl` function the check resolved it to, or the one
    /// the instance picks for the trait function its bound gives; `None` for a built-in operator or a bound no impl meets.
    pub(in crate::elaboration) fn operator_function(&mut self, expr: BodyExpressionId, lhs: BodyExpressionId) -> Option<DeclarationId> {
        match self.types.callee(expr)? {
            Callee::Method(function) => Some(function),
            Callee::Bound { item } => {
                let receiver = self.typed(lhs)?;
                self.bound_implementation(expr, item, &receiver)
            }
            _ => None,
        }
    }

    /// Whether the function `function` is `extern "intrinsic"`: its body is the engine's operator.
    pub(super) fn is_intrinsic_function(&self, function: DeclarationId) -> bool {
        matches!(&self.design.declaration_data(function).kind, DeclarationKind::Fn(data) if data.is_intrinsic())
    }

    /// Whether the type `ty` has the trait of the function `item` by a derive: a struct or an enum that lists it, and the
    /// types whose parts a trait is read through (the unit, a tuple, an array).
    fn has_derived_trait(&self, item: DeclarationId, ty: &CheckedType) -> bool {
        let Some(wanted) = self.design.declaration_data(item).parent.and_then(|owner| self.design.language_items().item(owner)) else { return false };
        match ty {
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => self.types.derives(nominal.declaration, wanted),
            CheckedType::Unit | CheckedType::Tuple(_) | CheckedType::Array(..) => true,
            _ => false,
        }
    }

    /// The function a written plain `impl PartialEq` gives `own`, never an `extern "intrinsic"` one of `std`.
    pub(in crate::elaboration) fn written_equality(&self, own: &CheckedType) -> Option<AssociatedItem> {
        self.written_item(LanguageItem::EqualFunction, own).filter(|written| !self.is_intrinsic_function(written.item))
    }

    /// How `==` compares values of `own`: by the whole type's written impl, part by part when some part is compared by one, or
    /// structurally.
    pub(in crate::elaboration) fn equality_plan(&self, own: &CheckedType) -> EqualityPlan {
        if let Some(written) = self.written_equality(own) {
            return EqualityPlan::Written(written);
        }
        if self.equality_parts(own).iter().any(|part| !matches!(self.equality_plan(part), EqualityPlan::Structural)) {
            return EqualityPlan::Parts;
        }
        EqualityPlan::Structural
    }

    /// The types of the parts a derived `==` over `own` compares: the fields of a struct, of every variant of an enum, the items
    /// of a tuple, the element of an array and the payload of an `Option`.
    pub(in crate::elaboration) fn equality_parts(&self, own: &CheckedType) -> Vec<CheckedType> {
        match own {
            CheckedType::Struct(nominal) => self.types.instance_fields(nominal.declaration, nominal).into_iter().map(|field| field.value_type).collect(),
            CheckedType::Enum(nominal) => match own.optional_payload(self.design) {
                Some(payload) => vec![payload.clone()],
                None => self.variants_of(nominal.declaration).into_iter().flat_map(|variant| self.types.instance_fields(variant, nominal)).map(|field| field.value_type).collect(),
            },
            CheckedType::Tuple(items) => items.clone(),
            CheckedType::Array(element, _) => vec![(**element).clone()],
            _ => Vec::new(),
        }
    }

    /// The variants of the enum `decl`, in declaration order.
    pub(in crate::elaboration) fn variants_of(&self, decl: DeclarationId) -> Vec<DeclarationId> {
        self.design.declaration_data(decl).children.iter().copied().filter(|child| matches!(self.design.declaration_data(*child).kind, DeclarationKind::Variant(_))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::OperatorImplementation;
    use crate::elaboration::constants::{Bindings, ConstEval, ConstFault};
    use crate::pom::{BodyExpressionId, BodyExpressionKind, Design};
    use crate::types::{Callee, Types};

    #[test]
    fn an_operator_on_an_untyped_receiver_is_refused() {
        // NAME-07: `a + b` in `twice` runs through the bound `T: Add`; asked with a receiver the check gave no type (the
        // literal `2.0` of the unreached `unused`, outside the reachable set), the plan picks no `impl`: `Missing`, an invariant
        // fault, never the built-in `+`. No source reaches this state, so the plan and the operator are asked directly
        let source = "fn twice<T: Add>(a: T, b: T) -> T { a + b }\nfn unused() -> f64 { 2.0 }\n\
                      pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\
                      module Top() { signal a: Electrical; let v1 = Vsource(a, gnd) { dc: twice(1.0, 2.0) }; }";
        let design = Design::builder().source("top.msl", source).build();
        let types = Types::check(&design, "Top").expect("a clean model");
        let expressions: Vec<BodyExpressionId> = (0..design.expression_count()).map(|index| BodyExpressionId(index as u32)).collect();
        let operator = expressions.iter().copied().find(|id| matches!(types.callee(*id), Some(Callee::Bound { .. })) && matches!(design.expression_node(*id).kind, BodyExpressionKind::Binary { .. })).expect("`a + b` through the bound");
        let BodyExpressionKind::Binary { op, left, .. } = design.expression_node(operator).kind.clone() else { panic!("`a + b` is a binary") };
        assert!(types.value_type(left).is_some(), "the written receiver `a` is typed");
        let untyped = expressions.iter().copied().find(|id| matches!(design.expression_node(*id).kind, BodyExpressionKind::Literal(_)) && types.value_type(*id).is_none()).expect("`2.0` of `unused` has no type");
        let mut evaluator = ConstEval::new(&design, &types);
        assert!(matches!(evaluator.operator_implementation(operator, untyped), Some(OperatorImplementation::Missing)), "an untyped receiver picks no `impl`");
        let refused = evaluator.binary(operator, op, untyped, untyped, &Bindings::new()).expect_err("the operator is refused");
        // the `Generics` family is gone (T200): a `Missing` plan after a clean check is an invariant fault (`P0004`)
        assert_eq!(refused, ConstFault::internal(operator, "the checker met this bound with an impl the instance does not have"));
    }
}
