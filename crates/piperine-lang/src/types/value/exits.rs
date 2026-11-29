//! `return` and `?` (§1.5.15, §1.8.11): the exits of the innermost function or closure.
//! `return` and `?` outside one are `E0185`, and so is `?` in one whose result is not an `Option`.

use crate::pom::BodyExpressionId;

use super::ExpressionTyping;
use crate::types::CheckedType;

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

    /// `operand?` (§1.5.15): the `T` of an `Option<T>`, in a function or closure whose result is an
    /// `Option`.
    pub(super) fn try_expression(&mut self, expr: BodyExpressionId, operand: BodyExpressionId) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        match self.state.values.flow.exit.as_ref().map(|frame| frame.result.clone()) {
            None => self.coded(file, "E0185", span, "`?` outside a function or a closure (§1.5.15)".to_string(), "not in a function"),
            Some(Some(result)) if !matches!(result, CheckedType::Option(_)) => {
                let message = format!("`?` in a function whose result is `{}`, not an `Option` (§1.5.15)", result.name(self.state.design));
                self.coded(file, "E0185", span, message, "the result is not an `Option`");
            }
            Some(_) => {}
        }
        match self.infer(operand)? {
            CheckedType::Option(inner) => Some(*inner),
            other => {
                let operand_span = self.state.design.expression_node(operand).span;
                self.checker.mismatch_text(file, operand_span, "an `Option`", &other.name(self.checker.state.design));
                None
            }
        }
    }
}
