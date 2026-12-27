//! Scope: the columns of the written partials (`Differentiation::with_partials`): a probe has `1.0` and `-1.0` by the pins of
//! its ends, the result of a `limit` is a read, a value that does not depend on a column gets no tangent statement and no
//! entry, and `ddx` differentiates as it did.

use crate::machine::{Machine, EvaluationPoint, Value};
use piperine_ir::{BinaryOp, Differentiation, Expression, ExpressionId, IrBuilder, Local, PartialCode, Place, ReadColumn, Statement, Terminal, ValueMethod, ValueType};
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
