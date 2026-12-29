//! Scope: the tangent pass over the statements of an `analog` block (§14.2.3, "The unit"): `Differentiation::of_block` on
//! hand-built blocks that hold `Expression::Ddx`. Each block is checked after the pass, its expressions are held to one parent
//! each, its values are held to the block before the pass, and its derivatives to closed forms or to central differences; the
//! size it adds is counted.

use std::collections::BTreeSet;

use crate::machine::{Machine, EvaluationPoint, Value};
use crate::tangents::{Bench, Bodies, Captured, Types, Writer};
use piperine_ir::{BinaryOp, Differentiation, Expression, ExpressionId, FunctionId, Ir, IrBuilder, Local, NotDifferentiable, Projection, SignalValues, Statement, StatementId, TangentCode, Terminal, ValueMethod, ValueType, Variable};
use piperine_ir_fixtures::operators::Operators;

/// The code of an `analog` block a test writes: its locals, its statements and the value read after them.
pub(crate) struct Program {
    /// The locals of the block.
    pub(crate) locals: Vec<Local>,
    /// The statements of the block.
    pub(crate) statements: Vec<StatementId>,
    /// The value whose derivative is asked, read after the statements.
    pub(crate) value: ExpressionId,
}

impl Program {
    /// The local `name` of type `value_type`.
    pub(crate) fn local(name: &str, value_type: ValueType, mutable: bool) -> Local {
        Local { name: name.into(), value_type, mutable }
    }

    /// The code of the body of the function `make` writes, run in the block with its param bound to `v(a)`.
    fn of_body(builder: &mut IrBuilder, make: impl Fn(&mut Writer<'_>, &Types) -> FunctionId) -> Program {
        let types = Types::new(builder);
        let mut s = Writer::new(builder);
        s.bodies_only = true;
        make(&mut s, &types);
        let (locals, value) = s.made.take().expect("a function was written");
        let argument = s.variable();
        let bind = s.bind(0, argument);
        Program { locals, statements: vec![bind], value }
    }
}

/// How much code a block holds: what `Ir::check` reaches from it, the bodies of functions aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Size {
    /// The statements.
    statements: usize,
    /// The expressions.
    expressions: usize,
}

impl Size {
    /// The size of the block `statements` of `ir`, each of whose expressions has one parent.
    fn of(ir: &Ir, statements: &[StatementId]) -> Size {
        let mut met = BTreeSet::new();
        let mut count = 0;
        let mut open = statements.to_vec();
        let mut expressions: Vec<ExpressionId> = Vec::new();
        loop {
            while let Some(statement) = open.pop() {
                count += 1;
                expressions.extend(ir.statement(statement).operands());
            }
            let Some(expression) = expressions.pop() else { return Size { statements: count, expressions: met.len() } };
            assert!(met.insert(expression), "e{} has two parents in\n{ir}", expression.index());
            expressions.extend(ir.expression(expression).operands());
            open.extend(ir.expression(expression).statements());
        }
    }
}

/// A block after the tangent pass, in a checked design.
pub(crate) struct TangentPass {
    ir: Ir,
    code: TangentCode,
}

impl TangentPass {
    /// `v(a, gnd)`, the variable of a derivative no test says otherwise of.
    pub(crate) const OWN: Variable = Variable::Potential { plus: Terminal::Node(0), minus: Terminal::Ground };
    /// `v(b, gnd)`, another.
    pub(crate) const OTHER: Variable = Variable::Potential { plus: Terminal::Node(1), minus: Terminal::Ground };

    /// The pass over the block `write` gives with its locals.
    pub(crate) fn run(write: impl FnOnce(&mut IrBuilder) -> (Vec<Local>, Vec<StatementId>)) -> Result<TangentPass, NotDifferentiable> {
        Self::run_over(SignalValues::default(), write)
    }

    /// [`TangentPass::run`], the explicit signals `signals` holding the unknowns of the nodes named.
    fn run_over(signals: SignalValues, write: impl FnOnce(&mut IrBuilder) -> (Vec<Local>, Vec<StatementId>)) -> Result<TangentPass, NotDifferentiable> {
        let mut builder = IrBuilder::new();
        let (locals, statements) = write(&mut builder);
        let given = locals.clone();
        let code = Differentiation::of_block(&mut builder, locals, &statements, signals)?;
        assert_eq!(code.locals[..given.len()], given[..], "the locals given come first, as they were");
        let root = Writer::new(&mut builder).real(0.0);
        let ir = Bench::finished_in(builder, root, code.locals.clone(), code.statements.clone());
        Size::of(&ir, &code.statements);
        Ok(TangentPass { ir, code })
    }

    /// The locals after the block at `v(a) = x`.
    pub(crate) fn locals_at(&self, x: f64) -> Vec<Value> {
        self.locals_at_point(Bench::at(x))
    }

    /// The locals after the block at `point`.
    pub(crate) fn locals_at_point(&self, point: EvaluationPoint) -> Vec<Value> {
        Machine::new(&self.ir, point).locals_after(&self.code.statements, self.code.locals.len())
    }

    /// How many times each function of `names` runs in the block at `v(a) = x`.
    pub(crate) fn calls<const N: usize>(&self, x: f64, names: [&str; N]) -> [usize; N] {
        let machine = Machine::new(&self.ir, Bench::at(x));
        machine.locals_after(&self.code.statements, self.code.locals.len());
        names.map(|name| machine.calls_of(name))
    }

    /// How many choices the block holds.
    pub(crate) fn choices(&self) -> usize {
        self.ir.expressions().filter(|expression| matches!(expression, Expression::If { .. })).count()
    }

    /// The size of the block.
    fn size(&self) -> Size {
        Size::of(&self.ir, &self.code.statements)
    }

    /// The program `build` writes with, after it, `let y = value; let g = ddx(.. ddx(y, v1) .., vn);` for the variables given,
    /// innermost first. The locals `y` and `g` follow those of the program: the index of `y` is the second half.
    pub(crate) fn derivatives(variables: &[Variable], build: impl Fn(&mut IrBuilder) -> Program) -> (TangentPass, usize) {
        Self::derivatives_or_refusal(variables, build).expect("differentiable")
    }

    /// [`TangentPass::derivatives`], or why the pass refuses the program.
    pub(crate) fn derivatives_or_refusal(variables: &[Variable], build: impl Fn(&mut IrBuilder) -> Program) -> Result<(TangentPass, usize), NotDifferentiable> {
        let mut at = 0;
        let pass = Self::run(|b| {
            let mut program = build(b);
            at = program.locals.len();
            let value_type = b.expression_type(program.value).cloned().expect("the value is in the builder");
            let mut s = Writer::new(b);
            let bind = s.bind(at as u32, program.value);
            let mut value = s.local(at as u32, value_type.clone());
            for variable in variables {
                value = s.add(Expression::Ddx { value, variable: *variable }, value_type.clone());
            }
            let name = s.bind(at as u32 + 1, value);
            program.statements.extend([bind, name]);
            program.locals.extend([Program::local("y", value_type.clone(), false), Program::local("g", value_type, false)]);
            (program.locals, program.statements)
        })?;
        Ok((pass, at))
    }

    /// The program `build` writes with, after it, `let y = value;` and one `let g = ddx(.. ddx(y, v1) .., vn);` for each row of
    /// `rows`. The locals follow those of the program: the index of `y` is the second half.
    pub(crate) fn gradient(rows: &[&[Variable]], build: impl Fn(&mut IrBuilder) -> Program) -> (TangentPass, usize) {
        let mut at = 0;
        let pass = Self::run(|b| {
            let mut program = build(b);
            at = program.locals.len();
            let mut s = Writer::new(b);
            program.statements.push(s.bind(at as u32, program.value));
            program.locals.push(Program::local("y", ValueType::F64, false));
            for (row, variables) in rows.iter().enumerate() {
                let y = s.local(at as u32, ValueType::F64);
                let value = variables.iter().fold(y, |value, variable| s.add(Expression::Ddx { value, variable: *variable }, ValueType::F64));
                program.statements.push(s.bind((at + 1 + row) as u32, value));
                program.locals.push(Program::local("g", ValueType::F64, false));
            }
            (program.locals, program.statements)
        })
        .expect("differentiable");
        (pass, at)
    }

