//! Symbolic differentiation (§14.2.3): [`Differentiation::of_block`] puts the tangent `∂e/∂v`, ordinary IR expressions, in place of
//! each [`Expression::Ddx`] of a body, so the transpiler learns no new form. The tangent has the shape of the value
//! (`shape`): a float of the same width for a float, a value of the same type for a struct, a tuple, an array, an enum or an `Option` that
//! holds one, nothing for a type with no float part.
//!
//! The variable `v` is a potential probe or a branch flow. The rule
//! of each form is design.md "ddx is symbolic" mechanism 1:
//!
//! * a leaf the run supplies (a param, the environment, a session parameter, a carrier, a site's
//!   result, a hoisted result of another instance) is a constant, so its derivative is 0;
//! * `limit` is transparent (§18 rule 3): the derivative of its `x`;
//! * the sum, product and quotient rules, the chain rule through `exp`, `ln`, `sqrt` and the
//!   methods, and piecewise rules (`abs`, `min`, `max`, `clamp`, `if`);
//! * a call `f(a)` is the call `f'(a, da)` of the tangent function of `f` (`functions`), made once per function and
//!   kept by [`IrBuilder::tangent_function`], which returns the value with its tangent; a function whose result holds
//!   no `f64` is constant;
//! * the body of a function differentiates forward (`statements`): each statement gains a tangent statement beside
//!   it, under the same control flow, so a loop, a `break`, a `continue`, an early `return` and an assignment run as
//!   written, each carrying its tangent;
//! * the unit of differentiation is the `analog` block ([`Differentiation::of_block`]): one pass resolves every `ddx` of it.
//!   `need` finds the statements whose tangent a `ddx` reads, and `forward` writes each tangent statement beside its
//!   statement, in place, once per variable however many `ddx` name it; a `ddx` of what holds a `ddx` is resolved by another
//!   walk, which takes the tangent of the tangent statements. An expression evaluated on its own is
//!   [`Differentiation::of_value`];
//! * a composite written out is the same form over the tangents of its parts, and a part read from a composite is that
//!   part of the composite's tangent (`shape`);
//! * a function value has the tangent of its environment, a function of its own type (`shape`): a closure's is the closure
//!   of the tangent of its body, a named function's is 0; a call through a value whose leaves the frame can name runs the
//!   leaf where it stands (`dispatch`), and any other call through a value is its callee's tangent called with the same
//!   arguments, which may not move (the refusal of a call);
//! * a form with no rule (a statement outside a function) is [`NotDifferentiable`], naming the form.
//!
//! A zero is folded as it is built (`0 + x`, `0 · x`), so the derivative of an expression that
//! does not read the variable is the literal `0.0`.

use std::fmt;
use std::rc::Rc;

mod block;
mod dispatch;
mod float_literal;
mod forward;
mod functions;
mod given_functions;
mod held_functions;
mod orders;
mod need;
mod point;
mod remainder;
mod shape;
mod signals;
mod statements;
mod widening;
mod written_calls;

pub use block::TangentCode;
pub use signals::{DelayedValue, SignalValues};
pub(crate) use given_functions::GivenFunctions;
use shape::{Tangent, TangentShape};
use statements::TangentFrame;

use serde::{Deserialize, Serialize};

use float_literal::FloatLiteral;

use crate::build::IrBuilder;
use crate::ids::{ExpressionId, StatementId};
use crate::model::{BinaryOp, DispatchArm, Expression, IrOrigin, MathFn, Statement, Terminal, UnaryOp, ValueMethod, ValueType};
use crate::real::IrReal;

/// What an expression is differentiated against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Variable {
    /// The potential probe `v(plus, minus)`: the probe of the same ends is 1, the reversed
    /// probe is −1, any other probe 0 but that of an explicit signal, which moves as the value contributed to it ([`SignalValues`]).
    /// `plus` and `minus` are the positive and negative terminals, respectively.
    Potential {
        /// Positive terminal of the probe.
        plus: Terminal,
        /// Negative terminal of the probe.
        minus: Terminal,
    },
    /// The flow of branch `branch` of the body (`i(..)`); the flow of another branch is 0.
    /// `branch` is the branch's index in the body.
    Flow {
        /// Index of the branch in the body.
        branch: u32,
    },
}

/// A form of an expression that has no derivative rule: `P0001` names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotDifferentiable {
    /// The form, spelled as the source does (`a call through a `fn` pointer with a tangent`, `a `table``).
    pub form: &'static str,
    /// Where the form stands.
    pub origin: IrOrigin,
    /// The pass of the unrolled loop it is refused in, from 1, for a `ddx` that reads its own result ([`Differentiation::ORDER_ABOVE_HIGHEST`]).
    pub pass: Option<u32>,
}

impl fmt::Display for NotDifferentiable {
    /// Writes the unsupported form and its source location.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} cannot be differentiated", self.form)?;
        if let Some(pass) = self.pass {
            write!(f, " in pass {pass} of its loop")?;
        }
        write!(f, " (at {}:{}:{})", self.origin.file, self.origin.line, self.origin.column)
    }
}

impl std::error::Error for NotDifferentiable {}

/// One differentiation of the expressions of a body or of a function against a [`Variable`].
pub struct Differentiation<'b> {
    builder: &'b mut IrBuilder,
    variable: Variable,
    /// `Some` while a function body or the `analog` block is differentiated: its locals are readable then.
    frame: Option<TangentFrame>,
    /// Where a tangent had to be written that cannot be: that of a value that may hold a value of its own type.
    unwritable: Option<IrOrigin>,
    /// The explicit signals the code reads the unknown of, and the sites whose results it reads; none in a function, which reads neither.
    signals: Rc<SignalValues>,
    /// The float type of the value whose tangent is being written: a tangent is computed in the width of its value (§14.2.3).
    width: ValueType,
}

