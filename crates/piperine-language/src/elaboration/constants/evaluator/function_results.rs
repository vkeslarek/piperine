//! A call whose result is a function value, run in a const context (part I §3, §8.1.16): `idt(|q: f64| q)` gives the
//! closure it was given, and `idt(|q: f64| q)(2.0)` calls it. Such a call is run up to the function value its body ends in,
//! which is then called or bound as any other.

use crate::pom::{BodyArm, BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, DeclarationKind};
use crate::refusal::forms::{ConstantForm, ValueForm};
use crate::types::CheckedType;

use super::control::{ControlArgument, FnValue};
use super::{Bindings, ConstEval, ConstFault};

impl ConstEval<'_, '_> {
    /// The function `expr` is when it is one: a closure, the name of a `fn`, a local that holds a function
    /// (`fn_value_of`), or a call whose result is a function (`function_result`). `None` for a value.
    pub(super) fn function_value(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<Option<FnValue>, ConstFault> {
        let expr = self.peel(expr);
        let gives_function = matches!(self.types.value_type(expr), Some(CheckedType::Fn(..)));
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Call { .. } if gives_function => self.function_result(expr, bindings).map(Some),
            // a method that returns a function value: its body run over the receiver and the arguments, as a call's is
            BodyExpressionKind::MethodCall { receiver, arguments, .. } if gives_function => {
                let (receiver, written) = (*receiver, arguments.iter().map(|argument| argument.value).collect::<Vec<_>>());
                self.method_function_result(expr, receiver, &written, bindings).map(Some)
            }
            _ => match self.fn_value_of(expr) {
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
        let outer = self.enter_instance(expr);
        self.enter(expr)?;
        let result = self.function_of_application(expr, function, arguments, bindings);
        self.depth -= 1;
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
            this.enter(expr)?;
            let result = this.function_of_application(expr, FnValue::Named(function), arguments, bindings);
            this.depth -= 1;
            result
        })
    }

    /// The function value `function`, applied to `arguments`, ends in: a `fn`'s body over its parameters, a closure's over
    /// what it captured and its parameters.
    fn function_of_application(&mut self, expr: BodyExpressionId, function: FnValue, arguments: Vec<ControlArgument>, bindings: &Bindings) -> Result<FnValue, ConstFault> {
        // a generic function's body runs for the arguments of the name that held it
        if let FnValue::Instance { function, site } = function {
            let outer = self.enter_instance(site);
            let result = self.function_of_application(expr, FnValue::Named(function), arguments, bindings);
            self.leave_instance(outer);
            return result;
        }
        let (frame, body, bindings) = match function {
            FnValue::Instance { .. } => return Err(ConstFault::internal(expr, "a generic function value is applied under its instance")),
            FnValue::Named(decl) => {
                let DeclarationKind::Fn(data) = &self.design.declaration_data(decl).kind else { return Err(ConstFault::refused(expr, ConstantForm::CallOfNameThatIsNotFunction)) };
                let body = data.body.as_ref().map(|body| body.statements.clone()).ok_or(ConstFault::refused(expr, ValueForm::LoweredFunctionWithoutBody))?;
                (self.function_frame(decl, arguments), AppliedBody::Statements(body), Bindings::new())
            }
            FnValue::Closure { params, body, captured } => {
                let outer = std::mem::replace(&mut self.locals, captured);
                let bound = self.bind_parameters(expr, &params, arguments, bindings);
                let frame = std::mem::replace(&mut self.locals, outer);
                bound?;
                (frame, AppliedBody::Expression(body), bindings.clone())
            }
        };
        let outer = std::mem::replace(&mut self.locals, frame);
        let result = match body {
            AppliedBody::Statements(statements) => self.function_of_statements(expr, &statements, &bindings),
            AppliedBody::Expression(body) => self.function_of_expression(expr, body, &bindings),
        };
        self.locals = outer;
        result
    }

