//! Scope: the columns of the written partials (`Differentiation::with_partials`): a probe has `1.0` and `-1.0` by the pins of
//! its ends, the result of a `limit` is a read, a value that does not depend on a column gets no tangent statement and no
//! entry, and `ddx` differentiates as it did.

use crate::machine::{Machine, EvaluationPoint, Value};
use crate::tangents::Writer;
use piperine_ir::{BinaryOp, Derives, Differentiation, Expression, ExpressionId, FunctionId, IrBuilder, IrTypeId, Local, ModelTypeKind, PartialCode, Place, ReadColumn, Statement, StatementId, Terminal, TypeData, TypeFieldsForm, ValueMethod, ValueType};
use piperine_ir_fixtures::operators::{OperatorWrites, Operators};

/// A block written by a test, differentiated, in a design.
struct Differentiated {
    ir: piperine_ir::Ir,
    code: PartialCode,
    roots: Vec<ExpressionId>,
}

impl Differentiated {
    /// The block `write` builds over the locals it names, its roots differentiated by `columns`.
    fn of(columns: &[ReadColumn], write: impl FnOnce(&mut IrBuilder) -> (Vec<&'static str>, Vec<Statement>, Vec<ExpressionId>)) -> Differentiated {
        let mut outcome = None;
        let ir = Operators::ir(|builder| {
            let (names, statements, roots) = write(builder);
            let statements: Vec<_> = statements.into_iter().map(|statement| builder.statement(statement)).collect();
            let locals = names.iter().map(|name| Local { name: (*name).into(), value_type: if *name == "i" { ValueType::Integer(32) } else { ValueType::F64 }, mutable: *name == "s" }).collect();
            let code = Differentiation::with_partials(builder, locals, &statements, &roots, columns).expect("differentiable");
            outcome = Some((code.clone(), roots));
            OperatorWrites { analog: code.statements, locals: code.locals, ..OperatorWrites::default() }
        });
        let (code, roots) = outcome.expect("written");
        Differentiated { ir, code, roots }
    }

    /// The tangent of root `root` by `column` at `v(a) = a`, `v(b) = b`; `None` where it has no entry.
    fn partial(&self, root: usize, column: ReadColumn, a: f64, b: f64) -> Option<f64> {
        let machine = Machine::new(&self.ir, EvaluationPoint { abscissa: a, other: b, factor: 3.0, flow: 0.0 });
        let body = self.ir.top().body();
        let locals: Vec<Value> = machine.locals_after(body.analog().expect("a block"), self.code.locals.len());
        self.code.partials.get(&(self.roots[root], column)).map(|tangent| machine.value_with(*tangent, &locals).real())
    }

    fn add(builder: &mut IrBuilder, kind: Expression) -> ExpressionId {
        builder.expression(kind, ValueType::F64, Operators::at())
    }

    fn probe(builder: &mut IrBuilder, plus: u32, minus: Option<u32>) -> ExpressionId {
        Self::add(builder, Expression::Probe { plus: Terminal::Node(plus), minus: minus.map_or(Terminal::Ground, Terminal::Node) })
    }
}

#[test]
fn a_probe_has_one_and_minus_one_by_the_pins_of_its_ends() {
    let columns = [ReadColumn::Node(0), ReadColumn::Node(1)];
    let block = Differentiated::of(&columns, |builder| {
        let between = Differentiated::probe(builder, 0, Some(1));
        let single = Differentiated::probe(builder, 1, None);
        (vec![], vec![], vec![between, single])
    });
    assert_eq!(block.partial(0, ReadColumn::Node(0), 2.0, 5.0), Some(1.0));
    assert_eq!(block.partial(0, ReadColumn::Node(1), 2.0, 5.0), Some(-1.0));
    assert_eq!(block.partial(1, ReadColumn::Node(0), 2.0, 5.0), None);
    assert_eq!(block.partial(1, ReadColumn::Node(1), 2.0, 5.0), Some(1.0));
}

#[test]
fn the_result_of_a_limit_is_a_read() {
    let columns = [ReadColumn::Node(0), ReadColumn::Limit(0)];
    let block = Differentiated::of(&columns, |builder| {
        let unlimited = Differentiated::probe(builder, 0, None);
        let limiter = Differentiated::add(builder, Expression::Real(piperine_ir::IrReal::new(1.0)));
        let limit = Differentiated::add(builder, Expression::Limit { site: 0, unlimited, limiter, seed: None });
        let again = Differentiated::probe(builder, 0, None);
        let sum = Differentiated::add(builder, Expression::Binary { operator: BinaryOp::Mul, left: limit, right: again });
        (vec![], vec![], vec![sum])
    });
    // limit · v(a) at the point: v(a) by the pin, the limit's result by its own column
    assert_eq!(block.partial(0, ReadColumn::Limit(0), 2.0, 0.0), Some(2.0));
    assert_eq!(block.partial(0, ReadColumn::Node(0), 2.0, 0.0), Some(2.0));
}

#[test]
fn a_statement_that_does_not_depend_on_a_column_gets_no_tangent_statement() {
    let columns = [ReadColumn::Node(0), ReadColumn::Node(1)];
    let block = Differentiated::of(&columns, |builder| {
        // let x = v(a).exp(); let y = k.sqrt(); let z = v(b) * y; root x + z
        let a = Differentiated::probe(builder, 0, None);
        let x = Differentiated::add(builder, Expression::Method { method: ValueMethod::Exp, receiver: a, arguments: vec![] });
        let k = Differentiated::add(builder, Expression::Param(0));
        let y = Differentiated::add(builder, Expression::Method { method: ValueMethod::Sqrt, receiver: k, arguments: vec![] });
        let b = Differentiated::probe(builder, 1, None);
        let y_read = Differentiated::add(builder, Expression::Local(1));
        let z = Differentiated::add(builder, Expression::Binary { operator: BinaryOp::Mul, left: b, right: y_read });
        let x_read = Differentiated::add(builder, Expression::Local(0));
        let z_read = Differentiated::add(builder, Expression::Local(2));
        let root = Differentiated::add(builder, Expression::Binary { operator: BinaryOp::Add, left: x_read, right: z_read });
        let statements = vec![Statement::Let { local: 0, initial_value: x }, Statement::Let { local: 1, initial_value: y }, Statement::Let { local: 2, initial_value: z }];
        (vec!["x", "y", "z"], statements, vec![root])
    });
    // `dx` by node a and `dz` by node b; nothing for `y`, `x` by b or `z` by a
    assert_eq!(block.code.tangent_statements, 2);
    assert_eq!(block.partial(0, ReadColumn::Node(0), 0.0, 1.0), Some(1.0));
    assert_eq!(block.partial(0, ReadColumn::Node(1), 0.0, 1.0), Some(3.0f64.sqrt()));
}

/// The block `let mut s = v(a); for i in 0..3 { s = s · v(b) }; if v(a) > v(b) { s = s + v(a) }`, its root `s`.
struct LoopedBlock;

impl LoopedBlock {
    fn add(builder: &mut IrBuilder, kind: Expression, value_type: ValueType) -> ExpressionId {
        builder.expression(kind, value_type, Operators::at())
    }