    /// `ddx(value, v(a))` of the program `build` writes, at `v(a) = x`.
    pub(crate) fn derivative(x: f64, build: impl Fn(&mut IrBuilder) -> Program) -> Value {
        Self::nth(1, x, build).1
    }

    /// The value of the program and its derivative of order `order` against `v(a)`, at `v(a) = x`.
    fn nth(order: usize, x: f64, build: impl Fn(&mut IrBuilder) -> Program) -> (Value, Value) {
        let (pass, at) = Self::derivatives(&vec![Self::OWN; order], build);
        let locals = pass.locals_at(x);
        (locals[at].clone(), locals[at + 1].clone())
    }

    /// The value of the program `build` writes at `v(a) = x`, no pass run.
    pub(crate) fn plain(x: f64, build: impl Fn(&mut IrBuilder) -> Program) -> Value {
        let mut builder = IrBuilder::new();
        let program = build(&mut builder);
        let at = program.locals.len();
        let value_type = builder.expression_type(program.value).cloned().expect("the value is in the builder");
        let mut s = Writer::new(&mut builder);
        let bind = s.bind(at as u32, program.value);
        let root = s.real(0.0);
        let locals: Vec<Local> = program.locals.into_iter().chain([Program::local("y", value_type, false)]).collect();
        let statements: Vec<StatementId> = program.statements.into_iter().chain([bind]).collect();
        let ir = Bench::finished_in(builder, root, locals.clone(), statements.clone());
        Machine::new(&ir, Bench::at(x)).locals_after(&statements, locals.len())[at].clone()
    }

    /// Holds the first and the second derivative of the `f64` program `build` writes to `first` and `second`, to the central
    /// differences of the value and of the first derivative, and its value to that of the block before the pass.
    pub(crate) fn agrees(row: &str, x: f64, [first, second]: [f64; 2], build: impl Fn(&mut IrBuilder) -> Program) {
        let plain = Self::plain(x, &build);
        let step = 1e-6;
        let (value, slope) = Self::nth(1, x, &build);
        assert_eq!(value, plain, "{row}: the pass keeps the value");
        slope.assert_close(&Value::Real(first), 1e-12, row);
        let difference = (Self::plain(x + step, &build).real() - Self::plain(x - step, &build).real()) / (2.0 * step);
        slope.assert_close(&Value::Real(difference), 1e-7, row);
        let (value, curvature) = Self::nth(2, x, &build);
        assert_eq!(value, plain, "{row}: the pass keeps the value");
        curvature.assert_close(&Value::Real(second), 1e-12, row);
        let slope_at = |x: f64| Self::nth(1, x, &build).1.real();
        curvature.assert_close(&Value::Real((slope_at(x + step) - slope_at(x - step)) / (2.0 * step)), 1e-6, row);
    }

    /// The form a refused block names.
    fn refusal(write: impl FnOnce(&mut IrBuilder) -> (Vec<Local>, Vec<StatementId>)) -> &'static str {
        match Self::run(write) {
            Ok(pass) => panic!("not refused:\n{}", pass.ir),
            Err(refused) => refused.form,
        }
    }
}

/// The chains whose growth is counted: `x_i = x_{i-1} * x_{i-1} + x_{i-1}`, 5 expressions and one statement a link.
struct Chain;

impl Chain {
    /// `held * held + held` of the local `held`.
    fn link(s: &mut Writer<'_>, held: u32) -> ExpressionId {
        let (a, b, c) = (s.local(held, ValueType::F64), s.local(held, ValueType::F64), s.local(held, ValueType::F64));
        let product = s.binary(BinaryOp::Mul, a, b);
        s.binary(BinaryOp::Add, product, c)
    }

    /// `links` links from `v(a)`, written after the locals `locals` into `statements`; the last local.
    fn write(s: &mut Writer<'_>, links: usize, locals: &mut Vec<Local>, statements: &mut Vec<StatementId>) -> u32 {
        let first = s.variable();
        let mut held = locals.len() as u32;
        locals.push(Program::local("x", ValueType::F64, false));
        statements.push(s.bind(held, first));
        for _ in 0..links {
            let next = Self::link(s, held);
            held = locals.len() as u32;
            locals.push(Program::local("x", ValueType::F64, false));
            statements.push(s.bind(held, next));
        }
        held
    }

    /// The pass over a chain of `links` links and `count` times `let g = ddx(x_n, v(a));`.
    fn differentiated(links: usize, count: usize) -> TangentPass {
        TangentPass::run(|b| {
            let mut s = Writer::new(b);
            let (mut locals, mut statements) = (Vec::new(), Vec::new());
            let last = Self::write(&mut s, links, &mut locals, &mut statements);
            for _ in 0..count {
                let value = s.local(last, ValueType::F64);
                let slope = s.add(Expression::Ddx { value, variable: TangentPass::OWN }, ValueType::F64);
                statements.push(s.bind(locals.len() as u32, slope));
                locals.push(Program::local("g", ValueType::F64, false));
            }
            (locals, statements)
        })
        .expect("differentiable")
    }

    /// The program of `links` assignments `y = y * y + y;`.
    fn reassigned(b: &mut IrBuilder, links: usize) -> Program {
        let mut s = Writer::new(b);
        let first = s.variable();
        let mut statements = vec![s.bind(0, first)];
        for _ in 0..links {
            let next = Self::link(&mut s, 0);
            statements.push(s.assign(0, vec![], None, next));
        }
        let value = s.local(0, ValueType::F64);
        Program { locals: vec![Program::local("y", ValueType::F64, true)], statements, value }
    }
}

#[test]
fn a_chain_gains_one_tangent_statement_a_link() {
    let [short, long] = [20, 40].map(|links| Chain::differentiated(links, 1));
    assert_eq!((long.code.tangent_statements, short.code.tangent_statements), (41, 21), "one a link, and that of `x_0 = v(a)`");
    let [short, long] = [short.size(), long.size()];
    assert_eq!(long.statements - short.statements, 40, "a link and its tangent");
    assert_eq!(long.expressions - short.expressions, 280, "5 expressions a link and 9 in its tangent");
}

#[test]
fn k_ddx_of_one_leaf_share_the_tangents() {
    let size = |links, count| Chain::differentiated(links, count).size().expressions as i64;
    assert_eq!(size(40, 8) - size(40, 4) - size(20, 8) + size(20, 4), 0);
    let statements = |links, count| Chain::differentiated(links, count).code.tangent_statements;
    assert_eq!(statements(40, 8), statements(40, 1), "the tangents are written once for the variable");
}

#[test]
fn a_let_no_ddx_reads_gains_no_tangent() {
    let links = 12;
    let pass = TangentPass::run(|b| {
        let mut s = Writer::new(b);
        let (mut locals, mut statements) = (Vec::new(), Vec::new());
        let read = Chain::write(&mut s, links, &mut locals, &mut statements);
        Chain::write(&mut s, links, &mut locals, &mut statements);
        let value = s.local(read, ValueType::F64);
        let slope = s.add(Expression::Ddx { value, variable: TangentPass::OWN }, ValueType::F64);
        statements.push(s.bind(locals.len() as u32, slope));
        locals.push(Program::local("g", ValueType::F64, false));
        (locals, statements)
    })
    .expect("differentiable");
    assert_eq!(pass.code.tangent_statements, links + 1, "those of the chain read, and of its head");
    assert_eq!(pass.size().statements, 3 * (links + 1) + 1);
}