impl<'b> Differentiation<'b> {
    /// `result`, unless a tangent it needed could not be written: [`Differentiation::RECURSIVE_CAPTURE`].
    pub(crate) fn written<T>(&mut self, result: Result<T, NotDifferentiable>) -> Result<T, NotDifferentiable> {
        match self.unwritable.take() {
            Some(origin) => Err(NotDifferentiable { form: Self::RECURSIVE_CAPTURE, origin, pass: None }),
            None => result,
        }
    }

    /// The tangent of `expression` against the variable: `Zero` for a value that does not move with it or carries no
    /// float, else an expression of the value's tangent shape.
    pub(crate) fn tangent(&mut self, expression: ExpressionId) -> Result<Tangent, NotDifferentiable> {
        let (kind, value_type, origin) = match self.builder.expression_data(expression) {
            Some(data) => (data.kind.clone(), data.value_type.clone(), data.origin.clone()),
            None => return Err(NotDifferentiable { form: "an expression that is not in the IR", origin: IrOrigin { file: "".into(), line: 0, column: 0 }, pass: None }),
        };
        // an integer, a boolean, a unit or a text has no tangent against a real variable
        if !self.carries(&value_type) {
            return Ok(Tangent::Zero);
        }
        if let Some(tangent) = self.composite(expression, &kind, &origin) {
            return tangent;
        }
        let width = if value_type.is_float() { value_type.clone() } else { self.width.clone() };
        let outer = std::mem::replace(&mut self.width, width);
        let tangent = self.tangent_of_form(expression, kind, value_type, origin);
        self.width = outer;
        tangent
    }

    /// The tangent of `expression`, of the form `kind`, which is no composite form ([`Differentiation::tangent`]); the literals and the
    /// arithmetic of a float are written in its width.
    fn tangent_of_form(&mut self, expression: ExpressionId, kind: Expression, value_type: ValueType, origin: IrOrigin) -> Result<Tangent, NotDifferentiable> {
        match kind {
            Expression::Real(_) | Expression::FloatBits(_) | Expression::Param(_) | Expression::Environment(_) | Expression::Carrier(_) | Expression::Previous(_) | Expression::ParamPrevious(_) | Expression::Convolution(_) | Expression::LastAccepted(_) | Expression::Noise(_) | Expression::Stimulus { .. } | Expression::SessionParameter { .. } | Expression::CarrierElement { .. } | Expression::ElementPrevious { .. } | Expression::Others(_) | Expression::Resolve { .. } => Ok(Tangent::Zero),
            Expression::Derivative(site) => self.rate_tangent(site, &origin),
            Expression::Delay(site) => self.delay_tangent(site, &origin),
            Expression::Probe { plus, minus } => self.probe(plus, minus, &origin),
            Expression::Flow { branch } => Ok(match self.variable {
                Variable::Flow { branch: wanted } if wanted == branch => Tangent::Of(self.one(&origin)),
                _ => Tangent::Zero,
            }),
            Expression::Limit { unlimited: x, .. } => self.tangent(x),
            Expression::Local(local) => self.local(local, &origin),
            Expression::Ddx { value, variable } => self.derivative_tangent(expression, value, variable, &value_type, &origin),
            // inside a function, a `break`, a `continue` or a `return` is written as a statement before it is read:
            // control leaves first, so what it stands for has no tangent
            Expression::Break(_) | Expression::Continue | Expression::Return(_) if self.frame.is_some() => Ok(Tangent::Zero),
            // a panic gives no value: what stands for it has no tangent
            Expression::Panic { .. } => Ok(Tangent::Zero),
            Expression::If { condition, then, otherwise } => self.choice(condition, then, otherwise, &value_type, &origin),
            // a call that moves was bound with its tangent (`flat_call`): one that stands is constant
            Expression::Call { .. } => Ok(Tangent::Zero),
            Expression::Dispatch { value, arms } => self.dispatched(value, arms, &value_type, &origin),
            Expression::CallValue { callee, arguments } => self.value_call(callee, &arguments, &value_type, &origin),
            // a named function captures nothing: its tangent, a function of its own type, gives 0 (`shape`)
            Expression::FunctionRef(_) => Ok(Tangent::Zero),
            Expression::Closure { params, body } => self.closure_tangent(&params, body, &value_type, &origin),
            Expression::Block { statements, value } => self.block(&statements, value, &origin),
            // a cast to the type its operand already has is the operand (§1.4.5), whatever its shape: it passes its tangent
            Expression::Cast { expression: inner, .. } if self.type_of(inner) == value_type => self.tangent(inner),
            other => self.scalar_form(expression, other, &origin),
        }
    }

    /// The tangent of a call of an elaboration value chosen at run time: the same choice over the tangents of the arms,
    /// as for an `if` (§14.2.3). An arm binds, beside what its leaf captured, the tangent of each capture that moves, read
    /// from the tangent of the value chosen among.
    fn dispatched(&mut self, value: ExpressionId, arms: Vec<DispatchArm>, value_type: &ValueType, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        let held = self.tangent(value)?;
        let mut tangents = Vec::with_capacity(arms.len());
        let mut lets = Vec::with_capacity(arms.len());
        for (variant, arm) in arms.iter().enumerate() {
            lets.push(self.capture_tangents(held, variant as u32, &arm.environment, origin)?);
            tangents.push(self.tangent(arm.body)?);
        }
        if tangents.iter().all(|tangent| *tangent == Tangent::Zero) {
            return Ok(Tangent::Zero);
        }
        let mut moved = Vec::with_capacity(arms.len());
        for ((arm, tangent), statements) in arms.into_iter().zip(tangents).zip(lets) {
            let body = self.written_tangent(tangent, arm.body, origin);
            moved.push(DispatchArm { body: self.under(statements, body, origin), environment: arm.environment });
        }
        let value = self.again(value);
        Ok(Tangent::Of(self.add_expression(Expression::Dispatch { value, arms: moved }, value_type.clone(), origin)))
    }

