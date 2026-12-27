//! The two sets of tangent rules the differentiator follows ([`TangentRules`]). `ddx` differentiates as the language says
//! (§14.2.3): a `limit` is transparent, a quotient is `(da - q·db) / b`. The written partials of a device follow instead the
//! rules of the dual numbers the generated code computed them with (`runtime/real.rs`), one for one, so that the numbers stay
//! ([`super::dual_rules::DualRules`]).

use crate::ids::ExpressionId;
use crate::model::{Expression, IrOrigin, ValueMethod, ValueType};

use super::forward::Rereads;
use super::{Differentiation, NotDifferentiable, Variable};

/// What a set of rules says of the forms the two sets differentiate differently.
pub(super) trait TangentRules {
    /// What a read of the run `kind` gives against `variable` where the set treats it as a read of its own: `Some(None)` for a
    /// tangent that is 0, `Some(Some(t))` for the tangent `t`; `None` where `kind` is no such read and is differentiated as a
    /// form.
    fn read(&self, variable: Variable, kind: &Expression) -> Option<Option<f64>>;

    /// The tangent of `-x`, `inner` the tangent of `x`.
    fn negated(&self, differentiation: &mut Differentiation<'_>, inner: ExpressionId, origin: &IrOrigin) -> ExpressionId;

    /// The tangent of the float quotient `whole`, `dividend / divisor`, their tangents `d_dividend` and `d_divisor`.
    fn quotient(&self, differentiation: &mut Differentiation<'_>, operands: (ExpressionId, ExpressionId, ExpressionId), tangents: (ExpressionId, ExpressionId), origin: &IrOrigin) -> ExpressionId;

    /// The tangent of the float remainder `dividend % divisor`.
    fn remainder(&self, differentiation: &mut Differentiation<'_>, operands: (ExpressionId, ExpressionId), tangents: (ExpressionId, ExpressionId), origin: &IrOrigin) -> ExpressionId;

    /// The tangent of `receiver.method(arguments)`, the form `whole`.
    fn method(&self, differentiation: &mut Differentiation<'_>, method: ValueMethod, receiver: ExpressionId, arguments: &[ExpressionId], whole: ExpressionId, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable>;

    /// The tangent `slope · moved` of a function whose slope is `slope` at an argument with the tangent `moved`, which is not 0.
    fn chained(&self, differentiation: &mut Differentiation<'_>, slope: ExpressionId, moved: ExpressionId, origin: &IrOrigin) -> ExpressionId;

    /// Which values the rule of `kind` reads beside the tangents of its operands, whose types are `types` and which move where
    /// `moves` says.
    fn rereads(&self, kind: &Expression, types: &[ValueType], moves: &[bool]) -> Rereads;
}

/// The rules of `ddx` (§14.2.3, design.md "ddx is symbolic").
pub(super) struct SourceRules;

impl TangentRules for SourceRules {
    fn read(&self, _variable: Variable, _kind: &Expression) -> Option<Option<f64>> {
        None
    }

    fn negated(&self, differentiation: &mut Differentiation<'_>, inner: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        differentiation.negate(inner, origin)
    }

    fn quotient(&self, differentiation: &mut Differentiation<'_>, (whole, _, divisor): (ExpressionId, ExpressionId, ExpressionId), (a, b): (ExpressionId, ExpressionId), origin: &IrOrigin) -> ExpressionId {
        // (a/b)' = (a' - (a/b)·b') / b
        if differentiation.is_zero(a) && differentiation.is_zero(b) {
            return a;
        }
        let divisor = differentiation.again(divisor);
        if differentiation.is_zero(b) {
            return differentiation.quotient(a, divisor, origin);
        }
        let scaled = differentiation.product_of(whole, b, origin);
        let numerator = differentiation.difference(a, scaled, origin);
        differentiation.quotient(numerator, divisor, origin)
    }

    fn remainder(&self, differentiation: &mut Differentiation<'_>, (dividend, divisor): (ExpressionId, ExpressionId), (a, b): (ExpressionId, ExpressionId), origin: &IrOrigin) -> ExpressionId {
        differentiation.remainder_tangent(dividend, divisor, a, b, origin)
    }

    fn method(&self, differentiation: &mut Differentiation<'_>, method: ValueMethod, receiver: ExpressionId, arguments: &[ExpressionId], whole: ExpressionId, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        differentiation.method(method, receiver, arguments, whole, origin)
    }

    fn chained(&self, differentiation: &mut Differentiation<'_>, slope: ExpressionId, moved: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        differentiation.product(slope, moved, origin)
    }

    fn rereads(&self, kind: &Expression, types: &[ValueType], moves: &[bool]) -> Rereads {
        Rereads::of(kind, types, moves)
    }
}
