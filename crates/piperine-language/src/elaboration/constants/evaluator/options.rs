//! `Option`s in a const expression (part I §3.2.10): `Some` and `None` as constants, the rows of Appendix H that read them,
//! and the rows that make one from a value that is no `Option` (`checked_add`, `bool::then`).

use piperine_ir::{TypeConstant};
use piperine_numbers::dynamic::DynamicInteger;
use super::{CompositeKind, Bindings, ConstEval, ConstFault, FaultExit};
use crate::pom::{BodyExpressionId, BodyExpressionKind, LanguageItem};
use crate::types::CalleeMethod;

impl ConstEval<'_, '_> {
    /// `Some(x)` or `None` named as a value; `None` for any other call or name.
    pub(super) fn option_value(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Option<Result<TypeConstant, ConstFault>> {
        match &self.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Path(path) if self.names_item(*path, LanguageItem::OptionNone) => Some(Ok(self.make(CompositeKind::Option, Vec::new()))),
            BodyExpressionKind::Call { callee, arguments: args, .. } if self.callee_names_item(*callee, LanguageItem::OptionSome) && args.len() == 1 => {
                // the payload: a probe does not need it (`presence.rs`)
                let inner = self.payload_of(|this| this.carried(args[0].value, bindings));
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

    /// What the panic of the `unwrap` or `expect` call `expr` on a `None` says: the message of an `expect` (H.4 rule 2), its
    /// last argument, when it is a text the evaluation knows.
    fn panic_of_none(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> String {
        let message = match &self.design.expression_node(expr).kind {
            BodyExpressionKind::MethodCall { arguments, .. } | BodyExpressionKind::Call { arguments, .. } => arguments.last().map(|argument| argument.value),
            _ => None,
        };
        match message.and_then(|message| self.text_of_expression(message, bindings).ok()) {
            Some((_, text)) => format!("`expect` of a `None`: {text} (H.4 rule 2)"),
            None => "`unwrap` of a `None` (H.4 rule 2)".to_string(),
        }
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
            (CalleeMethod::Unwrap | CalleeMethod::Expect, None) => Err(ConstFault::Panic { expression: expr, what: self.panic_of_none(expr, bindings) }),
            (CalleeMethod::UnwrapOr, Some(value)) => {
                self.fold(args[0], bindings)?;
                Ok(value)
            }
            (CalleeMethod::UnwrapOr, None) => self.fold(args[0], bindings),
            (CalleeMethod::UnwrapOrElse, Some(value)) => Ok(value),
            (CalleeMethod::UnwrapOrElse, None) => {
                let function = self.closure_argument(expr, args[0], bindings)?;
                self.call_with(expr, &function, Vec::new(), bindings)
            }
            (CalleeMethod::Map, Some(value)) => {
                let function = self.closure_argument(expr, args[0], bindings)?;
                let mapped = self.payload_of(|this| this.call_with(expr, &function, vec![value], bindings))?;
                Ok(self.make(CompositeKind::Option, vec![mapped]))
            }
            (CalleeMethod::AndThen, Some(value)) => {
                let function = self.closure_argument(expr, args[0], bindings)?;
                self.call_with(expr, &function, vec![value], bindings)
            }
            (CalleeMethod::Map | CalleeMethod::AndThen, None) => Ok(self.make(CompositeKind::Option, Vec::new())),
            (CalleeMethod::Or, Some(_)) => Ok(receiver),
            // `o.or()` leaves its parameter out: it is `None` (§3.2.2), and `None.or(None)` is `None`
            (CalleeMethod::Or, None) => match args.first() {
                Some(other) => self.fold(*other, bindings),
                None => Ok(self.make(CompositeKind::Option, Vec::new())),
            },
            _ => Err(ConstFault::without_row(expr, "this `Option` row in a const expression")),
        }
    }

    /// A row of Appendix H that makes an `Option` from a value that is no `Option`: `checked_add`, `checked_sub` and
    /// `checked_mul` of an integer (H.1), `then` and `then_some` of a `bool` (H.3). `None` for any other method.
    pub(super) fn option_making_row(&mut self, expr: BodyExpressionId, method: CalleeMethod, recv: BodyExpressionId, args: &[BodyExpressionId], bindings: &Bindings) -> Option<Result<TypeConstant, ConstFault>> {
        match method {
            CalleeMethod::CheckedAdd | CalleeMethod::CheckedSub | CalleeMethod::CheckedMul => Some(self.checked_integer(expr, method, recv, args, bindings)),
            CalleeMethod::Then | CalleeMethod::ThenSome => Some(self.bool_option(expr, method, recv, args, bindings)),
            _ => None,
        }
    }

    /// `a.checked_add(b)`, `checked_sub` or `checked_mul` (H.1): `Some` of the result when it lies in the range of the type of
    /// `a`, `None` when the operation overflows it. The operation is exact in a type wide enough for any two operands of
    /// the type (twice its width and two bits, signed), then read back in the type: it overflowed when the reading differs.
    fn checked_integer(&mut self, expr: BodyExpressionId, method: CalleeMethod, recv: BodyExpressionId, args: &[BodyExpressionId], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let ([other], Some(ty)) = (args, self.typed(recv)) else { return Err(ConstFault::without_row(expr, "this method of an integer")) };
        let (receiver, other) = (self.fold(recv, bindings)?, self.fold(*other, bindings)?);
        let (Some((width, signed)), Some(x), Some(y)) = (ty.integer_shape(), self.integer_of(&ty, receiver), self.integer_of(&ty, other)) else {
            return Err(ConstFault::mistyped(expr, "a method of an integer over a non-integer"));
        };
        let exact_width = 2 * width + 2;
        let (x, y) = (x.convert(exact_width, true), y.convert(exact_width, true));
        let exact = match method {
            CalleeMethod::CheckedAdd => x.wrapping_add(&y),
            CalleeMethod::CheckedSub => x.wrapping_sub(&y),
            _ => x.wrapping_mul(&y),
        };
        let result: DynamicInteger = exact.convert(width, signed);
        if result.convert(exact_width, true) != exact {
            return Ok(self.make(CompositeKind::Option, Vec::new()));
        }
        let value = self.integer_constant(&result);
        Ok(self.make(CompositeKind::Option, vec![value]))
    }

    /// `c.then(f)` and `c.then_some(v)` of a `bool` (H.3): `Some` of what `f` gives, or of `v`, when `c` is true, `None`
    /// otherwise. `f` is called only when `c` is true; `v` is an argument, evaluated either way.
    fn bool_option(&mut self, expr: BodyExpressionId, method: CalleeMethod, recv: BodyExpressionId, args: &[BodyExpressionId], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let [argument] = args else { return Err(ConstFault::without_row(expr, "this `Option` row in a const expression")) };
        let TypeConstant::Bool(condition) = self.fold(recv, bindings)? else { return Err(ConstFault::mistyped(recv, "a composite value where a `bool` is required")) };
        let held = match method {
            CalleeMethod::ThenSome => {
                let value = self.fold(*argument, bindings)?;
                condition.then_some(value)
            }
            _ if condition => {
                let function = self.closure_argument(expr, *argument, bindings)?;
                Some(self.call_with(expr, &function, Vec::new(), bindings)?)
            }
            _ => None,
        };
        Ok(self.make(CompositeKind::Option, held.into_iter().collect()))
    }
}