    /// The function value `body` ends in: the last statement of a block, after the others run, the branch an `if` or a `match` takes,
    /// the value of a `return`, else `body` itself.
    fn function_of_expression(&mut self, expr: BodyExpressionId, body: BodyExpressionId, bindings: &Bindings) -> Result<FnValue, ConstFault> {
        let body = self.peel(body);
        match self.design.expression_node(body).kind.clone() {
            BodyExpressionKind::Block(block) => self.function_of_statements(expr, &block.statements, bindings),
            BodyExpressionKind::If { condition, then, else_ } => {
                if self.condition(condition, bindings)? {
                    return self.function_of_statements(expr, &then.statements, bindings);
                }
                match else_ {
                    Some(otherwise) => self.function_of_expression(expr, otherwise, bindings),
                    None => Err(ConstFault::refused(expr, ConstantForm::FunctionBodyWithNoValue)),
                }
            }
            BodyExpressionKind::Match { scrutinee, arms } => {
                let arm = self.taken_arm(expr, scrutinee, &arms, bindings)?;
                self.function_of_expression(expr, arm, bindings)
            }
            BodyExpressionKind::Return(Some(value)) => self.function_of_expression(expr, value, bindings),
            _ => self.function_value(body, bindings)?.ok_or(ConstFault::refused(expr, ConstantForm::FunctionBodyWithNoValue)),
        }
    }

    /// The body of the first arm of `arms` whose pattern matches the value of `scrutinee` and whose guard holds.
    fn taken_arm(&mut self, expr: BodyExpressionId, scrutinee: BodyExpressionId, arms: &[BodyArm], bindings: &Bindings) -> Result<BodyExpressionId, ConstFault> {
        let subject = self.fold(scrutinee, bindings)?;
        for arm in arms {
            if !self.matches(arm.pattern, subject, scrutinee, bindings)? {
                continue;
            }
            if let Some(guard) = arm.guard {
                let held = self.fold(guard, bindings)?;
                if !Self::boolean(guard, held)? {
                    continue;
                }
            }
            return Ok(arm.body);
        }
        Err(ConstFault::refused(expr, ConstantForm::MatchNoArmOfWhichMatches))
    }

    /// The function value `statements` end in: each statement but the last runs, a `return f;` among them ends it with `f`, and the last is
    /// an expression whose value is a function.
    fn function_of_statements(&mut self, expr: BodyExpressionId, statements: &[BodyStatementId], bindings: &Bindings) -> Result<FnValue, ConstFault> {
        let Some((last, before)) = statements.split_last() else { return Err(ConstFault::refused(expr, ConstantForm::FunctionBodyWithNoValue)) };
        if let Some(returned) = self.returned_function(expr, before, bindings)? {
            return Ok(returned);
        }
        match self.design.statement_node(*last).kind {
            BodyStatementKind::Expression { expression, semi: false } => self.function_of_expression(expr, expression, bindings),
            BodyStatementKind::Expression { expression, semi: true } if matches!(self.design.expression_node(self.peel(expression)).kind, BodyExpressionKind::Return(Some(_))) => self.function_of_expression(expr, expression, bindings),
            _ => Err(ConstFault::refused(expr, ConstantForm::FunctionBodyWithNoValue)),
        }
    }

    /// `statements` run in order: the function a `return f;` in them ends with, directly or inside the branch of an `if` they run, else `None`
    /// after every one ran.
    fn returned_function(&mut self, expr: BodyExpressionId, statements: &[BodyStatementId], bindings: &Bindings) -> Result<Option<FnValue>, ConstFault> {
        for statement in statements {
            let BodyStatementKind::Expression { expression, .. } = self.design.statement_node(*statement).kind else {
                self.exec_block(expr, &[*statement], bindings)?;
                continue;
            };
            let found = match self.design.expression_node(self.peel(expression)).kind.clone() {
                BodyExpressionKind::Return(Some(value)) => Some(self.function_of_expression(expr, value, bindings)?),
                BodyExpressionKind::If { condition, then, else_ } => self.returned_from_branch(expr, (condition, &then.statements, else_), bindings)?,
                _ => {
                    self.exec_block(expr, &[*statement], bindings)?;
                    None
                }
            };
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }

    /// The function a `return f;` ends with in the branch of the `if` that `condition` chooses, `else_` being the other one.
    fn returned_from_branch(&mut self, expr: BodyExpressionId, (condition, then, else_): (BodyExpressionId, &[BodyStatementId], Option<BodyExpressionId>), bindings: &Bindings) -> Result<Option<FnValue>, ConstFault> {
        if self.condition(condition, bindings)? {
            return self.returned_function(expr, then, bindings);
        }
        let Some(otherwise) = else_ else { return Ok(None) };
        match self.design.expression_node(self.peel(otherwise)).kind.clone() {
            BodyExpressionKind::Block(block) => self.returned_function(expr, &block.statements, bindings),
            BodyExpressionKind::If { condition, then, else_ } => self.returned_from_branch(expr, (condition, &then.statements, else_), bindings),
            _ => Ok(None),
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
