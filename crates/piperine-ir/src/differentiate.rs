//! Symbolic differentiation of an `f64` expression (§14.2.3): [`Differentiation::of`] builds
//! `∂e/∂v` as ordinary IR expressions next to `e`, so the transpiler learns no new form.
//!
//! The variable `v` is a potential probe, a branch flow, or an argument of a function. The rule
//! of each form is design.md "ddx is symbolic" mechanism 1:
//!
//! * a leaf the run supplies (a param, the environment, a session parameter, a carrier, a site's
//!   result, a hoisted result of another instance) is a constant, so its derivative is 0;
//! * `limit` is transparent (§18 rule 3): the derivative of its `x`;
//! * the sum, product and quotient rules, the chain rule through `exp`, `ln`, `sqrt` and the
//!   methods, and piecewise rules (`abs`, `min`, `max`, `clamp`, `if`);
//! * a call is `Σ ∂f/∂argᵢ · ∂argᵢ`, where `∂f/∂argᵢ` is a derived function built once per
//!   `(function, i)` and memoized by [`IrBuilder::derived_function`];
//! * a block differentiates forward: each `let x = e` gains a `let ∂x = ∂e`;
//! * a field of a struct or a tuple written out (`Gain { k: 7.0 }.k`) is the derivative of the part it names;
//! * a form with no rule (a loop, an assignment, a closure, a call through a value) is
//!   [`NotDifferentiable`], naming the form.
//!
//! A zero is folded as it is built (`0 + x`, `0 · x`), so the derivative of an expression that
//! does not read the variable is the literal `0.0`.

use std::collections::BTreeMap;
use std::fmt;

use crate::build::{BuildFunctionSpec, IrBuilder};
use crate::ids::{BodyId, ExpressionId, FunctionId};
use crate::model::{BinaryOp, Expression, Local, MathFn, ValueMethod, IrOrigin, Statement, Terminal, UnaryOp, ValueType};
use crate::real::IrReal;

/// What an expression is differentiated against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variable {
    /// The potential probe `v(plus, minus)`: the probe of the same ends is 1, the reversed
    /// probe is −1, any other probe 0.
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
    /// The function argument held in local `argument` (the first locals of a function are its
    /// arguments); the value is the argument's local index.
    Argument(u32),
}

/// A form of an expression that has no derivative rule: `P0001` names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotDifferentiable {
    /// The form, spelled as the source does (`a loop`, `an assignment`, `a recursive function`).
    pub form: &'static str,
    /// Where the form stands.
    pub origin: IrOrigin,
}

impl fmt::Display for NotDifferentiable {
    /// Writes the unsupported form and its source location.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} cannot be differentiated (at {}:{}:{})", self.form, self.origin.file, self.origin.line, self.origin.column)
    }
}

impl std::error::Error for NotDifferentiable {}

/// The locals of the function being differentiated: where each differentiated local's
/// derivative lives, and the locals the derived function gains.
struct DifferentiateFrame {
    /// The derivative local of each local that holds an `f64` the walk differentiated.
    derivative_of: BTreeMap<u32, u32>,
    /// The locals of the derived function: those of the original, then one per derivative.
    locals: Vec<Local>,
}

/// One differentiation of the expressions of a body or of a function against a [`Variable`].
pub struct Differentiation<'b> {
    builder: &'b mut IrBuilder,
    variable: Variable,
    /// `Some` while a function body is differentiated: its locals are readable then.
    frame: Option<DifferentiateFrame>,
    /// The expression whose derivative stands for the derivative of a `limit` node: the argument of the `limit` written
    /// where no local is readable (a `limit` is transparent to the derivative). A node not listed uses its own argument.
    limit_arguments: BTreeMap<ExpressionId, ExpressionId>,
}

impl<'b> Differentiation<'b> {
    /// A differentiation against `variable` using the supplied builder. The body id is currently
    /// unused; body locals are not readable in a standalone derivative (§14 rule 9).
    pub fn new(builder: &'b mut IrBuilder, _body: BodyId, variable: Variable) -> Self {
        Differentiation { builder, variable, frame: None, limit_arguments: BTreeMap::new() }
    }

