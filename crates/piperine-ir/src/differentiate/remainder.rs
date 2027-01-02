//! The tangent of the two float remainders (§14.2.3, Appendix H rules 9 and 11).
//!
//! `a % b` is `a - b · trunc(a / b)`, so its tangent is `da - db · trunc(a / b)`: the quotient is held at its integer part,
//! which does not move with the leaf, exactly as `RealDual` of the runtime does it. `a.rem_euclid(b)` is
//! `a - |b| · floor(a / |b|)`, so its tangent is `da - db · signum(b) · floor(a / |b|)`.

use crate::ids::ExpressionId;
use crate::model::{IrOrigin, ValueMethod};

use super::Differentiation;

impl Differentiation<'_> {
    /// `dividend % divisor`: `da - db · trunc(a / b)`, and `da` alone where the divisor does not move.
    pub(super) fn remainder_tangent(&mut self, dividend: ExpressionId, divisor: ExpressionId, d_dividend: ExpressionId, d_divisor: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if self.is_zero(d_divisor) {
            return d_dividend;
        }
        let (dividend, divisor) = (self.again(dividend), self.again(divisor));
        let ratio = self.quotient(dividend, divisor, origin);
        let whole = self.method_of(ValueMethod::Trunc, ratio, &[], origin);
        let correction = self.product(d_divisor, whole, origin);
        self.difference(d_dividend, correction, origin)
    }

    /// `x.rem_euclid(d)`: `dx - dd · signum(d) · floor(x / abs(d))`, since the remainder is `x - |d| · floor(x / |d|)`.
    pub(super) fn rem_euclid_tangent(&mut self, receiver: ExpressionId, divisor: ExpressionId, d_receiver: ExpressionId, d_divisor: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if self.is_zero(d_divisor) {
            return d_receiver;
        }
        let read = self.again(divisor);
        let magnitude = self.method_of(ValueMethod::Abs, read, &[], origin);
        let receiver = self.again(receiver);
        let ratio = self.quotient(receiver, magnitude, origin);
        let floor = self.method_of(ValueMethod::Floor, ratio, &[], origin);
        let sign = self.method_again(ValueMethod::Signum, divisor, &[], origin);
        let scaled = self.product(d_divisor, sign, origin);
        let correction = self.product(scaled, floor, origin);
        self.difference(d_receiver, correction, origin)
    }
}
