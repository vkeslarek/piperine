//! A reference evaluator of the forms a tangent is built from: the value forms of a function body (locals, blocks, loops,
//! assignments, returns, calls, composites) over a fixed point of the leaves, counting the calls of each function.

use std::cell::RefCell;
use std::collections::BTreeMap;

use piperine_ir::{BinaryOp, EmitField, Expression, ExpressionId, FunctionId, Ir, Place, Projection, Statement, StatementId, Terminal, UnaryOp, ValueMethod, ValueType};

/// A value the evaluator computes.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// An `f64`.
    Real(f64),
    /// An integer of any width.
    Integer(i128),
    /// A `bool`.
    Bool(bool),
    /// `()`.
    Unit,
    /// A tuple, a struct or an array: its parts in order.
    Parts(Vec<Value>),
    /// A variant of an enum and its fields.
    Variant(u32, Vec<Value>),
    /// A function used as a value.
    Function(FunctionId),
    /// A closure used as a value: the local slots that receive its arguments, and its body, which runs over the locals
    /// of the code that calls it, so it reads what it captured as it stands then.
    Closure(Vec<u32>, ExpressionId),
}

impl Value {
    /// Holds this value to `other` within a relative `bound` at each `f64` part, and exactly at every other.
    pub fn assert_close(&self, other: &Value, bound: f64, row: &str) {
        assert!(self.is_close(other, bound), "{row}: {self:?} and {other:?}");
    }

    /// Whether this value is `other` within a relative `bound` at each `f64` part, a NaN being a NaN.
    pub fn is_close(&self, other: &Value, bound: f64) -> bool {
        let all = |left: &[Value], right: &[Value]| left.len() == right.len() && left.iter().zip(right).all(|(a, b)| a.is_close(b, bound));
        match (self, other) {
            (Value::Real(a), Value::Real(b)) => a == b || (a.is_nan() && b.is_nan()) || (a - b).abs() <= bound * a.abs().max(b.abs()).max(1.0),
            (Value::Parts(a), Value::Parts(b)) => all(a, b),
            (Value::Variant(at, a), Value::Variant(of, b)) => at == of && all(a, b),
            _ => self == other,
        }
    }

    /// The `f64` this value is.
    pub fn real(&self) -> f64 {
        match self {
            Value::Real(r) => *r,
            Value::Integer(i) => *i as f64,
            Value::Bool(b) => f64::from(*b),
            other => panic!("not a real: {other:?}"),
        }
    }

    /// The integer this value is.
    fn integer(&self) -> i128 {
        match self {
            Value::Integer(i) => *i,
            Value::Real(r) => *r as i128,
            Value::Bool(b) => i128::from(*b),
            other => panic!("not an integer: {other:?}"),
        }
    }

    /// The `bool` this value is.
    fn truth(&self) -> bool {
        match self {
            Value::Bool(b) => *b,
            Value::Real(r) => *r != 0.0,
            Value::Integer(i) => *i != 0,
            other => panic!("not a bool: {other:?}"),
        }
    }

    /// The part `index` of a tuple, a struct or an array.
    fn part(&self, index: usize) -> Value {
        match self {
            Value::Parts(parts) => parts[index].clone(),
            other => panic!("no part {index} in {other:?}"),
        }
    }

    /// The place `path` of this value, to be written.
    fn place(&mut self, path: &[usize]) -> &mut Value {
        match path.split_first() {
            None => self,
            Some((first, rest)) => match self {
                Value::Parts(parts) => parts[*first].place(rest),
                other => panic!("no part {first} in {other:?}"),
            },
        }
    }
}

/// How evaluation leaves an expression early.
#[derive(Debug)]
enum Leave {
    /// A `break`, with its value.
    Break(Value),
    /// A `continue`.
    Continue,
    /// A `return`, with its value.
    Return(Value),
}