    /// The `let`s of the tangents of the locals `environment` that the arm of variant `variant` binds, each the field of
    /// `held`, the tangent of the value chosen among; none for a value that does not move.
    pub(crate) fn capture_tangents(&mut self, held: Tangent, variant: u32, environment: &[u32], origin: &IrOrigin) -> Result<Vec<StatementId>, NotDifferentiable> {
        let Tangent::Of(held) = held else { return Ok(Vec::new()) };
        let mut lets = Vec::new();
        for (field, local) in environment.iter().enumerate() {
            let Some((name, value_type)) = self.frame.as_ref().and_then(|frame| frame.locals.get(*local as usize)).map(|local| (local.name.clone(), local.value_type.clone())) else {
                return Err(NotDifferentiable { form: "a local outside a function", origin: origin.clone(), pass: None });
            };
            if !self.carries(&value_type) {
                continue;
            }
            let slot = self.fresh_local(format!("d{name}"), value_type.clone(), false, origin)?;
            let held = self.again(held);
            let read = self.add_expression(Expression::VariantField { expression: held, variant, field: field as u32 }, value_type, origin);
            lets.push(self.builder.statement(Statement::Let { local: slot, initial_value: read }));
            if let Some(frame) = self.frame.as_mut() {
                frame.hold_tangent(*local, slot);
            }
        }
        Ok(lets)
    }

    /// `body` after `statements`: a block of them, or `body` alone when there are none.
    pub(crate) fn under(&mut self, statements: Vec<StatementId>, body: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if statements.is_empty() {
            return body;
        }
        let value_type = self.type_of(body);
        self.add_expression(Expression::Block { statements, value: Some(body) }, value_type, origin)
    }

    /// The form named when a closure chosen at run time captured a value of its own group that moves with the variable.
    pub const RECURSIVE_CAPTURE: &'static str = "a closure chosen at run time that captures a value of its own group with a tangent";

    /// The spelling of a call through a function value the frame does not know (a `fn` pointer), whose argument moves.
    pub const FN_POINTER_CALL: &'static str = "a call through a `fn` pointer with a tangent";

    /// The form named when a `return` inside a loop of a closure written where it is called would leave the closure: the loop
    /// the closure's body runs in is not the innermost one, so no `break` reaches it. Such a closure is called as one
    /// (`closure_exit`), so the form names a broken invariant of the pass, never a source the pass refuses.
    pub const RETURN_FROM_A_LOOP_OF_A_CLOSURE: &'static str = "a `return` inside a loop of a closure with a tangent";

    /// The tangent of a call through a function value whose leaves the frame cannot name (`dispatch`): a `fn` pointer has no
    /// tangent function to call, so an argument that moves with the leaf is [`Differentiation::FN_POINTER_CALL`] (§14.2.3,
    /// the refusal of a call); with the arguments held, the call's tangent is the tangent of the callee, a function of its own
    /// type, called with the same arguments: 0 for a named function, the tangent through what it captured for a closure.
    fn value_call(&mut self, callee: ExpressionId, arguments: &[ExpressionId], value_type: &ValueType, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        for argument in arguments {
            if self.tangent_at_point(*argument)? != Tangent::Zero {
                return Err(NotDifferentiable { form: Self::FN_POINTER_CALL, origin: origin.clone(), pass: None });
            }
        }
        Ok(match self.tangent(callee)? {
            Tangent::Zero => Tangent::Zero,
            Tangent::Of(tangent) => {
                let arguments = arguments.iter().map(|argument| self.again(*argument)).collect();
                Tangent::Of(self.add_expression(Expression::CallValue { callee: tangent, arguments }, value_type.clone(), origin))
            }
        })
    }

    /// The tangent of a form of the arithmetic of a float: an operator, a math function, a method, a cast.
    fn scalar_form(&mut self, expression: ExpressionId, kind: Expression, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        let derivative = match kind {
            Expression::Unary { operator: UnaryOp::Neg, expression } => {
                let inner = self.scalar(expression)?;
                self.negate(inner, origin)
            }
            Expression::Binary { operator: op, left: lhs, right: rhs } => self.binary(op, lhs, rhs, expression, origin)?,
            Expression::Math { function: f, arguments: args } => self.math(f, args[0], expression, origin)?,
            Expression::Method { method, receiver, arguments: args } => self.method(method, receiver, &args, expression, origin)?,
            // a cast of a float to another width carries its tangent, rounded to that width; one of an integer or a `bool`, a step
            // function of the variable, is constant (a cast to the type of the operand is the operand, `tangent`)
            Expression::Cast { expression: inner, to } if self.type_of(inner).is_float() => {
                let moved = self.scalar(inner)?;
                if self.is_zero(moved) { self.zero(origin) } else { self.add_expression(Expression::Cast { expression: moved, to: to.clone() }, to, origin) }
            }
            Expression::Cast { .. } => self.zero(origin),
            // a value decoded from levels is made of `bool`s and integers, which are constant
            Expression::LevelCast { expression: levels, .. } if self.width.is_other_float() && !self.carries(&self.type_of(levels)) => self.zero(origin),
            Expression::Table { abscissa, table, control } => self.table_tangent(abscissa, Expression::TableSlope { abscissa, table, control }, origin)?,
            Expression::TableSlope { abscissa, table, control } => self.table_tangent(abscissa, Expression::TableDerivative { abscissa, order: 2, table, control }, origin)?,
            Expression::TableDerivative { abscissa, order, table, control } => self.table_tangent(abscissa, Expression::TableDerivative { abscissa, order: order + 1, table, control }, origin)?,
            other => return Err(NotDifferentiable { form: Self::form_name(&other), origin: origin.clone(), pass: None }),
        };
        Ok(self.tangent_expression(derivative))
    }

    /// The tangent of a form of the interpolant of a `table_model` (§22.2.15 rule 5): the next derivative of the
    /// interpolant, `next`, at the abscissa times the tangent of the abscissa; 0 when the abscissa does not move.
    fn table_tangent(&mut self, abscissa: ExpressionId, next: Expression, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let moved = self.scalar(abscissa)?;
        if self.is_zero(moved) {
            return Ok(moved);
        }
        let read = self.again(abscissa);
        let next = next.with_operands(&[read]).unwrap_or(next);
        let slope = self.add_expression(next, ValueType::F64, origin);
        Ok(self.product(slope, moved, origin))
    }

