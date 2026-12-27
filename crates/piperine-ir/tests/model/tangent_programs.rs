//! Scope: the tangent pass over blocks written at random (§14.2.3): nested statements of every form that carries an `f64`
//! (`let`, assignments whole and compound, tuples, arrays, `if`, `for`, `while`, `loop` with a value, `break`, `continue`, calls,
//! closures with an early `return`, blocks inside operands, `ddx` read as a value), each program fixed by its seed. The value is
//! held to the block before the pass, the first derivative to the central difference of the value, the second to that of the
//! first.

use crate::machine::{EvaluationPoint, Machine, Value};
use crate::tangent_pass::{Program, TangentPass};
use crate::tangents::{Bodies, Types, Writer};
use piperine_ir::{BinaryOp, Differentiation, Expression, ExpressionId, FunctionId, IrBuilder, Local, Projection, ReadColumn, Statement, StatementId, Terminal, ValueMethod, ValueType};
use piperine_ir_fixtures::operators::{OperatorWrites, Operators};

/// The names in scope at one point of a program.
#[derive(Debug, Clone, Default)]
struct Scope {
    /// The `f64` locals.
    reals: Vec<u32>,
    /// The `f64` locals that may be assigned.
    mutable: Vec<u32>,
    /// The locals of a `[f64; 2]`, which may be assigned.
    arrays: Vec<u32>,
    /// The locals of a closure `|f64| -> f64`.
    closures: Vec<u32>,
    /// Whether the code may leave the loop around it by a `break` or a `continue`.
    in_loop: bool,
}

/// Writes one program from a seed.
struct Author<'b> {
    writer: Writer<'b>,
    /// The state of the generator of numbers.
    state: u64,
    /// The locals written so far.
    locals: Vec<Local>,
    /// The functions a program calls.
    functions: Vec<FunctionId>,
    /// Whether a `ddx` may be read as a value.
    derivatives: bool,
    /// Whether a closure may be written, which a written partial refuses to call.
    closures: bool,
}

impl<'b> Author<'b> {
    /// The program of `seed`, its value the last of its locals or an expression of them.
    fn program(builder: &'b mut IrBuilder, seed: u64, derivatives: bool) -> Program {
        Author::program_with(builder, seed, derivatives, true)
    }

    /// [`Author::program`], with a closure only where `closures`.
    fn program_with(builder: &'b mut IrBuilder, seed: u64, derivatives: bool, closures: bool) -> Program {
        let types = Types::new(builder);
        let mut writer = Writer::new(builder);
        let functions = vec![Bodies::clip(&mut writer), Bodies::unpack(&mut writer), Bodies::skip(&mut writer), Bodies::fields(&mut writer, &types), Bodies::elements(&mut writer)];
        let mut author = Author { writer, state: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1, locals: Vec::new(), functions, derivatives, closures };
        let mut scope = Scope::default();
        let mut statements = Vec::new();
        for mutable in [true, true, false] {
            let value = author.writer.variable();
            let value = author.bounded(value);
            statements.push(author.bind_real(value, mutable, &mut scope));
        }
        let count = 4 + author.below(5);
        author.statements(count, 3, &mut scope, &mut statements);
        let value = author.expression(2, &scope);
        Program { locals: author.locals, statements, value }
    }

    /// [`Author::program`], whose second and third locals start from `v(b)`, so its value moves with two variables.
    fn program_of_two(builder: &'b mut IrBuilder, seed: u64) -> Program {
        let program = Author::program(&mut *builder, seed, false);
        for statement in &program.statements[1..3] {
            Author::move_to_the_other(builder, *statement);
        }
        program
    }

    /// Makes every probe `statement` reads that of `v(b)`.
    fn move_to_the_other(builder: &mut IrBuilder, statement: StatementId) {
        let mut open = builder.statement_kind(statement).map(Statement::operands).unwrap_or_default();
        while let Some(at) = open.pop() {
            let Some(kind) = builder.expression_kind(at).cloned() else { continue };
            if matches!(kind, Expression::Probe { .. }) {
                builder.replace_expression(at, Expression::Probe { plus: Terminal::Node(1), minus: Terminal::Ground });
            }
            open.extend(kind.operands());
        }
    }