/// The point the leaves are read at: the potential of node `a` and of node `b`, the param `k` and the flow of branch 0.
#[derive(Debug, Clone, Copy)]
pub struct EvaluationPoint {
    /// The potential of node `a`, the variable of every `ddx` here.
    pub abscissa: f64,
    /// The potential of node `b`.
    pub other: f64,
    /// The value of the param `k`.
    pub factor: f64,
    /// The flow of branch 0.
    pub flow: f64,
}

/// The evaluator over one design.
pub struct Machine<'a> {
    ir: &'a Ir,
    point: EvaluationPoint,
    /// The number of calls of each function, by name.
    calls: RefCell<BTreeMap<String, usize>>,
    /// The records written, each the values of its fields in order.
    records: RefCell<Vec<Vec<Value>>>,
}

impl<'a> Machine<'a> {
    /// An evaluator of `ir` at `point`.
    pub fn new(ir: &'a Ir, point: EvaluationPoint) -> Self {
        Machine { ir, point, calls: RefCell::new(BTreeMap::new()), records: RefCell::new(Vec::new()) }
    }

    /// The value of the standalone expression `id`.
    pub fn value(&self, id: ExpressionId) -> Value {
        match self.eval(id, &mut Vec::new()) {
            Ok(value) => value,
            Err(leave) => panic!("left a standalone expression by {leave:?}"),
        }
    }

    /// The value of the expression `id` read in the `analog` block, whose `count` locals start unbound.
    pub fn value_in_block(&self, id: ExpressionId, count: usize) -> Value {
        match self.eval(id, &mut vec![Value::Unit; count]) {
            Ok(value) => value,
            Err(leave) => panic!("left an expression of the analog block by {leave:?}"),
        }
    }

    /// The value of the expression `id` read in the `analog` block with the locals `locals`, as the block left them.
    pub fn value_with(&self, id: ExpressionId, locals: &[Value]) -> Value {
        match self.eval(id, &mut locals.to_vec()) {
            Ok(value) => value,
            Err(leave) => panic!("left an expression of the analog block by {leave:?}"),
        }
    }

    /// The locals after the statements `statements` of the `analog` block, whose `count` locals start unbound; a contribution
    /// and a bound step are evaluated and dropped.
    pub fn locals_after(&self, statements: &[StatementId], count: usize) -> Vec<Value> {
        let mut locals = vec![Value::Unit; count];
        if let Err(leave) = self.run(statements, &mut locals) {
            panic!("left the analog block by {leave:?}");
        }
        locals
    }

    /// The number of times the function named `name` ran.
    pub fn calls_of(&self, name: &str) -> usize {
        self.calls.borrow().get(name).copied().unwrap_or(0)
    }

    /// The records written so far, each the values of its fields in order.
    pub fn records(&self) -> Vec<Vec<Value>> {
        self.records.borrow().clone()
    }

    /// The potential of `terminal`.
    fn potential(&self, terminal: Terminal) -> f64 {
        match terminal {
            Terminal::Node(0) => self.point.abscissa,
            Terminal::Node(_) => self.point.other,
            Terminal::Ground | Terminal::Own(_) => 0.0,
        }
    }