    fn write(builder: &mut IrBuilder) -> (Vec<&'static str>, Vec<Statement>, Vec<ExpressionId>) {
        let a = Differentiated::probe(builder, 0, None);
        let first = Statement::Let { local: 0, initial_value: a };
        let read = Differentiated::add(builder, Expression::Local(0));
        let b = Differentiated::probe(builder, 1, None);
        let times = Differentiated::add(builder, Expression::Binary { operator: BinaryOp::Mul, left: read, right: b });
        let repeated = builder.statement(Statement::Assign { place: Place { local: 0, path: vec![] }, operator: None, value: times });
        let low = Self::add(builder, Expression::Integer(0), ValueType::Integer(32));
        let high = Self::add(builder, Expression::Integer(3), ValueType::Integer(32));
        let looped = Self::add(builder, Expression::ForRange { local: 1, low, high, inclusive: false, reverse: false, body: vec![repeated] }, ValueType::Unit);
        let (a, b) = (Differentiated::probe(builder, 0, None), Differentiated::probe(builder, 1, None));
        let above = Self::add(builder, Expression::Binary { operator: BinaryOp::GreaterThan, left: a, right: b }, ValueType::Bool);
        let read = Differentiated::add(builder, Expression::Local(0));
        let a = Differentiated::probe(builder, 0, None);
        let more = Differentiated::add(builder, Expression::Binary { operator: BinaryOp::Add, left: read, right: a });
        let added = builder.statement(Statement::Assign { place: Place { local: 0, path: vec![] }, operator: None, value: more });
        let then = Self::add(builder, Expression::Block { statements: vec![added], value: None }, ValueType::Unit);
        let otherwise = Self::add(builder, Expression::Unit, ValueType::Unit);
        let chosen = Self::add(builder, Expression::If { condition: above, then, otherwise }, ValueType::Unit);
        let root = Differentiated::add(builder, Expression::Local(0));
        (vec!["s", "i"], vec![first, Statement::Expression(looped), Statement::Expression(chosen)], vec![root])
    }
}

#[test]
fn a_loop_and_a_branch_carry_the_tangent_of_each_column() {
    let columns = [ReadColumn::Node(0), ReadColumn::Node(1)];
    let block = Differentiated::of(&columns, LoopedBlock::write);
    // s = a·b³ below the branch, a·b³ + a above it
    assert_eq!(block.partial(0, ReadColumn::Node(0), 2.0, 3.0), Some(27.0));
    assert_eq!(block.partial(0, ReadColumn::Node(1), 2.0, 3.0), Some(54.0));
    assert_eq!(block.partial(0, ReadColumn::Node(0), 3.0, 2.0), Some(9.0));
    assert_eq!(block.partial(0, ReadColumn::Node(1), 3.0, 2.0), Some(36.0));
}

/// A block that calls functions, differentiated by `v(a)` and `v(b)`, in a design.
struct Called {
    ir: piperine_ir::Ir,
    code: PartialCode,
    roots: Vec<ExpressionId>,
}

impl Called {
    const COLUMNS: [ReadColumn; 2] = [ReadColumn::Node(0), ReadColumn::Node(1)];