    /// The next number under `bound`.
    fn below(&mut self, bound: u64) -> u64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        (self.state >> 20) % bound
    }

    /// One of `choices`.
    fn one_of(&mut self, choices: &[u32]) -> u32 {
        choices[self.below(choices.len() as u64) as usize]
    }

    /// A new local.
    fn declare(&mut self, name: &str, value_type: ValueType, mutable: bool) -> u32 {
        self.locals.push(Local { name: name.into(), value_type, mutable });
        self.locals.len() as u32 - 1
    }

    /// `let name = value;` of an `f64`, added to `scope`.
    fn bind_real(&mut self, value: ExpressionId, mutable: bool, scope: &mut Scope) -> StatementId {
        let local = self.declare(if mutable { "m" } else { "t" }, ValueType::F64, mutable);
        scope.reals.push(local);
        if mutable {
            scope.mutable.push(local);
        }
        self.writer.bind(local, value)
    }

    /// `value` through `sin` or `tanh`, so that no program grows without bound.
    fn bounded(&mut self, value: ExpressionId) -> ExpressionId {
        let method = if self.below(2) == 0 { ValueMethod::Sin } else { ValueMethod::Tanh };
        self.writer.add(Expression::Method { method, receiver: value, arguments: vec![] }, ValueType::F64)
    }

    /// A literal in -2 to 2.
    fn literal(&mut self) -> ExpressionId {
        let value = self.below(4001) as f64 / 1000.0 - 2.0;
        self.writer.real(value)
    }

    /// The type of a closure of a program.
    fn closure_type() -> ValueType {
        ValueType::Fn(vec![ValueType::F64], Box::new(ValueType::F64))
    }

    /// The type of an array of a program.
    fn array_type() -> ValueType {
        ValueType::Array(Box::new(ValueType::F64), 2)
    }

    /// `left op right`, of two reads.
    fn condition(&mut self, scope: &Scope) -> ExpressionId {
        let (left, right) = (self.expression(1, scope), self.literal());
        let operator = if self.below(2) == 0 { BinaryOp::LessThan } else { BinaryOp::GreaterThan };
        self.writer.binary(operator, left, right)
    }

    /// An index of an array, computed in the run half of the time.
    fn index(&mut self, scope: &Scope) -> ExpressionId {
        if self.below(2) == 0 {
            let at = self.below(2) as i128;
            return self.writer.index(at);
        }
        let condition = self.condition(scope);
        let (zero, one) = (self.writer.index(0), self.writer.index(1));
        self.writer.choice(condition, zero, one)
    }

    /// An `f64` expression nested to `depth`.
    fn expression(&mut self, depth: u64, scope: &Scope) -> ExpressionId {
        if depth == 0 {
            return match self.below(6) {
                0 => self.writer.variable(),
                1 => self.literal(),
                _ => {
                    let local = self.one_of(&scope.reals);
                    self.writer.local(local, ValueType::F64)
                }
            };
        }
        match self.below(15) {
            0..=2 => self.arithmetic(BinaryOp::Mul, depth, scope),
            3 => self.arithmetic(BinaryOp::Add, depth, scope),
            4 => self.arithmetic(BinaryOp::Sub, depth, scope),
            5 => {
                // a / (1 + b²)
                let (top, held, one) = (self.expression(depth - 1, scope), self.expression(0, scope), self.writer.real(1.0));
                let two = self.writer.integer(2);
                let square = self.writer.add(Expression::Method { method: ValueMethod::Powi, receiver: held, arguments: vec![two] }, ValueType::F64);
                let divisor = self.writer.binary(BinaryOp::Add, one, square);
                self.writer.binary(BinaryOp::Div, top, divisor)
            }
            6 => {
                let value = self.expression(depth - 1, scope);
                self.bounded(value)
            }
            7 => {
                let value = self.expression(depth - 1, scope);
                let value = self.bounded(value);
                self.writer.add(Expression::Method { method: piperine_ir::ValueMethod::Exp, receiver: value, arguments: vec![] }, ValueType::F64)
            }
            8 => {
                let (left, right) = (self.expression(depth - 1, scope), self.expression(depth - 1, scope));
                let method = if self.below(2) == 0 { ValueMethod::Max } else { ValueMethod::Min };
                self.writer.add(Expression::Method { method, receiver: left, arguments: vec![right] }, ValueType::F64)
            }
            9 => {
                let (condition, then, otherwise) = (self.condition(scope), self.expression(depth - 1, scope), self.expression(depth - 1, scope));
                self.writer.choice(condition, then, otherwise)
            }
            10 => self.call(depth, scope),
            11 if !scope.arrays.is_empty() => {
                let (array, index) = (self.one_of(&scope.arrays), self.index(scope));
                let held = self.writer.local(array, Self::array_type());
                self.writer.element(held, index)
            }
            12 => self.repeated(scope),
            13 if self.derivatives => {
                let value = self.expression(0, scope);
                let slope = self.writer.add(Expression::Ddx { value, variable: TangentPass::OWN }, ValueType::F64);
                self.bounded(slope)
            }
            _ => {
                // a block inside the operand, which may assign what the operands beside it read
                let mut inner = scope.clone();
                inner.in_loop = false;
                let mut statements = Vec::new();
                let count = 1 + self.below(2);
                self.statements(count, depth - 1, &mut inner, &mut statements);
                let value = self.expression(depth - 1, &inner);
                self.writer.block(statements, Some(value), ValueType::F64)
            }
        }
    }

    /// `left op right`.
    fn arithmetic(&mut self, operator: BinaryOp, depth: u64, scope: &Scope) -> ExpressionId {
        let (left, right) = (self.expression(depth - 1, scope), self.expression(depth - 1, scope));
        self.writer.binary(operator, left, right)
    }

    /// A call of a function or of a closure in scope.
    fn call(&mut self, depth: u64, scope: &Scope) -> ExpressionId {
        let argument = self.expression(depth - 1, scope);
        let argument = self.bounded(argument);
        if !scope.closures.is_empty() && self.below(3) > 0 {
            let local = self.one_of(&scope.closures);
            let callee = self.writer.local(local, Self::closure_type());
            return self.writer.add(Expression::CallValue { callee, arguments: vec![argument] }, ValueType::F64);
        }
        let at = self.below(self.functions.len() as u64) as usize;
        self.writer.call(self.functions[at], vec![argument], ValueType::F64)
    }

    /// `loop { if n > k { break <value> } n = n + 1; m = <value>; }` with the locals `n` and `m` of its own, bound in a block.
    fn repeated(&mut self, scope: &Scope) -> ExpressionId {
        let mut inner = scope.clone();
        inner.in_loop = false;
        let start = self.expression(0, scope);
        let mut statements = vec![self.bind_real(start, true, &mut inner)];
        let held = *inner.reals.last().expect("a local was bound");
        let count = self.declare("n", ValueType::Integer(32), true);
        let zero = self.writer.integer(0);
        statements.push(self.writer.bind(count, zero));
        let (n, last) = (self.writer.local(count, ValueType::Integer(32)), self.below(3) as i128);
        let last = self.writer.integer(last);
        let over = self.writer.binary(BinaryOp::GreaterThan, n, last);
        let value = self.expression(1, &inner);
        let leave = self.writer.add(Expression::Break(Some(value)), ValueType::Unit);
        let unit = self.writer.add(Expression::Unit, ValueType::Unit);
        let exit = self.writer.add(Expression::If { condition: over, then: leave, otherwise: unit }, ValueType::Unit);
        let exit = self.writer.builder.statement(Statement::Expression(exit));
        let (n, one) = (self.writer.local(count, ValueType::Integer(32)), self.writer.integer(1));
        let next = self.writer.binary(BinaryOp::Add, n, one);
        let step = self.writer.assign(count, vec![], None, next);
        let value = self.expression(1, &inner);
        let value = self.bounded(value);
        let grow = self.writer.assign(held, vec![], None, value);
        let looped = self.writer.add(Expression::Loop { body: vec![exit, step, grow] }, ValueType::F64);
        self.writer.block(statements, Some(looped), ValueType::F64)
    }

    /// `count` statements nested to `depth`, added to `out`.
    fn statements(&mut self, count: u64, depth: u64, scope: &mut Scope, out: &mut Vec<StatementId>) {
        for _ in 0..count {
            self.statement(depth, scope, out);
        }
    }

    /// One statement nested to `depth`.
    fn statement(&mut self, depth: u64, scope: &mut Scope, out: &mut Vec<StatementId>) {
        match self.below(12) {
            0..=2 => {
                let (value, mutable) = (self.expression(depth.min(2), scope), self.below(2) == 0);
                let bind = self.bind_real(value, mutable, scope);
                out.push(bind);
            }
            3 | 4 if !scope.mutable.is_empty() => {
                let (local, value) = (self.one_of(&scope.mutable), self.expression(depth.min(2), scope));
                let value = self.bounded(value);
                out.push(self.writer.assign(local, vec![], None, value));
            }
            5 if !scope.mutable.is_empty() => {
                let (local, value) = (self.one_of(&scope.mutable), self.expression(depth.min(1), scope));
                let value = self.bounded(value);
                let operator = [BinaryOp::Add, BinaryOp::Sub, BinaryOp::Mul][self.below(3) as usize];
                out.push(self.writer.assign(local, vec![], Some(operator), value));
            }
            6 if scope.arrays.is_empty() => {
                let parts = vec![self.expression(1, scope), self.expression(0, scope)];
                let value = self.writer.add(Expression::Array(parts), Self::array_type());
                let local = self.declare("a", Self::array_type(), true);
                scope.arrays.push(local);
                out.push(self.writer.bind(local, value));
            }
            6 => {
                let (array, index, value) = (self.one_of(&scope.arrays), self.index(scope), self.expression(1, scope));
                let value = self.bounded(value);
                let operator = (self.below(2) == 0).then_some(BinaryOp::Mul);
                out.push(self.writer.assign(array, vec![Projection::Index(index)], operator, value));
            }
            7 if self.closures => out.push(self.closure(scope)),
            8 if scope.in_loop => {
                let condition = self.condition(scope);
                let leave = if self.below(2) == 0 { Expression::Break(None) } else { Expression::Continue };
                let (then, otherwise) = (self.writer.add(leave, ValueType::Unit), self.writer.add(Expression::Unit, ValueType::Unit));
                let exit = self.writer.add(Expression::If { condition, then, otherwise }, ValueType::Unit);
                out.push(self.writer.builder.statement(Statement::Expression(exit)));
            }
            8 | 9 if depth > 0 => {
                let condition = self.condition(scope);
                let arms = [(); 2].map(|()| self.nested(depth - 1, scope, scope.in_loop));
                let [then, otherwise] = arms.map(|statements| self.writer.block(statements, None, ValueType::Unit));
                let choice = self.writer.add(Expression::If { condition, then, otherwise }, ValueType::Unit);
                out.push(self.writer.builder.statement(Statement::Expression(choice)));
            }
            10 | 11 if depth > 0 => {
                let local = self.declare("i", ValueType::Integer(32), false);
                let (low, high) = (self.writer.integer(0), self.below(4) as i128);
                let high = self.writer.integer(high);
                let body = self.nested(depth - 1, scope, true);
                let looped = self.writer.add(Expression::ForRange { local, low, high, inclusive: false, reverse: false, body }, ValueType::Unit);
                out.push(self.writer.builder.statement(Statement::Expression(looped)));
            }
            _ => {
                // `let (p, q) = (a, b); let t = q;`
                let pair = ValueType::Tuple(vec![ValueType::F64, ValueType::F64]);
                let parts = vec![self.expression(1, scope), self.expression(1, scope)];
                let made = self.writer.tuple(parts);
                let local = self.declare("p", pair.clone(), false);
                out.push(self.writer.bind(local, made));
                let (held, at) = (self.writer.local(local, pair), self.below(2) as u32);
                let part = self.writer.field(held, at, ValueType::F64);
                let bind = self.bind_real(part, false, scope);
                out.push(bind);
            }
        }
    }

    /// The statements of an arm or of a loop body, whose names end with it.
    fn nested(&mut self, depth: u64, scope: &Scope, in_loop: bool) -> Vec<StatementId> {
        let mut inner = scope.clone();
        inner.in_loop = in_loop;
        let mut statements = Vec::new();
        let count = 1 + self.below(3);
        self.statements(count, depth, &mut inner, &mut statements);
        statements
    }

    /// `let f = |x| { if x > c { return <value> } <value> };` over the locals no statement assigns, which a closure captures as
    /// they are.
    fn closure(&mut self, scope: &mut Scope) -> StatementId {
        let param = self.declare("x", ValueType::F64, false);
        let reals = scope.reals.iter().copied().filter(|local| !scope.mutable.contains(local)).chain([param, param]).collect();
        let derivatives = std::mem::replace(&mut self.derivatives, false);
        let mut inner = Scope { reals, ..Scope::default() };
        let mut statements = Vec::new();
        if self.below(2) == 0 {
            let condition = self.condition(&inner);
            let early = self.expression(1, &inner);
            let leave = self.writer.add(Expression::Return(Some(early)), ValueType::Unit);
            let unit = self.writer.add(Expression::Unit, ValueType::Unit);
            let exit = self.writer.add(Expression::If { condition, then: leave, otherwise: unit }, ValueType::Unit);
            statements.push(self.writer.builder.statement(Statement::Expression(exit)));
        }
        let value = self.expression(1, &inner);
        statements.push(self.bind_real(value, false, &mut inner));
        let value = self.expression(1, &inner);
        self.derivatives = derivatives;
        let body = self.writer.block(statements, Some(value), ValueType::F64);
        let made = self.writer.add(Expression::Closure { params: vec![param], body }, Self::closure_type());
        let local = self.declare("f", Self::closure_type(), false);
        scope.closures.push(local);
        self.writer.bind(local, made)
    }
}