    /// The tangent of the float `expression` as an expression of its type: the literal `0.0` for a zero tangent.
    fn scalar(&mut self, expression: ExpressionId) -> Result<ExpressionId, NotDifferentiable> {
        let tangent = self.tangent(expression)?;
        let origin = self.origin_of(expression);
        Ok(match tangent {
            Tangent::Of(derivative) => derivative,
            Tangent::Zero => {
                let width = self.type_of(expression);
                self.zero_of(&width, &origin)
            }
        })
    }

    /// The origin of expression `id`; an empty origin for an id the builder never handed out.
    fn origin_of(&self, id: ExpressionId) -> IrOrigin {
        self.builder.expression_origin(id).cloned().unwrap_or(IrOrigin { file: "".into(), line: 0, column: 0 })
    }

    /// `if c { a } else { b }`: the same choice over the tangents of the arms.
    fn choice(&mut self, condition: ExpressionId, then: ExpressionId, otherwise: ExpressionId, value_type: &ValueType, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        let (then_tangent, otherwise_tangent) = (self.tangent(then)?, self.tangent(otherwise)?);
        if then_tangent == Tangent::Zero && otherwise_tangent == Tangent::Zero {
            return Ok(Tangent::Zero);
        }
        let then = self.written_tangent(then_tangent, then, origin);
        let otherwise = self.written_tangent(otherwise_tangent, otherwise, origin);
        let condition = self.again(condition);
        Ok(Tangent::Of(self.add_expression(Expression::If { condition, then, otherwise }, value_type.clone(), origin)))
    }

    /// The probe rule: 1 for the variable's own probe, −1 for its reverse, and for any other what the value contributed to an explicit
    /// signal gives (`signals`), 0 where neither end is one.
    fn probe(&mut self, plus: Terminal, minus: Terminal, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        match self.signals.reverses(self.variable, plus, minus) {
            Some(false) => Ok(Tangent::Of(self.one(origin))),
            Some(true) => Ok(Tangent::Of(self.constant(-1.0, origin))),
            None => self.signal_tangent(plus, minus, origin),
        }
    }

    /// The tangent of a read of local `local`: that of its tangent local, else 0. A local outside a function produces
    /// an error.
    fn local(&mut self, local: u32, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        let Some(frame) = &self.frame else {
            return Err(NotDifferentiable { form: "a local outside a function", origin: origin.clone(), pass: None });
        };
        // the decision of a call of a function value reads a held local's tangent where it stands (`point.rs`)
        if frame.reading_point && frame.point.zero_tangent(local) {
            return Ok(Tangent::Zero);
        }
        if let Some(tangent) = frame.tangent_of.get(&local).copied() {
            let value_type = frame.locals.get(tangent as usize).map_or(ValueType::F64, |l| l.value_type.clone());
            return Ok(Tangent::Of(self.add_expression(Expression::Local(tangent), value_type, origin)));
        }
        self.tangent_not_held(local, origin)
    }

    /// The tangent of a `ddx` read as a value (§14.2.3, "The unit"). Partial derivatives commute, so that of a `ddx` against
    /// another variable is the `ddx`, against that variable, of the tangent of what it differentiates. One against the variable
    /// itself stands only where the tangent it reads is made by this walk: it is the `ddx` of the `ddx`, which the next resolves.
    fn derivative_tangent(&mut self, expression: ExpressionId, value: ExpressionId, variable: Variable, value_type: &ValueType, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        if variable == self.variable {
            let read = self.again(expression);
            return Ok(Tangent::Of(self.add_expression(Expression::Ddx { value: read, variable }, value_type.clone(), origin)));
        }
        Ok(match self.tangent(value)? {
            Tangent::Zero => Tangent::Zero,
            Tangent::Of(tangent) => Tangent::Of(self.add_expression(Expression::Ddx { value: tangent, variable }, value_type.clone(), origin)),
        })
    }

    /// Builds the derivative of a binary expression.
    fn binary(&mut self, op: BinaryOp, lhs: ExpressionId, rhs: ExpressionId, whole: ExpressionId, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        match op {
            BinaryOp::Add | BinaryOp::Sub => {
                let (a, b) = (self.scalar(lhs)?, self.scalar(rhs)?);
                Ok(if op == BinaryOp::Add { self.sum(a, b, origin) } else { self.difference(a, b, origin) })
            }
            BinaryOp::Mul => {
                // (a·b)' = a'·b + a·b'
                let (a, b) = (self.scalar(lhs)?, self.scalar(rhs)?);
                let left = self.product_with(a, rhs, origin);
                let right = self.product_of(lhs, b, origin);
                Ok(self.sum(left, right, origin))
            }
            BinaryOp::Div => {
                // (a/b)' = (a' - (a/b)·b') / b
                let (a, b) = (self.scalar(lhs)?, self.scalar(rhs)?);
                if self.is_zero(a) && self.is_zero(b) {
                    return Ok(a);
                }
                let divisor = self.again(rhs);
                if self.is_zero(b) {
                    return Ok(self.quotient(a, divisor, origin));
                }
                let scaled = self.product_of(whole, b, origin);
                let numerator = self.difference(a, scaled, origin);
                Ok(self.quotient(numerator, divisor, origin))
            }
            BinaryOp::Rem => {
                let (a, b) = (self.scalar(lhs)?, self.scalar(rhs)?);
                Ok(self.remainder_tangent(lhs, rhs, a, b, origin))
            }
            // a comparison, a logic or a bit operator has no float result
            _ => Ok(self.zero(origin)),
        }
    }

