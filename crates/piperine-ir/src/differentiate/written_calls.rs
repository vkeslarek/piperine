//! A call of a function that is given a function (`option.map(|q| q * 3.0)`), written where it stands (§14.2.3).
//!
//! The tangent function of such a function would take the function as a pointer, which names no `f'`. The call knows what it gives,
//! so its body is written in its place, its params bound to the arguments: inside it each call of the param is dispatched to the leaf
//! the argument holds (`dispatch`), whose own tangent is taken. A function that calls itself has no such copy, and a function whose
//! tangent function is given (`#[derivative]`) or made needs none. A value whose leaves the call does not know keeps its rule in the copy: its arguments must be held.

use std::collections::BTreeSet;

use crate::ids::{ExpressionId, FunctionId};
use crate::model::{Expression, IrOrigin, Statement, ValueType};

use super::forward::Flat;
use super::shape::{Tangent, TangentShape};
use super::{Differentiation, NotDifferentiable};

impl Differentiation<'_> {
    /// Whether a call of `function` is written where it stands: it is given a function value, or a composite with one in it.
    pub(crate) fn is_written_out(&self, function: FunctionId) -> bool {
        let Some(data) = self.builder.function_data(function) else { return false };
        let is_given_a_function = data.params.iter().any(|param| TangentShape::holds_function(self.builder, &param.value_type));
        is_given_a_function && self.builder.tangent_function(function).is_none() && !self.calls_itself(function)
    }

    /// Whether a call of `function` can lead to another of it.
    fn calls_itself(&self, function: FunctionId) -> bool {
        let mut met = BTreeSet::new();
        let mut functions = vec![function];
        while let Some(next) = functions.pop() {
            let mut open: Vec<ExpressionId> = self.builder.function_data(next).map(|data| data.body).into_iter().collect();
            while let Some(at) = open.pop() {
                let Some(kind) = self.builder.expression_kind(at) else { continue };
                if let Expression::Call { function: called, .. } | Expression::FunctionRef(called) = kind {
                    if *called == function {
                        return true;
                    }
                    if met.insert(*called) {
                        functions.push(*called);
                    }
                }
                open.extend(kind.operands());
                open.extend(kind.statements().iter().filter_map(|statement| self.builder.statement_kind(*statement)).flat_map(Statement::operands));
            }
        }
        false
    }

    /// `function(arguments)`, wanted: the body of `function` in place of `expression`, over locals of its own, when an argument moves.
    pub(crate) fn flat_written_call(&mut self, expression: ExpressionId, function: FunctionId, arguments: &[ExpressionId], value_type: &ValueType, origin: &IrOrigin) -> Result<Flat, NotDifferentiable> {
        let asked: Vec<(ExpressionId, bool)> = arguments.iter().map(|argument| (*argument, true)).collect();
        let flats = self.flat_operands(&asked, true)?;
        let mut moves = false;
        for argument in arguments {
            moves |= self.tangent_at_point(*argument)? != Tangent::Zero;
        }
        let Some(data) = self.builder.function_data(function).cloned().filter(|_| moves) else { return Ok(Flat::default()) };
        let frame = self.frame_mut(origin)?;
        let first = frame.locals.len() as u32;
        frame.locals.extend(data.locals);
        let body = self.copied_past(data.body, first)?;
        let builder = &*self.builder;
        if let Some(frame) = &mut self.frame {
            frame.scan_added(builder, first, body);
        }
        for ((param, argument), flat) in (first..).zip(arguments).zip(flats) {
            let statement = self.builder.statement(Statement::Let { local: param, initial_value: *argument });
            self.frame_mut(origin)?.writes.entry(param).or_default().push(*argument);
            self.let_in_place(statement, param, *argument, flat)?;
        }
        let body = self.closure_exit(body, value_type, origin)?;
        self.flat_in_its_place(expression, body)
    }
}