/// One function of `v(a)` read near a point, for the central difference of it.
struct Neighbourhood {
    /// The values at the point less the step, at the point and at the point and the step.
    values: [f64; 3],
}

impl Neighbourhood {
    /// The step.
    const STEP: f64 = 1e-6;

    /// `value` read around `x`.
    fn around(x: f64, value: impl Fn(f64) -> f64) -> Self {
        Neighbourhood { values: [x - Self::STEP, x, x + Self::STEP].map(value) }
    }

    /// The central difference; `None` where the two one-sided ones differ, as at a corner or a jump, or a value is no number.
    fn slope(&self) -> Option<f64> {
        let [below, at, above] = self.values;
        let (left, right) = ((at - below) / Self::STEP, (above - at) / Self::STEP);
        ((left - right).abs() <= 1e-3 * left.abs().max(right.abs()).max(1.0)).then_some((above - below) / (2.0 * Self::STEP))
    }
}

/// What the programs of a range of seeds held.
#[derive(Debug, Default, PartialEq, Eq)]
struct Tally {
    /// The first derivatives held to a central difference.
    first: usize,
    /// The second derivatives held to one.
    second: usize,
    /// The programs refused: a name in a loop holds a `ddx` of what it holds itself, so no order of derivative is the last.
    refused: usize,
}

