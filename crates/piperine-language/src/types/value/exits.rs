//! `return` and `?` (§1.5.15, §1.8.11): the exits of the innermost function or closure.
//! `return` and `?` outside one are `E0185`; `?` is the function of `Try` (H.10).

use crate::pom::{BodyExpressionId, DeclarationId, LanguageItem};
use crate::types::generics::bounds::BoundCheck;
use crate::types::generics::inference::Inference;
use crate::types::{Callee, GenericValue};

use super::ExpressionTyping;
use crate::types::CheckedType;
use super::float_variables::WidthChoice;

impl ExpressionTyping<'_, '_> {
    /// `return` or `return value` (§1.8.11): the value has the innermost function's or closure's
    /// result type, `return` alone gives `()`. Its type is `!` (§1.5.16).
    pub(super) fn return_expression(&mut self, expr: BodyExpressionId, value: Option<BodyExpressionId>) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        match self.state.values.flow.exit.clone() {
            None => {
                self.coded(file, "E0185", span, "`return` outside a function or a closure (§1.8.11)".to_string(), "not in a function");
                if let Some(value) = value {
                    self.infer(value);
                }
            }
            Some(frame) => match (value, frame.result) {
                (Some(value), Some(result)) => self.check(value, &result),
                (Some(value), None) => {
                    // a closure whose result is not given: its first `return` gives it
                    let found = self.infer(value);
                    if let (Some(open), true) = (self.state.values.flow.exit.as_mut(), frame.inferred) {
                        open.returned = open.returned.take().or(found);
                    }
                }
                (None, Some(result)) if result != CheckedType::Unit => self.mismatch(file, span, &result, &CheckedType::Unit),
                (None, _) => {}
            },
        }
        self.state.values.flow.assigned.diverge();
        Some(CheckedType::Never)
    }

    /// `operand?` (§1.5.15) is `match Try::branch(operand) { Continue(v) => v, Break(r) => return r }` (H.10): the `T` of the one
    /// `impl Try<T, R> for` the type of the operand, `R` being the result of the innermost function or closure, which the
    /// impl's `R` is read against. `?` outside a function or a closure is `E0185`; an operand with no `impl`, or a result no
    /// `impl` gives, is `E0180` naming `Try`.
    pub(super) fn try_expression(&mut self, expr: BodyExpressionId, operand: BodyExpressionId) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let enclosing = self.state.values.flow.exit.as_ref().map(|frame| frame.result.clone());
        if enclosing.is_none() {
            self.coded(file, "E0185", span, "`?` outside a function or a closure (§1.5.15)".to_string(), "not in a function");
        }
        let operand_ty = self.infer(operand)?;
        let operand_span = self.state.design.expression_node(operand).span;
        let design = self.state.design;
        let trait_declaration = design.language_items().declaration(LanguageItem::Try)?;
        // the impls that take the operand (one per float width of an open field): one settles its widths, two are `E0181` (§1.4.2)
        let impls: Vec<DeclarationId> = self.state.traits.library_functions(LanguageItem::TryBranchFunction, &operand_ty).into_iter().filter(|function| self.receiver_taken_by(*function, &operand_ty).is_some()).collect();
        if impls.len() > 1 {
            let owns: Vec<CheckedType> = impls.iter().filter_map(|function| self.receiver_taken_by(*function, &operand_ty)).collect();
            let message = format!("the impls of `Try` for {} each take the operand of `?`, whose float widths nothing fixes: its type is ambiguous (§1.4.2)", WidthChoice::names(&owns, design));
            self.coded(file, "E0181", operand_span, message, "more than one impl takes it");
            return None;
        }
        let operand_ty = match impls.first().and_then(|function| self.receiver_taken_by(*function, &operand_ty).map(|own| (*function, own))) {
            Some((function, own)) => self.receiver_settled(expr, function, &operand_ty, own)?,
            None => operand_ty,
        };
        let header = impls.first().and_then(|function| design.declaration_data(*function).parent).and_then(|owner| BoundCheck::new(self).impl_header(owner, trait_declaration, &operand_ty).map(|header| (owner, header)));
        let Some((owner, (Some(self_type), arguments))) = header else {
            let message = format!("mismatched types: `{}` has no `Try`, so `?` does not apply to it (Appendix H.10)", operand_ty.name(design));
            self.coded(file, "E0180", operand_span, message, "an operand no `impl` of `Try` takes");
            return None;
        };
        let (Some(GenericValue::Type(payload)), Some(GenericValue::Type(result))) = (arguments.first(), arguments.get(1)) else { return None };
        // a model's own `impl` is the call `?` makes; the `Option`'s is the lowering's own pair
        if !operand_ty.is_optional(design) && let Some(function) = impls.first() {
            self.state.result.callees.insert(expr, Callee::Method(*function));
            if self.state.values.places.in_closure() {
                self.state.result.closure_exits.insert(expr);
            }
            self.reach(*function);
        }
        let signature = self.generics().generic_signature(owner);
        let mut inference = Inference::new(&signature);
        inference.unify(&self_type, &operand_ty);
        if let Some(Some(returned)) = &enclosing {
            inference.unify(result, returned);
        }
        let (payload, result) = (inference.found().apply(payload), inference.found().apply(result));
        if let Some(Some(returned)) = &enclosing
            && !returned.fits(&result)
        {
            let message = format!("mismatched types: `?` on `{}` returns `{}`, but the result of the function is `{}` (`Try`, Appendix H.10)", operand_ty.name(design), result.name(design), returned.name(design));
            self.coded(file, "E0180", span, message, "the result is not the one `Try` gives");
        }
        Some(payload)
    }
}