    /// This differentiation, differentiating `arguments[node]` where it meets the `limit` node `node`: the argument of a
    /// `limit` that reads a local is written again where no local is readable.
    pub fn with_limit_arguments(mut self, arguments: BTreeMap<ExpressionId, ExpressionId>) -> Self {
        self.limit_arguments = arguments;
        self
    }

    /// `∂expression/∂variable`, an `f64` expression of the same builder.
    pub fn of(&mut self, expression: ExpressionId) -> Result<ExpressionId, NotDifferentiable> {
        let (kind, value_type, origin) = match self.builder.expression_data(expression) {
            Some(data) => (data.kind.clone(), data.value_type.clone(), data.origin.clone()),
            None => return Err(NotDifferentiable { form: "an expression that is not in the IR", origin: IrOrigin { file: String::new(), line: 0, column: 0 } }),
        };
        // an integer, a boolean or a unit has no derivative against a real variable
        if value_type != ValueType::F64 {
            return Ok(self.zero(&origin));
        }
        match kind {
            Expression::Real(_) | Expression::Integer(_) | Expression::Bool(_) | Expression::Unit | Expression::Param(_) | Expression::Environment(_) | Expression::Carrier(_) | Expression::Previous(_) | Expression::ParamPrevious(_) | Expression::Derivative(_) | Expression::Delay(_) | Expression::Convolution(_) | Expression::LastAccepted(_) | Expression::Noise(_) | Expression::Stimulus { .. } | Expression::SessionParameter { .. } => Ok(self.zero(&origin)),
            Expression::Probe { plus, minus } => Ok(self.probe(plus, minus, &origin)),
            Expression::Flow { branch } => Ok(match self.variable {
                Variable::Flow { branch: wanted } if wanted == branch => self.one(&origin),
                _ => self.zero(&origin),
            }),
            Expression::Limit { unlimited: x, .. } => self.of(self.limit_arguments.get(&expression).copied().unwrap_or(x)),
            Expression::Local(local) => self.local(local, &origin),
            // an element of an array written out, at a constant index, is the part it names: the derivative of that part
            Expression::Index { expression: base, index } => match (self.builder.expression_data(base).map(|d| d.kind.clone()), self.builder.expression_data(index).map(|d| d.kind.clone())) {
                (Some(Expression::Array(parts)), Some(Expression::Integer(position))) if (0..parts.len() as i128).contains(&position) => self.of(parts[position as usize]),
                _ => Err(NotDifferentiable { form: "an element of an array that is not written out", origin }),
            },
            Expression::Unary { operator: UnaryOp::Neg, expression } => {
                let inner = self.of(expression)?;
                Ok(self.negate(inner, &origin))
            }
            Expression::Unary { operator: UnaryOp::Not, .. } => Ok(self.zero(&origin)),
            Expression::Binary { operator: op, left: lhs, right: rhs } => self.binary(op, lhs, rhs, expression, &origin),
            Expression::If { condition: cond, then, otherwise } => {
                let (then, otherwise) = (self.of(then)?, self.of(otherwise)?);
                if self.is_zero(then) && self.is_zero(otherwise) {
                    return Ok(self.zero(&origin));
                }
                Ok(self.add_expression(Expression::If { condition: cond, then, otherwise }, ValueType::F64, &origin))
            }
            Expression::Math { function: f, arguments: args } => self.math(f, args[0], expression, &origin),
            Expression::Method { method, receiver, arguments: args } => self.method(method, receiver, &args, expression, &origin),
            Expression::Cast { expression: inner, .. } => {
                // only a cast of an `f64` reaches here (the result is `f64`): an integer or a
                // boolean source is a step function of the variable
                let source = self.builder.expression_data(inner).map(|d| d.value_type.clone());
                if source == Some(ValueType::F64) { self.of(inner) } else { Ok(self.zero(&origin)) }
            }
            Expression::Call { function, arguments: args } => self.call(function, &args, &origin),
            Expression::Block { statements, value } => self.block(&statements, value, &origin),
            // a field of a struct or a tuple written out is the part it names: the derivative of that part
            Expression::Field { expression: base, index } => match self.builder.expression_data(base).map(|d| d.kind.clone()) {
                Some(Expression::StructOf { fields, .. } | Expression::Tuple(fields)) if (index as usize) < fields.len() => self.of(fields[index as usize]),
                _ => Err(NotDifferentiable { form: "a field of a composite value that is not written out", origin }),
            },
            other => Err(NotDifferentiable { form: Self::form_name(&other), origin }),
        }
    }