impl Tally {
    /// The one form a program written here is refused by.
    const UNBOUNDED: &'static str = "a `ddx` of its own result in a loop that is not unrolled";

    /// Holds each program of `seeds` at the points `points`.
    fn of(seeds: std::ops::Range<u64>, points: &[f64], derivatives: bool) -> Tally {
        let mut tally = Tally::default();
        for seed in seeds {
            let pass = |order: usize| TangentPass::derivatives_or_refusal(&vec![TangentPass::OWN; order], |b| Author::program(b, seed, derivatives));
            match (pass(1), pass(2)) {
                (Ok(first), Ok(second)) => {
                    for x in points {
                        tally.hold(seed, *x, [&first, &second], derivatives);
                    }
                }
                (first, second) => {
                    for refused in [first, second].into_iter().filter_map(Result::err) {
                        assert_eq!((refused.form, derivatives), (Self::UNBOUNDED, true), "seed {seed}");
                    }
                    tally.refused += 1;
                }
            }
        }
        tally
    }

    /// Holds the program of `seed` at `x`, whose first and second derivatives `passes` compute.
    fn hold(&mut self, seed: u64, x: f64, passes: [&(TangentPass, usize); 2], derivatives: bool) {
        let read = |order: usize, x: f64| {
            let (pass, at) = passes[order - 1];
            let locals = pass.locals_at(x);
            [locals[*at].real(), locals[at + 1].real()]
        };
        let row = format!("seed {seed} at {x}");
        let ([value, slope], [again, curvature]) = (read(1, x), read(2, x));
        if !derivatives {
            let plain = TangentPass::plain(x, |b| Author::program(b, seed, false)).real();
            assert_eq!((value, again), (plain, plain), "{row}: the pass keeps the value");
        }
        if let Some(difference) = Neighbourhood::around(x, |x| read(1, x)[0]).slope() {
            Value::Real(slope).assert_close(&Value::Real(difference), 2e-4, &row);
            self.first += 1;
        }
        if let Some(difference) = Neighbourhood::around(x, |x| read(1, x)[1]).slope() {
            Value::Real(curvature).assert_close(&Value::Real(difference), 2e-3, &format!("{row}, the second"));
            self.second += 1;
        }
    }
}

