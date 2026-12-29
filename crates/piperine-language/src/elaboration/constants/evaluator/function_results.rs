//! A call whose result is a function value, run in a const context (part I §3, §8.1.16): `idt(|q: f64| q)` gives the
//! closure it was given, and `idt(|q: f64| q)(2.0)` calls it. Such a call is run up to the function value its body ends in,
//! which is then called or bound as any other.

use crate::pom::{BodyExpressionId, BodyExpressionKind};
use crate::types::CheckedType;

use super::control::{ControlArgument, FnValue};
use super::{Bindings, ConstEval, ConstFault};

impl ConstEval<'_, '_> {
    /// The function `expr` is when it is one: a closure, the name of a `fn`, a local that holds a function
    /// (`fn_value_of`), or a call whose result is a function (`function_result`). `None` for a value.
    pub(super) fn function_value(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<Option<FnValue>, ConstFault> {
        let expr = self.design.inside_parentheses(expr);
        let gives_function = matches!(self.types.value_type(expr), Some(CheckedType::Fn(..)));
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Call { .. } if gives_function => self.function_result(expr, bindings).map(Some),
            // a method that returns a function value: its body run over the receiver and the arguments, as a call's is
            BodyExpressionKind::MethodCall { receiver, arguments, .. } if gives_function => {
                let (receiver, written) = (*receiver, arguments.iter().map(|argument| argument.value).collect::<Vec<_>>());
                self.method_function_result(expr, receiver, &written, bindings).map(Some)
            }
            _ => match self.fn_value_of(expr, bindings) {
                Some(function) => Ok(Some(function)),
                // any other form of a function type (`s.f`, `t.0`, `[f, g][i]`, `if c { f } else { g }`) folds as written, to the
                // value that holds the function
                None if gives_function => {
                    let value = self.fold_written(expr, bindings)?;
                    Ok(self.held_function(value))
                }
                None => Ok(None),
            },
        }
    }

    /// The function value the call `expr` gives: its callee run over its arguments, under the instance it is, up to the
    /// function value its body ends in.
    fn function_result(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<FnValue, ConstFault> {
        let written: Vec<BodyExpressionId> = match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Call { arguments, .. } => arguments.iter().map(|argument| argument.value).collect(),
            _ => Vec::new(),
        };
        let function = self.called_function(expr, bindings)?;
        let arguments = self.bound_arguments(expr, &written, bindings)?;
        let outer = self.enter_instance(expr)?;
        let result = self.function_of_application(expr, function, arguments, bindings);
        self.leave_instance(outer);
        result
    }

    /// The function value the method call `expr` on `recv` gives: the method the check chose, run in its instance over the
    /// receiver and `written`, up to the function value its body ends in.
    fn method_function_result(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, written: &[BodyExpressionId], bindings: &Bindings) -> Result<FnValue, ConstFault> {
        let function = self.called_method(expr, recv).ok_or(ConstFault::Dynamic { expression: expr, what: "a call that is not a function".to_string() })?;
        self.in_method_instance(expr, function, recv, |this| {
            let operands: Vec<BodyExpressionId> = std::iter::once(recv).chain(written.iter().copied()).collect();
            let arguments = this.bound_arguments(expr, &operands, bindings)?;
            this.function_of_application(expr, FnValue::Named(function), arguments, bindings)
        })
    }

    /// The function value `function`, applied to `arguments`, gives: its body is run as any call of it is, and the value it
    /// ends in, by its tail, a `return` or a `break`, is a function value as any value is (§3 rule 3).
    fn function_of_application(&mut self, expr: BodyExpressionId, function: FnValue, arguments: Vec<ControlArgument>, bindings: &Bindings) -> Result<FnValue, ConstFault> {
        let value = self.apply_value(expr, function, arguments, bindings)?;
        self.held_function(value).ok_or(ConstFault::mistyped(expr, "a call that gives no function where one is read"))
    }
}
