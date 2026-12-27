//! The tangent function of a function called under `ddx` (§14.2.3).
//!
//! The tangent function `f'` of a function `f` takes `f`'s arguments, then the tangent of each argument whose type
//! carries one, and returns the pair of `f`'s value and its tangent. Its body is `f`'s body with its tangent statements
//! (`statements`), so one run gives both: a call `f(a)` under a `ddx` becomes the call `f'(a, da)`, whose first half is
//! the value and whose second half the tangent. It is made once per function of the IR, which is one instantiation of
//! its source item (its type and const arguments are fixed), and per set of functions its calls are known to give it
//! (`given_functions`), and kept by the builder (`IrBuilder::tangent_function`).
//! A function whose result holds no `f64`, or whose arguments all have the tangent 0, is constant and is not called for
//! a tangent. A function's body reads no probe and no flow, so its tangent function is the same whatever `ddx` is
//! taken against.
//!
//! The params of a function are its first locals, so the tangent params sit right after them and the function's other
//! locals move past them ([`TangentLayout`]): the body of `f'` is `f`'s body copied with its locals moved, then given its
//! tangent statements.

use crate::build::BuildFunctionSpec;
use crate::ids::{ExpressionId, FunctionId, StatementId};
use crate::model::{DispatchArm, EmitField, Expression, IrOrigin, Local, Place, Projection, Statement, ValueType};

use super::shape::Tangent;
use super::statements::TangentFrame;
use super::{Differentiation, GivenFunctions, NotDifferentiable};

/// Where the locals of a function sit in its tangent function: the params first, then a tangent param for each param
/// whose type carries a tangent, then the function's other locals, moved past the tangent params.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TangentLayout {
    /// The number of params of the function.
    pub(super) params: u32,
    /// The number of tangent params the tangent function adds.
    pub(super) tangent_params: u32,
}

impl TangentLayout {
    /// The layout of a copy of code that stays where it is: every local keeps its place.
    pub(super) const IN_PLACE: TangentLayout = TangentLayout { params: 0, tangent_params: 0 };

    /// The local of the tangent function that holds the function's local `local`.
    pub(super) fn slot(&self, local: u32) -> u32 {
        if local < self.params { local } else { local + self.tangent_params }
    }
}

/// The parts of one tangent function before its body is written: its params, its locals and the tangent param of each
/// param that has one.
struct TangentFunction {
    /// The params of the function, then its tangent params.
    params: Vec<Local>,
    /// The locals of the tangent function: its params, then the function's other locals.
    locals: Vec<Local>,
    /// Each param that has a tangent param, with its tangent param.
    tangent_params: Vec<(u32, u32)>,
    /// Where the function's locals sit.
    layout: TangentLayout,
}

impl TangentFunction {
    /// The parts of the tangent function of a function with the params `params` and the locals `locals`, of which the
    /// params whose type carries a tangent are marked in `carrying`.
    fn of(params: &[Local], locals: &[Local], carrying: &[bool]) -> Self {
        let mut all = params.to_vec();
        let mut tangent_params = Vec::new();
        for (index, param) in params.iter().enumerate() {
            if carrying.get(index).copied().unwrap_or(false) {
                tangent_params.push((index as u32, all.len() as u32));
                all.push(Local { name: format!("d{}", param.name), value_type: param.value_type.clone(), mutable: param.mutable });
            }
        }
        let params_with_tangents = all.clone();
        all.extend(locals.iter().skip(params.len()).cloned());
        let layout = TangentLayout { params: params.len() as u32, tangent_params: tangent_params.len() as u32 };
        TangentFunction { params: params_with_tangents, locals: all, tangent_params, layout }
    }
}