    /// Applies the chain rule to a math function, returning its derivative expression.
    fn math(&mut self, f: MathFn, x: ExpressionId, whole: ExpressionId, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let derivative = self.scalar(x)?;
        if self.is_zero(derivative) {
            return Ok(derivative);
        }
        Ok(match f {
            // exp(x)' = exp(x)·x'
            MathFn::Exp => self.product_of(whole, derivative, origin),
            // ln(x)' = x'/x
            MathFn::Ln => {
                let x = self.again(x);
                self.quotient(derivative, x, origin)
            }
            // sqrt(x)' = x' / (2·sqrt(x))
            MathFn::Sqrt => {
                let two = self.constant(2.0, origin);
                let twice = self.product_with(two, whole, origin);
                self.quotient(derivative, twice, origin)
            }
            // |x|' = signum(x)·x' (Appendix H.2): -x' at -0.0 and NaN at NaN, as `signum` is
            MathFn::Abs => {
                let x = self.again(x);
                let sign = self.method_of(ValueMethod::Signum, x, &[], origin);
                self.product(sign, derivative, origin)
            }
        })
    }

    /// Builds a value method's derivative from its receiver and arguments, or reports an unsupported form.
    fn method(&mut self, method: ValueMethod, receiver: ExpressionId, args: &[ExpressionId], whole: ExpressionId, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let derivatives: Vec<ExpressionId> = std::iter::once(receiver).chain(args.iter().copied()).map(|e| self.scalar(e)).collect::<Result<_, _>>()?;
        if derivatives.iter().all(|d| self.is_zero(*d)) && !matches!(method, ValueMethod::Powf | ValueMethod::Powi) {
            return Ok(self.zero(origin));
        }
        let derivative = derivatives[0];
        Ok(match method {
            // a step function of x
            ValueMethod::Floor | ValueMethod::Ceil | ValueMethod::Round | ValueMethod::Trunc | ValueMethod::Signum => self.zero(origin),
            ValueMethod::Fract => derivative,
            ValueMethod::Sin => {
                let cos = self.method_again(ValueMethod::Cos, receiver, &[], origin);
                self.product(cos, derivative, origin)
            }
            ValueMethod::Cos => {
                let sin = self.method_again(ValueMethod::Sin, receiver, &[], origin);
                let negative = self.negate(sin, origin);
                self.product(negative, derivative, origin)
            }
            ValueMethod::Tan => {
                // tan(x)' = (1 + tan(x)²)·x'
                let square = self.square(whole, origin);
                let one = self.one(origin);
                let slope = self.sum(one, square, origin);
                self.product(slope, derivative, origin)
            }
            ValueMethod::Asin | ValueMethod::Acos => {
                // asin(x)' = x'/sqrt(1 - x²), acos(x)' = -asin(x)'
                let square = self.square(receiver, origin);
                let one = self.one(origin);
                let gap = self.difference(one, square, origin);
                let root = self.math_of(MathFn::Sqrt, gap, origin);
                let slope = self.quotient(derivative, root, origin);
                if method == ValueMethod::Acos { self.negate(slope, origin) } else { slope }
            }
            ValueMethod::Atan => {
                let square = self.square(receiver, origin);
                let one = self.one(origin);
                let norm = self.sum(one, square, origin);
                self.quotient(derivative, norm, origin)
            }
            ValueMethod::Atan2 => {
                // atan2(y, x)' = (x·y' - y·x') / (x² + y²)
                let (dy, dxx) = (derivatives[0], derivatives[1]);
                let x = args[0];
                let left = self.product_of(x, dy, origin);
                let right = self.product_of(receiver, dxx, origin);
                let numerator = self.difference(left, right, origin);
                let x_square = self.square(x, origin);
                let y_square = self.square(receiver, origin);
                let norm = self.sum(x_square, y_square, origin);
                self.quotient(numerator, norm, origin)
            }
            ValueMethod::Sinh => {
                let cosh = self.method_again(ValueMethod::Cosh, receiver, &[], origin);
                self.product(cosh, derivative, origin)
            }
            ValueMethod::Cosh => {
                let sinh = self.method_again(ValueMethod::Sinh, receiver, &[], origin);
                self.product(sinh, derivative, origin)
            }
            ValueMethod::Tanh => {
                // tanh(x)' = (1 - tanh(x)²)·x'
                let square = self.square(whole, origin);
                let one = self.one(origin);
                let slope = self.difference(one, square, origin);
                self.product(slope, derivative, origin)
            }
            ValueMethod::Log10 | ValueMethod::Log2 => {
                let (base, logarithm) = if method == ValueMethod::Log10 { (10.0, std::f64::consts::LN_10) } else { (2.0, std::f64::consts::LN_2) };
                let scale = if self.width == ValueType::F64 {
                    self.constant(logarithm, origin)
                } else {
                    let base = self.constant(base, origin);
                    self.math_of(MathFn::Ln, base, origin)
                };
                let denominator = self.product_of(receiver, scale, origin);
                self.quotient(derivative, denominator, origin)
            }
            ValueMethod::Hypot => {
                // hypot(a, b)' = (a·a' + b·b') / hypot(a, b)
                let (da, db) = (derivatives[0], derivatives[1]);
                let left = self.product_of(receiver, da, origin);
                let right = self.product_of(args[0], db, origin);
                let numerator = self.sum(left, right, origin);
                let whole = self.again(whole);
                self.quotient(numerator, whole, origin)
            }
            ValueMethod::Powf => self.power(receiver, args[0], derivatives[0], derivatives[1], whole, origin),
            ValueMethod::Powi => self.integer_power(receiver, args[0], derivative, origin),
            ValueMethod::Min | ValueMethod::Max => {
                // the tangent of the operand the result is: the receiver on a tie, and when the other operand is NaN
                let op = if method == ValueMethod::Min { BinaryOp::LessEqual } else { BinaryOp::GreaterEqual };
                let ordered = self.compared(op, receiver, args[0], origin);
                let other = self.again(args[0]);
                let other_is_nan = self.add_expression(Expression::Method { method: ValueMethod::IsNan, receiver: other, arguments: vec![] }, ValueType::Bool, origin);
                let cond = self.add_expression(Expression::Binary { operator: BinaryOp::Or, left: ordered, right: other_is_nan }, ValueType::Bool, origin);
                self.add_expression(Expression::If { condition: cond, then: derivatives[0], otherwise: derivatives[1] }, self.width.clone(), origin)
            }
            ValueMethod::Clamp => {
                // clamp(x, lo, hi)': lo' below lo, hi' above hi, else x'
                let below = self.compared(BinaryOp::LessThan, receiver, args[0], origin);
                let above = self.compared(BinaryOp::GreaterThan, receiver, args[1], origin);
                let upper = self.add_expression(Expression::If { condition: above, then: derivatives[2], otherwise: derivatives[0] }, self.width.clone(), origin);
                self.add_expression(Expression::If { condition: below, then: derivatives[1], otherwise: upper }, self.width.clone(), origin)
            }
            ValueMethod::RemEuclid => self.rem_euclid_tangent(receiver, args[0], derivatives[0], derivatives[1], origin),
            // the quotient is piecewise constant, a step function of both operands
            ValueMethod::DivEuclid => self.zero(origin),
            ValueMethod::Copysign => {
                // copysign(x, s)' = copysign(1.0, x) · copysign(1.0, r) · x', r the result; `s` contributes 0
                let one = self.one(origin);
                let sign_of_receiver = self.method_again(ValueMethod::Copysign, one, &[receiver], origin);
                let sign_of_result = self.method_again(ValueMethod::Copysign, one, &[whole], origin);
                let signs = self.product(sign_of_receiver, sign_of_result, origin);
                self.product(signs, derivative, origin)
            }
            ValueMethod::MulAdd => {
                // mul_add(x, a, b)' = a · x' + x · a' + b'
                let from_receiver = self.product_of(args[0], derivatives[0], origin);
                let from_factor = self.product_of(receiver, derivatives[1], origin);
                let partial = self.sum(from_receiver, from_factor, origin);
                self.sum(partial, derivatives[2], origin)
            }
            ValueMethod::ToDegrees | ValueMethod::ToRadians => {
                // to_degrees(x)' = x' · (180.0 / PI), to_radians(x)' = x' · (PI / 180.0)
                let factor = if self.width == ValueType::F64 {
                    self.constant(if method == ValueMethod::ToDegrees { 180.0 / std::f64::consts::PI } else { std::f64::consts::PI / 180.0 }, origin)
                } else {
                    let one = self.one(origin);
                    self.method_of(method, one, &[], origin)
                };
                self.product(derivative, factor, origin)
            }
            ValueMethod::Cbrt => {
                // cbrt(x)' = x' / (3.0 · cbrt(x)²)
                let square = self.square(whole, origin);
                let three = self.constant(3.0, origin);
                let denominator = self.product(three, square, origin);
                self.quotient(derivative, denominator, origin)
            }
            ValueMethod::ExpM1 => {
                // exp_m1(x)' = exp(x) · x'
                let read = self.again(receiver);
                let exponential = self.math_of(MathFn::Exp, read, origin);
                self.product(exponential, derivative, origin)
            }
            ValueMethod::Ln1p => {
                // ln_1p(x)' = x' / (1.0 + x)
                let one = self.one(origin);
                let read = self.again(receiver);
                let denominator = self.sum(one, read, origin);
                self.quotient(derivative, denominator, origin)
            }
            // a value held to 0 where it is not finite has the tangent held the same way
            ValueMethod::FiniteOrZero => self.method_of(ValueMethod::FiniteOrZero, derivative, &[], origin),
            // an integer method or a predicate answers no float: an integer and a `bool` are constant under `ddx`
            ValueMethod::AbsDiff | ValueMethod::WrappingAdd | ValueMethod::WrappingSub | ValueMethod::WrappingMul | ValueMethod::LeadingZeros | ValueMethod::TrailingZeros | ValueMethod::CountOnes | ValueMethod::RotateLeft | ValueMethod::RotateRight | ValueMethod::IntegerAbs | ValueMethod::Pow | ValueMethod::SaturatingAdd | ValueMethod::SaturatingSub | ValueMethod::SaturatingMul | ValueMethod::AddOverflows | ValueMethod::SubOverflows | ValueMethod::MulOverflows | ValueMethod::IsNan | ValueMethod::IsFinite | ValueMethod::IsInfinite => self.zero(origin),
        })
    }