    /// The value of `id` with the locals `locals`.
    fn eval(&self, id: ExpressionId, locals: &mut Vec<Value>) -> Result<Value, Leave> {
        Ok(match self.ir.expression(id) {
            Expression::Real(r) => Value::Real(r.get()),
            Expression::Integer(v) => Value::Integer(*v),
            Expression::Bool(b) => Value::Bool(*b),
            Expression::Unit => Value::Unit,
            Expression::Param(_) => Value::Real(self.point.factor),
            Expression::Flow { .. } => Value::Real(self.point.flow),
            Expression::Probe { plus, minus } => Value::Real(self.potential(*plus) - self.potential(*minus)),
            Expression::Local(i) => locals[*i as usize].clone(),
            Expression::Limit { unlimited, .. } => self.eval(*unlimited, locals)?,
            Expression::Unary { operator, expression } => {
                let value = self.eval(*expression, locals)?;
                match operator {
                    UnaryOp::Neg => match value {
                        Value::Integer(i) => Value::Integer(-i),
                        other => Value::Real(-other.real()),
                    },
                    UnaryOp::Not => Value::Bool(!value.truth()),
                }
            }
            Expression::Binary { operator, left, right } => self.binary(*operator, *left, *right, locals)?,
            Expression::If { condition, then, otherwise } => {
                if self.eval(*condition, locals)?.truth() { self.eval(*then, locals)? } else { self.eval(*otherwise, locals)? }
            }
            Expression::Method { method, receiver, arguments } => self.method(*method, *receiver, arguments, locals)?,
            Expression::Cast { expression, to } => {
                let value = self.eval(*expression, locals)?;
                match to {
                    ValueType::F64 => Value::Real(value.real()),
                    _ => Value::Integer(value.integer()),
                }
            }
            Expression::Block { statements, value } => {
                self.run(statements, locals)?;
                match value {
                    Some(value) => self.eval(*value, locals)?,
                    None => Value::Unit,
                }
            }
            Expression::Call { function, arguments } => self.call(*function, arguments, locals)?,
            Expression::FunctionRef(function) => Value::Function(*function),
            _ => self.composite_or_control(id, locals)?,
        })
    }

    /// The value of a composite form or of a control form.
    fn composite_or_control(&self, id: ExpressionId, locals: &mut Vec<Value>) -> Result<Value, Leave> {
        Ok(match self.ir.expression(id) {
            Expression::Tuple(parts) | Expression::Array(parts) | Expression::StructOf { fields: parts, .. } => Value::Parts(self.all(parts, locals)?),
            Expression::VariantOf { variant, fields, .. } => Value::Variant(*variant, self.all(fields, locals)?),
            Expression::ArrayRepeat { element, count } => Value::Parts(vec![self.eval(*element, locals)?; *count as usize]),
            Expression::Field { expression, index } => self.eval(*expression, locals)?.part(*index as usize),
            Expression::Index { expression, index } => {
                let base = self.eval(*expression, locals)?;
                base.part(self.eval(*index, locals)?.integer() as usize)
            }
            Expression::Length(expression) => match self.eval(*expression, locals)? {
                Value::Parts(parts) => Value::Integer(parts.len() as i128),
                other => panic!("no length of {other:?}"),
            },
            Expression::IsVariant { expression, variant } => match self.eval(*expression, locals)? {
                Value::Variant(at, _) => Value::Bool(at == *variant),
                other => panic!("not an enum: {other:?}"),
            },
            Expression::VariantField { expression, variant, field } => match self.eval(*expression, locals)? {
                Value::Variant(at, fields) if at == *variant => fields[*field as usize].clone(),
                other => panic!("the value {other:?} is not the variant {variant}"),
            },
            Expression::Unwrap { expression, variant, field, message } => match self.eval(*expression, locals)? {
                Value::Variant(at, fields) if at == *variant => fields[*field as usize].clone(),
                other => panic!("{message}: {other:?}"),
            },
            Expression::Loop { body } => self.repeat(body, locals)?,
            Expression::While { condition, body } => {
                while self.eval(*condition, locals)?.truth() {
                    if self.iteration(body, locals)? {
                        break;
                    }
                }
                Value::Unit
            }
            Expression::ForRange { local, low, high, inclusive, reverse, body } => {
                let (low, high) = (self.eval(*low, locals)?.integer(), self.eval(*high, locals)?.integer());
                let end = if *inclusive { high + 1 } else { high };
                let order: Vec<i128> = if *reverse { (low..end).rev().collect() } else { (low..end).collect() };
                for at in order {
                    locals[*local as usize] = Value::Integer(at);
                    if self.iteration(body, locals)? {
                        break;
                    }
                }
                Value::Unit
            }
            Expression::Break(value) => return Err(Leave::Break(self.optional(*value, locals)?)),
            Expression::Continue => return Err(Leave::Continue),
            Expression::Return(value) => return Err(Leave::Return(self.optional(*value, locals)?)),
            Expression::Closure { params, body } => Value::Closure(params.clone(), *body),
            Expression::CallValue { callee, arguments } => match self.eval(*callee, locals)? {
                Value::Function(function) => self.call(function, arguments, locals)?,
                Value::Closure(params, body) => {
                    let values = self.all(arguments, locals)?;
                    for (param, value) in params.iter().zip(values) {
                        locals[*param as usize] = value;
                    }
                    match self.eval(body, locals) {
                        Err(Leave::Return(value)) => value,
                        left => left?,
                    }
                }
                other => panic!("not a function: {other:?}"),
            },
            other => panic!("the evaluator has no rule for {other:?}"),
        })
    }

