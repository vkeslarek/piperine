//! The pairs of a value and its tangent an earlier round bound, read by a later one (§14.2.3, "The unit").
//!
//! A choice, a loop or a call that moves is bound once with its tangent: `let pair$ = if c { …; (v, dv) } else { … }`. A round
//! against another variable asks the tangent of the value `pair$.0` alone. Taking the tangent of the whole pair would give the
//! tangent of `dv` too, and the pair of both would hold twice what the one before it held: `2^n` for `n` variables. So the parts
//! of a pair are asked one by one (`need`), and the tangent of a part is written as one more part of the same local:
//! `(v, dv)` becomes `(v, dv, d2v)`, in every arm and at every `break`. The code of the choice stands once, whatever the number of
//! variables, and every read of a part stays right, since no part moves.
//!
//! The call of a tangent function gives a pair that can take no part. The tangent of its value is the tangent of the call of the
//! function itself, a pair of its own after the first.

use std::rc::Rc;

use crate::build::IrBuilder;
use crate::ids::{ExpressionId, FunctionId, StatementId};
use crate::model::{DispatchArm, Expression, IrOrigin, Statement, ValueType};

use super::shape::Tangent;
use super::statements::ReturnExit;
use super::{Differentiation, NotDifferentiable};

/// A local that holds the value of a form and its tangent, as the parts of a tuple.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PairLocal {
    /// The function whose tangent function gave the pair; `None` for a pair the walk wrote out.
    pub(crate) called: Option<FunctionId>,
}

impl PairLocal {
    /// Whether `value`, what the local is bound to, can give one part more: the parts are written out wherever the value ends.
    pub(crate) fn can_widen(builder: &IrBuilder, value: ExpressionId) -> bool {
        let mut open = vec![value];
        while let Some(at) = open.pop() {
            match builder.expression_kind(at) {
                Some(Expression::Tuple(_) | Expression::Loop { .. } | Expression::Break(_) | Expression::Continue | Expression::Return(_) | Expression::Block { value: None, .. }) => {}
                Some(Expression::Block { value: Some(value), .. }) => open.push(*value),
                Some(Expression::If { then, otherwise, .. }) => open.extend([*then, *otherwise]),
                Some(Expression::Dispatch { arms, .. }) => open.extend(arms.iter().map(|arm| arm.body)),
                _ => return false,
            }
        }
        true
    }
}

/// What the parts of a pair become: those whose tangent is added, and the type of the whole.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Widening {
    /// The parts whose tangent is added, in the order it is.
    pub(crate) parts: Vec<u32>,
    /// The type of the tuple with them.
    pub(crate) value_type: ValueType,
}

