//! Scope: the highest order of a derivative (§14.2.3): 8 is taken and 9 is refused at the `ddx` that forms it, whether the order
//! rises through names, through `ddx` written in one another or through the passes of an unrolled loop, and the refusal writes nothing.

use crate::tangent_pass::{Program, TangentPass};
use crate::tangents::Writer;
use piperine_ir::{BinaryOp, Differentiation, Expression, ExpressionId, IrBuilder, IrOrigin, Local, NotDifferentiable, SignalValues, StatementId, ValueMethod, ValueType};

/// The blocks whose order rises.
struct Orders;

impl Orders {
    /// `ddx(value, v(a))` at line `line` of the source.
    fn derivative(s: &mut Writer<'_>, value: ExpressionId, line: u32) -> ExpressionId {
        let origin = IrOrigin { file: "orders.msl".into(), line, column: 5 };
        s.builder.expression(Expression::Ddx { value, variable: TangentPass::OWN }, ValueType::F64, origin)
    }

    /// `exp(v(a))`, equal to each of its derivatives.
    fn exponential(s: &mut Writer<'_>) -> ExpressionId {
        let read = s.variable();
        s.add(Expression::Method { method: piperine_ir::ValueMethod::Exp, receiver: read, arguments: vec![] }, ValueType::F64)
    }

    /// `let g0 = exp(v(a)); let g1 = ddx(g0); ..`, `count` names that each hold the `ddx` of the one before, on a line of its own.
    fn names(b: &mut IrBuilder, count: u32) -> Program {
        let mut s = Writer::new(b);
        let first = Self::exponential(&mut s);
        let mut statements = vec![s.bind(0, first)];
        for at in 1..=count {
            let before = s.local(at - 1, ValueType::F64);
            let slope = Self::derivative(&mut s, before, at);
            statements.push(s.bind(at, slope));
        }
        let locals = (0..=count).map(|at| Local { name: format!("g{at}"), value_type: ValueType::F64, mutable: false }).collect();
        Program { locals, statements, value: s.local(count, ValueType::F64) }
    }

    /// `ddx(ddx(.. exp(v(a)) ..))`, `count` deep.
    fn nested(b: &mut IrBuilder, count: u32) -> Program {
        let mut s = Writer::new(b);
        let mut value = Self::exponential(&mut s);
        for line in 1..=count {
            value = Self::derivative(&mut s, value, line);
        }
        Program { locals: vec![], statements: vec![], value }
    }

    /// `let mut y = exp(v(a)); for _ in 0..count { y = ddx(y); .. }` unrolled, with `each` `ddx` a pass, each on a line of its own.
    fn unrolled(b: &mut IrBuilder, count: u32, each: u32) -> Program {
        let mut s = Writer::new(b);
        let first = Self::exponential(&mut s);
        let mut statements = vec![s.bind(0, first)];
        for _ in 0..count {
            for line in 1..=each {
                let before = s.local(0, ValueType::F64);
                let slope = Self::derivative(&mut s, before, line);
                statements.push(s.assign(0, vec![], None, slope));
            }
        }
        Program { locals: vec![Local { name: "y".into(), value_type: ValueType::F64, mutable: true }], statements, value: s.local(0, ValueType::F64) }
    }

    /// The value of the program `write` gives at `v(a) = 0.3`, its `ddx` resolved.
    fn value(write: impl FnOnce(&mut IrBuilder) -> Program) -> f64 {
        let mut at = 0;
        let pass = TangentPass::run(|b| {
            let mut program = write(b);
            at = program.locals.len();
            program.statements.push(Writer::new(b).bind(at as u32, program.value));
            program.locals.push(Local { name: "result".into(), value_type: ValueType::F64, mutable: false });
            (program.locals, program.statements)
        })
        .expect("the order is taken");
        pass.locals_at(0.3)[at].real()
    }

    /// Why the program `write` gives is refused; the refusal has added no expression to the builder.
    fn refusal(write: impl FnOnce(&mut IrBuilder) -> Program) -> NotDifferentiable {
        let mut b = IrBuilder::new();
        let program = write(&mut b);
        let statements: Vec<StatementId> = program.statements.into_iter().chain([Writer::new(&mut b).bind(program.locals.len() as u32, program.value)]).collect();
        let locals = program.locals.into_iter().chain([Local { name: "result".into(), value_type: ValueType::F64, mutable: false }]).collect();
        let given = b.expression_count();
        let refused = Differentiation::of_block(&mut b, locals, &statements, SignalValues::default()).expect_err("the order is refused");
        assert_eq!(b.expression_count(), given, "nothing is built before the refusal");
        assert_eq!(refused.form, Differentiation::ORDER_ABOVE_HIGHEST);
        refused
    }
}

