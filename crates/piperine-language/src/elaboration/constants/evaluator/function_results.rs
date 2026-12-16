//! A call whose result is a function value, run in a const context (part I §3, §8.1.16): `idt(|q: f64| q)` gives the
//! closure it was given, and `idt(|q: f64| q)(2.0)` calls it. A function value is no [`TypeConstant`], so such a call is run
//! up to the function value its body ends in, which is then called or bound as any other.

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, DeclarationKind};
use crate::refusal::forms::{ConstantForm, ValueForm};
use crate::types::CheckedType;

use super::control::{ControlArgument, FnValue};
use super::{Bindings, ConstEval, ConstFault};

impl ConstEval<'_, '_> {
    /// The function `expr` is when it is one: a closure, the name of a `fn`, a local that holds a function
    /// (`fn_value_of`), or a call whose result is a function (`function_result`). `None` for a value.
    pub(super) fn function_value(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<Option<FnValue>, ConstFault> {
        let expr = self.peel(expr);
        let call = matches!(self.design.expression_node(expr).kind, BodyExpressionKind::Call { .. });
        if call && matches!(self.types.value_type(expr), Some(CheckedType::Fn(..))) {
            return self.function_result(expr, bindings).map(Some);
        }
        Ok(self.fn_value_of(expr))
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
        let outer = self.enter_instance(expr);
        self.enter(expr)?;
        let result = self.function_of_application(expr, function, arguments, bindings);
        self.depth -= 1;
        self.leave_instance(outer);
        result
    }

    /// The function value `function`, applied to `arguments`, ends in: a `fn`'s body over its parameters, a closure's over
    /// what it captured and its parameters.
    fn function_of_application(&mut self, expr: BodyExpressionId, function: FnValue, arguments: Vec<ControlArgument>, bindings: &Bindings) -> Result<FnValue, ConstFault> {
        let (frame, functions, body, bindings) = match function {
            FnValue::Named(decl) => {
                let DeclarationKind::Fn(data) = &self.design.declaration_data(decl).kind else { return Err(ConstFault::refused(expr, ConstantForm::CallOfNameThatIsNotFunction)) };
                let body = data.body.as_ref().map(|body| body.statements.clone()).ok_or(ConstFault::refused(expr, ValueForm::LoweredFunctionWithoutBody))?;
                let (frame, functions) = self.function_frame(decl, arguments);
                (frame, functions, AppliedBody::Statements(body), Bindings::new())
            }
            FnValue::Closure { params, body, captured, functions } => {
                let outer = std::mem::replace(&mut self.locals, captured);
                let outer_functions = std::mem::replace(&mut self.fn_values, functions);
                let bound = self.bind_parameters(expr, &params, arguments, bindings);
                let frame = std::mem::replace(&mut self.locals, outer);
                let functions = std::mem::replace(&mut self.fn_values, outer_functions);
                bound?;
                (frame, functions, AppliedBody::Expression(body), bindings.clone())
            }
        };
        let outer = std::mem::replace(&mut self.locals, frame);
        let outer_functions = std::mem::replace(&mut self.fn_values, functions);
        let result = match body {
            AppliedBody::Statements(statements) => self.function_of_statements(expr, &statements, &bindings),
            AppliedBody::Expression(body) => self.function_of_expression(expr, body, &bindings),
        };
        self.locals = outer;
        self.fn_values = outer_functions;
        result
    }

    /// The function value `body` ends in: the last statement of a block, after the others run, else `body` itself.
    fn function_of_expression(&mut self, expr: BodyExpressionId, body: BodyExpressionId, bindings: &Bindings) -> Result<FnValue, ConstFault> {
        match &self.design.expression_node(self.peel(body)).kind {
            BodyExpressionKind::Block(block) => {
                let statements = block.statements.clone();
                self.function_of_statements(expr, &statements, bindings)
            }
            _ => self.function_value(body, bindings)?.ok_or(ConstFault::refused(expr, ConstantForm::FunctionBodyWithNoValue)),
        }
    }

    /// The function value `statements` end in: each statement but the last runs, and the last is an expression with no `;`
    /// whose value is a function.
    fn function_of_statements(&mut self, expr: BodyExpressionId, statements: &[BodyStatementId], bindings: &Bindings) -> Result<FnValue, ConstFault> {
        let Some((last, before)) = statements.split_last() else { return Err(ConstFault::refused(expr, ConstantForm::FunctionBodyWithNoValue)) };
        self.exec_block(expr, before, bindings)?;
        match self.design.statement_node(*last).kind {
            BodyStatementKind::Expression { expression, semi: false } => self.function_of_expression(expr, expression, bindings),
            _ => Err(ConstFault::refused(expr, ConstantForm::FunctionBodyWithNoValue)),
        }
    }
}

/// The body a function value runs: the statements of a `fn`, or the expression of a closure.
enum AppliedBody {
    /// The statements of a `fn`'s body.
    Statements(Vec<BodyStatementId>),
    /// A closure's body.
    Expression(BodyExpressionId),
}