#[test]
fn a_reassigned_local_costs_one_tangent_per_assignment() {
    let pass = |links| TangentPass::derivatives(&[TangentPass::OWN], |b| Chain::reassigned(b, links)).0;
    let (short, long) = (pass(20), pass(40));
    assert_eq!(long.code.tangent_statements - short.code.tangent_statements, 20);
    assert_eq!(long.size().expressions - short.size().expressions, 280);
    assert_eq!(long.size().statements - short.size().statements, 40);
}

#[test]
fn a_second_derivative_is_the_tangent_of_the_tangent() {
    // `x_2` of the chain from `x`: `u = x² + x`, `y = u² + u`; `y' = (2u + 1) u'`, `y'' = 2 u'² + (2u + 1) 2`
    let x = 0.7f64;
    let (u, du) = (x * x + x, 2.0 * x + 1.0);
    TangentPass::agrees("two links", x, [(2.0 * u + 1.0) * du, 2.0 * du * du + (2.0 * u + 1.0) * 2.0], |b| Chain::reassigned(b, 2));
    // the size is linear in the links whatever the order, for `let`s and for assignments
    for order in [2, 3] {
        let size = |links| TangentPass::derivatives(&vec![TangentPass::OWN; order], |b| Chain::reassigned(b, links)).0.size();
        let [a, b, c] = [10, 20, 30].map(size);
        assert_eq!((c.statements - b.statements, c.expressions - b.expressions), (b.statements - a.statements, b.expressions - a.expressions), "order {order}");
    }
}