#[test]
fn an_integer_power_lowered_to_nothing_has_no_tangent() {
    // `v²` at 0: the third derivative is 0, where `(2 - 1 - 1) · powi(0, -1)` is NaN
    for order in [1, 2, 3] {
        for (method, exponent) in [(ValueMethod::Powi, Expression::Integer(2)), (ValueMethod::Powf, Expression::Real(piperine_ir::IrReal::new(2.0)))] {
            let (pass, at) = TangentPass::derivatives(&vec![TangentPass::OWN; order], |b| {
                let mut s = Writer::new(b);
                let exponent = s.add(exponent.clone(), if method == ValueMethod::Powi { ValueType::Integer(32) } else { ValueType::F64 });
                let base = s.variable();
                Program { locals: vec![], statements: vec![], value: s.add(Expression::Method { method, receiver: base, arguments: vec![exponent] }, ValueType::F64) }
            });
            assert_eq!(pass.locals_at(0.0)[at + 1].real(), if order == 2 { 2.0 } else { 0.0 }, "{method:?}, order {order}");
        }
    }
}

#[test]
fn a_capture_only_an_unread_let_of_a_closure_reads_is_differentiated() {
    // `let c = sin(v); let f = |x| { let unread = c * x; x * x }; f(v)`
    let program = |b: &mut IrBuilder| {
        let mut s = Writer::new(b);
        let real = |name: &str| Local { name: name.into(), value_type: ValueType::F64, mutable: false };
        let read = s.variable();
        let sine = s.add(Expression::Method { method: ValueMethod::Sin, receiver: read, arguments: vec![] }, ValueType::F64);
        let captured = s.bind(0, sine);
        let (c, x) = (s.local(0, ValueType::F64), s.local(1, ValueType::F64));
        let product = s.binary(BinaryOp::Mul, c, x);
        let unread = s.bind(2, product);
        let (left, right) = (s.local(1, ValueType::F64), s.local(1, ValueType::F64));
        let square = s.binary(BinaryOp::Mul, left, right);
        let body = s.block(vec![unread], Some(square), ValueType::F64);
        let closure = s.add(Expression::Closure { params: vec![1], body }, Author::closure_type());
        let bound = s.bind(3, closure);
        let (callee, argument) = (s.local(3, Author::closure_type()), s.variable());
        let value = s.add(Expression::CallValue { callee, arguments: vec![argument] }, ValueType::F64);
        Program { locals: vec![real("c"), real("x"), real("unread"), Local { name: "f".into(), value_type: Author::closure_type(), mutable: false }], statements: vec![captured, bound], value }
    };
    TangentPass::derivative(0.7, program).assert_close(&Value::Real(1.4), 1e-15, "the derivative of v²");
}