    /// The values of `parts`, in order.
    fn all(&self, parts: &[ExpressionId], locals: &mut Vec<Value>) -> Result<Vec<Value>, Leave> {
        parts.iter().map(|part| self.eval(*part, locals)).collect()
    }

    /// The value of an optional operand: `()` when absent.
    fn optional(&self, value: Option<ExpressionId>, locals: &mut Vec<Value>) -> Result<Value, Leave> {
        match value {
            Some(value) => self.eval(value, locals),
            None => Ok(Value::Unit),
        }
    }

    /// `loop { body }`: its value is that of the `break` that leaves it.
    fn repeat(&self, body: &[StatementId], locals: &mut Vec<Value>) -> Result<Value, Leave> {
        loop {
            match self.run(body, locals) {
                Ok(()) | Err(Leave::Continue) => {}
                Err(Leave::Break(value)) => return Ok(value),
                Err(other) => return Err(other),
            }
        }
    }

    /// One iteration of a `while` or a `for`: whether it broke out.
    fn iteration(&self, body: &[StatementId], locals: &mut Vec<Value>) -> Result<bool, Leave> {
        match self.run(body, locals) {
            Ok(()) | Err(Leave::Continue) => Ok(false),
            Err(Leave::Break(_)) => Ok(true),
            Err(other) => Err(other),
        }
    }

    /// Writes the record whose value fields are `fields`.
    fn write_record(&self, fields: &[EmitField], locals: &mut Vec<Value>) -> Result<(), Leave> {
        let mut values = Vec::new();
        for field in fields {
            if let EmitField::Value { value, .. } = field {
                values.push(self.eval(*value, locals)?);
            }
        }
        self.records.borrow_mut().push(values);
        Ok(())
    }

    /// Runs `statements` in order.
    fn run(&self, statements: &[StatementId], locals: &mut Vec<Value>) -> Result<(), Leave> {
        for statement in statements {
            match self.ir.statement(*statement) {
                Statement::Let { local, initial_value } => {
                    let value = self.eval(*initial_value, locals)?;
                    locals[*local as usize] = value;
                }
                Statement::Expression(e) => {
                    self.eval(*e, locals)?;
                }
                Statement::Assign { place, operator, value } => self.assign(place, *operator, *value, locals)?,
                Statement::Emit { fields, .. } => self.write_record(fields, locals)?,
                Statement::Contribute { addends, .. } => {
                    for addend in addends {
                        self.eval(addend.value, locals)?;
                    }
                }
                Statement::BoundStep { value, .. } => {
                    self.eval(*value, locals)?;
                }
                other => panic!("the evaluator has no rule for {other:?}"),
            }
        }
        Ok(())
    }

    /// `place = value`, its value first and then the indexes of its place, or `place op= value`, the indexes first, then what the
    /// place holds and then the value (§1.5.12, §1.5.18).
    fn assign(&self, place: &Place, operator: Option<BinaryOp>, value: ExpressionId, locals: &mut Vec<Value>) -> Result<(), Leave> {
        let Some(op) = operator else {
            let value = self.eval(value, locals)?;
            let path = self.path_of(place, locals)?;
            *locals[place.local as usize].place(&path) = value;
            return Ok(());
        };
        let path = self.path_of(place, locals)?;
        let held = locals[place.local as usize].place(&path).clone();
        let value = self.eval(value, locals)?;
        *locals[place.local as usize].place(&path) = Self::arithmetic(op, held, value);
        Ok(())
    }