impl Differentiation<'_> {
    /// Whether a call of `function` under a `ddx` may call its tangent function: its result and one of its params
    /// carry a tangent, and it does not give the zero tangent of an enum, which is constant.
    pub(crate) fn calls_a_tangent_function(&self, function: FunctionId) -> bool {
        !self.builder.gives_a_zero_tangent(function)
            && self.builder.function_data(function).is_some_and(|data| self.carries(&data.return_type) && data.params.iter().any(|param| self.carries(&param.value_type)))
    }

    /// The call `function'(args, dargs)` of the tangent function of `function`, the pair of the value and its tangent;
    /// `None` when the call has the tangent 0.
    pub(crate) fn tangent_call(&mut self, function: FunctionId, args: &[ExpressionId], origin: &IrOrigin) -> Result<Option<ExpressionId>, NotDifferentiable> {
        let Some(data) = self.builder.function_data(function).cloned() else {
            return Err(NotDifferentiable { form: "a function that is not in the IR", origin: origin.clone(), pass: None });
        };
        if !self.carries(&data.return_type) || self.builder.gives_a_zero_tangent(function) {
            return Ok(None);
        }
        let mut tangents = Vec::with_capacity(args.len());
        for arg in args {
            tangents.push(self.tangent(*arg)?);
        }
        if tangents.iter().all(|tangent| *tangent == Tangent::Zero) {
            return Ok(None);
        }
        let tangent_function = self.tangent_function((function, self.given_functions(args)), origin)?;
        let mut arguments = args.to_vec();
        for (index, param) in data.params.iter().enumerate() {
            if self.carries(&param.value_type) {
                arguments.push(self.written_tangent(tangents[index], args[index], origin));
            }
        }
        let pair_type = ValueType::Tuple(vec![data.return_type.clone(), data.return_type]);
        Ok(Some(self.add_expression(Expression::Call { function: tangent_function, arguments }, pair_type, origin)))
    }

    /// The tangent function of the function of `call` for the functions beside it, which its calls give it, made once.
    /// It is reserved before its body is written, so a call of the function in its own body, or in the body of a function
    /// it calls, calls the tangent function being made.
    fn tangent_function(&mut self, call: (FunctionId, GivenFunctions), origin: &IrOrigin) -> Result<FunctionId, NotDifferentiable> {
        if let Some(made) = self.builder.tangent_function_given(&call) {
            return Ok(made);
        }
        let function = call.0;
        let Some(original) = self.builder.function_data(function).cloned() else {
            return Err(NotDifferentiable { form: "a function that is not in the IR", origin: origin.clone(), pass: None });
        };
        let carrying: Vec<bool> = original.params.iter().map(|param| self.carries(&param.value_type)).collect();
        let parts = TangentFunction::of(&original.params, &original.locals, &carrying);
        let pair_type = ValueType::Tuple(vec![original.return_type.clone(), original.return_type.clone()]);
        let placeholder = self.add_expression(Expression::Unit, ValueType::Unit, &original.origin);
        let spec = BuildFunctionSpec { name: self.builder.tangent_name(function, &original.name), origin: original.origin.clone(), params: parts.params.clone(), return_type: pair_type.clone(), locals: parts.locals.clone(), body: placeholder };
        let tangent = self.builder.begin_tangent(call.clone(), spec);
        match self.write_tangent_function(original.body, parts, &call.1, &pair_type) {
            Ok((locals, body)) => {
                self.builder.define_tangent(tangent, locals, body);
                Ok(tangent)
            }
            Err(error) => {
                self.builder.abandon_tangent(&call);
                Err(error)
            }
        }
    }

    /// The locals and the body of a tangent function: the function's body copied with its locals moved, with its tangent
    /// statements, in a frame of its own whose params hold the functions `given`.
    fn write_tangent_function(&mut self, original_body: ExpressionId, parts: TangentFunction, given: &GivenFunctions, pair_type: &ValueType) -> Result<(Vec<Local>, ExpressionId), NotDifferentiable> {
        let body = self.moved(original_body, parts.layout)?;
        let mut frame = TangentFrame::of_function(self.builder, parts.locals, body);
        frame.tangent_of.extend(parts.tangent_params.iter().copied());
        let mut inner = Differentiation { builder: &mut *self.builder, variable: self.variable, frame: Some(frame), unwritable: None, signals: Default::default(), width: ValueType::F64, shared_below: 0 };
        let origin = inner.origin_of(body);
        for param in 0..parts.params.len() as u32 {
            inner.note_carried(param, given.get(&param).cloned(), &origin)?;
        }
        let body = inner.function_body(body, Vec::new(), pair_type);
        let body = inner.written(body)?;
        let locals = inner.frame.take().map(|frame| frame.locals).unwrap_or_default();
        Ok((locals, body))
    }

    /// A copy of `expression` over the same locals.
    pub(crate) fn copied(&mut self, expression: ExpressionId) -> Result<ExpressionId, NotDifferentiable> {
        self.moved(expression, TangentLayout::IN_PLACE)
    }

    /// A copy of `expression` whose locals sit `first` places further on.
    pub(crate) fn copied_past(&mut self, expression: ExpressionId, first: u32) -> Result<ExpressionId, NotDifferentiable> {
        self.moved(expression, TangentLayout { params: 0, tangent_params: first })
    }

    /// A copy of `statement` over the same locals.
    pub(crate) fn copied_statement(&mut self, statement: StatementId, origin: &IrOrigin) -> Result<StatementId, NotDifferentiable> {
        self.moved_statement(statement, TangentLayout::IN_PLACE, origin)
    }

    /// A copy of `expression` whose locals sit where `layout` puts them.
    pub(super) fn moved(&mut self, expression: ExpressionId, layout: TangentLayout) -> Result<ExpressionId, NotDifferentiable> {
        let kind = self.builder.expression_kind(expression).cloned().unwrap_or(Expression::Unit);
        let (value_type, origin) = (self.type_of(expression), self.origin_of(expression));
        let mut operands = Vec::new();
        for operand in kind.operands() {
            operands.push(self.moved(operand, layout)?);
        }
        let mut statements = Vec::with_capacity(kind.statements().len());
        for statement in kind.statements() {
            statements.push(self.moved_statement(*statement, layout, &origin)?);
        }
        let moved = kind.with_operands(&operands).ok_or_else(|| NotDifferentiable { form: "a form whose operands cannot be replaced", origin: origin.clone(), pass: None })?;
        let moved = Self::moved_locals(moved, statements, layout);
        Ok(self.add_expression(moved, value_type, &origin))
    }

    /// `kind` with its locals moved by `layout` and its statement list, if it has one, replaced by `statements`.
    fn moved_locals(kind: Expression, statements: Vec<StatementId>, layout: TangentLayout) -> Expression {
        match kind {
            Expression::Local(local) => Expression::Local(layout.slot(local)),
            Expression::Closure { params, body } => Expression::Closure { params: params.into_iter().map(|param| layout.slot(param)).collect(), body },
            // an arm binds what its leaf captured to locals of the function
            Expression::Dispatch { value, arms } => Expression::Dispatch {
                value,
                arms: arms.into_iter().map(|arm| DispatchArm { environment: arm.environment.into_iter().map(|local| layout.slot(local)).collect(), body: arm.body }).collect(),
            },
            Expression::ForRange { local, low, high, inclusive, reverse, .. } => Expression::ForRange { local: layout.slot(local), low, high, inclusive, reverse, body: statements },
            Expression::Block { value, .. } => Expression::Block { statements, value },
            Expression::Loop { .. } => Expression::Loop { body: statements },
            Expression::While { condition, .. } => Expression::While { condition, body: statements },
            other => other,
        }
    }

    /// A copy of the statement `statement` of a function's body whose locals sit where `layout` puts them.
    pub(super) fn moved_statement(&mut self, statement: StatementId, layout: TangentLayout, origin: &IrOrigin) -> Result<StatementId, NotDifferentiable> {
        let kind = self.builder.statement_kind(statement).cloned();
        let moved = match kind {
            Some(Statement::Let { local, initial_value }) => Statement::Let { local: layout.slot(local), initial_value: self.moved(initial_value, layout)? },
            Some(Statement::Expression(expression)) => Statement::Expression(self.moved(expression, layout)?),
            Some(Statement::Assign { place, operator, value }) => {
                let value = self.moved(value, layout)?;
                let mut path = Vec::with_capacity(place.path.len());
                for step in place.path {
                    path.push(match step {
                        Projection::Index(index) => Projection::Index(self.moved(index, layout)?),
                        field => field,
                    });
                }
                Statement::Assign { place: Place { local: layout.slot(place.local), path }, operator, value }
            }
            Some(Statement::Trace { site, fields }) => Statement::Trace { site, fields: self.moved_fields(fields, layout)? },
            Some(Statement::Emit { stream, fields }) => Statement::Emit { stream, fields: self.moved_fields(fields, layout)? },
            None => return Err(NotDifferentiable { form: "a statement the builder never handed out", origin: origin.clone(), pass: None }),
            // a contribution, a commit and a `bound_step` are no statement of a function: `Ir::check` reports each as outside
            // the analog block or the body, so a copy of one stays a finding of the check, never a refusal here
            Some(other) => other,
        };
        Ok(self.builder.statement(moved))
    }

    /// The fields of a record, each value copied with its locals moved by `layout`.
    fn moved_fields(&mut self, fields: Vec<EmitField>, layout: TangentLayout) -> Result<Vec<EmitField>, NotDifferentiable> {
        fields
            .into_iter()
            .map(|field| match field {
                EmitField::Value { field, value } => self.moved(value, layout).map(|value| EmitField::Value { field, value }),
                text => Ok(text),
            })
            .collect()
    }
}
