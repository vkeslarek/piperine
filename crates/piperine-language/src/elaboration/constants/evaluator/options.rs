//! `Option`s in a const expression (part I §3.2.10): `Some` and `None` as constants, and the rows of Appendix H that read them.

use piperine_ir::{TypeConstant};
use super::{CompositeKind, Bindings, ConstEval, ConstFault, FaultExit};
use crate::refusal::forms::{ConstantForm};
use crate::pom::{BodyExpressionId, BodyExpressionKind, LanguageItem};
use crate::types::CalleeMethod;

impl ConstEval<'_, '_> {
    /// `Some(x)` or `None` named as a value; `None` for any other call or name.
    pub(super) fn option_value(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Option<Result<TypeConstant, ConstFault>> {
        match &self.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Path(path) if self.names_item(*path, LanguageItem::OptionNone) => Some(Ok(self.make(CompositeKind::Option, Vec::new()))),
            BodyExpressionKind::Call { callee, arguments: args, .. } if self.callee_names_item(*callee, LanguageItem::OptionSome) && args.len() == 1 => {
                // the payload: a probe does not need it (`presence.rs`)
                let inner = self.carried(args[0].value, bindings);
                let inner = self.payload(inner);
                Some(inner.map(|inner| self.make(CompositeKind::Option, vec![inner])))
            }
            _ => None,
        }
    }

    /// `operand?` of an `Option` (§1.5.15): the payload of `Some`, or the innermost function or closure returns `None`.
    pub(super) fn exec_option_try(&mut self, expr: BodyExpressionId, operand: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let option = self.fold(operand, bindings)?;
        let (_, parts) = self.parts_of(expr, option, "the operand of `?`")?;
        match parts.first().copied() {
            Some(payload) => Ok(payload),
            None => {
                self.leaving = Some(self.make(CompositeKind::Option, Vec::new()));
                Err(ConstFault::Leaves { expression: expr, exit: FaultExit::Return })
            }
        }
    }

    /// A method of `Option` that is not one of the sequence rows: `is_some`, `is_none`, `unwrap`,
    /// `expect`, `unwrap_or`, `unwrap_or_else`, `map`, `and_then` and `or` over a composite
    /// `Option`; `None` for any other method.
    pub(super) fn option_row(&mut self, expr: BodyExpressionId, method: CalleeMethod, recv: BodyExpressionId, args: &[BodyExpressionId], bindings: &Bindings) -> Option<Result<TypeConstant, ConstFault>> {
        if !matches!(method, CalleeMethod::IsSome | CalleeMethod::IsNone | CalleeMethod::Unwrap | CalleeMethod::Expect | CalleeMethod::UnwrapOr | CalleeMethod::UnwrapOrElse | CalleeMethod::Map | CalleeMethod::AndThen | CalleeMethod::Or) || !self.typed(recv).is_some_and(|ty| ty.is_optional(self.design)) {
            return None;
        }
        Some(self.run_option_row(expr, method, recv, args, bindings))
    }

    /// One row of `Option`.
    pub(super) fn run_option_row(&mut self, expr: BodyExpressionId, method: CalleeMethod, recv: BodyExpressionId, args: &[BodyExpressionId], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let receiver = self.fold(recv, bindings)?;
        let (_, parts) = self.parts_of(expr, receiver, "an `Option` row over a value")?;
        let held = parts.first().copied();
        let known = |value: bool| Ok(TypeConstant::Bool(value));
        match (method, held) {
            (CalleeMethod::IsSome, held) => known(held.is_some()),
            (CalleeMethod::IsNone, held) => known(held.is_none()),
            (CalleeMethod::Unwrap | CalleeMethod::Expect, Some(value)) => Ok(value),
            (CalleeMethod::Unwrap | CalleeMethod::Expect, None) => Err(ConstFault::Panic { expression: expr, what: "`unwrap` of a `None` (H.4 rule 2)".to_string() }),
            (CalleeMethod::UnwrapOr, Some(value)) => {
                self.fold(args[0], bindings)?;
                Ok(value)
            }
            (CalleeMethod::UnwrapOr, None) => self.fold(args[0], bindings),
            (CalleeMethod::UnwrapOrElse, Some(value)) => Ok(value),
            (CalleeMethod::UnwrapOrElse, None) => {
                let function = self.closure_argument(expr, args[0])?;
                self.call_with(expr, &function, Vec::new(), bindings)
            }
            (CalleeMethod::Map, Some(value)) => {
                let function = self.closure_argument(expr, args[0])?;
                let mapped = self.call_with(expr, &function, vec![value], bindings);
                let mapped = self.payload(mapped)?;
                Ok(self.make(CompositeKind::Option, vec![mapped]))
            }
            (CalleeMethod::AndThen, Some(value)) => {
                let function = self.closure_argument(expr, args[0])?;
                self.call_with(expr, &function, vec![value], bindings)
            }
            (CalleeMethod::Map | CalleeMethod::AndThen, None) => Ok(self.make(CompositeKind::Option, Vec::new())),
            (CalleeMethod::Or, Some(_)) => Ok(receiver),
            // `o.or()` leaves its parameter out: it is `None` (§3.2.2), and `None.or(None)` is `None`
            (CalleeMethod::Or, None) => match args.first() {
                Some(other) => self.fold(*other, bindings),
                None => Ok(self.make(CompositeKind::Option, Vec::new())),
            },
            _ => Err(ConstFault::refused(expr, ConstantForm::OptionRowInConstExpression)),
        }
    }
}