#[test]
fn a_statement_form_has_its_closed_derivatives() {
    type Make = fn(&mut Writer<'_>, &Types) -> FunctionId;
    let rows: Vec<(&str, Make, f64, [f64; 2])> = vec![
        ("a while", |s, _| Bodies::power(s), 0.7, [3.0 * 0.49, 6.0 * 0.7]),
        ("a loop and a break with a value", |s, _| Bodies::grow(s), 1.5, [8.0 * 1.5f64.powi(3), 24.0 * 1.5f64.powi(2)]),
        ("a for and a continue", |s, _| Bodies::skip(s), 0.7, [6.0 * 0.7, 6.0]),
        ("a pattern let", |s, _| Bodies::unpack(s), 0.7, [3.0 * 0.49, 6.0 * 0.7]),
        ("an if let, Some", Bodies::maybe, 0.7, [3.0 * 0.49, 6.0 * 0.7]),
        ("an if let, None", Bodies::maybe, -0.7, [0.0, 0.0]),
        ("a field assignment", Bodies::fields, 0.7, [5.0 * (2.0 * 0.7 + 1.0), 10.0]),
        ("an element assignment", |s, _| Bodies::elements(s), 0.7, [3.0 * 0.49, 6.0 * 0.7]),
    ];
    for (row, make, x, closed) in rows {
        TangentPass::agrees(row, x, closed, |b| Program::of_body(b, make));
        // the same body as a function: its tangent function, then the tangent function of that
        TangentPass::agrees(row, x, closed, |b| {
            let types = Types::new(b);
            let mut s = Writer::new(b);
            let function = make(&mut s, &types);
            let argument = s.variable();
            Program { locals: vec![], statements: vec![], value: s.call(function, vec![argument], ValueType::F64) }
        });
    }
}

/// The loop of the growth diagnosis (A4): `let mut w = v(a); for k in 0..n { if w > 90.0 { break; } w = w * 1.5; }`, and the one
/// with a second exit a pass, `if w < -90.0 { break; }`.
struct Exits;

impl Exits {
    /// `if w op bound { break; }`.
    fn exit(s: &mut Writer<'_>, operator: BinaryOp, bound: f64) -> StatementId {
        let (w, bound) = (s.local(0, ValueType::F64), s.real(bound));
        let over = s.binary(operator, w, bound);
        let leave = s.add(Expression::Break(None), ValueType::Unit);
        let unit = s.add(Expression::Unit, ValueType::Unit);
        let test = s.add(Expression::If { condition: over, then: leave, otherwise: unit }, ValueType::Unit);
        s.builder.statement(Statement::Expression(test))
    }

    /// `w = w * 1.5;`.
    fn step(s: &mut Writer<'_>) -> StatementId {
        let (w, factor) = (s.local(0, ValueType::F64), s.real(1.5));
        let grown = s.binary(BinaryOp::Mul, w, factor);
        s.assign(0, vec![], None, grown)
    }

    /// The loop as it is written, of `passes` passes.
    fn residual(b: &mut IrBuilder, passes: usize, exits: usize) -> Program {
        let mut s = Writer::new(b);
        let first = s.variable();
        let bind = s.bind(0, first);
        let mut body = vec![Self::exit(&mut s, BinaryOp::GreaterThan, 90.0)];
        if exits == 2 {
            body.push(Self::exit(&mut s, BinaryOp::LessThan, -90.0));
        }
        body.push(Self::step(&mut s));
        let (low, high) = (s.integer(0), s.integer(passes as i128));
        let looped = s.add(Expression::ForRange { local: 1, low, high, inclusive: false, reverse: false, body }, ValueType::Unit);
        let run = s.builder.statement(Statement::Expression(looped));
        let value = s.local(0, ValueType::F64);
        Program { locals: Self::locals(), statements: vec![bind, run], value }
    }

    /// The loop unrolled, each pass in the arm of the `if`s before it that did not leave: `if w > 90 { } else { w = ..; <next> }`.
    fn unrolled(b: &mut IrBuilder, passes: usize, exits: usize) -> Program {
        let mut s = Writer::new(b);
        let first = s.variable();
        let bind = s.bind(0, first);
        let mut inner: Vec<StatementId> = Vec::new();
        for _ in 0..passes {
            let mut statements = vec![Self::step(&mut s)];
            statements.append(&mut inner);
            for (operator, bound) in [(BinaryOp::GreaterThan, 90.0), (BinaryOp::LessThan, -90.0)].into_iter().take(exits) {
                let (w, bound) = (s.local(0, ValueType::F64), s.real(bound));
                let over = s.binary(operator, w, bound);
                let left = s.add(Expression::Unit, ValueType::Unit);
                let next = s.block(statements, None, ValueType::Unit);
                let test = s.add(Expression::If { condition: over, then: left, otherwise: next }, ValueType::Unit);
                statements = vec![s.builder.statement(Statement::Expression(test))];
            }
            inner = statements;
        }
        let value = s.local(0, ValueType::F64);
        let statements = std::iter::once(bind).chain(inner).collect();
        Program { locals: Self::locals(), statements, value }
    }

    /// The locals `w` and `k`.
    fn locals() -> Vec<Local> {
        vec![Program::local("w", ValueType::F64, true), Program::local("k", ValueType::Integer(32), false)]
    }
}

#[test]
fn a_loop_with_exits_is_differentiated_in_linear_size() {
    type Write = fn(&mut IrBuilder, usize, usize) -> Program;
    for exits in [1, 2] {
        for (row, write) in [("residual", Exits::residual as Write), ("unrolled", Exits::unrolled as Write)] {
            for passes in [8, 10] {
                // 1.5^k v until it passes 90: from 10 it does after 6 passes (113.9), from 0.5 never within 10
                TangentPass::agrees(&format!("{row}, {exits} exits, {passes} passes, left"), 10.0, [1.5f64.powi(6), 0.0], |b| write(b, passes, exits));
                TangentPass::agrees(&format!("{row}, {exits} exits, {passes} passes, ran out"), 0.5, [1.5f64.powi(passes as i32), 0.0], |b| write(b, passes, exits));
            }
            let size = |passes| TangentPass::derivatives(&[TangentPass::OWN], |b| write(b, passes, exits)).0;
            let [four, eight, sixteen] = [4, 8, 16].map(size);
            let tangents = |pass: &TangentPass| pass.code.tangent_statements;
            let (first, second) = (eight.size().expressions - four.size().expressions, sixteen.size().expressions - eight.size().expressions);
            assert_eq!(second, 2 * first, "{row}, {exits} exits: linear in the passes");
            let added = if row == "residual" { 0 } else { 8 };
            assert_eq!(tangents(&sixteen) - tangents(&eight), added, "{row}, {exits} exits: one tangent statement an assignment");
        }
    }
}

#[test]
fn a_chain_of_choices_does_not_fork() {
    // n × `y = if y > 0.5 { y * 2.0 } else { y };`, and the same as statements
    let choices = |b: &mut IrBuilder, links: usize| {
        let mut s = Writer::new(b);
        let first = s.variable();
        let mut statements = vec![s.bind(0, first)];
        for _ in 0..links {
            let (y, half, z, two, w) = (s.local(0, ValueType::F64), s.real(0.5), s.local(0, ValueType::F64), s.real(2.0), s.local(0, ValueType::F64));
            let (over, doubled) = (s.binary(BinaryOp::GreaterThan, y, half), s.binary(BinaryOp::Mul, z, two));
            let next = s.choice(over, doubled, w);
            statements.push(s.assign(0, vec![], None, next));
        }
        let value = s.local(0, ValueType::F64);
        Program { locals: vec![Program::local("y", ValueType::F64, true)], statements, value }
    };
    TangentPass::agrees("doubled from 0.7", 0.7, [1024.0, 0.0], |b| choices(b, 10));
    TangentPass::agrees("kept at 0.3", 0.3, [1.0, 0.0], |b| choices(b, 10));
    let size = |links| TangentPass::derivatives(&[TangentPass::OWN], |b| choices(b, links)).0.size().expressions;
    assert_eq!(size(40) - size(20), size(20) - size(0));
}

/// The value rules, each a program of the variable alone.
struct Rules;

impl Rules {
    /// `v(a) * v(a) + 1`, a value that is no leaf.
    fn inner(s: &mut Writer<'_>) -> ExpressionId {
        let (a, b, one) = (s.variable(), s.variable(), s.real(1.0));
        let square = s.binary(BinaryOp::Mul, a, b);
        s.binary(BinaryOp::Add, square, one)
    }

    /// The program of the value `write` gives.
    fn program(b: &mut IrBuilder, write: impl Fn(&mut Writer<'_>) -> ExpressionId) -> Program {
        let value = write(&mut Writer::new(b));
        Program { locals: vec![], statements: vec![], value }
    }
}

#[test]
fn a_value_a_rule_reads_again_is_computed_once() {
    let x = 0.7f64;
    let (u, du) = (x * x + 1.0, 2.0 * x);
    TangentPass::agrees("exp(u)", x, [u.exp() * du, u.exp() * (du * du + 2.0)], |b| {
        Rules::program(b, |s| {
            let u = Rules::inner(s);
            s.add(Expression::Method { method: piperine_ir::ValueMethod::Exp, receiver: u, arguments: vec![] }, ValueType::F64)
        })
    });
    TangentPass::agrees("ln(u)", x, [du / u, 2.0 / u - du * du / (u * u)], |b| {
        Rules::program(b, |s| {
            let u = Rules::inner(s);
            s.add(Expression::Method { method: piperine_ir::ValueMethod::Ln, receiver: u, arguments: vec![] }, ValueType::F64)
        })
    });
    TangentPass::agrees("u / u²", x, [-du / (u * u), 2.0 * du * du / (u * u * u) - 2.0 / (u * u)], |b| {
        Rules::program(b, |s| {
            let (top, left, right) = (Rules::inner(s), Rules::inner(s), Rules::inner(s));
            let square = s.binary(BinaryOp::Mul, left, right);
            s.binary(BinaryOp::Div, top, square)
        })
    });
    TangentPass::agrees("tanh(u)", x, [(1.0 - u.tanh().powi(2)) * du, (1.0 - u.tanh().powi(2)) * (2.0 - 2.0 * u.tanh() * du * du)], |b| {
        Rules::program(b, |s| {
            let u = Rules::inner(s);
            s.add(Expression::Method { method: ValueMethod::Tanh, receiver: u, arguments: vec![] }, ValueType::F64)
        })
    });
    // `exp(exp(.. x ..))`: each level is bound, so the tangent of `n` levels has `n` products
    let nested = |levels: usize| {
        TangentPass::derivatives(&[TangentPass::OWN], |b| {
            Rules::program(b, |s| {
                let mut value = s.variable();
                for _ in 0..levels {
                    value = s.add(Expression::Method { method: piperine_ir::ValueMethod::Exp, receiver: value, arguments: vec![] }, ValueType::F64);
                }
                value
            })
        })
        .0
        .size()
        .expressions
    };
    assert_eq!(nested(40) - nested(20), nested(60) - nested(40), "linear in the depth of an expression");
}

#[test]
fn a_mixed_derivative_is_the_same_in_both_orders() {
    // f = v(a)² v(b) + exp(v(a) v(b)): f_ab = 2a + (1 + ab) exp(ab), at a = 0.7, b = 0.3
    let build = |b: &mut IrBuilder| {
        Rules::program(b, |s| {
            let other = |s: &mut Writer<'_>| s.add(Expression::Probe { plus: Terminal::Node(1), minus: Terminal::Ground }, ValueType::F64);
            let (a, a2, b1) = (s.variable(), s.variable(), other(s));
            let square = s.binary(BinaryOp::Mul, a, a2);
            let first = s.binary(BinaryOp::Mul, square, b1);
            let (a, b1) = (s.variable(), other(s));
            let product = s.binary(BinaryOp::Mul, a, b1);
            let exponential = s.add(Expression::Method { method: piperine_ir::ValueMethod::Exp, receiver: product, arguments: vec![] }, ValueType::F64);
            s.binary(BinaryOp::Add, first, exponential)
        })
    };
    let (a, b) = (0.7f64, 0.3f64);
    let e = (a * b).exp();
    let (own, other) = (TangentPass::OWN, TangentPass::OTHER);
    let rows: [(&[Variable], f64); 5] = [
        (&[other], a * a + a * e),
        (&[own, other], 2.0 * a + (1.0 + a * b) * e),
        (&[other, own], 2.0 * a + (1.0 + a * b) * e),
        // f_aab = 2 + (2b + ab²) exp(ab)
        (&[own, other, own], 2.0 + (2.0 * b + a * b * b) * e),
        // f_aabb = (2 + 4ab + a²b²) exp(ab)
        (&[own, other, own, other], (2.0 + 4.0 * a * b + a * a * b * b) * e),
    ];
    for (variables, closed) in rows {
        let (pass, at) = TangentPass::derivatives(variables, build);
        pass.locals_at(a)[at + 1].assert_close(&Value::Real(closed), 1e-12, &format!("{variables:?}"));
    }
}

#[test]
fn a_name_that_holds_a_ddx_is_differentiated() {
    // `let g = ddx(x³); let h = g * x; let q = ddx(h);`: h = 3x³, q = 9x²; the assignment form reads its own result
    let x = 0.7f64;
    let pass = TangentPass::run(|b| {
        let mut s = Writer::new(b);
        let (x1, x2, x3) = (s.variable(), s.variable(), s.variable());
        let square = s.binary(BinaryOp::Mul, x1, x2);
        let cube = s.binary(BinaryOp::Mul, square, x3);
        let g = s.add(Expression::Ddx { value: cube, variable: TangentPass::OWN }, ValueType::F64);
        let bind_g = s.bind(0, g);
        let (g, x4) = (s.local(0, ValueType::F64), s.variable());
        let h = s.binary(BinaryOp::Mul, g, x4);
        let bind_h = s.bind(1, h);
        let h = s.local(1, ValueType::F64);
        let q = s.add(Expression::Ddx { value: h, variable: TangentPass::OWN }, ValueType::F64);
        let bind_q = s.bind(2, q);
        (["g", "h", "q"].map(|name| Program::local(name, ValueType::F64, false)).to_vec(), vec![bind_g, bind_h, bind_q])
    })
    .expect("differentiable");
    let locals = pass.locals_at(x);
    locals[0].assert_close(&Value::Real(3.0 * x * x), 1e-12, "g");
    locals[1].assert_close(&Value::Real(3.0 * x * x * x), 1e-12, "h");
    locals[2].assert_close(&Value::Real(9.0 * x * x), 1e-12, "q");
    // `y = x⁴; y = ddx(y) * x; y = ddx(y) * x; y = ddx(y);`: 4x⁴, 16x⁴, 64x³
    let pass = TangentPass::run(|b| {
        let mut s = Writer::new(b);
        let factors = [s.variable(), s.variable(), s.variable(), s.variable()];
        let power = factors.into_iter().reduce(|left, right| s.binary(BinaryOp::Mul, left, right)).expect("four factors");
        let mut statements = vec![s.bind(0, power)];
        for scaled in [true, true, false] {
            let y = s.local(0, ValueType::F64);
            let mut next = s.add(Expression::Ddx { value: y, variable: TangentPass::OWN }, ValueType::F64);
            if scaled {
                let x = s.variable();
                next = s.binary(BinaryOp::Mul, next, x);
            }
            statements.push(s.assign(0, vec![], None, next));
        }
        (vec![Program::local("y", ValueType::F64, true)], statements)
    })
    .expect("differentiable");
    pass.locals_at(x)[0].assert_close(&Value::Real(64.0 * x.powi(3)), 1e-12, "y");
}

#[test]
fn a_ddx_is_resolved_wherever_it_stands() {
    let x = 0.7f64;
    // in a condition, in the arm of an `if`, in an addend, in an index, inside a loop that reads the tangent of what it carries:
    // `let mut y = v(a); let mut t = 0.0; for i in 0..3 { y = y * y; if ddx(y) > 0.5 { t = t + ddx(y); } } <contribute ddx(t)>`
    // y = x², x⁴, x⁸ with slopes 1.4, 1.372, 0.6588
    let slope = |s: &mut Writer<'_>, local: u32| {
        let value = s.local(local, ValueType::F64);
        s.add(Expression::Ddx { value, variable: TangentPass::OWN }, ValueType::F64)
    };
    let pass = TangentPass::run(|b| {
        let mut s = Writer::new(b);
        let (first, zero) = (s.variable(), s.real(0.0));
        let (bind_y, bind_t) = (s.bind(0, first), s.bind(1, zero));
        let (y1, y2) = (s.local(0, ValueType::F64), s.local(0, ValueType::F64));
        let square = s.binary(BinaryOp::Mul, y1, y2);
        let step = s.assign(0, vec![], None, square);
        let (dy, half) = (slope(&mut s, 0), s.real(0.5));
        let steep = s.binary(BinaryOp::GreaterThan, dy, half);
        let dy = slope(&mut s, 0);
        let add = s.assign(1, vec![], Some(BinaryOp::Add), dy);
        let (then, unit) = (s.block(vec![add], None, ValueType::Unit), s.add(Expression::Unit, ValueType::Unit));
        let test = s.add(Expression::If { condition: steep, then, otherwise: unit }, ValueType::Unit);
        let test = s.builder.statement(Statement::Expression(test));
        let (low, high) = (s.integer(0), s.integer(3));
        let looped = s.add(Expression::ForRange { local: 2, low, high, inclusive: false, reverse: false, body: vec![step, test] }, ValueType::Unit);
        let run = s.builder.statement(Statement::Expression(looped));
        let curvature = slope(&mut s, 1);
        let contribute = Operators::contribute(s.builder, curvature);
        let again = slope(&mut s, 1);
        let bind_q = s.bind(3, again);
        let locals = vec![Program::local("y", ValueType::F64, true), Program::local("t", ValueType::F64, true), Program::local("i", ValueType::Integer(32), false), Program::local("q", ValueType::F64, false)];
        (locals, vec![bind_y, bind_t, run, contribute, bind_q])
    })
    .expect("differentiable");
    let locals = pass.locals_at(x);
    locals[1].assert_close(&Value::Real(2.0 * x + 4.0 * x.powi(3) + 8.0 * x.powi(7)), 1e-12, "t");
    locals[3].assert_close(&Value::Real(2.0 + 12.0 * x.powi(2) + 56.0 * x.powi(6)), 1e-12, "ddx(t)");
}

#[test]
fn a_ddx_of_its_own_result_in_a_loop_is_refused() {
    // `for i in 0..3 { y = ddx(y) * v(a); }`: the order of the first `y` is the number of iterations
    let refused = TangentPass::refusal(|b| {
        let mut s = Writer::new(b);
        let first = s.variable();
        let bind = s.bind(0, first);
        let y = s.local(0, ValueType::F64);
        let (slope, x) = (s.add(Expression::Ddx { value: y, variable: TangentPass::OWN }, ValueType::F64), s.variable());
        let next = s.binary(BinaryOp::Mul, slope, x);
        let step = s.assign(0, vec![], None, next);
        let (low, high) = (s.integer(0), s.integer(3));
        let looped = s.add(Expression::ForRange { local: 1, low, high, inclusive: false, reverse: false, body: vec![step] }, ValueType::Unit);
        let run = s.builder.statement(Statement::Expression(looped));
        (vec![Program::local("y", ValueType::F64, true), Program::local("i", ValueType::Integer(32), false)], vec![bind, run])
    });
    assert_eq!(refused, Differentiation::UNBOUNDED_ORDER);
}

#[test]
fn a_ddx_in_a_closure_of_the_ir_is_refused() {
    let function_type = ValueType::Fn(vec![ValueType::F64], Box::new(ValueType::F64));
    let refused = TangentPass::refusal(|b| {
        let mut s = Writer::new(b);
        let value = s.local(1, ValueType::F64);
        let body = s.add(Expression::Ddx { value, variable: TangentPass::OWN }, ValueType::F64);
        let closure = s.add(Expression::Closure { params: vec![1], body }, function_type.clone());
        let bind = s.bind(0, closure);
        (vec![Program::local("f", function_type.clone(), false), Program::local("x", ValueType::F64, false)], vec![bind])
    });
    assert_eq!(refused, Differentiation::DDX_IN_A_CLOSURE);
}

#[test]
fn a_callee_the_run_chooses_takes_an_argument_that_moves_only_when_a_closure_is_among_its_leaves() {
    // §14.2.3, the refusal of a call: `(if v(a) > 0 { |x| x * k } else { |x| x * x })(v(a))`, a choice whose leaves are closures, is
    // dispatched to them; the same choice between two named functions is a `fn` pointer
    let function_type = ValueType::Fn(vec![ValueType::F64], Box::new(ValueType::F64));
    let chosen = |b: &mut IrBuilder, moves: bool, is_named: bool| {
        let Captured { mut locals, mut prefix } = Captured::new(b);
        let mut s = Writer::new(b);
        let (p, q) = (s.local(3, ValueType::F64), s.local(3, ValueType::F64));
        let square = s.binary(BinaryOp::Mul, p, q);
        let squared = s.add(Expression::Closure { params: vec![3], body: square }, function_type.clone());
        let (x, zero, scaled) = (s.variable(), s.real(0.0), s.local(1, function_type.clone()));
        let positive = s.binary(BinaryOp::GreaterThan, x, zero);
        let [left, right] = [(); 2].map(|()| s.local(0, ValueType::F64));
        let doubled = s.binary(BinaryOp::Add, left, right);
        let function = s.function("doubled", &[("x", ValueType::F64)], &[], ValueType::F64, doubled);
        let [first, second] = [(); 2].map(|()| s.add(Expression::FunctionRef(function), function_type.clone()));
        let callee = if is_named { s.choice(positive, first, second) } else { s.choice(positive, scaled, squared) };
        prefix.push(s.bind(4, callee));
        locals.extend([Program::local("z", ValueType::F64, false), Program::local("g", function_type.clone(), false)]);
        let callee = s.local(4, function_type.clone());
        let argument = if moves { s.variable() } else { s.real(2.0) };
        let value = s.add(Expression::CallValue { callee, arguments: vec![argument] }, ValueType::F64);
        Program { locals, statements: prefix, value }
    };
    let refused = TangentPass::refusal(|b| {
        let mut program = chosen(b, true, true);
        let mut s = Writer::new(b);
        let slope = s.add(Expression::Ddx { value: program.value, variable: TangentPass::OWN }, ValueType::F64);
        program.statements.push(s.bind(5, slope));
        program.locals.push(Program::local("g", ValueType::F64, false));
        (program.locals, program.statements)
    });
    assert_eq!(refused, Differentiation::FN_POINTER_CALL);
    // held, the call carries the tangent of what the leaf captured: `2 · 3v` above 0, `4` below
    TangentPass::agrees("the leaf that captured", 0.7, [6.0, 0.0], |b| chosen(b, false, false));
    TangentPass::agrees("the leaf that did not", -0.7, [0.0, 0.0], |b| chosen(b, false, false));
    // given `v`, which moves, `3 v^2` above 0 and `v^2` below: `6 v` and 6, `2 v` and 2
    TangentPass::agrees("the leaf that captured, moving", 0.7, [4.2, 6.0], |b| chosen(b, true, false));
    TangentPass::agrees("the leaf that did not, moving", -0.7, [-1.4, 2.0], |b| chosen(b, true, false));
}

#[test]
fn a_function_given_a_closure_is_written_where_it_is_called() {
    // `apply(f, x) = f(f(x)) + x`, `f = |q| q * q * k` with `k = v(a)`: at `u`, `f(f(u)) = k^3 u^4`. With `u = 2 v`, `16 v^7 + 2 v`:
    // `112 v^6 + 2` and `672 v^5`; one copy of `apply` a call, so two calls add
    let function_type = ValueType::Fn(vec![ValueType::F64], Box::new(ValueType::F64));
    let program = |b: &mut IrBuilder| {
        let mut s = Writer::new(b);
        let (f, x) = (s.local(0, function_type.clone()), s.local(1, ValueType::F64));
        let inner = s.add(Expression::CallValue { callee: f, arguments: vec![x] }, ValueType::F64);
        let outer = s.local(0, function_type.clone());
        let twice = s.add(Expression::CallValue { callee: outer, arguments: vec![inner] }, ValueType::F64);
        let x = s.local(1, ValueType::F64);
        let sum = s.binary(BinaryOp::Add, twice, x);
        let apply = s.function("apply", &[("f", function_type.clone()), ("x", ValueType::F64)], &[], ValueType::F64, sum);
        let k = s.variable();
        let bind = s.bind(0, k);
        let (p, q, k) = (s.local(1, ValueType::F64), s.local(1, ValueType::F64), s.local(0, ValueType::F64));
        let square = s.binary(BinaryOp::Mul, p, q);
        let body = s.binary(BinaryOp::Mul, square, k);
        let closure = s.add(Expression::Closure { params: vec![1], body }, function_type.clone());
        let hold = s.bind(2, closure);
        let call = |s: &mut Writer<'_>| {
            let (two, v) = (s.real(2.0), s.variable());
            let argument = s.binary(BinaryOp::Mul, two, v);
            let f = s.local(2, function_type.clone());
            s.add(Expression::Call { function: apply, arguments: vec![f, argument] }, ValueType::F64)
        };
        let (first, second) = (call(&mut s), call(&mut s));
        let value = s.binary(BinaryOp::Add, first, second);
        let locals = vec![Program::local("k", ValueType::F64, false), Program::local("q", ValueType::F64, false), Program::local("f", function_type.clone(), false)];
        Program { locals, statements: vec![bind, hold], value }
    };
    let v: f64 = 0.7;
    // the machine runs a closure over the locals of the code that calls it, so only the code of the pass, where the call is written out, runs
    for (order, derivative) in [(1, 2.0 * (112.0 * v.powi(6) + 2.0)), (2, 2.0 * 672.0 * v.powi(5))] {
        let (value, found) = TangentPass::nth(order, v, program);
        value.assert_close(&Value::Real(2.0 * (16.0 * v.powi(7) + 2.0 * v)), 1e-12, "the value");
        found.assert_close(&Value::Real(derivative), 1e-12, "the derivative");
    }
}

