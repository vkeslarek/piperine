//! Calls of a function value (§3.2.4, §3.2.16): a `fn` pointer, a value of a type parameter bounded by `Fn`, a closure. A
//! function value has no parameter names, so the one binder binds its arguments by position: a named argument is `E0140`
//! and an argument left out the wrong count, `E0141`, as for a constructor.

use crate::pom::{BodyArgument, BodyExpressionId};
use crate::types::CheckedType;

use super::ExpressionTyping;
use super::call::{CallParameters, PositionalCallee};

impl ExpressionTyping<'_, '_> {
    /// The call `expr` of the function value named `callee` whose parameters have the types `params`: its arguments bound by
    /// the one binder, by position, and each checked against its parameter. `None` after a binding error.
    pub(in crate::types) fn apply_function_value(&mut self, expr: BodyExpressionId, callee: String, params: &[CheckedType], args: &[BodyArgument]) -> Option<()> {
        let parameters = CallParameters::positional(callee, params.len(), PositionalCallee::FunctionValue);
        self.bind_and_check(expr, &parameters, params, args, None).map(|_| ())
    }

    /// Whether the arguments `args` of the call `expr` of the function value named `callee`, which takes `count` arguments,
    /// bind by position (§3.2.16): `E0140` for a named one and `E0141` for a wrong count, else `Some`. The arguments are not
    /// checked: the caller does that (a connection through an `Fn` bound connects its nodes).
    pub(in crate::types) fn function_value_arguments_fit(&mut self, expr: BodyExpressionId, callee: String, count: usize, args: &[BodyArgument]) -> Option<()> {
        let parameters = CallParameters::positional(callee, count, PositionalCallee::FunctionValue);
        let binding = self.bind_arguments(expr, &parameters, args);
        if binding.fits {
            return Some(());
        }
        for (value, _) in &binding.bound {
            self.infer(*value);
        }
        None
    }
}