    /// `powf`: `e · x.powf(e - 1.0) · dx + ln(x) · x.powf(e) · de`, each term present only when its tangent is not
    /// identically 0.
    fn power(&mut self, base: ExpressionId, exponent: ExpressionId, d_base: ExpressionId, d_exponent: ExpressionId, whole: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        let from_base = if self.is_zero(d_base) || self.is_the_constant_zero(exponent) {
            self.zero(origin)
        } else {
            let one = self.one(origin);
            let read = self.again(exponent);
            let lowered = self.difference(read, one, origin);
            let read = self.again(base);
            let reduced = self.method_of(ValueMethod::Powf, read, &[lowered], origin);
            let reduced = self.unless_the_power_is_constant(reduced, base, exponent, origin);
            let scaled = self.product_of(exponent, reduced, origin);
            self.product(scaled, d_base, origin)
        };
        let from_exponent = if self.is_zero(d_exponent) {
            self.zero(origin)
        } else {
            let read = self.again(base);
            let log = self.math_of(MathFn::Ln, read, origin);
            let scaled = self.product_with(log, whole, origin);
            self.product(scaled, d_exponent, origin)
        };
        self.sum(from_base, from_exponent, origin)
    }

    /// Whether `exponent` is a constant 0: a power of it is 1 everywhere, where `0·powi(a, -1)` is NaN at `a = 0`. A derivative of a
    /// higher order meets it: the rule lowers the exponent `2` to `2 - 1`, then to `2 - 1 - 1`.
    fn is_the_constant_zero(&self, exponent: ExpressionId) -> bool {
        self.constant_exponent(exponent) == Some(0.0)
    }

