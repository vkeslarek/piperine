//! The control flow and the calls of the written partials. A choice or a loop whose value moves yields a pair of its value
//! and its tangents, one for each lane it depends on, known before it is written; a `break` and a `return` give that pair
//! where they stand. A call with a moving argument calls the function written for the pattern of its arguments.

use crate::build::BuildFunctionSpec;
use crate::ids::{ExpressionId, FunctionId, StatementId};
use crate::model::{DualCall, Expression, IrOrigin, Local, Statement, ValueType};

use super::super::dependence::{LaneDependence, LanePattern};
use super::super::functions::TangentLayout;
use super::super::lane_analysis::LaneKey;
use super::PartialWriter;
use super::{Differentiation, NotDifferentiable};

impl PartialWriter<'_> {
    /// Writes `source` in a statement list of its own, and gives it with the value, `None` where control leaves.
    pub(super) fn apart(&mut self, source: ExpressionId, atomize: bool) -> Result<(Vec<StatementId>, Option<ExpressionId>), NotDifferentiable> {
        let outer = self.written();
        let leaves = self.differentiation.leaves(source);
        let value = if atomize && !leaves { self.atom(source)? } else { self.lower(source)? };
        let statements = self.restore(outer);
        Ok((statements, (!leaves).then_some(value)))
    }

    /// Takes the statement list being written, leaving an empty one.
    fn written(&mut self) -> Vec<StatementId> {
        self.differentiation.frame.as_mut().map(|frame| std::mem::take(&mut frame.written)).unwrap_or_default()
    }

    /// Puts `outer` back as the list being written, and gives the one written meanwhile.
    fn restore(&mut self, outer: Vec<StatementId>) -> Vec<StatementId> {
        self.differentiation.frame.as_mut().map(|frame| std::mem::replace(&mut frame.written, outer)).unwrap_or_default()
    }

    /// The block of `statements` and `value`, or `value` alone where there is no statement.
    pub(super) fn enclosed(&mut self, statements: Vec<StatementId>, value: Option<ExpressionId>, value_type: &ValueType, origin: &IrOrigin) -> ExpressionId {
        match value {
            Some(value) if statements.is_empty() => value,
            value => self.add(Expression::Block { statements, value }, value_type.clone(), origin),
        }
    }

    /// The type of a value of `value_type` with `tangents` tangents.
    fn pair_type(value_type: &ValueType, tangents: usize) -> ValueType {
        ValueType::Tuple(vec![value_type.clone(); tangents + 1])
    }

    /// `(value, t_0, ..)` of `value`, a leaf or a read, by `lanes`.
    fn tuple(&mut self, value: ExpressionId, lanes: &[u32]) -> Result<ExpressionId, NotDifferentiable> {
        let (value_type, origin) = (self.differentiation.type_of(value), self.differentiation.origin_of(value));
        let mut parts = vec![value];
        for lane in lanes {
            let tangent = self.tangent(*lane, value, None)?;
            let read = self.differentiation.again(value);
            parts.push(self.tangent_value(tangent, read, &origin));
        }
        Ok(self.add(Expression::Tuple(parts), Self::pair_type(&value_type, lanes.len()), &origin))
    }

    /// Binds `pair`, a value of `value_type` with its tangents by `lanes`, takes it apart and reads the value.
    fn split_pair(&mut self, pair: ExpressionId, lanes: &[u32], value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let pair_type = self.differentiation.type_of(pair);
        let held = self.fresh("pair$", pair_type, origin)?;
        self.write(Statement::Let { local: held, initial_value: pair }, origin)?;
        let local = self.fresh("value$", value_type.clone(), origin)?;
        let targets = std::iter::once(Ok(local)).chain(lanes.iter().map(|lane| self.slot(local, *lane, origin))).collect::<Result<Vec<_>, _>>()?;
        for (index, target) in targets.into_iter().enumerate() {
            let read = self.read(held, origin);
            let part = self.add(Expression::Field { expression: read, index: index as u32 }, value_type.clone(), origin);
            self.write(Statement::Let { local: target, initial_value: part }, origin)?;
        }
        self.tangent_statements += lanes.len();
        Ok(self.read(local, origin))
    }

    /// `if condition { then } else { otherwise }`: the choice itself where its arms write nothing out, else the choice of
    /// the pairs of its arms.
    pub(super) fn choice(&mut self, condition: ExpressionId, [then, otherwise]: [ExpressionId; 2], dependence: &LaneDependence, value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let lanes: Vec<u32> = dependence.lanes().into_iter().collect();
        let moves = !lanes.is_empty();
        let condition = if moves { self.atom(condition)? } else { self.lower(condition)? };
        let arms = [self.apart(then, moves)?, self.apart(otherwise, moves)?];
        let whole = !moves || arms.iter().all(|(statements, value)| statements.is_empty() && value.is_some());
        let mut written = Vec::with_capacity(2);
        for (statements, value) in arms {
            if whole {
                written.push(self.enclosed(statements, value, value_type, origin));
                continue;
            }
            let pair_type = Self::pair_type(value_type, lanes.len());
            let outer = self.written();
            self.restore(statements);
            let pair = value.map(|value| self.tuple(value, &lanes)).transpose()?;
            let statements = self.restore(outer);
            written.push(self.enclosed(statements, pair, &pair_type, origin));
        }
        let (then, otherwise) = (written[0], written[1]);
        if whole {
            return Ok(self.add(Expression::If { condition, then, otherwise }, value_type.clone(), origin));
        }
        let choice = self.add(Expression::If { condition, then, otherwise }, Self::pair_type(value_type, lanes.len()), origin);
        self.split_pair(choice, &lanes, value_type, origin)
    }

    /// The statements of a loop's body, written.
    fn body(&mut self, statements: &[StatementId]) -> Result<Vec<StatementId>, NotDifferentiable> {
        let outer = self.written();
        for statement in statements {
            self.statement(*statement)?;
        }
        Ok(self.restore(outer))
    }

    /// A `loop`, a `while` or a `for`, whose `break`s give the pair of their value where the loop's value moves.
    pub(super) fn looped(&mut self, kind: Expression, dependence: &LaneDependence, value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let lanes: Vec<u32> = dependence.lanes().into_iter().collect();
        let kind = match kind {
            Expression::ForRange { local, low, high, inclusive, reverse, body } => {
                let bounds = self.operands(&[low, high], false)?;
                self.loops.push(lanes.clone());
                let body = self.body(&body)?;
                Expression::ForRange { local: self.layout.slot(local), low: bounds[0], high: bounds[1], inclusive, reverse, body }
            }
            Expression::While { condition, body } => {
                let outer = self.written();
                let condition = self.lower(condition)?;
                let statements = self.restore(outer);
                let condition = self.enclosed(statements, Some(condition), &ValueType::Bool, origin);
                self.loops.push(lanes.clone());
                Expression::While { condition, body: self.body(&body)? }
            }
            Expression::Loop { body } => {
                self.loops.push(lanes.clone());
                Expression::Loop { body: self.body(&body)? }
            }
            other => other,
        };
        self.loops.pop();
        if lanes.is_empty() {
            return Ok(self.add(kind, value_type.clone(), origin));
        }
        let looped = self.add(kind, Self::pair_type(value_type, lanes.len()), origin);
        self.split_pair(looped, &lanes, value_type, origin)
    }

    /// Writes a `break`, a `continue` or a `return`, with the pair of its value where its place asks one.
    pub(super) fn exit(&mut self, kind: &Expression, value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let lanes = match kind {
            Expression::Break(_) => self.loops.last().cloned().unwrap_or_default(),
            _ => self.returned.clone(),
        };
        let value = match kind.operands().first().copied() {
            None => None,
            Some(value) if lanes.is_empty() => Some(self.lower(value)?),
            Some(value) => {
                let value = self.atom(value)?;
                Some(self.tuple(value, &lanes)?)
            }
        };
        let kind = match kind {
            Expression::Break(_) => Expression::Break(value),
            Expression::Return(_) => Expression::Return(value),
            _ => Expression::Continue,
        };
        let exit = self.add(kind, ValueType::Unit, origin);
        self.write(Statement::Expression(exit), origin)?;
        Ok(self.add(Expression::Unit, value_type.clone(), origin))
    }

    /// `function(arguments)`: the call of the function written for the pattern of its arguments, where its result moves.
    pub(super) fn call(&mut self, function: FunctionId, arguments: &[ExpressionId], dependence: &LaneDependence, value_type: &ValueType, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let mut written = self.operands(arguments, true)?;
        if dependence.is_still() {
            return Ok(self.add(Expression::Call { function, arguments: written }, value_type.clone(), origin));
        }
        let dependences: Vec<LaneDependence> = arguments.iter().map(|argument| self.depends(*argument)).collect();
        let pattern = LanePattern::of(&dependences);
        let key = (function, pattern.arguments);
        let Some(returned) = self.analysis.functions.get(&key).map(|unit| unit.result.lanes()) else {
            return Err(NotDifferentiable { form: Differentiation::CALL_NOT_ANALYSED, origin: origin.clone(), pass: None });
        };
        let called = self.lane_function(&key)?;
        for (argument, depends) in written.clone().into_iter().zip(&key.1) {
            for lane in depends.lanes() {
                let Some(caller) = pattern.callers.get(lane as usize).copied() else { continue };
                let tangent = self.tangent(caller, argument, None)?;
                let read = self.differentiation.again(argument);
                written.push(self.tangent_value(tangent, read, origin));
            }
        }
        let lanes: Vec<u32> = returned.iter().filter_map(|lane| pattern.callers.get(lane as usize).copied()).collect();
        let pair = self.add(Expression::Call { function: called, arguments: written }, Self::pair_type(value_type, lanes.len()), origin);
        self.split_pair(pair, &lanes, value_type, origin)
    }

    /// The function of `key`, made once: its params, then a tangent param for each param and lane it depends on. It is
    /// reserved before its body is written, so that a call of itself has a function to call.
    fn lane_function(&mut self, key: &LaneKey) -> Result<FunctionId, NotDifferentiable> {
        if let Some(made) = self.differentiation.builder.lane_function(key) {
            return Ok(made);
        }
        let (function, arguments) = (key.0, &key.1);
        let (Some(original), Some(unit)) = (self.differentiation.builder.function_data(function).cloned(), self.analysis.functions.get(key).cloned()) else {
            return Err(NotDifferentiable { form: Differentiation::CALL_NOT_ANALYSED, origin: Differentiation::no_origin(), pass: None });
        };
        let count = original.params.len();
        let mut params = original.params.clone();
        let mut tangents = Vec::new();
        for (index, (param, depends)) in original.params.iter().zip(arguments).enumerate() {
            for lane in depends.lanes() {
                tangents.push((index as u32, lane, params.len() as u32));
                params.push(Local { name: format!("d{}_{lane}", param.name), value_type: param.value_type.clone(), mutable: false });
            }
        }
        let layout = TangentLayout { params: count as u32, tangent_params: tangents.len() as u32 };
        let mut locals = params.clone();
        locals.extend(original.locals.iter().skip(count).cloned());
        let returned: Vec<u32> = unit.result.lanes().into_iter().collect();
        let pair_type = Self::pair_type(&original.return_type, returned.len());
        let placeholder = self.add(Expression::Unit, ValueType::Unit, &original.origin);
        let name = self.differentiation.builder.lane_name(function, &original.name);
        let spec = BuildFunctionSpec { name, origin: original.origin.clone(), params, return_type: pair_type.clone(), locals: locals.clone(), body: placeholder };
        let made = self.differentiation.builder.begin_lane_function(key.clone(), spec);
        let lanes = LanePattern::of(arguments).callers.len();
        if lanes > self.analysis.widest_written_call {
            let tangents = tangents.iter().map(|(param, lane, _)| (*param, *lane)).collect();
            self.evaluate_by_dual_numbers(made, DualCall { function, lanes: lanes as u32, tangents, returned }, locals, &original.return_type, &pair_type, &original.origin);
            return Ok(made);
        }
        let analysis = std::mem::take(&mut self.analysis);
        let mut inner = PartialWriter::of_unit(&mut *self.differentiation.builder, analysis, unit, locals, layout);
        inner.returned = returned;
        for (param, lane, slot) in tangents {
            inner.slots.entry(lane).or_default().insert(param, slot);
        }
        let body = inner.function_body(original.body, &pair_type);
        let body = body.and_then(|body| inner.differentiation.written(Ok(body)));
        let locals = inner.differentiation.frame.take().map(|frame| frame.locals).unwrap_or_default();
        self.analysis = std::mem::take(&mut inner.analysis);
        self.tangent_statements += inner.tangent_statements;
        self.differentiation.builder.define_tangent(made, locals, body?);
        Ok(made)
    }

    /// Makes `made` a function evaluated by dual numbers. Its body, which is never printed, calls the function it is of
    /// with the values, so that what the function reads of the run is what `made` reads.
    fn evaluate_by_dual_numbers(&mut self, made: FunctionId, dual: DualCall, mut locals: Vec<Local>, value_type: &ValueType, pair_type: &ValueType, origin: &IrOrigin) {
        let count = self.differentiation.builder.function_data(dual.function).map_or(0, |data| data.params.len());
        let arguments = (0..count as u32).map(|local| {
            let value_type = locals[local as usize].value_type.clone();
            self.add(Expression::Local(local), value_type, origin)
        }).collect();
        let call = self.add(Expression::Call { function: dual.function, arguments }, value_type.clone(), origin);
        let held = locals.len() as u32;
        locals.push(Local { name: "value$".to_string(), value_type: value_type.clone(), mutable: false });
        let bind = self.differentiation.builder.statement(Statement::Let { local: held, initial_value: call });
        let parts = (0..=dual.returned.len()).map(|_| self.add(Expression::Local(held), value_type.clone(), origin)).collect();
        let tuple = self.add(Expression::Tuple(parts), pair_type.clone(), origin);
        let body = self.add(Expression::Block { statements: vec![bind], value: Some(tuple) }, pair_type.clone(), origin);
        self.differentiation.builder.define_tangent(made, locals, body);
        self.differentiation.builder.evaluate_by_dual_numbers(made, dual);
    }

    /// The body of a lane function: that of the function written, then the pair of its value and its tangents.
    fn function_body(&mut self, body: ExpressionId, pair_type: &ValueType) -> Result<ExpressionId, NotDifferentiable> {
        let origin = self.differentiation.origin_of(body);
        let leaves = self.differentiation.leaves(body);
        let value = if leaves {
            self.lower(body)?;
            None
        } else {
            let value = self.atom(body)?;
            let lanes = self.returned.clone();
            Some(self.tuple(value, &lanes)?)
        };
        let statements = self.written();
        Ok(self.enclosed(statements, value, pair_type, &origin))
    }
}