impl Differentiation<'_> {
    /// Writes the pair `local`, the value `value` of the `let` `statement` an earlier round wrote, with the tangents of its `parts`
    /// that no round has written yet.
    pub(crate) fn pair_in_place(&mut self, statement: StatementId, local: u32, value: ExpressionId, parts: &[u32]) -> Result<(), NotDifferentiable> {
        let frame = self.code()?;
        let called = frame.pairs.get(&local).and_then(|pair| pair.called);
        let parts: Vec<u32> = parts.iter().copied().filter(|part| !frame.written_tangents.parts.contains_key(&(local, *part))).collect();
        let origin = self.origin_of(value);
        if parts.is_empty() {
            self.flat_operands(&[(value, false)], false)?;
            return self.write_given(statement);
        }
        if let Some(function) = called {
            return self.called_again(statement, local, value, function, &origin);
        }
        let ValueType::Tuple(mut types) = self.code()?.local_type(local) else { return self.write_given(statement) };
        let first = types.len() as u32;
        let added: Vec<ValueType> = parts.iter().filter_map(|part| types.get(*part as usize).cloned()).collect();
        types.extend(added);
        let widening = Rc::new(Widening { parts, value_type: ValueType::Tuple(types) });
        self.widen(value, &widening)?;
        let frame = self.code()?;
        if let Some(held) = frame.locals.get_mut(local as usize) {
            held.value_type = widening.value_type.clone();
        }
        frame.widened.insert(local);
        for (at, part) in widening.parts.iter().enumerate() {
            let tangent = (local, first + at as u32);
            frame.deferred_parts.insert(tangent);
            frame.written_tangents.parts.insert((local, *part), Some(tangent));
        }
        self.write_given(statement)
    }

    /// The tangent of the value of `local`, bound to the call `value` of the tangent function of `function`: that of the same call
    /// against the variable, a pair of its own.
    fn called_again(&mut self, statement: StatementId, local: u32, value: ExpressionId, function: FunctionId, origin: &IrOrigin) -> Result<(), NotDifferentiable> {
        let Some(Expression::Call { arguments, .. }) = self.builder.expression_kind(value).cloned() else { return self.write_given(statement) };
        let given = self.builder.function_data(function).map_or(0, |data| data.params.len());
        let asked: Vec<(ExpressionId, bool)> = arguments.iter().enumerate().map(|(at, argument)| (*argument, at < given)).collect();
        let flats = self.flat_operands(&asked, true)?;
        for (argument, flat) in arguments.iter().zip(flats).take(given) {
            // both calls read it
            self.hold(*argument, flat)?;
        }
        self.write_given(statement)?;
        let again: Vec<ExpressionId> = arguments.iter().take(given).map(|argument| self.again(*argument)).collect();
        let tangent = match self.tangent_call(function, &again, origin)? {
            Some(call) => Some((self.bind_pair_local(call, Some(function), origin)?, 1)),
            None => None,
        };
        self.code()?.written_tangents.parts.insert((local, 0), tangent);
        Ok(())
    }

    /// Adds the parts `widening` asks to `value`, wherever it ends.
    pub(crate) fn widen(&mut self, value: ExpressionId, widening: &Rc<Widening>) -> Result<(), NotDifferentiable> {
        let origin = self.origin_of(value);
        match self.builder.expression_kind(value).cloned() {
            Some(Expression::Tuple(parts)) => {
                let widened = self.widened_parts(parts, widening, &origin)?;
                self.builder.replace_expression(value, Expression::Tuple(widened));
            }
            Some(Expression::Block { statements, value: Some(last) }) => {
                let outer = std::mem::take(&mut self.code()?.written);
                for statement in statements {
                    self.statement_in_place(statement)?;
                }
                self.widen(last, widening)?;
                let statements = std::mem::replace(&mut self.code()?.written, outer);
                self.builder.replace_expression(value, Expression::Block { statements, value: Some(last) });
            }
            Some(Expression::If { condition, then, otherwise }) => {
                self.flat_operands(&[(condition, false)], true)?;
                self.widen_arm(Vec::new(), then, widening)?;
                self.widen_arm(Vec::new(), otherwise, widening)?;
            }
            Some(Expression::Dispatch { value: chosen, arms }) => self.widen_dispatch(value, chosen, &arms, widening, &origin)?,
            Some(Expression::Loop { body }) => {
                let body = self.loop_in_place(value, &body, LoopResult::Widened(Rc::clone(widening)))?;
                self.builder.replace_expression(value, Expression::Loop { body });
            }
            // an exit gives no value here
            _ => {
                self.flat(value, false)?;
            }
        }
        self.builder.retype_expression(value, widening.value_type.clone());
        Ok(())
    }

    /// The parts `parts` of a tuple, then the tangents `widening` asks.
    fn widened_parts(&mut self, mut parts: Vec<ExpressionId>, widening: &Widening, origin: &IrOrigin) -> Result<Vec<ExpressionId>, NotDifferentiable> {
        let asked: Vec<(ExpressionId, bool)> = parts.iter().enumerate().map(|(at, part)| (*part, widening.parts.contains(&(at as u32)))).collect();
        let flats = self.flat_operands(&asked, true)?;
        for part in &widening.parts {
            let (Some(value), Some(flat)) = (parts.get(*part as usize).copied(), flats.get(*part as usize).copied()) else { continue };
            if !flat.moves && self.type_of(value) != ValueType::F64 {
                self.hold(value, flat)?;
            }
            let tangent = if flat.moves { self.tangent(value)? } else { Tangent::Zero };
            parts.push(self.written_tangent(tangent, value, origin));
        }
        Ok(parts)
    }

    /// Widens the arm `arm`, which runs `statements` first, in a statement list of its own.
    fn widen_arm(&mut self, statements: Vec<StatementId>, arm: ExpressionId, widening: &Rc<Widening>) -> Result<(), NotDifferentiable> {
        let frame = self.code()?;
        let outer = std::mem::replace(&mut frame.written, statements);
        let point = frame.point.enter_arm();
        self.widen(arm, widening)?;
        let frame = self.code()?;
        frame.point.leave_arm(point);
        let statements = std::mem::replace(&mut frame.written, outer);
        self.enclose_statements(arm, statements);
        Ok(())
    }

    /// Widens each arm of the dispatch `expression` of `chosen`, after the tangents of what its leaf captured.
    fn widen_dispatch(&mut self, expression: ExpressionId, chosen: ExpressionId, arms: &[DispatchArm], widening: &Rc<Widening>, origin: &IrOrigin) -> Result<(), NotDifferentiable> {
        let captures = self.code()?.reads_captures(expression);
        let (held, acts) = self.dispatch_value(chosen, captures)?;
        if acts {
            self.bind_value(chosen, false, super::forward::Flat { moves: false, acts })?;
        }
        self.code()?.closure_exits.push(ReturnExit::Widened(Rc::clone(widening)));
        for (variant, arm) in arms.iter().enumerate() {
            let lets = self.arm_captures((chosen, held), variant as u32, arm, origin)?;
            self.widen_arm(lets, arm.body, widening)?;
        }
        self.code()?.closure_exits.pop();
        Ok(())
    }

    /// Binds `call`, which gives a pair, to a new local, and says so.
    pub(crate) fn bind_pair_local(&mut self, call: ExpressionId, called: Option<FunctionId>, origin: &IrOrigin) -> Result<u32, NotDifferentiable> {
        let pair_type = self.type_of(call);
        let pair = self.fresh_local("pair$".into(), pair_type, false, origin)?;
        self.write(Statement::Let { local: pair, initial_value: call }, origin)?;
        let frame = self.code()?;
        frame.writes.entry(pair).or_default().push(call);
        frame.pairs.insert(pair, PairLocal { called });
        frame.deferred_parts.insert((pair, 1));
        frame.written_tangents.parts.insert((pair, 0), Some((pair, 1)));
        Ok(pair)
    }

    /// The tangent of the part `part` of what `base` reads, where it reads a pair whose parts are asked one by one; `None` for any
    /// other value.
    pub(crate) fn pair_part_tangent(&mut self, base: ExpressionId, part: u32, part_type: &ValueType, origin: &IrOrigin) -> Option<Tangent> {
        let Some(Expression::Local(local)) = self.builder.expression_kind(base) else { return None };
        let local = *local;
        let frame = self.frame.as_ref()?;
        if !frame.pairs.contains_key(&local) {
            return None;
        }
        if let Some(written) = frame.written_tangents.parts.get(&(local, part)).copied() {
            return Some(written.map_or(Tangent::Zero, |(held, at)| Tangent::Of(self.pair_part(held, at, part_type, origin))));
        }
        if !frame.deferred_parts.contains(&(local, part)) {
            return None;
        }
        let value = self.pair_part(local, part, part_type, origin);
        let variable = self.variable;
        Some(Tangent::Of(self.add_expression(Expression::Ddx { value, variable }, part_type.clone(), origin)))
    }

    /// The read of the part `part`, of `part_type`, of the pair `local`.
    fn pair_part(&mut self, local: u32, part: u32, part_type: &ValueType, origin: &IrOrigin) -> ExpressionId {
        let held = self.frame.as_ref().map_or(ValueType::Unit, |frame| frame.local_type(local));
        let read = self.add_expression(Expression::Local(local), held, origin);
        self.add_expression(Expression::Field { expression: read, index: part }, part_type.clone(), origin)
    }
}

/// What a loop's `break` leaves with.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LoopResult {
    /// Its value, whose tangent is not asked.
    Plain,
    /// The pair of its value and its tangent.
    Pair,
    /// The parts its value has, and more.
    Widened(Rc<Widening>),
}