#[test]
fn the_eighth_order_is_taken_in_every_form() {
    let expected = 0.3f64.exp();
    for (row, value) in [
        ("names", Orders::value(|b| Orders::names(b, 8))),
        ("nested", Orders::value(|b| Orders::nested(b, 8))),
        ("unrolled", Orders::value(|b| Orders::unrolled(b, 8, 1))),
        ("unrolled, two a pass", Orders::value(|b| Orders::unrolled(b, 4, 2))),
    ] {
        assert!((value - expected).abs() <= 1e-13, "{row}: {value} and {expected}");
    }
}

#[test]
fn the_ninth_order_is_refused_at_the_ddx_that_forms_it() {
    for write in [Orders::names as fn(&mut IrBuilder, u32) -> Program, Orders::nested] {
        for count in [9, 40] {
            let refused = Orders::refusal(|b| write(b, count));
            assert_eq!((refused.origin.line, refused.pass), (9, None));
            assert_eq!(refused.to_string(), "a `ddx` of order 9, where 8 is the highest, cannot be differentiated (at orders.msl:9:5)");
        }
    }
}

#[test]
fn an_unrolled_loop_is_refused_at_the_pass_that_forms_the_ninth_order() {
    for passes in [9, 2000] {
        let refused = Orders::refusal(|b| Orders::unrolled(b, passes, 1));
        assert_eq!((refused.origin.line, refused.pass), (1, Some(9)));
        assert_eq!(refused.to_string(), "a `ddx` of order 9, where 8 is the highest, cannot be differentiated in pass 9 of its loop (at orders.msl:1:5)");
    }
    // two a pass: the ninth is the first of the fifth pass
    let refused = Orders::refusal(|b| Orders::unrolled(b, 5, 2));
    assert_eq!((refused.origin.line, refused.pass), (1, Some(5)));
}

#[test]
fn ddx_that_do_not_read_one_another_do_not_add_up() {
    // `for _ in 0..20 { y = sin(v(a)); y = ddx(y) * y; }`: 20 `ddx`, each of order 1
    let value = Orders::value(|b| {
        let mut s = Writer::new(b);
        let zero = s.real(0.0);
        let mut statements = vec![s.bind(0, zero)];
        for _ in 0..20 {
            let read = s.variable();
            let sine = s.add(Expression::Method { method: ValueMethod::Sin, receiver: read, arguments: vec![] }, ValueType::F64);
            statements.push(s.assign(0, vec![], None, sine));
            let (before, other) = (s.local(0, ValueType::F64), s.local(0, ValueType::F64));
            let slope = Orders::derivative(&mut s, before, 1);
            let product = s.binary(BinaryOp::Mul, slope, other);
            statements.push(s.assign(0, vec![], None, product));
        }
        Program { locals: vec![Local { name: "y".into(), value_type: ValueType::F64, mutable: true }], statements, value: s.local(0, ValueType::F64) }
    });
    assert!((value - 0.3f64.cos() * 0.3f64.sin()).abs() <= 1e-15);
}

#[test]
fn an_order_that_rises_in_one_arm_counts_after_the_choice() {
    // `y = if v(a) > 0.5 { ddx(y) } else { y };` nine times
    let refused = Orders::refusal(|b| {
        let mut s = Writer::new(b);
        let first = Orders::exponential(&mut s);
        let mut statements = vec![s.bind(0, first)];
        for _ in 0..9 {
            let (read, half) = (s.variable(), s.real(0.5));
            let over = s.binary(BinaryOp::GreaterThan, read, half);
            let (before, kept) = (s.local(0, ValueType::F64), s.local(0, ValueType::F64));
            let slope = Orders::derivative(&mut s, before, 1);
            let next = s.choice(over, slope, kept);
            statements.push(s.assign(0, vec![], None, next));
        }
        Program { locals: vec![Local { name: "y".into(), value_type: ValueType::F64, mutable: true }], statements, value: s.local(0, ValueType::F64) }
    });
    assert_eq!(refused.pass, Some(9));
}