    /// The positions `place` names, its indexes evaluated in the order written.
    fn path_of(&self, place: &Place, locals: &mut Vec<Value>) -> Result<Vec<usize>, Leave> {
        let mut path = Vec::with_capacity(place.path.len());
        for step in &place.path {
            path.push(match step {
                Projection::Field(index) => *index as usize,
                Projection::Index(index) => self.eval(*index, locals)?.integer() as usize,
            });
        }
        Ok(path)
    }

    /// `left op right` on two values.
    fn arithmetic(op: BinaryOp, left: Value, right: Value) -> Value {
        if let (Value::Integer(a), Value::Integer(b)) = (&left, &right) {
            let (a, b) = (*a, *b);
            return match op {
                BinaryOp::Add => Value::Integer(a + b),
                BinaryOp::Sub => Value::Integer(a - b),
                BinaryOp::Mul => Value::Integer(a * b),
                BinaryOp::Div => Value::Integer(a / b),
                BinaryOp::Rem => Value::Integer(a % b),
                BinaryOp::LessThan => Value::Bool(a < b),
                BinaryOp::LessEqual => Value::Bool(a <= b),
                BinaryOp::GreaterThan => Value::Bool(a > b),
                BinaryOp::GreaterEqual => Value::Bool(a >= b),
                BinaryOp::Eq => Value::Bool(a == b),
                BinaryOp::Ne => Value::Bool(a != b),
                other => panic!("the evaluator has no integer rule for {other:?}"),
            };
        }
        if let (Value::Bool(a), Value::Bool(b)) = (&left, &right) {
            match op {
                BinaryOp::And => return Value::Bool(*a && *b),
                BinaryOp::Or => return Value::Bool(*a || *b),
                _ => {}
            }
        }
        let (a, b) = (left.real(), right.real());
        match op {
            BinaryOp::Add => Value::Real(a + b),
            BinaryOp::Sub => Value::Real(a - b),
            BinaryOp::Mul => Value::Real(a * b),
            BinaryOp::Div => Value::Real(a / b),
            BinaryOp::Rem => Value::Real(a % b),
            BinaryOp::LessThan => Value::Bool(a < b),
            BinaryOp::LessEqual => Value::Bool(a <= b),
            BinaryOp::GreaterThan => Value::Bool(a > b),
            BinaryOp::GreaterEqual => Value::Bool(a >= b),
            BinaryOp::Eq => Value::Bool(a == b),
            BinaryOp::Ne => Value::Bool(a != b),
            other => panic!("the evaluator has no real rule for {other:?}"),
        }
    }

    /// A binary operator; `&&` and `||` evaluate their right side only when needed.
    fn binary(&self, op: BinaryOp, left: ExpressionId, right: ExpressionId, locals: &mut Vec<Value>) -> Result<Value, Leave> {
        let left = self.eval(left, locals)?;
        match (op, &left) {
            (BinaryOp::And, Value::Bool(false)) => return Ok(Value::Bool(false)),
            (BinaryOp::Or, Value::Bool(true)) => return Ok(Value::Bool(true)),
            _ => {}
        }
        let right = self.eval(right, locals)?;
        Ok(Self::arithmetic(op, left, right))
    }