    /// The value of an exponent written as a literal and lowered by the power rules any number of times.
    pub(crate) fn constant_exponent(&self, exponent: ExpressionId) -> Option<f64> {
        match self.builder.expression_kind(exponent)? {
            Expression::Real(value) => Some(value.get()),
            Expression::FloatBits(bits) => FloatLiteral::value(&self.type_of(exponent), *bits),
            Expression::Integer(value) => Some(*value as f64),
            Expression::Unary { operator: UnaryOp::Neg, expression } => Some(-self.constant_exponent(*expression)?),
            Expression::Cast { expression, to: ValueType::F64 | ValueType::F128 } => self.constant_exponent(*expression),
            // a whole number an `i32` holds is itself in every integer at least as wide
            Expression::Cast { expression, to: ValueType::Integer(32..) } => self.constant_exponent(*expression).filter(|value| f64::from(*value as i32) == *value),
            Expression::Binary { operator: BinaryOp::Sub, left, right } => Some(self.constant_exponent(*left)? - self.constant_exponent(*right)?),
            _ => None,
        }
    }

    /// `reduced`, which is `base` to `exponent - 1`, or 0 where the exponent is 0 in the run: the power is 1 everywhere, where
    /// `0·powf(0, -1)` is NaN. An exponent known here gets no choice. One that may itself move keeps `reduced` wherever it is
    /// finite: the derivative of `e·a^(e-1)` against `e` is `a^(e-1)` at `e = 0` too.
    fn unless_the_power_is_constant(&mut self, reduced: ExpressionId, base: ExpressionId, exponent: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if self.constant_exponent(exponent).is_some() {
            return reduced;
        }
        let exponent_type = self.type_of(exponent);
        let nothing = if exponent_type.is_float() { self.zero_of(&exponent_type, origin) } else { self.add_expression(Expression::Integer(0), exponent_type, origin) };
        let mut condition = self.compared(BinaryOp::Eq, exponent, nothing, origin);
        if !self.is_fixed(exponent) {
            let (one, read) = (self.one(origin), self.again(base));
            let inverse = self.add_expression(Expression::Binary { operator: BinaryOp::Div, left: one, right: read }, self.width.clone(), origin);
            let infinite = self.add_expression(Expression::Method { method: ValueMethod::IsInfinite, receiver: inverse, arguments: vec![] }, ValueType::Bool, origin);
            condition = self.add_expression(Expression::Binary { operator: BinaryOp::And, left: condition, right: infinite }, ValueType::Bool, origin);
        }
        let zero = self.zero(origin);
        self.add_expression(Expression::If { condition, then: zero, otherwise: reduced }, self.width.clone(), origin)
    }

    /// Whether `expression` has the derivative 0 against every variable, as far as the code says: it reads params, the
    /// environment and constants alone, through locals bound once. An integer never moves.
    fn is_fixed(&self, expression: ExpressionId) -> bool {
        let mut open = vec![expression];
        let mut met = std::collections::BTreeSet::new();
        while let Some(at) = open.pop() {
            if !met.insert(at) || !TangentShape::carries(self.builder, &self.type_of(at)) {
                continue;
            }
            match self.builder.expression_kind(at) {
                Some(Expression::Real(_) | Expression::FloatBits(_) | Expression::Param(_) | Expression::Environment(_) | Expression::SessionParameter { .. }) => {}
                Some(Expression::Local(local)) => match self.frame.as_ref().and_then(|frame| frame.bound_once(*local)) {
                    Some(value) => open.push(value),
                    None => return false,
                },
                Some(kind @ (Expression::Unary { .. } | Expression::Binary { .. } | Expression::Cast { .. } | Expression::Math { .. } | Expression::Method { .. } | Expression::If { .. })) => open.extend(kind.operands()),
                _ => return false,
            }
        }
        true
    }

    /// `powi(a, n)' = n·powi(a, n - 1)·a'`, `n` an integer expression.
    fn integer_power(&mut self, base: ExpressionId, exponent: ExpressionId, d_base: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if self.is_zero(d_base) || self.is_the_constant_zero(exponent) {
            return self.zero(origin);
        }
        let exponent_type = self.builder.expression_data(exponent).map_or(ValueType::Integer(32), |d| d.value_type.clone());
        let one = self.add_expression(Expression::Integer(1), exponent_type.clone(), origin);
        let read = self.again(exponent);
        let lowered = self.add_expression(Expression::Binary { operator: BinaryOp::Sub, left: read, right: one }, exponent_type, origin);
        let read = self.again(base);
        let reduced = self.method_of(ValueMethod::Powi, read, &[lowered], origin);
        let reduced = self.unless_the_power_is_constant(reduced, base, exponent, origin);
        let read = self.again(exponent);
        let factor = self.add_expression(Expression::Cast { expression: read, to: self.width.clone() }, self.width.clone(), origin);
        let scaled = self.product(factor, reduced, origin);
        self.product(scaled, d_base, origin)
    }

    /// The tangent of a block: that of its value. A function's statements are written out by its frame
    /// (`statements`), so a block that holds a statement here stands outside a function.
    fn block(&mut self, statements: &[crate::ids::StatementId], value: Option<ExpressionId>, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        if !statements.is_empty() {
            return Err(NotDifferentiable { form: "a block with `let` outside a function", origin: origin.clone(), pass: None });
        }
        match value {
            Some(value) => self.tangent(value),
            None => Ok(Tangent::Zero),
        }
    }