#[test]
fn a_closure_called_on_its_own_result_reads_each_argument_once() {
    // `f(f(v))` with `f = |x| x * k`, `k = 3v`: v (3v)² = 9v³; and `h(h(v))` with `h = |x| x * x`: v⁴
    let x = 0.7f64;
    TangentPass::agrees("f(f(v))", x, [27.0 * x * x, 54.0 * x], |b| {
        let Captured { locals, prefix } = Captured::new(b);
        let argument = Writer::new(b).variable();
        let inner = Captured::call(b, argument);
        Program { locals, statements: prefix, value: Captured::call(b, inner) }
    });
    TangentPass::agrees("h(h(v))", x, [4.0 * x.powi(3), 12.0 * x * x], |b| {
        let function_type = ValueType::Fn(vec![ValueType::F64], Box::new(ValueType::F64));
        let mut s = Writer::new(b);
        let (p, q) = (s.local(1, ValueType::F64), s.local(1, ValueType::F64));
        let square = s.binary(BinaryOp::Mul, p, q);
        let closure = s.add(Expression::Closure { params: vec![1], body: square }, function_type.clone());
        let bind = s.bind(0, closure);
        let mut value = s.variable();
        for _ in 0..2 {
            let callee = s.local(0, function_type.clone());
            value = s.add(Expression::CallValue { callee, arguments: vec![value] }, ValueType::F64);
        }
        Program { locals: vec![Program::local("h", function_type, false), Program::local("x", ValueType::F64, false)], statements: vec![bind], value }
    });
}