    fn of(write: impl FnOnce(&mut IrBuilder) -> (Vec<Local>, Vec<StatementId>, Vec<ExpressionId>)) -> Called {
        let mut outcome = None;
        let ir = Operators::ir(|builder| {
            let (locals, statements, roots) = write(builder);
            let code = Differentiation::with_partials(builder, locals, &statements, &roots, &Self::COLUMNS).expect("differentiable");
            outcome = Some((code.clone(), roots));
            OperatorWrites { analog: code.statements, locals: code.locals, ..OperatorWrites::default() }
        });
        let (code, roots) = outcome.expect("written");
        Called { ir, code, roots }
    }

    /// The value of root `root` and its tangents by `v(a)` and `v(b)` at the point, 0 for no entry.
    fn at(&self, root: usize, a: f64, b: f64) -> [f64; 3] {
        let machine = Machine::new(&self.ir, EvaluationPoint { abscissa: a, other: b, factor: 3.0, flow: 0.0 });
        let body = self.ir.top().body();
        let locals = machine.locals_after(body.analog().expect("a block"), self.code.locals.len());
        let root = self.roots[root];
        let [own, other] = Self::COLUMNS.map(|column| self.code.partials.get(&(root, column)).map_or(0.0, |tangent| machine.value_with(*tangent, &locals).real()));
        [machine.value_with(self.code.roots[&root], &locals).real(), own, other]
    }

    /// The columns root `root` has an entry by.
    fn entries(&self, root: usize) -> Vec<ReadColumn> {
        Self::COLUMNS.into_iter().filter(|column| self.code.partials.contains_key(&(self.roots[root], *column))).collect()
    }

    /// The names of the functions of the written partials.
    fn written_functions(&self) -> Vec<String> {
        let mut names: Vec<String> = self.ir.functions().map(|function| function.name().to_string()).filter(|name| name.contains("$partials")).collect();
        names.sort();
        names
    }
}

/// The code of a call, written through [`Writer`].
struct Calls;

impl Calls {
    fn read(s: &mut Writer<'_>, local: u32) -> ExpressionId {
        s.local(local, ValueType::F64)
    }

    /// `product(x, y) { let p = x * y; p + p * x }`.
    fn product(s: &mut Writer<'_>) -> FunctionId {
        let (x, y) = (Self::read(s, 0), Self::read(s, 1));
        let p = s.binary(BinaryOp::Mul, x, y);
        let bind = s.bind(2, p);
        let (p, again, x) = (Self::read(s, 2), Self::read(s, 2), Self::read(s, 0));
        let square = s.binary(BinaryOp::Mul, again, x);
        let sum = s.binary(BinaryOp::Add, p, square);
        let body = s.block(vec![bind], Some(sum), ValueType::F64);
        s.function("product", &[("x", ValueType::F64), ("y", ValueType::F64)], &[("p", ValueType::F64, false)], ValueType::F64, body)
    }