#[test]
fn a_compound_assignment_whose_operands_write_what_it_reads_keeps_its_value_and_its_derivatives() {
    let array = Author::array_type();
    let names = || vec![Local { name: "a".into(), value_type: Author::array_type(), mutable: true }, Local { name: "m".into(), value_type: ValueType::F64, mutable: true }];
    // `let a = [v, 1.0]; let m = v; a[{ m = 2.0 * v; 0 }] *= m;`: the index runs before the value, so `a[0]` is 2v²
    TangentPass::agrees("an index that writes what the value reads", 1.3, [5.2, 4.0], |b| {
        let mut s = Writer::new(b);
        let (first, one, start) = (s.variable(), s.real(1.0), s.variable());
        let made = s.add(Expression::Array(vec![first, one]), array.clone());
        let (bind_a, bind_m) = (s.bind(0, made), s.bind(1, start));
        let (two, read) = (s.real(2.0), s.variable());
        let double = s.binary(BinaryOp::Mul, two, read);
        let (set, zero) = (s.assign(1, vec![], None, double), s.index(0));
        let index = s.block(vec![set], Some(zero), ValueType::UnsignedInteger(64));
        let m = s.local(1, ValueType::F64);
        let scale = s.assign(0, vec![Projection::Index(index)], Some(BinaryOp::Mul), m);
        let (held, zero) = (s.local(0, array.clone()), s.index(0));
        Program { locals: names(), statements: vec![bind_a, bind_m, scale], value: s.element(held, zero) }
    });
    // `let a = [v, 1.0]; let m = v; m += { m *= 3.0; m };`: what the place held is read before the value runs, so `m` is v + 3v
    TangentPass::agrees("a value that writes the place", 0.7, [4.0, 0.0], |b| {
        let mut s = Writer::new(b);
        let (first, one, start) = (s.variable(), s.real(1.0), s.variable());
        let made = s.add(Expression::Array(vec![first, one]), array.clone());
        let (bind_a, bind_m, three) = (s.bind(0, made), s.bind(1, start), s.real(3.0));
        let triple = s.assign(1, vec![], Some(BinaryOp::Mul), three);
        let m = s.local(1, ValueType::F64);
        let right = s.block(vec![triple], Some(m), ValueType::F64);
        let add = s.assign(1, vec![], Some(BinaryOp::Add), right);
        Program { locals: names(), statements: vec![bind_a, bind_m, add], value: s.local(1, ValueType::F64) }
    });
}