#[test]
fn an_operand_that_writes_a_local_runs_after_those_before_it() {
    // `m * { m = m * m; m } + m` with `m = v(a)`: v · v² + v² = v³ + v²
    let x = 0.7f64;
    TangentPass::agrees("an assignment between two reads", x, [3.0 * x * x + 2.0 * x, 6.0 * x + 2.0], |b| {
        let mut s = Writer::new(b);
        let first = s.variable();
        let bind = s.bind(0, first);
        let reads = [(); 5].map(|()| s.local(0, ValueType::F64));
        let square = s.binary(BinaryOp::Mul, reads[0], reads[1]);
        let step = s.assign(0, vec![], None, square);
        let block = s.block(vec![step], Some(reads[2]), ValueType::F64);
        let product = s.binary(BinaryOp::Mul, reads[3], block);
        let value = s.binary(BinaryOp::Add, product, reads[4]);
        Program { locals: vec![Program::local("m", ValueType::F64, true)], statements: vec![bind], value }
    });
}

#[test]
fn a_struct_and_an_array_that_move_in_one_part_keep_the_others() {
    // `ddx(Pair { a: v², n: 3 })` is `Pair { a: 2v, n: 3 }`; an array assigned at an index computed in the run
    let x = 0.7f64;
    let whole = TangentPass::derivative(x, |b| {
        let types = Types::new(b);
        let mut s = Writer::new(b);
        let (p, q, n) = (s.variable(), s.variable(), s.integer(3));
        let square = s.binary(BinaryOp::Mul, p, q);
        let value = s.add(Expression::StructOf { value_type: types.pair, fields: vec![square, n] }, ValueType::Struct(types.pair));
        Program { locals: vec![], statements: vec![], value }
    });
    assert_eq!(whole, Value::Parts(vec![Value::Real(2.0 * x), Value::Integer(3)]));
    // `let mut a = [v, 1.0]; a[i + 0] = a[0] * a[i]; a[i + 0] *= v;` with `i = 1`: [v, v²], slopes [1, 2v]
    let array = ValueType::Array(Box::new(ValueType::F64), 2);
    let slopes = TangentPass::derivative(x, |b| {
        let mut s = Writer::new(b);
        let (first, one) = (s.variable(), s.real(1.0));
        let made = s.add(Expression::Array(vec![first, one]), array.clone());
        let bind_a = s.bind(0, made);
        let index = s.index(1);
        let bind_i = s.bind(1, index);
        let at = |s: &mut Writer<'_>| {
            let (i, zero) = (s.local(1, ValueType::UnsignedInteger(64)), s.index(0));
            s.binary(BinaryOp::Add, i, zero)
        };
        let (held, zero) = (s.local(0, array.clone()), s.index(0));
        let left = s.element(held, zero);
        let (held, i) = (s.local(0, array.clone()), at(&mut s));
        let right = s.element(held, i);
        let product = s.binary(BinaryOp::Mul, left, right);
        let place = at(&mut s);
        let set = s.assign(0, vec![Projection::Index(place)], None, product);
        let (place, factor) = (at(&mut s), s.variable());
        let scale = s.assign(0, vec![Projection::Index(place)], Some(BinaryOp::Mul), factor);
        let value = s.local(0, array.clone());
        Program { locals: vec![Program::local("a", array.clone(), true), Program::local("i", ValueType::UnsignedInteger(64), false)], statements: vec![bind_a, bind_i, set, scale], value }
    });
    slopes.assert_close(&Value::Parts(vec![Value::Real(1.0), Value::Real(2.0 * x)]), 1e-12, "the slopes of the array");
}