    /// `quit(x) { if x > 1 { return x * x; } let mut s = x; for i in 0..3 { if s > 0.5 { return s * 3.0; } s = s + x; } s }`.
    fn quit(s: &mut Writer<'_>) -> FunctionId {
        let over = Self::above(s, 0, 1.0);
        let (u, v) = (Self::read(s, 0), Self::read(s, 0));
        let square = s.binary(BinaryOp::Mul, u, v);
        let early = Self::unless_returned(s, over, square);
        let x = Self::read(s, 0);
        let first = s.bind(1, x);
        let inside = Self::above(s, 1, 0.5);
        let (held, three) = (Self::read(s, 1), s.real(3.0));
        let tripled = s.binary(BinaryOp::Mul, held, three);
        let leave = Self::unless_returned(s, inside, tripled);
        let (held, x) = (Self::read(s, 1), Self::read(s, 0));
        let more = s.binary(BinaryOp::Add, held, x);
        let grow = s.assign(1, vec![], None, more);
        let (low, high) = (s.integer(0), s.integer(3));
        let looped = s.add(Expression::ForRange { local: 2, low, high, inclusive: false, reverse: false, body: vec![leave, grow] }, ValueType::Unit);
        let looped = s.builder.statement(Statement::Expression(looped));
        let last = Self::read(s, 1);
        let body = s.block(vec![early, first, looped], Some(last), ValueType::F64);
        s.function("quit", &[("x", ValueType::F64)], &[("s", ValueType::F64, true), ("i", ValueType::Integer(32), false)], ValueType::F64, body)
    }

    /// `local > bound`.
    fn above(s: &mut Writer<'_>, local: u32, bound: f64) -> ExpressionId {
        let (read, bound) = (Self::read(s, local), s.real(bound));
        s.binary(BinaryOp::GreaterThan, read, bound)
    }

    /// `if test { return value; }`.
    fn unless_returned(s: &mut Writer<'_>, test: ExpressionId, value: ExpressionId) -> StatementId {
        let leave = s.add(Expression::Return(Some(value)), ValueType::Unit);
        let unit = s.add(Expression::Unit, ValueType::Unit);
        let choice = s.add(Expression::If { condition: test, then: leave, otherwise: unit }, ValueType::Unit);
        s.builder.statement(Statement::Expression(choice))
    }

