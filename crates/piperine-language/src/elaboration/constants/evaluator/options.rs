//! `Option`s in a const expression (part I §3.2.10): the rows of Appendix H that read them
//! and the rows that make one from a value that is no `Option` (`checked_add`).

use piperine_ir::{TypeConstant};
use piperine_numbers::dynamic::DynamicInteger;
use super::{Bindings, ConstEval, ConstFault};
use crate::pom::BodyExpressionId;
use crate::types::CalleeMethod;

impl ConstEval<'_, '_> {
    /// `unwrap` of an `Option` (H.4 rule 2), the intrinsic method of `Option`: the payload of `Some`, a panic on `None`;
    /// `None` for any other method.
    pub(super) fn option_row(&mut self, expr: BodyExpressionId, method: CalleeMethod, recv: BodyExpressionId, bindings: &Bindings) -> Option<Result<TypeConstant, ConstFault>> {
        if !matches!(method, CalleeMethod::Unwrap) {
            return None;
        }
        Some(self.run_option_row(expr, recv, bindings))
    }

    /// `unwrap` of the `Option` `recv`.
    fn run_option_row(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let receiver = self.fold(recv, bindings)?;
        let (_, parts) = self.parts_of(expr, receiver, "an `Option` row over a value")?;
        match parts.first().copied() {
            Some(value) => Ok(value),
            None => Err(ConstFault::Panic { expression: expr, what: ConstFault::UNWRAPPED_NONE.to_string() }),
        }
    }

    /// A row of Appendix H that makes an `Option` from a value that is no `Option`: `checked_add`, `checked_sub` and
    /// `checked_mul` of an integer (H.1). `None` for any other method.
    pub(super) fn option_making_row(&mut self, expr: BodyExpressionId, method: CalleeMethod, recv: BodyExpressionId, args: &[BodyExpressionId], bindings: &Bindings) -> Option<Result<TypeConstant, ConstFault>> {
        match method {
            CalleeMethod::CheckedAdd | CalleeMethod::CheckedSub | CalleeMethod::CheckedMul => Some(self.checked_integer(expr, method, recv, args, bindings)),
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
            return Ok(self.optional(None));
        }
        let value = self.integer_constant(&result);
        Ok(self.optional(Some(value)))
    }
}