    /// The probe rule: 1 for the variable's own probe, −1 for its reverse, 0 otherwise.
    fn probe(&mut self, plus: Terminal, minus: Terminal, origin: &IrOrigin) -> ExpressionId {
        match self.variable {
            Variable::Potential { plus: p, minus: m } if (plus, minus) == (p, m) => self.one(origin),
            Variable::Potential { plus: p, minus: m } if (plus, minus) == (m, p) => self.constant(-1.0, origin),
            _ => self.zero(origin),
        }
    }

    /// The derivative of a read of local `local`: 1 for the argument, the derivative local of a
    /// `let`, else 0 inside a function. A local outside a function produces an error.
    fn local(&mut self, local: u32, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let Some(frame) = &self.frame else {
            return Err(NotDifferentiable { form: "a local outside a function", origin: origin.clone() });
        };
        if self.variable == Variable::Argument(local) {
            return Ok(self.one(origin));
        }
        match frame.derivative_of.get(&local).copied() {
            Some(derivative) => Ok(self.add_expression(Expression::Local(derivative), ValueType::F64, origin)),
            None => Ok(self.zero(origin)),
        }
    }

    /// Builds the derivative of a binary expression, or reports an unsupported remainder.
    fn binary(&mut self, op: BinaryOp, lhs: ExpressionId, rhs: ExpressionId, whole: ExpressionId, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        match op {
            BinaryOp::Add | BinaryOp::Sub => {
                let (a, b) = (self.of(lhs)?, self.of(rhs)?);
                Ok(if op == BinaryOp::Add { self.sum(a, b, origin) } else { self.difference(a, b, origin) })
            }
            BinaryOp::Mul => {
                // (a·b)' = a'·b + a·b'
                let (a, b) = (self.of(lhs)?, self.of(rhs)?);
                let left = self.product(a, rhs, origin);
                let right = self.product(lhs, b, origin);
                Ok(self.sum(left, right, origin))
            }
            BinaryOp::Div => {
                // (a/b)' = (a' - (a/b)·b') / b
                let (a, b) = (self.of(lhs)?, self.of(rhs)?);
                if self.is_zero(b) {
                    return Ok(self.quotient(a, rhs, origin));
                }
                let scaled = self.product(whole, b, origin);
                let numerator = self.difference(a, scaled, origin);
                Ok(self.quotient(numerator, rhs, origin))
            }
            BinaryOp::Rem => Err(NotDifferentiable { form: "a remainder", origin: origin.clone() }),
            // a comparison, a logic or a bit operator has no `f64` result
            _ => Ok(self.zero(origin)),
        }
    }

    /// Applies the chain rule to a math function, returning its derivative expression.
    fn math(&mut self, f: MathFn, x: ExpressionId, whole: ExpressionId, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let digital_expression_builder = self.of(x)?;
        if self.is_zero(digital_expression_builder) {
            return Ok(digital_expression_builder);
        }
        Ok(match f {
            // exp(x)' = exp(x)·x'
            MathFn::Exp => self.product(whole, digital_expression_builder, origin),
            // ln(x)' = x'/x
            MathFn::Ln => self.quotient(digital_expression_builder, x, origin),
            // sqrt(x)' = x' / (2·sqrt(x))
            MathFn::Sqrt => {
                let two = self.constant(2.0, origin);
                let twice = self.product(two, whole, origin);
                self.quotient(digital_expression_builder, twice, origin)
            }
            // |x|' = x' for x >= 0, -x' below
            MathFn::Abs => {
                let zero = self.zero(origin);
                let cond = self.add_expression(Expression::Binary { operator: BinaryOp::GreaterEqual, left: x, right: zero }, ValueType::Bool, origin);
                let negative = self.negate(digital_expression_builder, origin);
                self.add_expression(Expression::If { condition: cond, then: digital_expression_builder, otherwise: negative }, ValueType::F64, origin)
            }
        })
    }