    /// `v(a)` and `v(b)`.
    fn probes(s: &mut Writer<'_>) -> [ExpressionId; 2] {
        [0, 1].map(|node| s.add(Expression::Probe { plus: Terminal::Node(node), minus: Terminal::Ground }, ValueType::F64))
    }
}

#[test]
fn a_function_of_two_columns_is_one_function_that_computes_each_value_once() {
    let block = Called::of(|builder| {
        let mut s = Writer::new(builder);
        let product = Calls::product(&mut s);
        let [a, b] = Calls::probes(&mut s);
        let first = s.call(product, vec![a, b], ValueType::F64);
        let [a, b] = Calls::probes(&mut s);
        // the same pattern, the columns the other way round
        let second = s.call(product, vec![b, a], ValueType::F64);
        (vec![], vec![], vec![first, second])
    });
    assert_eq!(block.written_functions(), ["product$partials0"]);
    // p = ab, the result ab + a²b
    assert_eq!(block.at(0, 2.0, 3.0), [18.0, 3.0 + 12.0, 2.0 + 4.0]);
    assert_eq!(block.at(1, 2.0, 3.0), [24.0, 3.0 + 9.0, 2.0 + 12.0]);
    let function = block.ir.functions().find(|function| function.name() == "product$partials0").expect("written");
    let mut machine_lets = 0;
    let mut open = vec![function.body()];
    while let Some(at) = open.pop() {
        let kind = block.ir.expression(at);
        for statement in kind.statements() {
            machine_lets += usize::from(matches!(block.ir.statement(*statement), Statement::Let { local: 4, .. }));
        }
        open.extend(kind.operands());
    }
    // `p`, moved past the two tangent params, is bound once
    assert_eq!(machine_lets, 1);
}

#[test]
fn one_function_has_one_written_function_for_each_lane_pattern() {
    let block = Called::of(|builder| {
        let mut s = Writer::new(builder);
        let product = Calls::product(&mut s);
        let [a, b] = Calls::probes(&mut s);
        let both = s.call(product, vec![a, b], ValueType::F64);
        let ([a, _], two) = (Calls::probes(&mut s), s.real(2.0));
        let one = s.call(product, vec![a, two], ValueType::F64);
        (vec![], vec![], vec![both, one])
    });
    assert_eq!(block.written_functions(), ["product$partials0", "product$partials1"]);
    assert_eq!(block.at(1, 2.0, 7.0), [12.0, 2.0 + 8.0, 0.0]);
    assert_eq!(block.entries(1), [ReadColumn::Node(0)]);
}

#[test]
fn an_early_return_in_an_arm_and_in_a_loop_gives_the_pair_where_it_stands() {
    let block = Called::of(|builder| {
        let mut s = Writer::new(builder);
        let quit = Calls::quit(&mut s);
        let [a, _] = Calls::probes(&mut s);
        let root = s.call(quit, vec![a], ValueType::F64);
        (vec![], vec![], vec![root])
    });
    // returns in the arm, in the second pass of the loop, and at the end
    assert_eq!(block.at(0, 2.0, 0.0), [4.0, 4.0, 0.0]);
    assert_eq!(block.at(0, 0.3, 0.0), [0.3 * 2.0 * 3.0, 6.0, 0.0]);
    assert_eq!(block.at(0, 0.1, 0.0), [0.4, 4.0, 0.0]);
}

#[test]
fn a_function_that_calls_another_and_itself_calls_their_written_functions() {
    let block = Called::of(|builder| {
        let mut s = Writer::new(builder);
        let product = Calls::product(&mut s);
        // `power(x, n) { if n > 0 { product(x, x) * power(x, n - 1) } else { 1.0 } }`
        let power = FunctionId(s.builder.function_count() as u32);
        let (n, zero) = (s.local(1, ValueType::Integer(32)), s.integer(0));
        let more = s.binary(BinaryOp::GreaterThan, n, zero);
        let (x, again) = (Calls::read(&mut s, 0), Calls::read(&mut s, 0));
        let inner = s.call(product, vec![x, again], ValueType::F64);
        let (x, n, one) = (Calls::read(&mut s, 0), s.local(1, ValueType::Integer(32)), s.integer(1));
        let less = s.add(Expression::Binary { operator: BinaryOp::Sub, left: n, right: one }, ValueType::Integer(32));
        let rest = s.call(power, vec![x, less], ValueType::F64);
        let times = s.binary(BinaryOp::Mul, inner, rest);
        let one = s.real(1.0);
        let body = s.choice(more, times, one);
        assert_eq!(s.function("power", &[("x", ValueType::F64), ("n", ValueType::Integer(32))], &[], ValueType::F64, body), power);
        let ([a, _], two) = (Calls::probes(&mut s), s.integer(2));
        let root = s.call(power, vec![a, two], ValueType::F64);
        (vec![], vec![], vec![root])
    });
    assert_eq!(block.written_functions(), ["power$partials0", "product$partials0"]);
    // (x² + x³)²
    let x: f64 = 1.5;
    let inner = x * x + x * x * x;
    let [value, slope, _] = block.at(0, x, 0.0);
    assert_eq!(value, inner * inner);
    assert_eq!(slope, 2.0 * inner * (2.0 * x + 3.0 * x * x));
}

/// `Three { x, y, z }` through `pick(s) = Three { x: s.x * s.x, y: s.y, z: 2.0 }`.
struct Parted;

impl Parted {
    fn three(builder: &mut IrBuilder) -> IrTypeId {
        let fields = ["x", "y", "z"].map(|name| (name.to_string(), ValueType::F64)).to_vec();
        builder.type_data(TypeData { name: "Three".into(), path: "Three".into(), origin: Operators::at(), kind: ModelTypeKind::Struct { form: TypeFieldsForm::Named, fields }, derives: Derives::default(), instance: None, repr: Default::default() })
    }