#[test]
fn programs_written_at_random_have_the_derivatives_of_their_values() {
    let points = [0.7, -0.4];
    let tally = Tally::of(0..300, &points, false);
    assert_eq!(tally, Tally { first: 600, second: 600, refused: 0 });
}

#[test]
fn programs_that_read_a_ddx_have_the_derivatives_of_their_values() {
    let points = [0.7, -0.4];
    let tally = Tally::of(1000..1200, &points, true);
    assert_eq!(tally, Tally { first: 380, second: 380, refused: 10 });
}

/// The written partials of one program by `v(a)` and `v(b)`, held to the program itself and to `ddx`.
struct WrittenProgram;

impl WrittenProgram {
    const COLUMNS: [ReadColumn; 2] = [ReadColumn::Node(0), ReadColumn::Node(1)];

    /// The program of `seed` with no closure, its second and third locals moving with `v(b)`.
    fn program(builder: &mut IrBuilder, seed: u64) -> Program {
        let program = Author::program_with(&mut *builder, seed, false, false);
        for statement in &program.statements[1..3] {
            Author::move_to_the_other(builder, *statement);
        }
        program
    }

    /// The value and the two partials of the program of `seed` at `point`, by its written code.
    fn written(seed: u64, points: &[EvaluationPoint]) -> Vec<[f64; 3]> {
        let mut outcome = None;
        let ir = Operators::ir(|builder| {
            let program = Self::program(builder, seed);
            let code = Differentiation::with_partials(builder, program.locals, &program.statements, &[program.value], &Self::COLUMNS).unwrap_or_else(|error| panic!("seed {seed}: {error}"));
            let value = code.roots[&program.value];
            let partials = Self::COLUMNS.map(|column| code.partials.get(&(program.value, column)).copied());
            outcome = Some((value, partials, code.locals.len()));
            OperatorWrites { analog: code.statements, locals: code.locals, ..OperatorWrites::default() }
        });
        let (value, partials, count) = outcome.expect("written");
        points.iter().map(|point| {
            let machine = Machine::new(&ir, *point);
            let locals = machine.locals_after(ir.top().body().analog().expect("a block"), count);
            let [own, other] = partials.map(|partial| partial.map_or(0.0, |partial| machine.value_with(partial, &locals).real()));
            [machine.value_with(value, &locals).real(), own, other]
        }).collect()
    }
}