    /// Builds a value method's derivative from its receiver and arguments, or reports an unsupported form.
    fn method(&mut self, method: ValueMethod, receiver: ExpressionId, args: &[ExpressionId], whole: ExpressionId, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let derivatives: Vec<ExpressionId> = std::iter::once(receiver).chain(args.iter().copied()).map(|e| self.of(e)).collect::<Result<_, _>>()?;
        if derivatives.iter().all(|d| self.is_zero(*d)) && !matches!(method, ValueMethod::Powf | ValueMethod::Powi) {
            return Ok(self.zero(origin));
        }
        let digital_expression_builder = derivatives[0];
        Ok(match method {
            // a step function of x
            ValueMethod::Floor | ValueMethod::Ceil | ValueMethod::Round | ValueMethod::Trunc | ValueMethod::Signum => self.zero(origin),
            ValueMethod::Fract => digital_expression_builder,
            ValueMethod::Sin => {
                let cos = self.method_of(ValueMethod::Cos, receiver, &[], origin);
                self.product(cos, digital_expression_builder, origin)
            }
            ValueMethod::Cos => {
                let sin = self.method_of(ValueMethod::Sin, receiver, &[], origin);
                let negative = self.negate(sin, origin);
                self.product(negative, digital_expression_builder, origin)
            }
            ValueMethod::Tan => {
                // tan(x)' = (1 + tan(x)²)·x'
                let square = self.product(whole, whole, origin);
                let one = self.one(origin);
                let slope = self.sum(one, square, origin);
                self.product(slope, digital_expression_builder, origin)
            }
            ValueMethod::Asin | ValueMethod::Acos => {
                // asin(x)' = x'/sqrt(1 - x²), acos(x)' = -asin(x)'
                let square = self.product(receiver, receiver, origin);
                let one = self.one(origin);
                let gap = self.difference(one, square, origin);
                let root = self.math_of(MathFn::Sqrt, gap, origin);
                let slope = self.quotient(digital_expression_builder, root, origin);
                if method == ValueMethod::Acos { self.negate(slope, origin) } else { slope }
            }
            ValueMethod::Atan => {
                let square = self.product(receiver, receiver, origin);
                let one = self.one(origin);
                let norm = self.sum(one, square, origin);
                self.quotient(digital_expression_builder, norm, origin)
            }
            ValueMethod::Atan2 => {
                // atan2(y, x)' = (x·y' - y·x') / (x² + y²)
                let (dy, dxx) = (derivatives[0], derivatives[1]);
                let x = args[0];
                let left = self.product(x, dy, origin);
                let right = self.product(receiver, dxx, origin);
                let numerator = self.difference(left, right, origin);
                let x_square = self.product(x, x, origin);
                let y_square = self.product(receiver, receiver, origin);
                let norm = self.sum(x_square, y_square, origin);
                self.quotient(numerator, norm, origin)
            }
            ValueMethod::Sinh => {
                let cosh = self.method_of(ValueMethod::Cosh, receiver, &[], origin);
                self.product(cosh, digital_expression_builder, origin)
            }
            ValueMethod::Cosh => {
                let sinh = self.method_of(ValueMethod::Sinh, receiver, &[], origin);
                self.product(sinh, digital_expression_builder, origin)
            }
            ValueMethod::Tanh => {
                // tanh(x)' = (1 - tanh(x)²)·x'
                let square = self.product(whole, whole, origin);
                let one = self.one(origin);
                let slope = self.difference(one, square, origin);
                self.product(slope, digital_expression_builder, origin)
            }
            ValueMethod::Log10 | ValueMethod::Log2 => {
                let base = if method == ValueMethod::Log10 { std::f64::consts::LN_10 } else { std::f64::consts::LN_2 };
                let scale = self.constant(base, origin);
                let denominator = self.product(receiver, scale, origin);
                self.quotient(digital_expression_builder, denominator, origin)
            }
            ValueMethod::Hypot => {
                // hypot(a, b)' = (a·a' + b·b') / hypot(a, b)
                let (da, db) = (derivatives[0], derivatives[1]);
                let left = self.product(receiver, da, origin);
                let right = self.product(args[0], db, origin);
                let numerator = self.sum(left, right, origin);
                self.quotient(numerator, whole, origin)
            }
            ValueMethod::Powf => self.power(receiver, args[0], derivatives[0], derivatives[1], whole, origin),
            ValueMethod::Powi => self.integer_power(receiver, args[0], digital_expression_builder, origin),
            ValueMethod::Min | ValueMethod::Max => {
                let op = if method == ValueMethod::Min { BinaryOp::LessEqual } else { BinaryOp::GreaterEqual };
                let cond = self.add_expression(Expression::Binary { operator: op, left: receiver, right: args[0] }, ValueType::Bool, origin);
                self.add_expression(Expression::If { condition: cond, then: derivatives[0], otherwise: derivatives[1] }, ValueType::F64, origin)
            }
            ValueMethod::Clamp => {
                // clamp(x, lo, hi)': lo' below lo, hi' above hi, else x'
                let below = self.add_expression(Expression::Binary { operator: BinaryOp::LessThan, left: receiver, right: args[0] }, ValueType::Bool, origin);
                let above = self.add_expression(Expression::Binary { operator: BinaryOp::GreaterThan, left: receiver, right: args[1] }, ValueType::Bool, origin);
                let upper = self.add_expression(Expression::If { condition: above, then: derivatives[2], otherwise: derivatives[0] }, ValueType::F64, origin);
                self.add_expression(Expression::If { condition: below, then: derivatives[1], otherwise: upper }, ValueType::F64, origin)
            }
            ValueMethod::RemEuclid => return Err(NotDifferentiable { form: "a euclidean remainder", origin: origin.clone() }),
            // the remaining methods hold integers or answer a `bool`: no `f64` result
            _ => self.zero(origin),
        })
    }