    fn field(s: &mut Writer<'_>, local: u32, three: IrTypeId, index: u32) -> ExpressionId {
        let held = s.local(local, ValueType::Struct(three));
        s.field(held, index, ValueType::F64)
    }

    fn pick(s: &mut Writer<'_>, three: IrTypeId) -> FunctionId {
        let (x, again) = (Self::field(s, 0, three, 0), Self::field(s, 0, three, 0));
        let square = s.binary(BinaryOp::Mul, x, again);
        let y = Self::field(s, 0, three, 1);
        let two = s.real(2.0);
        let body = s.add(Expression::StructOf { value_type: three, fields: vec![square, y, two] }, ValueType::Struct(three));
        s.function("pick", &[("s", ValueType::Struct(three))], &[], ValueType::Struct(three), body)
    }

    /// `let s = Three { x: v(a), y: v(b), z: 1.0 }; let mut r = pick(s);`, in a loop and an `if` where `nested`, and the
    /// roots `r.x`, `r.y`, `r.z`.
    fn write(builder: &mut IrBuilder, nested: bool) -> (Vec<Local>, Vec<StatementId>, Vec<ExpressionId>) {
        let three = Self::three(builder);
        let mut s = Writer::new(builder);
        let pick = Self::pick(&mut s, three);
        let [a, b] = Calls::probes(&mut s);
        let one = s.real(1.0);
        let made = s.add(Expression::StructOf { value_type: three, fields: vec![a, b, one] }, ValueType::Struct(three));
        let first = s.bind(0, made);
        let held = s.local(0, ValueType::Struct(three));
        let picked = s.call(pick, vec![held], ValueType::Struct(three));
        let second = s.bind(1, picked);
        let mut statements = vec![first, second];
        if nested {
            // for i in 0..2 { if v(a) > 0 { r = pick(r); } }
            let held = s.local(1, ValueType::Struct(three));
            let picked = s.call(pick, vec![held], ValueType::Struct(three));
            let again = s.assign(1, vec![], None, picked);
            let ([a, _], zero) = (Calls::probes(&mut s), s.real(0.0));
            let above = s.binary(BinaryOp::GreaterThan, a, zero);
            let then = s.block(vec![again], None, ValueType::Unit);
            let unit = s.add(Expression::Unit, ValueType::Unit);
            let choice = s.add(Expression::If { condition: above, then, otherwise: unit }, ValueType::Unit);
            let choice = s.builder.statement(Statement::Expression(choice));
            let (low, high) = (s.integer(0), s.integer(2));
            let looped = s.add(Expression::ForRange { local: 2, low, high, inclusive: false, reverse: false, body: vec![choice] }, ValueType::Unit);
            statements.push(s.builder.statement(Statement::Expression(looped)));
        }
        let roots = (0..3).map(|index| Self::field(&mut s, 1, three, index)).collect();
        let value_type = ValueType::Struct(three);
        let locals = vec![Local { name: "s".into(), value_type: value_type.clone(), mutable: false }, Local { name: "r".into(), value_type, mutable: true }, Local { name: "i".into(), value_type: ValueType::Integer(32), mutable: false }];
        (locals, statements, roots)
    }
}

#[test]
fn a_part_of_a_struct_depends_on_the_columns_of_the_parts_it_is_made_of() {
    let block = Called::of(|builder| Parted::write(builder, false));
    assert_eq!(block.entries(0), [ReadColumn::Node(0)]);
    assert_eq!(block.entries(1), [ReadColumn::Node(1)]);
    assert_eq!(block.entries(2), []);
    assert_eq!(block.at(0, 3.0, 5.0), [9.0, 6.0, 0.0]);
    assert_eq!(block.at(1, 3.0, 5.0), [5.0, 0.0, 1.0]);
}

#[test]
fn a_part_keeps_its_columns_through_a_loop_and_a_branch() {
    let block = Called::of(|builder| Parted::write(builder, true));
    assert_eq!(block.entries(0), [ReadColumn::Node(0)]);
    assert_eq!(block.entries(1), [ReadColumn::Node(1)]);
    assert_eq!(block.entries(2), []);
    // x = a⁸ after three squarings
    assert_eq!(block.at(0, 1.5, 5.0), [1.5f64.powi(8), 8.0 * 1.5f64.powi(7), 0.0]);
    assert_eq!(block.at(0, -1.5, 5.0), [2.25, -3.0, 0.0]);
}