#[test]
fn programs_written_at_random_have_their_written_partials() {
    let points = [EvaluationPoint { abscissa: 0.7, other: 0.3, factor: 1.5, flow: 0.0 }, EvaluationPoint { abscissa: -0.4, other: 0.9, factor: 1.5, flow: 0.0 }];
    let (own, other) = (TangentPass::OWN, TangentPass::OTHER);
    let mut moved = [0; 2];
    for seed in 0..600 {
        let (pass, at) = TangentPass::gradient(&[&[own], &[other]], |b| WrittenProgram::program(b, seed));
        for (point, [value, by_own, by_other]) in points.iter().zip(WrittenProgram::written(seed, &points)) {
            let expected = pass.locals_at_point(*point);
            let row = format!("seed {seed} at {point:?}");
            assert_eq!(value.to_bits(), expected[at].real().to_bits(), "{row}: the value");
            for (index, written) in [by_own, by_other].into_iter().enumerate() {
                let symbolic = expected[at + 1 + index].real();
                Value::Real(written).assert_close(&Value::Real(symbolic), 1e-9, &format!("{row}, column {index}"));
                moved[index] += usize::from(symbolic != 0.0);
            }
        }
    }
    assert_eq!(moved, [727, 745]);
}

#[test]
fn a_program_of_two_variables_has_its_gradient_and_its_mixed_derivatives() {
    // each round against one variable reads the code the rounds against the other wrote: `v(a)` and `v(b)` in one block, the
    // first derivatives, the mixed one in both orders and the second against `v(b)`
    let (own, other) = (TangentPass::OWN, TangentPass::OTHER);
    let rows: [&[piperine_ir::Variable]; 5] = [&[own], &[other], &[own, other], &[other, own], &[other, other]];
    let mut held = [0; 5];
    for seed in 0..300 {
        let (pass, at) = TangentPass::gradient(&rows, |b| Author::program_of_two(b, seed));
        for point in [EvaluationPoint { abscissa: 0.7, other: 0.3, factor: 1.5, flow: 0.0 }, EvaluationPoint { abscissa: -0.4, other: 0.9, factor: 1.5, flow: 0.0 }] {
            let read = |point: EvaluationPoint, row: usize| pass.locals_at_point(point)[at + row].real();
            let along = |row: usize, own: bool| {
                let from = if own { point.abscissa } else { point.other };
                Neighbourhood::around(from, |x| read(if own { EvaluationPoint { abscissa: x, ..point } } else { EvaluationPoint { other: x, ..point } }, row)).slope()
            };
            // each row of `rows` against the difference of the row it is the derivative of
            for (row, (of, own, tolerance)) in [(0, true, 2e-4), (0, false, 2e-4), (1, false, 2e-3), (2, true, 2e-3), (2, false, 2e-3)].into_iter().enumerate() {
                if let Some(difference) = along(of, own) {
                    Value::Real(read(point, row + 1)).assert_close(&Value::Real(difference), tolerance, &format!("seed {seed} at {point:?}, row {row}"));
                    held[row] += 1;
                }
            }
        }
    }
    assert_eq!(held, [600; 5]);
}