    /// `powf`: `a^b·(b'·ln a + b·a'/a)`, with the two simple cases kept short.
    fn power(&mut self, base: ExpressionId, exponent: ExpressionId, d_base: ExpressionId, d_exponent: ExpressionId, whole: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if self.is_zero(d_exponent) {
            if self.is_zero(d_base) {
                return self.zero(origin);
            }
            // (a^n)' = n·a^(n-1)·a'
            let one = self.one(origin);
            let lowered = self.difference(exponent, one, origin);
            let reduced = self.method_of(ValueMethod::Powf, base, &[lowered], origin);
            let scaled = self.product(exponent, reduced, origin);
            return self.product(scaled, d_base, origin);
        }
        let log = self.math_of(MathFn::Ln, base, origin);
        let from_exponent = self.product(d_exponent, log, origin);
        let from_base = {
            let ratio = self.quotient(d_base, base, origin);
            self.product(exponent, ratio, origin)
        };
        let total = self.sum(from_exponent, from_base, origin);
        self.product(whole, total, origin)
    }

    /// `powi(a, n)' = n·powi(a, n - 1)·a'`, `n` an integer expression.
    fn integer_power(&mut self, base: ExpressionId, exponent: ExpressionId, d_base: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if self.is_zero(d_base) {
            return d_base;
        }
        let exponent_type = self.builder.expression_data(exponent).map_or(ValueType::Integer(32), |d| d.value_type.clone());
        let one = self.add_expression(Expression::Integer(1), exponent_type.clone(), origin);
        let lowered = self.add_expression(Expression::Binary { operator: BinaryOp::Sub, left: exponent, right: one }, exponent_type, origin);
        let reduced = self.method_of(ValueMethod::Powi, base, &[lowered], origin);
        let factor = self.add_expression(Expression::Cast { expression: exponent, to: ValueType::F64 }, ValueType::F64, origin);
        let scaled = self.product(factor, reduced, origin);
        self.product(scaled, d_base, origin)
    }

    /// `Σ ∂f/∂argᵢ(args)·∂argᵢ`, one derived function per `(function, i)`.
    fn call(&mut self, function: FunctionId, args: &[ExpressionId], origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        let mut total = self.zero(origin);
        for (index, arg) in args.iter().enumerate() {
            let inner = self.of(*arg)?;
            if self.is_zero(inner) {
                continue;
            }
            let derived = self.derived_function(function, index as u32, origin)?;
            let partial = self.add_expression(Expression::Call { function: derived, arguments: args.to_vec() }, ValueType::F64, origin);
            let term = self.product(partial, inner, origin);
            total = self.sum(total, term, origin);
        }
        Ok(total)
    }