#[test]
fn a_limit_is_transparent_and_its_node_stays_one() {
    // `let vd = limit(v(a), f); let i = exp(vd) * vd; ddx(i)`: exp(vd)(1 + vd), read at the limited value, the site once
    let mut builder = IrBuilder::new();
    let mut s = Writer::new(&mut builder);
    let function_type = ValueType::Fn(vec![ValueType::F64], Box::new(ValueType::F64));
    let (x, held) = (s.variable(), s.local(2, ValueType::F64));
    let limiter = s.add(Expression::Closure { params: vec![2], body: held }, function_type);
    let limited = s.add(Expression::Limit { site: 0, unlimited: x, limiter, seed: None }, ValueType::F64);
    let bind_v = s.bind(0, limited);
    let (a, b) = (s.local(0, ValueType::F64), s.local(0, ValueType::F64));
    let exponential = s.add(Expression::Method { method: piperine_ir::ValueMethod::Exp, receiver: a, arguments: vec![] }, ValueType::F64);
    let current = s.binary(BinaryOp::Mul, exponential, b);
    let slope = s.add(Expression::Ddx { value: current, variable: TangentPass::OWN }, ValueType::F64);
    let bind_g = s.bind(1, slope);
    let locals = ["v", "g", "x"].map(|name| Program::local(name, ValueType::F64, false)).to_vec();
    let code = Differentiation::of_block(&mut builder, locals, &[bind_v, bind_g], SignalValues::default()).expect("differentiable");
    let Some(Statement::Let { initial_value, .. }) = builder.statement_kind(code.statements[0]) else { panic!("the first statement is the `let` given") };
    assert_eq!(*initial_value, limited, "the node keeps its place and its id");
    assert!(matches!(builder.expression_kind(limited), Some(Expression::Limit { .. })));
    let Some(Statement::Let { initial_value: tangent, .. }) = builder.statement_kind(code.statements[1]) else { panic!("its tangent stands beside it") };
    assert_eq!(builder.expression_kind(*tangent), Some(&Expression::Real(piperine_ir::IrReal::new(1.0))), "the tangent of `limit(v(a), f)` is that of `v(a)`");
    assert_eq!(code.value, None);
}

#[test]
fn a_value_on_its_own_holds_its_tangent_statements() {
    let x = 0.7f64;
    let mut builder = IrBuilder::new();
    let mut s = Writer::new(&mut builder);
    let u = Rules::inner(&mut s);
    let exponential = s.add(Expression::Method { method: piperine_ir::ValueMethod::Exp, receiver: u, arguments: vec![] }, ValueType::F64);
    let slope = s.add(Expression::Ddx { value: exponential, variable: TangentPass::OWN }, ValueType::F64);
    let code = Differentiation::of_value(&mut builder, vec![], slope, SignalValues::default()).expect("differentiable");
    assert_eq!((code.value, code.statements.len()), (Some(slope), 0), "the value keeps its id and holds its statements");
    let count = code.locals.len();
    let ir = Bench::finished_in(builder, slope, code.locals, vec![]);
    let value = Machine::new(&ir, Bench::at(x)).value_in_block(slope, count);
    value.assert_close(&Value::Real((x * x + 1.0).exp() * 2.0 * x), 1e-12, "exp(v² + 1)'");
}

#[test]
fn a_ddx_left_in_a_finished_ir_is_refused_and_printed() {
    let mut builder = IrBuilder::new();
    let mut s = Writer::new(&mut builder);
    let value = s.variable();
    let left = s.add(Expression::Ddx { value, variable: TangentPass::OWN }, ValueType::F64);
    let ir = Bench::design(builder, left, vec![], vec![]);
    let findings: Vec<String> = ir.check().into_iter().map(|broken| broken.what).collect();
    assert_eq!(findings, ["a `ddx` the tangent pass did not resolve"]);
    let printed = ir.to_string();
    assert!(printed.contains("ddx(probe(a, gnd), probe(a, gnd))"), "{printed}");
}

impl Chain {
    /// The program of a chain of `links` links, its value the last.
    fn program(b: &mut IrBuilder, links: usize) -> Program {
        let mut s = Writer::new(b);
        let (mut locals, mut statements) = (Vec::new(), Vec::new());
        let last = Self::write(&mut s, links, &mut locals, &mut statements);
        Program { locals, statements, value: s.local(last, ValueType::F64) }
    }

    /// `links` times `y = if y > 0.5 { let t = y * y; t * t } else { y };` from `y = v(a)`: an arm that binds a local yields the
    /// pair of its value and its tangent.
    fn of_choices(b: &mut IrBuilder, links: usize) -> Program {
        let mut s = Writer::new(b);
        let mut locals = vec![Program::local("y", ValueType::F64, true)];
        let first = s.variable();
        let mut statements = vec![s.bind(0, first)];
        for link in 0..links {
            let held = 1 + link as u32;
            locals.push(Program::local("t", ValueType::F64, false));
            let [compared, left, right, kept] = [(); 4].map(|()| s.local(0, ValueType::F64));
            let half = s.real(0.5);
            let over = s.binary(BinaryOp::GreaterThan, compared, half);
            let square = s.binary(BinaryOp::Mul, left, right);
            let bind = s.bind(held, square);
            let [left, right] = [(); 2].map(|()| s.local(held, ValueType::F64));
            let fourth = s.binary(BinaryOp::Mul, left, right);
            let arm = s.block(vec![bind], Some(fourth), ValueType::F64);
            let next = s.choice(over, arm, kept);
            statements.push(s.assign(0, vec![], None, next));
        }
        Program { locals, statements, value: s.local(0, ValueType::F64) }
    }
}