    /// A value method of the `f64` methods the tangents read.
    fn method(&self, method: ValueMethod, receiver: ExpressionId, arguments: &[ExpressionId], locals: &mut Vec<Value>) -> Result<Value, Leave> {
        let x = self.eval(receiver, locals)?.real();
        let rest: Vec<f64> = self.all(arguments, locals)?.iter().map(Value::real).collect();
        match method {
            ValueMethod::IsNan => return Ok(Value::Bool(x.is_nan())),
            ValueMethod::IsFinite => return Ok(Value::Bool(x.is_finite())),
            ValueMethod::IsInfinite => return Ok(Value::Bool(x.is_infinite())),
            _ => {}
        }
        Ok(Value::Real(match method {
            ValueMethod::Exp => x.exp(),
            ValueMethod::Ln => x.ln(),
            ValueMethod::Sqrt => x.sqrt(),
            ValueMethod::Abs => x.abs(),
            ValueMethod::Sin => x.sin(),
            ValueMethod::Cos => x.cos(),
            ValueMethod::Tan => x.tan(),
            ValueMethod::Asin => x.asin(),
            ValueMethod::Acos => x.acos(),
            ValueMethod::Atan => x.atan(),
            ValueMethod::Atan2 => x.atan2(rest[0]),
            ValueMethod::Sinh => x.sinh(),
            ValueMethod::Cosh => x.cosh(),
            ValueMethod::Tanh => x.tanh(),
            ValueMethod::Powf => x.powf(rest[0]),
            ValueMethod::Powi => x.powi(rest[0] as i32),
            ValueMethod::Log10 => x.log10(),
            ValueMethod::Log2 => x.log2(),
            ValueMethod::Hypot => x.hypot(rest[0]),
            // -0.0 below +0.0 (H.2 rule 3), which Rust's `min` and `max` leave open
            ValueMethod::Min if x == rest[0] && x.is_sign_negative() => x,
            ValueMethod::Max if x == rest[0] && x.is_sign_positive() => x,
            ValueMethod::Min if x == rest[0] => rest[0],
            ValueMethod::Max if x == rest[0] => rest[0],
            ValueMethod::Min => x.min(rest[0]),
            ValueMethod::Max => x.max(rest[0]),
            ValueMethod::Clamp => x.clamp(rest[0], rest[1]),
            ValueMethod::Floor => x.floor(),
            ValueMethod::Ceil => x.ceil(),
            ValueMethod::Round => x.round(),
            ValueMethod::Trunc => x.trunc(),
            ValueMethod::Fract => x.fract(),
            ValueMethod::RemEuclid => x.rem_euclid(rest[0]),
            ValueMethod::Signum => x.signum(),
            // NaN for a zero divisor (Appendix H), where Rust's gives an infinity
            ValueMethod::DivEuclid if rest[0] == 0.0 => f64::NAN,
            ValueMethod::DivEuclid => x.div_euclid(rest[0]),
            ValueMethod::Copysign => x.copysign(rest[0]),
            ValueMethod::MulAdd => x.mul_add(rest[0], rest[1]),
            ValueMethod::ToDegrees => x.to_degrees(),
            ValueMethod::ToRadians => x.to_radians(),
            ValueMethod::Cbrt => x.cbrt(),
            ValueMethod::ExpM1 => x.exp_m1(),
            ValueMethod::Ln1p => x.ln_1p(),
            ValueMethod::FiniteOrZero => if x.is_finite() { x } else { 0.0 },
            other => panic!("the evaluator has no rule for {other:?}"),
        }))
    }

    /// A call of `function`: its body in its own locals, counted.
    fn call(&self, function: FunctionId, arguments: &[ExpressionId], locals: &mut Vec<Value>) -> Result<Value, Leave> {
        let values = self.all(arguments, locals)?;
        let callee = self.ir.function(function);
        *self.calls.borrow_mut().entry(callee.name().to_string()).or_default() += 1;
        let mut own = vec![Value::Unit; callee.locals().len()];
        for (slot, value) in own.iter_mut().zip(values) {
            *slot = value;
        }
        match self.eval(callee.body(), &mut own) {
            Ok(value) | Err(Leave::Return(value)) => Ok(value),
            Err(other) => panic!("left the function {} by {other:?}", callee.name()),
        }
    }
}