    /// The spelling of a form no rule covers.
    fn form_name(kind: &Expression) -> &'static str {
        match kind {
            Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } => "a loop",
            Expression::Break(_) | Expression::Continue | Expression::Return(_) => "a break, continue or return",
            Expression::Unwrap { .. } | Expression::Same { .. } | Expression::LevelCast { .. } => "an `unwrap`, `same` or `cast::<..>`",
            _ => "this form",
        }
    }

    // ---- building, with zero folded ----------------------------------------------------

    /// Adds an expression to the shared builder and returns its id.
    fn add_expression(&mut self, kind: Expression, value_type: ValueType, origin: &IrOrigin) -> ExpressionId {
        self.builder.expression(kind, value_type, origin.clone())
    }

    /// Adds the literal `value` in the width of the rule being applied and returns its id: one that is not 0 or 1 is rounded to it from an
    /// `f64` by a cast.
    fn constant(&mut self, value: f64, origin: &IrOrigin) -> ExpressionId {
        let width = self.width.clone();
        if width == ValueType::F64 {
            return self.add_expression(Expression::Real(IrReal::new(value)), width, origin);
        }
        if let Some(bits) = FloatLiteral::of_zero_or_one(&width, value) {
            return self.add_expression(Expression::FloatBits(bits), width, origin);
        }
        let real = self.add_expression(Expression::Real(IrReal::new(value)), ValueType::F64, origin);
        self.add_expression(Expression::Cast { expression: real, to: width.clone() }, width, origin)
    }

    /// Adds a zero derivative and returns its id.
    fn zero(&mut self, origin: &IrOrigin) -> ExpressionId {
        self.constant(0.0, origin)
    }

    /// Adds the zero of the float type `width` and returns its id.
    pub(crate) fn zero_of(&mut self, width: &ValueType, origin: &IrOrigin) -> ExpressionId {
        let zero = if *width == ValueType::F64 { Expression::Real(IrReal::new(0.0)) } else { Expression::FloatBits(0) };
        self.add_expression(zero, width.clone(), origin)
    }

    /// Adds a unit derivative and returns its id.
    fn one(&mut self, origin: &IrOrigin) -> ExpressionId {
        self.constant(1.0, origin)
    }

    /// The value of `id` when it is a literal of a float type.
    fn literal(&self, id: ExpressionId) -> Option<f64> {
        match self.builder.expression_kind(id)? {
            Expression::Real(value) => Some(value.get()),
            Expression::FloatBits(bits) => FloatLiteral::value(&self.type_of(id), *bits),
            _ => None,
        }
    }

    /// Whether `id` is the literal `0.0`.
    fn is_zero(&self, id: ExpressionId) -> bool {
        self.literal(id) == Some(0.0)
    }

    /// Whether `id` is the literal `1.0`.
    fn is_one(&self, id: ExpressionId) -> bool {
        self.literal(id) == Some(1.0)
    }

    /// Returns a sum expression, omitting literal zero operands.
    fn sum(&mut self, a: ExpressionId, b: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if self.is_zero(a) {
            return b;
        }
        if self.is_zero(b) {
            return a;
        }
        self.add_expression(Expression::Binary { operator: BinaryOp::Add, left: a, right: b }, self.width.clone(), origin)
    }

    /// Returns a difference expression, simplifying literal zero operands.
    fn difference(&mut self, a: ExpressionId, b: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if self.is_zero(b) {
            return a;
        }
        if self.is_zero(a) {
            return self.negate(b, origin);
        }
        self.add_expression(Expression::Binary { operator: BinaryOp::Sub, left: a, right: b }, self.width.clone(), origin)
    }

    /// Returns a product expression, folding literal zero and unit operands.
    fn product(&mut self, a: ExpressionId, b: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if self.is_zero(a) || self.is_zero(b) {
            return self.zero(origin);
        }
        if self.is_one(a) {
            return b;
        }
        if self.is_one(b) {
            return a;
        }
        self.add_expression(Expression::Binary { operator: BinaryOp::Mul, left: a, right: b }, self.width.clone(), origin)
    }

    /// The product of `a`, a tangent, and another read of `operand`, a value the residual reads too: no read is made of
    /// a value a zero folds away.
    fn product_with(&mut self, a: ExpressionId, operand: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if self.is_zero(a) {
            return a;
        }
        let operand = self.again(operand);
        self.product(a, operand, origin)
    }

    /// The product of another read of `operand`, a value the residual reads too, and `b`, a tangent.
    fn product_of(&mut self, operand: ExpressionId, b: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if self.is_zero(b) {
            return b;
        }
        let operand = self.again(operand);
        self.product(operand, b, origin)
    }

    /// The square of `operand`, a value the residual reads too.
    fn square(&mut self, operand: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        let (left, right) = (self.again(operand), self.again(operand));
        self.product(left, right, origin)
    }

    /// `left op right`, a comparison of two values the residual reads too.
    fn compared(&mut self, operator: BinaryOp, left: ExpressionId, right: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        let (left, right) = (self.again(left), self.again(right));
        self.add_expression(Expression::Binary { operator, left, right }, ValueType::Bool, origin)
    }

    /// `receiver.method(args)` over other reads of `receiver` and `args`, values the residual reads too.
    fn method_again(&mut self, method: ValueMethod, receiver: ExpressionId, args: &[ExpressionId], origin: &IrOrigin) -> ExpressionId {
        let receiver = self.again(receiver);
        let args: Vec<ExpressionId> = args.iter().map(|argument| self.again(*argument)).collect();
        self.method_of(method, receiver, &args, origin)
    }

    /// Returns a quotient expression, folding a literal zero numerator.
    fn quotient(&mut self, numerator: ExpressionId, denominator: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if self.is_zero(numerator) {
            return numerator;
        }
        self.add_expression(Expression::Binary { operator: BinaryOp::Div, left: numerator, right: denominator }, self.width.clone(), origin)
    }

    /// Returns a negated expression, folding real literals.
    fn negate(&mut self, a: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if self.is_zero(a) {
            return a;
        }
        if let Some(Expression::Real(r)) = self.builder.expression_kind(a) {
            let negated = -r.get();
            return self.constant(negated, origin);
        }
        self.add_expression(Expression::Unary { operator: UnaryOp::Neg, expression: a }, self.width.clone(), origin)
    }

    /// Adds a one-argument math expression for a derivative and returns its id.
    fn math_of(&mut self, f: MathFn, x: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        self.add_expression(Expression::Math { function: f, arguments: vec![x] }, self.width.clone(), origin)
    }

    /// Adds a value method expression for a derivative and returns its id.
    fn method_of(&mut self, method: ValueMethod, receiver: ExpressionId, args: &[ExpressionId], origin: &IrOrigin) -> ExpressionId {
        self.add_expression(Expression::Method { method, receiver, arguments: args.to_vec() }, self.width.clone(), origin)
    }
}