/// A block that binds the value of the signal of the node `b` to a local and differentiates a product of its reads.
struct HeldSignal;

impl HeldSignal {
    /// The signal of `b` is held by the first local.
    fn values() -> SignalValues {
        SignalValues { held: [(1, 0)].into(), ..SignalValues::default() }
    }

    /// `let q = v(a) * v(a); let g = ddx(.. ddx(v(b) * v(b), v1) .., vn);`, the first statement last when `late`.
    fn pass(signals: SignalValues, variables: &[Variable], late: bool) -> Result<TangentPass, NotDifferentiable> {
        TangentPass::run_over(signals, |b| {
            let mut s = Writer::new(b);
            let (left, right) = (s.variable(), s.variable());
            let square = s.binary(BinaryOp::Mul, left, right);
            let held = s.bind(0, square);
            let [left, right] = [(); 2].map(|()| s.add(Expression::Probe { plus: Terminal::Node(1), minus: Terminal::Ground }, ValueType::F64));
            let mut value = s.binary(BinaryOp::Mul, left, right);
            for variable in variables {
                value = s.add(Expression::Ddx { value, variable: *variable }, ValueType::F64);
            }
            let derived = s.bind(1, value);
            let statements = if late { vec![derived, held] } else { vec![held, derived] };
            (["q", "g"].map(|name| Program::local(name, ValueType::F64, false)).to_vec(), statements)
        })
    }
}

#[test]
fn a_probe_of_a_signal_moves_as_the_local_that_holds_its_value() {
    // `q = a²` is the value of the node `b`, whose unknown the solver gives (0.3): `d(b²)/da = 2b·2a`, `d²(b²)/da² = 2(2a)² + 2b·2`
    let (a, unknown) = (0.7, 0.3);
    let rows: [(&[Variable], f64); 4] = [
        (&[TangentPass::OWN], 4.0 * unknown * a),
        (&[TangentPass::OWN; 2], 8.0 * a * a + 4.0 * unknown),
        // against the signal itself its unknown is the variable, and its value reads it no more
        (&[TangentPass::OTHER], 2.0 * unknown),
        (&[TangentPass::OTHER; 2], 2.0),
    ];
    for (variables, closed) in rows {
        let pass = HeldSignal::pass(HeldSignal::values(), variables, false).expect("differentiable");
        pass.locals_at(a)[1].assert_close(&Value::Real(closed), 1e-12, &format!("{variables:?}"));
    }
    // a node that holds no signal is constant
    let pass = HeldSignal::pass(SignalValues::default(), &[TangentPass::OWN], false).expect("differentiable");
    pass.locals_at(a)[1].assert_close(&Value::Real(0.0), 0.0, "another probe");
}

#[test]
fn a_signal_read_ahead_of_its_value_is_refused() {
    let refused = HeldSignal::pass(HeldSignal::values(), &[TangentPass::OWN], true).err().expect("refused");
    assert_eq!(refused.form, Differentiation::SIGNAL_NOT_BOUND);
    // the variable needs no value
    let own = HeldSignal::pass(HeldSignal::values(), &[TangentPass::OTHER], true).expect("differentiable");
    own.locals_at(0.7)[1].assert_close(&Value::Real(0.6), 1e-12, "the variable itself");
}

#[test]
fn a_signal_named_as_the_result_of_an_instance_moves_against_itself_alone() {
    // `d(r + b)/dv`, `r` the node `b` under the number 9, a result: against `a` only `b` moves, as `a²`; against `b` both are the variable
    for (variable, closed) in [(TangentPass::OWN, 2.0 * 0.7), (TangentPass::OTHER, 2.0)] {
        let signals = SignalValues { results: [(9, 1)].into(), ..HeldSignal::values() };
        let pass = TangentPass::run_over(signals, |builder| {
            let mut s = Writer::new(builder);
            let (left, right) = (s.variable(), s.variable());
            let square = s.binary(BinaryOp::Mul, left, right);
            let held = s.bind(0, square);
            let [result, own] = [9, 1].map(|node| s.add(Expression::Probe { plus: Terminal::Node(node), minus: Terminal::Ground }, ValueType::F64));
            let value = s.binary(BinaryOp::Add, result, own);
            let derivative = s.add(Expression::Ddx { value, variable }, ValueType::F64);
            let derived = s.bind(1, derivative);
            (["q", "g"].map(|name| Program::local(name, ValueType::F64, false)).to_vec(), vec![held, derived])
        })
        .expect("differentiable");
        pass.locals_at(0.7)[1].assert_close(&Value::Real(closed), 1e-12, &format!("{variable:?}"));
    }
}

#[test]
fn a_third_derivative_costs_a_factor_that_does_not_grow_with_the_block() {
    // statements and expressions of a body of 50 and of 100 statements with its three orders of tangents
    let sizes = |write: fn(&mut IrBuilder, usize) -> Program| {
        [50, 100].map(|links| {
            let size = TangentPass::derivatives(&[TangentPass::OWN; 3], |b| write(b, links)).0.size();
            (size.statements, size.expressions)
        })
    };
    assert_eq!(sizes(Chain::program), [(206, 3154), (406, 6354)]);
    assert_eq!(sizes(Chain::of_choices), [(459, 6609), (909, 13209)]);
}

#[test]
fn a_gradient_costs_the_same_for_each_variable() {
    // `y = if y > 0.5 { let t = y * y; t * t } else { y }` and `y = square(y)`, three times, from the sum of the probes: the pair one
    // variable binds is given one part, or one call, more by each other one, so a gradient is linear in its variables
    let (a, b, ground) = (Terminal::Node(0), Terminal::Node(1), Terminal::Ground);
    let variables: Vec<Variable> = [(a, ground), (b, ground), (a, b), (ground, a), (ground, b), (b, a)].map(|(plus, minus)| Variable::Potential { plus, minus }).to_vec();
    let sum = |s: &mut Writer<'_>| {
        let probes = [(a, ground), (b, ground), (a, b)].map(|(plus, minus)| s.add(Expression::Probe { plus, minus }, ValueType::F64));
        probes.into_iter().reduce(|left, right| s.binary(BinaryOp::Add, left, right)).expect("three probes")
    };
    let choices = |b: &mut IrBuilder| {
        let mut program = Chain::of_choices(b, 3);
        let mut s = Writer::new(b);
        let first = sum(&mut s);
        program.statements[0] = s.bind(0, first);
        program
    };
    let calls = |b: &mut IrBuilder| {
        let mut s = Writer::new(b);
        let clip = Bodies::clip(&mut s);
        let mut value = sum(&mut s);
        for _ in 0..3 {
            value = s.add(Expression::Call { function: clip, arguments: vec![value] }, ValueType::F64);
        }
        Program { locals: vec![], statements: vec![], value }
    };
    let builds: [&dyn Fn(&mut IrBuilder) -> Program; 2] = [&choices, &calls];
    for build in builds {
        let size = |count: usize| {
            let rows: Vec<&[Variable]> = variables[..count].iter().map(std::slice::from_ref).collect();
            TangentPass::gradient(&rows, build).0.size()
        };
        let [two, four, six] = [2, 4, 6].map(size);
        assert_eq!(six.expressions - four.expressions, four.expressions - two.expressions, "{two:?} {four:?} {six:?}");
        assert_eq!(six.statements - four.statements, four.statements - two.statements, "{two:?} {four:?} {six:?}");
    }
}
