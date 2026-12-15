//! `Lift`, the one implicit conversion (§3.2.3): an argument that does not unify with its parameter's type `P` is passed as
//! `Lift::lift(x)` through the one impl `P: Lift<U>` that accepts it. It is consulted at an argument of a call, a connection
//! of a placement and a value of a param block alone, once, never in a chain, and never for a bare type parameter. The
//! checker names no type for this: `x` for an `Option<T>` parameter is `Some(x)` because `std` writes
//! `impl<T> Lift<T> for T?`, and a model's own impl lifts its type the same way.

use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationKind, LanguageItem, PomResolution};
use crate::types::generics::bounds::BoundCheck;
use crate::types::{CheckedType, Instantiation};

use super::ExpressionTyping;

/// One impl `P: Lift<U>` that applies to a parameter's type `P`: its `lift` function and the type `U` it accepts.
#[derive(Debug, Clone)]
struct LiftCandidate {
    /// The `lift` function of the impl, with the arguments of a generic impl.
    lift: Instantiation,
    /// The type of the argument the impl accepts.
    accepts: CheckedType,
}

impl ExpressionTyping<'_, '_> {
    /// The impls `ty: Lift<U>` that apply to the parameter type `ty`, each with its `lift` function and its `U` read for
    /// `ty`: none for a bare type parameter, which an argument binds (§3.2.3).
    fn lifts_into(&mut self, ty: &CheckedType) -> Vec<LiftCandidate> {
        if matches!(ty, CheckedType::Param(_)) {
            return Vec::new();
        }
        let Some(trait_decl) = self.state.design.language_items().declaration(LanguageItem::Lift) else { return Vec::new() };
        let Some(trait_item) = self.state.design.language_items().declaration(LanguageItem::LiftLift) else { return Vec::new() };
        let table = std::rc::Rc::clone(&self.state.traits);
        let entries: Vec<_> = table.implementing(ty, trait_decl, &mut |candidate, bound| BoundCheck::new(self).satisfies(candidate, bound)).into_iter().cloned().collect();
        let name = self.state.design.declaration_data(trait_item).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let mut candidates = Vec::new();
        for entry in entries {
            let (Some(function), Some(accepted)) = (table.item(entry.declaration, &name), entry.trait_arguments.first().copied()) else { continue };
            let substitution = self.impl_substitution_for(function, ty);
            let Some(accepted) = self.lower_type_quietly(accepted) else { continue };
            let arguments = self.impl_arguments_of(function, &substitution);
            candidates.push(LiftCandidate { lift: Instantiation { item: function, arguments }, accepts: substitution.apply(&accepted) });
        }
        candidates
    }
}

impl ExpressionTyping<'_, '_> {
    /// `check` of the argument `expr` of a call, a connection of a placement or a value of a param block (§3.2.3): an argument
    /// that unifies with `expected` passes as it is; one that does not is lifted by the one impl `expected: Lift<U>` that
    /// accepts it, recorded; two impls that accept it are `E0181`, none the mismatch `E0180`.
    pub(in crate::types) fn lifted_argument(&mut self, expr: BodyExpressionId, expected: &CheckedType) {
        let candidates = self.lifts_into(expected);
        if candidates.is_empty() || self.constructs(expr, expected) {
            self.check(expr, expected);
            return;
        }
        // an unsuffixed integer literal takes its type from its position: it is the parameter's own value only when the
        // parameter is an integer, which a type with a `Lift` impl is not
        if self.integer_literal_waits(expr) {
            let accepting: Vec<LiftCandidate> = candidates.into_iter().filter(|candidate| candidate.accepts.is_integer()).collect();
            if let [only] = &accepting[..] {
                self.check(expr, &only.accepts.clone());
                self.record_lift(expr, expected, only.lift.clone());
                return;
            }
            return self.lift_failed(expr, expected, accepting.len());
        }
        let Some(found) = self.infer(expr) else { return };
        if self.generics().compatible(expr, &found, expected) {
            return;
        }
        let accepting: Vec<LiftCandidate> = candidates.into_iter().filter(|candidate| self.generics().compatible(expr, &found, &candidate.accepts)).collect();
        match &accepting[..] {
            [only] => self.record_lift(expr, expected, only.lift.clone()),
            _ => {
                let span = self.state.design.expression_node(expr).span;
                let file = self.file_of_expression(expr);
                if accepting.is_empty() {
                    self.mismatch(file, span, expected, &found);
                } else {
                    self.two_lifts(expr, expected, accepting.len());
                }
            }
        }
    }

    /// The refusal of an integer literal no single impl lifts: `E0181` for two, else the literal checked against `expected`,
    /// which reports the mismatch.
    fn lift_failed(&mut self, expr: BodyExpressionId, expected: &CheckedType, accepting: usize) {
        if accepting > 1 {
            self.two_lifts(expr, expected, accepting);
        } else {
            self.check(expr, expected);
        }
    }

    /// `E0181` at `expr`: `accepting` impls of `Lift` for `expected` accept it (§3.2.3).
    fn two_lifts(&mut self, expr: BodyExpressionId, expected: &CheckedType, accepting: usize) {
        let span = self.state.design.expression_node(expr).span;
        let file = self.file_of_expression(expr);
        let message = format!("{accepting} impls of `Lift` for `{}` accept this argument: the lift is ambiguous (§3.2.3)", expected.name(self.state.design));
        self.coded(file, "E0181", span, message, "more than one `Lift` impl accepts it");
    }

    /// Records that the argument `expr` is passed as `lift(expr)` for a parameter of type `expected`; the lift of `std` into
    /// an `Option` is also read as `Some` of it.
    fn record_lift(&mut self, expr: BodyExpressionId, expected: &CheckedType, lift: Instantiation) {
        if matches!(expected, CheckedType::Option(_)) && self.state.design.is_declared_in_std(lift.item) {
            self.state.result.somes.insert(expr);
        }
        self.reach(lift.item);
        self.state.result.lifts.insert(expr, lift);
    }

    /// Whether `expr` is written as a constructor of the type `expected` (a variant of its enum, `None` or `Some(..)` for an
    /// `Option`): it is a value of that type, which the check of it against `expected` types.
    fn constructs(&self, expr: BodyExpressionId, expected: &CheckedType) -> bool {
        let design = self.state.design;
        let resolution = match &design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => return self.constructs(*inner, expected),
            BodyExpressionKind::Path(path) => design.path_node(*path).segments.last().map(|segment| segment.resolution),
            BodyExpressionKind::Call { callee, .. } => self.callee_resolution(*callee),
            _ => None,
        };
        let Some(PomResolution::Declaration(variant)) = resolution else { return false };
        if !matches!(design.declaration_data(variant).kind, DeclarationKind::Variant(_)) {
            return false;
        }
        let owner = design.declaration_data(variant).parent;
        match expected {
            CheckedType::Option(_) => owner.is_some_and(|owner| design.language_items().item(owner) == Some(LanguageItem::Option)),
            CheckedType::Enum(nominal) => owner == Some(nominal.declaration),
            _ => false,
        }
    }
}