    /// The function `∂function/∂argument`, built once: the body of `function` differentiated
    /// against its local `argument`, with the same arguments.
    fn derived_function(&mut self, function: FunctionId, argument: u32, origin: &IrOrigin) -> Result<FunctionId, NotDifferentiable> {
        if let Some(built) = self.builder.derived_function(function, argument) {
            return Ok(built);
        }
        if !self.builder.begin_derived(function, argument) {
            return Err(NotDifferentiable { form: "a recursive function", origin: origin.clone() });
        }
        let Some(original) = self.builder.function_data(function).cloned() else {
            self.builder.abandon_derived(function, argument);
            return Err(NotDifferentiable { form: "a function that is not in the IR", origin: origin.clone() });
        };
        if original.return_type != ValueType::F64 {
            self.builder.abandon_derived(function, argument);
            return Err(NotDifferentiable { form: "a function that returns no `f64`", origin: original.origin });
        }
        let frame = DifferentiateFrame { derivative_of: BTreeMap::new(), locals: original.locals.clone() };
        let mut inner = Differentiation { builder: &mut *self.builder, variable: Variable::Argument(argument), frame: Some(frame), limit_arguments: BTreeMap::new() };
        let result = inner.of(original.body);
        let locals = inner.frame.take().map(|f| f.locals).unwrap_or_default();
        let body = match result {
            Ok(body) => body,
            Err(error) => {
                self.builder.abandon_derived(function, argument);
                return Err(error);
            }
        };
        let derived = self.builder.function(BuildFunctionSpec { name: format!("{}$d{argument}", original.name), origin: original.origin, params: original.params, return_type: ValueType::F64, locals, body });
        self.builder.end_derived(function, argument, derived);
        Ok(derived)
    }

    /// A block differentiates forward: each `let x = e` of an `f64` is followed by
    /// `let ∂x = ∂e`; the derivative of the block is that of its value.
    fn block(&mut self, statements: &[crate::ids::StatementId], value: Option<ExpressionId>, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        if statements.is_empty() {
            return match value {
                Some(value) => self.of(value),
                None => Ok(self.zero(origin)),
            };
        }
        if self.frame.is_none() {
            return Err(NotDifferentiable { form: "a block with `let` outside a function", origin: origin.clone() });
        }
        let mut lowered = Vec::with_capacity(statements.len() * 2);
        for statement in statements {
            let Some(data) = self.builder.statement_data(*statement).cloned() else { continue };
            match data {
                Statement::Let { local, initial_value } => {
                    lowered.push(*statement);
                    let typed_real = self.frame.as_ref().and_then(|f| f.locals.get(local as usize)).is_some_and(|l| l.value_type == ValueType::F64);
                    if typed_real {
                        let derivative = self.of(initial_value)?;
                        let slot = self.fresh_local(local);
                        lowered.push(self.builder.statement(Statement::Let { local: slot, initial_value: derivative }));
                    }
                }
                // a statement that only reads (a call of a pure function) changes no derivative
                Statement::Expression(_) => lowered.push(*statement),
                Statement::Assign { .. } => return Err(NotDifferentiable { form: "an assignment", origin: origin.clone() }),
                _ => return Err(NotDifferentiable { form: "a statement that is no `let`", origin: origin.clone() }),
            }
        }
        let derivative_value = match value {
            Some(value) => self.of(value)?,
            None => self.zero(origin),
        };
        Ok(self.add_expression(Expression::Block { statements: lowered, value: Some(derivative_value) }, ValueType::F64, origin))
    }

    /// A new local of the derived function holding the derivative of `local`.
    fn fresh_local(&mut self, local: u32) -> u32 {
        let Some(frame) = self.frame.as_mut() else { return local };
        let name = frame.locals.get(local as usize).map_or("d".to_string(), |l| format!("d{}", l.name));
        frame.locals.push(Local { name, value_type: ValueType::F64, mutable: false });
        let slot = frame.locals.len() as u32 - 1;
        frame.derivative_of.insert(local, slot);
        slot
    }

    /// The spelling of a form no rule covers.
    fn form_name(kind: &Expression) -> &'static str {
        match kind {
            Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } => "a loop",
            Expression::Break(_) | Expression::Continue | Expression::Return(_) => "a break, continue or return",
            Expression::Closure { .. } | Expression::FunctionRef(_) | Expression::CallValue { .. } => "a closure or a call through a function value",
            Expression::Table { .. } | Expression::TableSlope { .. } => "a `table`",
            Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Field { .. } | Expression::Index { .. } | Expression::Length(_) | Expression::IsVariant { .. } | Expression::VariantField { .. } | Expression::OptionPack { .. } | Expression::OptionPart { .. } | Expression::Default(_) => "a composite value",
            Expression::Unwrap { .. } | Expression::Same { .. } | Expression::LevelCast { .. } => "an `unwrap`, `same` or `cast::<..>`",
            _ => "this form",
        }
    }

    // ---- building, with zero folded ----------------------------------------------------

    /// Adds an expression to the shared builder and returns its id.
    fn add_expression(&mut self, kind: Expression, value_type: ValueType, origin: &IrOrigin) -> ExpressionId {
        self.builder.expression(kind, value_type, origin.clone())
    }

    /// Adds a real literal for a derivative and returns its id.
    fn constant(&mut self, value: f64, origin: &IrOrigin) -> ExpressionId {
        self.add_expression(Expression::Real(IrReal::new(value)), ValueType::F64, origin)
    }

    /// Adds a real zero derivative and returns its id.
    fn zero(&mut self, origin: &IrOrigin) -> ExpressionId {
        self.constant(0.0, origin)
    }

    /// Adds a real unit derivative and returns its id.
    fn one(&mut self, origin: &IrOrigin) -> ExpressionId {
        self.constant(1.0, origin)
    }

    /// Whether `id` is the literal `0.0`.
    fn is_zero(&self, id: ExpressionId) -> bool {
        matches!(self.builder.expression_kind(id), Some(Expression::Real(r)) if r.get() == 0.0)
    }

    /// Whether `id` is the literal `1.0`.
    fn is_one(&self, id: ExpressionId) -> bool {
        matches!(self.builder.expression_kind(id), Some(Expression::Real(r)) if r.get() == 1.0)
    }

    /// Returns a sum expression, omitting literal zero operands.
    fn sum(&mut self, a: ExpressionId, b: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if self.is_zero(a) {
            return b;
        }
        if self.is_zero(b) {
            return a;
        }
        self.add_expression(Expression::Binary { operator: BinaryOp::Add, left: a, right: b }, ValueType::F64, origin)
    }

    /// Returns a difference expression, simplifying literal zero operands.
    fn difference(&mut self, a: ExpressionId, b: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if self.is_zero(b) {
            return a;
        }
        if self.is_zero(a) {
            return self.negate(b, origin);
        }
        self.add_expression(Expression::Binary { operator: BinaryOp::Sub, left: a, right: b }, ValueType::F64, origin)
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
        self.add_expression(Expression::Binary { operator: BinaryOp::Mul, left: a, right: b }, ValueType::F64, origin)
    }

    /// Returns a quotient expression, folding a literal zero numerator.
    fn quotient(&mut self, numerator: ExpressionId, denominator: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        if self.is_zero(numerator) {
            return numerator;
        }
        self.add_expression(Expression::Binary { operator: BinaryOp::Div, left: numerator, right: denominator }, ValueType::F64, origin)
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
        self.add_expression(Expression::Unary { operator: UnaryOp::Neg, expression: a }, ValueType::F64, origin)
    }

    /// Adds a one-argument math expression for a derivative and returns its id.
    fn math_of(&mut self, f: MathFn, x: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        self.add_expression(Expression::Math { function: f, arguments: vec![x] }, ValueType::F64, origin)
    }

    /// Adds a value method expression for a derivative and returns its id.
    fn method_of(&mut self, method: ValueMethod, receiver: ExpressionId, args: &[ExpressionId], origin: &IrOrigin) -> ExpressionId {
        self.add_expression(Expression::Method { method, receiver, arguments: args.to_vec() }, ValueType::F64, origin)
    }
}
