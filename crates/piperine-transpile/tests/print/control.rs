//! Scope: the printer's control flow: functions of hand-built IR
//! with mutable locals, assignment, loops and exits, printed, compiled by `rustc` with the runtime
//! and run, each compared with the same Rust written in the test. Under known control the text is
//! plain Rust and every loop is counted by an `runtime::Trips` (Q5 (b)).
#![cfg(unix)]

use piperine_ir_fixtures::digital;
use piperine_ir_fixtures::single_body;
use crate::probe;

use std::sync::{Mutex, OnceLock};

use single_body::Alone;
use digital::{Buck, DigitalExpressionBuilder, ValueAliases};
use piperine_abi::caller::{DeviceHandle, RequestedCommit};
use piperine_abi::raw::{RawDeviceType, aspect, status};
use piperine_ir::{BinaryOp, BodyId, CarrierRole, Expression, ExpressionId, FunctionId, BuildFunctionSpec, Ir, IrBuilder, Local, IrOrigin, Place, Statement, StatementId, ValueType};
use piperine_plan::Modules;
use piperine_transpile::print::ExpressionPrinter;
use piperine_transpile::{Compiled, Transpiler};
use probe::Probe;
use piperine_parity::compile_cache::CompileCache;

const FILE: &str = "control.msl";

/// Builds the functions of this file: each takes its source line so an origin names it.
struct Functions;

impl Functions {
    fn local(name: &str, ty: ValueType, mutable: bool) -> Local {
        Local { name: name.into(), value_type: ty, mutable }
    }

    fn origin(line: u32) -> IrOrigin {
        IrOrigin { file: FILE.into(), line, column: 1 }
    }

    /// `fn name(params) -> ret { body }` at `line`; `locals` start with the params.
    fn define(b: &mut IrBuilder, name: &str, line: u32, locals: Vec<Local>, params: usize, ret: ValueType, body: ExpressionId) -> FunctionId {
        b.function(BuildFunctionSpec { name: name.into(), origin: Self::origin(line), params: locals[..params].to_vec(), return_type: ret, locals, body })
    }

    /// `local op= value;`
    fn assign(b: &mut IrBuilder, local: u32, op: Option<BinaryOp>, value: ExpressionId) -> StatementId {
        b.statement(Statement::Assign { place: Place { local, path: vec![] }, operator: op, value })
    }

    /// A control expression at `line` of type `ty`.
    fn control(b: &mut IrBuilder, kind: Expression, ty: ValueType, line: u32) -> ExpressionId {
        b.expression(kind, ty, Self::origin(line))
    }

    /// The IR of the functions of the tests below, with the MSL each transcribes.
    fn library() -> Ir {
        let (u16, boolean) = (ValueAliases::unsigned(16), ValueType::Bool);
        let mut b = IrBuilder::new();

        // control.msl:1  fn sum_to(n: u16) -> u16 { let mut s = 0; let mut i = 0; while i < n { s += i; i += 1; } s }
        let locals = vec![Functions::local("n", u16.clone(), false), Functions::local("s", u16.clone(), true), Functions::local("i", u16.clone(), true)];
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 2, 5);
        let (zero, zero_again) = (x.integer(0, u16.clone()), x.integer(0, u16.clone()));
        let (let_s, let_i) = (x.let_(1, zero), x.let_(2, zero_again));
        let (i, n) = (x.local(2, u16.clone()), x.local(0, u16.clone()));
        let below = x.bin(BinaryOp::LessThan, i, n, boolean.clone());
        let i_value = x.local(2, u16.clone());
        let one = x.integer(1, u16.clone());
        let add = Functions::assign(&mut b, 1, Some(BinaryOp::Add), i_value);
        let step = Functions::assign(&mut b, 2, Some(BinaryOp::Add), one);
        let looped = Functions::control(&mut b, Expression::While { condition: below, body: vec![add, step] }, ValueType::Unit, 3);
        let looped = b.statement(Statement::Expression(looped));
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 4, 5);
        let result = x.local(1, u16.clone());
        let body = x.block(vec![let_s, let_i, looped], Some(result), u16.clone());
        Functions::define(&mut b, "sum_to", 1, locals, 1, u16.clone(), body);

        // control.msl:10  fn countdown(n: u16) -> u16 {
        //     let mut s = 0;
        //     for k in (0..=n).rev() { if k == 3 { continue; } if k < 2 { break; } s *= 2; s += k; }
        //     s
        // }
        let locals = vec![Functions::local("n", u16.clone(), false), Functions::local("s", u16.clone(), true), Functions::local("k", u16.clone(), false)];
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 11, 5);
        let zero = x.integer(0, u16.clone());
        let let_s = x.let_(1, zero);
        let (k, three) = (x.local(2, u16.clone()), x.integer(3, u16.clone()));
        let is_three = x.bin(BinaryOp::Eq, k, three, boolean.clone());
        let (k, two) = (x.local(2, u16.clone()), x.integer(2, u16.clone()));
        let below_two = x.bin(BinaryOp::LessThan, k, two, boolean.clone());
        let doubled = x.integer(2, u16.clone());
        let k_value = x.local(2, u16.clone());
        let skip = Functions::control(&mut b, Expression::Continue, ValueType::Unit, 12);
        let skip = b.statement(Statement::Expression(skip));
        let stop = Functions::control(&mut b, Expression::Break(None), ValueType::Unit, 13);
        let stop = b.statement(Statement::Expression(stop));
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 12, 9);
        let if_three = x.when(is_three, vec![skip], None);
        let if_three = x.statement(if_three);
        let if_two = x.when(below_two, vec![stop], None);
        let if_two = x.statement(if_two);
        let double = Functions::assign(&mut b, 1, Some(BinaryOp::Mul), doubled);
        let add = Functions::assign(&mut b, 1, Some(BinaryOp::Add), k_value);
        let (low, high) = {
            let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 11, 20);
            (x.integer(0, u16.clone()), x.local(0, u16.clone()))
        };
        let looped = Functions::control(&mut b, Expression::ForRange { local: 2, low, high, inclusive: true, reverse: true, body: vec![if_three, if_two, double, add] }, ValueType::Unit, 11);
        let looped = b.statement(Statement::Expression(looped));
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 16, 5);
        let result = x.local(1, u16.clone());
        let body = x.block(vec![let_s, looped], Some(result), u16.clone());
        Functions::define(&mut b, "countdown", 10, locals, 1, u16.clone(), body);

        // control.msl:20  fn first_square_over(limit: u16) -> u16 {
        //     let mut i = 1;
        //     loop { if i * i > limit { break i; } i += 1; }
        // }
        let locals = vec![Functions::local("limit", u16.clone(), false), Functions::local("i", u16.clone(), true)];
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 21, 5);
        let one = x.integer(1, u16.clone());
        let let_i = x.let_(1, one);
        let (i, i_again) = (x.local(1, u16.clone()), x.local(1, u16.clone()));
        let square = x.bin(BinaryOp::Mul, i, i_again, u16.clone());
        let limit = x.local(0, u16.clone());
        let over = x.bin(BinaryOp::GreaterThan, square, limit, boolean.clone());
        let (found, one) = (x.local(1, u16.clone()), x.integer(1, u16.clone()));
        let leave = Functions::control(&mut b, Expression::Break(Some(found)), ValueType::Unit, 22);
        let leave = b.statement(Statement::Expression(leave));
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 22, 9);
        let if_over = x.when(over, vec![leave], None);
        let if_over = x.statement(if_over);
        let step = Functions::assign(&mut b, 1, Some(BinaryOp::Add), one);
        let looped = Functions::control(&mut b, Expression::Loop { body: vec![if_over, step] }, u16.clone(), 22);
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 24, 5);
        let body = x.block(vec![let_i], Some(looped), u16.clone());
        Functions::define(&mut b, "first_square_over", 20, locals, 1, u16.clone(), body);

        // control.msl:30  fn find_root(n: u16) -> u16 { for k in 0..n { if k * k == 49 { return k; } } 255 }
        let locals = vec![Functions::local("n", u16.clone(), false), Functions::local("k", u16.clone(), false)];
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 31, 5);
        let (k, k_again, forty_nine) = (x.local(1, u16.clone()), x.local(1, u16.clone()), x.integer(49, u16.clone()));
        let square = x.bin(BinaryOp::Mul, k, k_again, u16.clone());
        let is_root = x.bin(BinaryOp::Eq, square, forty_nine, boolean.clone());
        let root = x.local(1, u16.clone());
        let give = Functions::control(&mut b, Expression::Return(Some(root)), ValueType::Unit, 31);
        let give = b.statement(Statement::Expression(give));
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 31, 9);
        let if_root = x.when(is_root, vec![give], None);
        let if_root = x.statement(if_root);
        let (zero, n) = (x.integer(0, u16.clone()), x.local(0, u16.clone()));
        let looped = Functions::control(&mut b, Expression::ForRange { local: 1, low: zero, high: n, inclusive: false, reverse: false, body: vec![if_root] }, ValueType::Unit, 31);
        let looped = b.statement(Statement::Expression(looped));
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 32, 5);
        let fallback = x.integer(255, u16.clone());
        let body = x.block(vec![looped], Some(fallback), u16.clone());
        Functions::define(&mut b, "find_root", 30, locals, 1, u16.clone(), body);

        // control.msl:40  fn doubled(x: f64, n: u8) -> f64 { let mut y = x; for _k in 0..n { y *= 2.0; } y }
        let locals = vec![
            Functions::local("x", ValueType::F64, false),
            Functions::local("n", ValueAliases::unsigned(8), false),
            Functions::local("y", ValueType::F64, true),
            Functions::local("k", ValueAliases::unsigned(8), false),
        ];
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 41, 5);
        let start = x.local(0, ValueType::F64);
        let let_y = x.let_(2, start);
        let two = x.real(2.0);
        let (zero, n) = (x.integer(0, ValueAliases::unsigned(8)), x.local(1, ValueAliases::unsigned(8)));
        let scale = Functions::assign(&mut b, 2, Some(BinaryOp::Mul), two);
        let looped = Functions::control(&mut b, Expression::ForRange { local: 3, low: zero, high: n, inclusive: false, reverse: false, body: vec![scale] }, ValueType::Unit, 42);
        let looped = b.statement(Statement::Expression(looped));
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 43, 5);
        let result = x.local(2, ValueType::F64);
        let body = x.block(vec![let_y, looped], Some(result), ValueType::F64);
        Functions::define(&mut b, "doubled", 40, locals, 2, ValueType::F64, body);

        Alone::finish(b)
    }

    /// The IR of `fact`, `twice` and `demo`, with the MSL each transcribes.
    fn function_library() -> Ir {
        let (u16, boolean) = (ValueAliases::unsigned(16), ValueType::Bool);
        let function = ValueType::Fn(vec![u16.clone()], Box::new(u16.clone()));
        let mut b = IrBuilder::new();

        // control.msl:100  fn fact(n: u16) -> u16 { if n < 2 { 1 } else { n * fact(n - 1) } }
        let locals = vec![Functions::local("n", u16.clone(), false)];
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 101, 5);
        let (n, two) = (x.local(0, u16.clone()), x.integer(2, u16.clone()));
        let small = x.bin(BinaryOp::LessThan, n, two, boolean.clone());
        let one = x.integer(1, u16.clone());
        let (n, n_again, one_again) = (x.local(0, u16.clone()), x.local(0, u16.clone()), x.integer(1, u16.clone()));
        let below = x.bin(BinaryOp::Sub, n_again, one_again, u16.clone());
        let rest = x.call(FunctionId(0), vec![below], u16.clone());
        let product = x.bin(BinaryOp::Mul, n, rest, u16.clone());
        let body = x.if_(small, one, product, u16.clone());
        Functions::define(&mut b, "fact", 100, locals, 1, u16.clone(), body);

        // control.msl:110  fn twice(f: fn(u16) -> u16, x: u16) -> u16 { f(f(x)) }
        let locals = vec![Functions::local("f", function.clone(), false), Functions::local("x", u16.clone(), false)];
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 111, 5);
        let (f, f_again, value) = (x.local(0, function.clone()), x.local(0, function.clone()), x.local(1, u16.clone()));
        let inner = Functions::control(&mut b, Expression::CallValue { callee: f_again, arguments: vec![value] }, u16.clone(), 111);
        let body = Functions::control(&mut b, Expression::CallValue { callee: f, arguments: vec![inner] }, u16.clone(), 111);
        Functions::define(&mut b, "twice", 110, locals, 2, u16.clone(), body);

        // control.msl:120  fn demo(x: u16) -> u16 { let add = |y| y + x; twice(add, 1) + twice(fact, 3) }
        let locals = vec![Functions::local("x", u16.clone(), false), Functions::local("add", function.clone(), false), Functions::local("y", u16.clone(), false)];
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 121, 5);
        let (y, captured) = (x.local(2, u16.clone()), x.local(0, u16.clone()));
        let sum = x.bin(BinaryOp::Add, y, captured, u16.clone());
        let closure = Functions::control(&mut b, Expression::Closure { params: vec![2], body: sum }, function.clone(), 121);
        let let_add = b.statement(Statement::Let { local: 1, initial_value: closure });
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 121, 30);
        let (add, one) = (x.local(1, function.clone()), x.integer(1, u16.clone()));
        let first = x.call(FunctionId(1), vec![add, one], u16.clone());
        let reference = Functions::control(&mut b, Expression::FunctionRef(FunctionId(0)), function.clone(), 122);
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 122, 5);
        let three = x.integer(3, u16.clone());
        let second = x.call(FunctionId(1), vec![reference, three], u16.clone());
        let total = x.bin(BinaryOp::Add, first, second, u16.clone());
        let body = x.block(vec![let_add], Some(total), u16.clone());
        Functions::define(&mut b, "demo", 120, locals, 1, u16.clone(), body);

        // control.msl:130  fn forever(n: u16) -> u16 { forever(n + 1) }
        let locals = vec![Functions::local("n", u16.clone(), false)];
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 131, 5);
        let (n, one) = (x.local(0, u16.clone()), x.integer(1, u16.clone()));
        let next = x.bin(BinaryOp::Add, n, one, u16.clone());
        let body = x.call(FunctionId(3), vec![next], u16.clone());
        Functions::define(&mut b, "forever", 130, locals, 1, u16.clone(), body);
        Alone::finish(b)
    }

    /// Functions whose result is a function value (§1.5.10): a named function, a capturing
    /// closure, and a closure capturing two function values.
    fn returned_function_library() -> Ir {
        let function = ValueType::Fn(vec![ValueType::F64], Box::new(ValueType::F64));
        let mut b = IrBuilder::new();

        // control.msl:140  fn twice(y: f64) -> f64 { y * 2.0 }
        let locals = vec![Functions::local("y", ValueType::F64, false)];
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 141, 5);
        let (y, two) = (x.local(0, ValueType::F64), x.real(2.0));
        let body = x.bin(BinaryOp::Mul, y, two, ValueType::F64);
        let twice = Functions::define(&mut b, "twice", 140, locals, 1, ValueType::F64, body);

        // control.msl:150  fn doubler() -> fn(f64) -> f64 { twice }
        let body = Functions::control(&mut b, Expression::FunctionRef(twice), function.clone(), 151);
        let doubler = Functions::define(&mut b, "doubler", 150, Vec::new(), 0, function.clone(), body);

        // control.msl:160  fn scaler(k: f64) -> fn(f64) -> f64 { |y| y * k }
        let locals = vec![Functions::local("k", ValueType::F64, false), Functions::local("y", ValueType::F64, false)];
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 161, 5);
        let (y, k) = (x.local(1, ValueType::F64), x.local(0, ValueType::F64));
        let product = x.bin(BinaryOp::Mul, y, k, ValueType::F64);
        let body = Functions::control(&mut b, Expression::Closure { params: vec![1], body: product }, function.clone(), 161);
        let scaler = Functions::define(&mut b, "scaler", 160, locals, 1, function.clone(), body);

        // control.msl:170  fn compose(f: fn(f64) -> f64, g: fn(f64) -> f64) -> fn(f64) -> f64 { |y| f(g(y)) }
        let locals = vec![Functions::local("f", function.clone(), false), Functions::local("g", function.clone(), false), Functions::local("y", ValueType::F64, false)];
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 171, 5);
        let (f, g, y) = (x.local(0, function.clone()), x.local(1, function.clone()), x.local(2, ValueType::F64));
        let inner = Functions::control(&mut b, Expression::CallValue { callee: g, arguments: vec![y] }, ValueType::F64, 171);
        let outer = Functions::control(&mut b, Expression::CallValue { callee: f, arguments: vec![inner] }, ValueType::F64, 171);
        let body = Functions::control(&mut b, Expression::Closure { params: vec![2], body: outer }, function.clone(), 171);
        let compose = Functions::define(&mut b, "compose", 170, locals, 2, function.clone(), body);

        // control.msl:180  fn demo(x: f64) -> f64 { let s = scaler(3.0); compose(s, doubler())(x) + s(x) }
        let locals = vec![Functions::local("x", ValueType::F64, false), Functions::local("s", function.clone(), false)];
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 181, 5);
        let three = x.real(3.0);
        let made = x.call(scaler, vec![three], function.clone());
        let let_s = x.let_(1, made);
        let (s, doubled) = (x.local(1, function.clone()), x.call(doubler, Vec::new(), function.clone()));
        let composed = x.call(compose, vec![s, doubled], function.clone());
        let (input, s_again, input_again) = (x.local(0, ValueType::F64), x.local(1, function.clone()), x.local(0, ValueType::F64));
        let first = Functions::control(&mut b, Expression::CallValue { callee: composed, arguments: vec![input] }, ValueType::F64, 182);
        let second = Functions::control(&mut b, Expression::CallValue { callee: s_again, arguments: vec![input_again] }, ValueType::F64, 182);
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 182, 5);
        let total = x.bin(BinaryOp::Add, first, second, ValueType::F64);
        let body = x.block(vec![let_s], Some(total), ValueType::F64);
        Functions::define(&mut b, "demo", 180, locals, 1, ValueType::F64, body);
        Alone::finish(b)
    }

    /// The printed text of every function of `ir`, in the order they were added.
    fn printed(ir: &Ir) -> Vec<String> {
        ir.functions().map(|f| ExpressionPrinter::function(ir, f.id()).unwrap_or_else(|e| panic!("{e}"))).collect()
    }
}

/// `sum_to`, `countdown`, `first_square_over`, `find_root` and `fact` as Rust writes them.
struct RustReference;

impl RustReference {
    /// `sum_to` as Rust writes it, on `u16` (the `runtime` integers wrap at their width).
    fn sum_to(n: u16) -> u16 {
        let (mut s, mut i) = (0u16, 0u16);
        while i < n {
            s = s.wrapping_add(i);
            i = i.wrapping_add(1);
        }
        s
    }

    /// `countdown` as Rust writes it.
    fn countdown(n: u16) -> u16 {
        let mut s = 0u16;
        for k in (0..=n).rev() {
            if k == 3 {
                continue;
            }
            if k < 2 {
                break;
            }
            s = s.wrapping_mul(2);
            s = s.wrapping_add(k);
        }
        s
    }

    /// `first_square_over` as Rust writes it.
    fn first_square_over(limit: u16) -> u16 {
        let mut i = 1u16;
        loop {
            if i.wrapping_mul(i) > limit {
                break i;
            }
            i = i.wrapping_add(1);
        }
    }

    /// `find_root` as Rust writes it.
    fn find_root(n: u16) -> u16 {
        for k in 0..n {
            if k.wrapping_mul(k) == 49 {
                return k;
            }
        }
        255
    }

    /// `fact` as Rust writes it, on `u16`.
    fn fact(n: u16) -> u16 {
        if n < 2 { 1 } else { n.wrapping_mul(RustReference::fact(n - 1)) }
    }
}

#[test]
fn known_control_prints_plain_rust_and_runs() {
    // CV-01 to CV-03: a mutable local, compound assignment, `while`, `for` (inclusive and
    // reversed), `loop` with a `break` value, `continue`, `break` and `return` from inside a loop,
    // on integers and on a real
    let ir = Functions::library();
    let functions = Functions::printed(&ir);
    let text = functions.join("\n");

    // the text is plain Rust, its path and origin in the comment above each function, and each
    // loop counted by its own `runtime::Trips` naming where the loop was written (Q5 (b))
    assert!(text.contains("// fn sum_to @ control.msl:1:1"), "{text}");
    assert!(text.contains("let mut s = runtime::UnsignedInteger::<16>::new(0);"), "{text}");
    assert!(text.contains("while i < n {"), "{text}");
    assert!(text.contains("s = s + i;"), "{text}");
    assert!(text.contains("let mut trips_ = runtime::Trips::new(\"while @ control.msl:3:1\");"), "{text}");
    assert!(text.contains("for index_ in (runtime::UnsignedInteger::<16>::new(0).get()..=n.get()).rev() {"), "{text}");
    assert!(text.contains("continue"), "{text}");
    assert!(text.contains("break i"), "{text}");
    assert!(text.contains("return k"), "{text}");
    assert!(text.contains("y = y * R::constant(2.0);"), "{text}");

    let u = |v: u16| format!("runtime::UnsignedInteger::<16>::new({v})");
    let (inputs, mut main, mut expected) = ([0u16, 1, 2, 3, 4, 10, 50, 300], String::from("fn main() {\n"), Vec::new());
    for n in inputs {
        main += &format!("    println!(\"sum_to {n} {{}}\", sum_to({}).get());\n", u(n));
        expected.push(format!("sum_to {n} {}", RustReference::sum_to(n)));
        main += &format!("    println!(\"countdown {n} {{}}\", countdown({}).get());\n", u(n));
        expected.push(format!("countdown {n} {}", RustReference::countdown(n)));
        main += &format!("    println!(\"first_square_over {n} {{}}\", first_square_over({}).get());\n", u(n));
        expected.push(format!("first_square_over {n} {}", RustReference::first_square_over(n)));
        main += &format!("    println!(\"find_root {n} {{}}\", find_root({}).get());\n", u(n));
        expected.push(format!("find_root {n} {}", RustReference::find_root(n)));
    }
    main += "    println!(\"doubled {}\", doubled::<f64>(1.5, runtime::UnsignedInteger::<8>::new(5)));\n}\n";
    expected.push(format!("doubled {}", 1.5f64 * 32.0));
    let out = Probe::run(&functions, &main);
    assert_eq!(out.lines().collect::<Vec<_>>(), expected.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn a_known_loop_past_the_bound_panics_naming_it() {
    // Q5 (b): a loop that never ends is a panic naming the loop, not a hang: `loop {}` made of
    // `let mut i = 0; loop { i += 1; }` at control.msl:50
    let u16 = ValueAliases::unsigned(16);
    let mut b = IrBuilder::new();
    let locals = vec![Functions::local("i", u16.clone(), true)];
    let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 51, 5);
    let zero = x.integer(0, u16.clone());
    let let_i = x.let_(0, zero);
    let one = x.integer(1, u16.clone());
    let step = Functions::assign(&mut b, 0, Some(BinaryOp::Add), one);
    let looped = Functions::control(&mut b, Expression::Loop { body: vec![step] }, ValueType::Unit, 52);
    let looped = b.statement(Statement::Expression(looped));
    let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 53, 5);
    let body = x.block(vec![let_i, looped], None, ValueType::Unit);
    Functions::define(&mut b, "spin", 50, locals, 0, ValueType::Unit, body);
    let ir = Alone::finish(b);
    let main = "fn main() {\n    let caught = std::panic::catch_unwind(|| spin());\n    let payload = caught.err().expect(\"the loop panics\");\n    println!(\"{}\", payload.downcast_ref::<String>().expect(\"text\"));\n}\n";
    let out = Probe::run(&Functions::printed(&ir), main);
    assert!(out.contains("loop @ control.msl:52:1") && out.contains("16777216"), "{out}");
}

#[test]
fn an_exit_in_the_condition_of_a_while_leaves_the_loop_around_it() {
    // §1.8.10: the `break` in the condition is of the `for`, which Rust takes only with its label. control.msl:70
    //   fn leaves(n: u16) -> u16 { let s = 0; for k in 0..n { while (if k == 3 { break } else { s < 5 }) { s += 1; } s += 10; } s }
    let (u16, boolean) = (ValueAliases::unsigned(16), ValueType::Bool);
    let mut b = IrBuilder::new();
    let locals = vec![Functions::local("n", u16.clone(), false), Functions::local("s", u16.clone(), true), Functions::local("k", u16.clone(), false)];
    let leave = Functions::control(&mut b, Expression::Break(None), boolean.clone(), 72);
    let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 71, 5);
    let zero = x.integer(0, u16.clone());
    let let_s = x.let_(1, zero);
    let (k, three, s, five) = (x.local(2, u16.clone()), x.integer(3, u16.clone()), x.local(1, u16.clone()), x.integer(5, u16.clone()));
    let is_three = x.bin(BinaryOp::Eq, k, three, boolean.clone());
    let below = x.bin(BinaryOp::LessThan, s, five, boolean.clone());
    let condition = x.if_(is_three, leave, below, boolean);
    let (one, ten, low, high) = (x.integer(1, u16.clone()), x.integer(10, u16.clone()), x.integer(0, u16.clone()), x.local(0, u16.clone()));
    let step = Functions::assign(&mut b, 1, Some(BinaryOp::Add), one);
    let inner = Functions::control(&mut b, Expression::While { condition, body: vec![step] }, ValueType::Unit, 72);
    let inner = b.statement(Statement::Expression(inner));
    let add = Functions::assign(&mut b, 1, Some(BinaryOp::Add), ten);
    let looped = Functions::control(&mut b, Expression::ForRange { local: 2, low, high, inclusive: false, reverse: false, body: vec![inner, add] }, ValueType::Unit, 71);
    let looped = b.statement(Statement::Expression(looped));
    let mut x = DigitalExpressionBuilder::new(&mut b, FILE, 73, 5);
    let result = x.local(1, u16.clone());
    let body = x.block(vec![let_s, looped], Some(result), u16.clone());
    Functions::define(&mut b, "leaves", 70, locals, 1, u16, body);
    let functions = Functions::printed(&Alone::finish(b));
    let text = functions.join("\n");
    // only the loop the exit names has a label
    assert!(text.contains("'loop1: for index_ in") && text.contains("break 'loop1") && !text.contains("'loop2"), "{text}");
    // by hand: 5 + 10, then 10 a pass, and the fourth pass leaves with 35
    let main = "fn main() {\n    for n in [0, 1, 2, 5] { println!(\"{}\", leaves(runtime::UnsignedInteger::<16>::new(n)).get()); }\n}\n";
    assert_eq!(Probe::run(&functions, main).lines().collect::<Vec<_>>(), ["0", "15", "25", "35"]);
}

#[test]
fn a_decided_left_side_never_runs_the_right_side() {
    // `&&` and `||` evaluate the right side only when the left does not decide; the right side
    // here is a division by zero, which panics in the runtime integers, at control.msl:60
    //   fn both(x: u16) -> bool { x != 0 && 100 / x > 5 }
    //   fn either(x: u16) -> bool { x == 0 || 100 / x > 5 }
    let (u16, boolean) = (ValueAliases::unsigned(16), ValueType::Bool);
    let mut b = IrBuilder::new();
    for (name, line, compare, join) in [("both", 61, BinaryOp::Ne, BinaryOp::And), ("either", 62, BinaryOp::Eq, BinaryOp::Or)] {
        let locals = vec![Functions::local("x", u16.clone(), false)];
        let mut x = DigitalExpressionBuilder::new(&mut b, FILE, line, 5);
        let (value, zero) = (x.local(0, u16.clone()), x.integer(0, u16.clone()));
        let left = x.bin(compare, value, zero, boolean.clone());
        let (hundred, divisor) = (x.integer(100, u16.clone()), x.local(0, u16.clone()));
        let quotient = x.bin(BinaryOp::Div, hundred, divisor, u16.clone());
        let five = x.integer(5, u16.clone());
        let right = x.bin(BinaryOp::GreaterThan, quotient, five, boolean.clone());
        let body = x.bin(join, left, right, boolean.clone());
        Functions::define(&mut b, name, line, locals, 1, boolean.clone(), body);
    }
    let ir = Alone::finish(b);
    let u = |v: u16| format!("runtime::UnsignedInteger::<16>::new({v})");
    let mut main = String::from("fn main() {\n");
    for x in [0u16, 4, 50] {
        main += &format!("    println!(\"both {x} {{}}\", both({}));\n    println!(\"either {x} {{}}\", either({}));\n", u(x), u(x));
    }
    main += "}\n";
    let out = Probe::run(&Functions::printed(&ir), &main);
    let expected = ["both 0 false", "either 0 true", "both 4 true", "either 4 true", "both 50 false", "either 50 false"];
    assert_eq!(out.lines().collect::<Vec<_>>(), expected);
}

// ---- T9: a loop of a reaction (CV-08) ----------------------------------------------------------------

/// The compiled `Looper` design, built once.
struct Design {
    compiled: Compiled,
    ir: std::sync::Arc<Ir>,
}

impl Design {
    /// The `Looper` body (control.msl:90): a loop that commits, with an exit on an input.
    ///
    /// ```text
    /// on clk.rise() {
    ///     let mut i = 0;
    ///     loop { q <- i; if stop { break; } i += 1; if i == 2 { break; } }
    /// }
    /// ```
    fn looper(b: &mut IrBuilder) -> BodyId {
        let byte = ValueAliases::unsigned(8);
        let body = b.body(Buck::spec("Looper", FILE, 90));
        for (name, ty, role, col) in [("clk", ValueType::Bool, CarrierRole::In, 20), ("stop", ValueType::Bool, CarrierRole::In, 30), ("q", ValueAliases::unsigned(8), CarrierRole::Out, 40)] {
            b.carrier(body, Buck::carrier(name, ty, role, None, FILE, 90, col)).expect("a body this builder handed out");
        }
        let rise = Buck::rise(b, body, 0, FILE, 91, 8);
        let mut x = DigitalExpressionBuilder::new(b, FILE, 92, 9);
        let zero = x.integer(0, ValueAliases::unsigned(8));
        let let_i = x.let_(0, zero);
        let i = x.local(0, byte.clone());
        let commit = x.commit(2, i, None);
        let stop = x.carrier(1, ValueType::Bool);
        let leave = Functions::control(b, Expression::Break(None), ValueType::Unit, 94);
        let leave = b.statement(Statement::Expression(leave));
        let mut x = DigitalExpressionBuilder::new(b, FILE, 94, 9);
        let if_stop = x.when(stop, vec![leave], None);
        let if_stop = x.statement(if_stop);
        let one = x.integer(1, ValueAliases::unsigned(8));
        let step = Functions::assign(b, 0, Some(BinaryOp::Add), one);
        let mut x = DigitalExpressionBuilder::new(b, FILE, 95, 9);
        let (i, two) = (x.local(0, byte.clone()), x.integer(2, ValueAliases::unsigned(8)));
        let is_two = x.bin(BinaryOp::Eq, i, two, ValueType::Bool);
        let leave = Functions::control(b, Expression::Break(None), ValueType::Unit, 95);
        let leave = b.statement(Statement::Expression(leave));
        let mut x = DigitalExpressionBuilder::new(b, FILE, 95, 9);
        let if_two = x.when(is_two, vec![leave], None);
        let if_two = x.statement(if_two);
        let looped = Functions::control(b, Expression::Loop { body: vec![commit, if_stop, step, if_two] }, ValueType::Unit, 93);
        let looped = b.statement(Statement::Expression(looped));
        Buck::reaction(b, body, vec![rise], vec![let_i, looped], vec![Functions::local("i", byte, true)], FILE, 91);
        body
    }

    fn shared() -> &'static Mutex<Design> {
        static DESIGN: OnceLock<Mutex<Design>> = OnceLock::new();
        DESIGN.get_or_init(|| {
            let mut b = IrBuilder::new();
            Design::looper(&mut b);
            let ir = std::sync::Arc::new(Alone::finish(b));
            let settings = CompileCache::shared().settings();
            let compiled = Transpiler::new(ir.clone()).unwrap_or_else(|e| panic!("{e}")).compile(&settings).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(compiled.report().warnings, "", "the generated source compiles with no warning");
            Mutex::new(Design { compiled, ir })
        })
    }

    fn module() -> &'static RawDeviceType {
        let design = Design::shared().lock().unwrap_or_else(|e| e.into_inner());
        let body = design.ir.bodies().find(|b| b.name() == "Looper").expect("the body").id();
        Modules::module(&design.compiled, body).expect("Looper has a module")
    }
}

/// The reaction of the `Looper` design, run with its `stop` input.
struct LooperReaction;

impl LooperReaction {
    /// The bytes of a `Bit<u8>` or `Bit` pin holding `value`: the value.
    fn pin(value: u8) -> Vec<u8> {
        vec![value]
    }

    /// Runs the reaction with `stop` and returns what it committed: statement, bytes, delay.
    fn run_reaction(stop: u8) -> Vec<(u32, Vec<u8>, f64)> {
        let mut handle = DeviceHandle::create(Design::module(), &[]).expect("an instance");
        let shape = handle.shape();
        let reaction = *shape.reactions.get(0).expect("one reaction");
        let mut input: Vec<Vec<u8>> = Vec::new();
        for c in (0..reaction.reads.len()).map(|i| *reaction.reads.get(i).expect("a read")) {
            assert_eq!(c.aspect, aspect::DISCRETE_PIN_VALUE, "a reaction of this body reads discrete pins");
            let name = shape.discrete_pins.get(c.index as usize).expect("a pin").name.as_str().to_string();
            input.push(match name.as_str() {
                "clk" => LooperReaction::pin(1),
                "stop" => LooperReaction::pin(stop),
                other => panic!("the reaction reads `{other}`"),
            });
        }
        let reads: Vec<&[u8]> = input.iter().map(Vec::as_slice).collect();
        let mut made = Vec::new();
        handle
            .react(0, &reads, &mut |c: RequestedCommit<'_>| {
                made.push((c.commit_site, c.bytes.to_vec(), c.after));
                status::OK
            })
            .expect("the reaction runs");
        made
    }
}

#[test]
fn a_reaction_loop_commits_on_every_iteration_it_runs() {
    // §13: the first iteration commits `q <- 0`, then `stop` decides: low, the loop goes on, `i`
    // becomes 1 and `q <- 1` is committed, then `i == 2` leaves it; high, the loop leaves after
    // the first commit
    assert_eq!(LooperReaction::run_reaction(0), [(0, LooperReaction::pin(0), 0.0), (0, LooperReaction::pin(1), 0.0)]);
    assert_eq!(LooperReaction::run_reaction(1), [(0, LooperReaction::pin(0), 0.0)]);
}

// ---- T10: function values and recursion (CV-05 to CV-07) -------------------------------------------------

#[test]
fn function_values_and_recursion_compile_and_run() {
    // §1.5.10, §1.5.14, §3 rule 12: a function used as a value, called through it, a closure
    // capturing by value, and a recursive function; the recursive function carries a depth, the
    // others keep their text, a closure's parameter written with its type
    let ir = Functions::function_library();
    let functions = Functions::printed(&ir);
    let text = functions.join("\n");
    assert!(text.contains("fn fact(n: runtime::UnsignedInteger<16>, depth_: runtime::ControlDepth) -> runtime::UnsignedInteger<16> {"), "{text}");
    assert!(text.contains("fact(n - runtime::UnsignedInteger::<16>::new(1), depth_.deeper(\"fact\"))"), "{text}");
    assert!(text.contains("fn twice(f: std::rc::Rc<dyn Fn(runtime::UnsignedInteger<16>) -> runtime::UnsignedInteger<16>>, x: runtime::UnsignedInteger<16>) -> runtime::UnsignedInteger<16> {"), "{text}");
    assert!(text.contains("let add: std::rc::Rc<dyn Fn(runtime::UnsignedInteger<16>) -> runtime::UnsignedInteger<16>> = std::rc::Rc::new(move |y: runtime::UnsignedInteger<16>| y + x) as std::rc::Rc<dyn Fn(runtime::UnsignedInteger<16>) -> runtime::UnsignedInteger<16>>;"), "{text}");
    assert!(text.contains("twice(add.clone(), runtime::UnsignedInteger::<16>::new(1))"), "{text}");
    assert!(text.contains("std::rc::Rc::new(move |arg0_| fact(arg0_, runtime::ControlDepth::root())) as std::rc::Rc<dyn Fn(runtime::UnsignedInteger<16>) -> runtime::UnsignedInteger<16>>"), "{text}");

    let mut main = String::from("fn main() {\n");
    let mut expected = Vec::new();
    for n in [0u16, 1, 5, 8] {
        main += &format!("    println!(\"fact {n} {{}}\", fact(runtime::UnsignedInteger::<16>::new({n}), runtime::ControlDepth::root()).get());\n");
        expected.push(format!("fact {n} {}", RustReference::fact(n)));
        main += &format!("    println!(\"demo {n} {{}}\", demo(runtime::UnsignedInteger::<16>::new({n})).get());\n");
        // twice(add, 1) is 1 + x + x; twice(fact, 3) is fact(fact(3))
        expected.push(format!("demo {n} {}", (1 + 2 * n).wrapping_add(RustReference::fact(RustReference::fact(3)))));
    }
    main += "}\n";
    let out = Probe::run(&functions, &main);
    assert_eq!(out.lines().collect::<Vec<_>>(), expected.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn a_function_value_returned_by_a_function_compiles_and_runs() {
    // §1.5.10, §1.5.14: a function's result is a function value, a named function or a closure
    // capturing a real or two function values; every function value is one owned `Rc<dyn Fn>`,
    // so the function is generic over the real its function type holds, and a captured function
    // value is cloned before the `move` closure takes it
    let ir = Functions::returned_function_library();
    let functions = Functions::printed(&ir);
    let text = functions.join("\n");
    assert!(text.contains("fn doubler<R: RuntimeReal>() -> std::rc::Rc<dyn Fn(R) -> R> {\n    std::rc::Rc::new(twice::<R>) as std::rc::Rc<dyn Fn(R) -> R>\n}"), "{text}");
    assert!(text.contains("fn scaler<R: RuntimeReal>(k: R) -> std::rc::Rc<dyn Fn(R) -> R> {\n    std::rc::Rc::new(move |y: R| y * k) as std::rc::Rc<dyn Fn(R) -> R>\n}"), "{text}");
    assert!(text.contains("let f = f.clone();\n        let g = g.clone();\n        std::rc::Rc::new(move |y: R| f(g(y)))"), "{text}");
    assert!(text.contains("(compose(s.clone(), doubler::<R>()))(x) + s(x)"), "{text}");

    let mut main = String::from("fn main() {\n");
    let mut expected = Vec::new();
    main += "    println!(\"doubler {}\", doubler::<f64>()(1.0));\n";
    expected.push(format!("doubler {}", 2.0));
    main += "    println!(\"scaler {}\", scaler::<f64>(4.0)(0.5));\n";
    expected.push(format!("scaler {}", 4.0 * 0.5));
    for v in [0.0f64, 1.5, -2.0] {
        main += &format!("    println!(\"demo {v} {{}}\", demo::<f64>({v:?}));\n");
        expected.push(format!("demo {v} {}", 3.0 * (2.0 * v) + 3.0 * v));
    }
    main += "}\n";
    let out = Probe::run(&functions, &main);
    assert_eq!(out.lines().collect::<Vec<_>>(), expected.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn a_recursion_past_the_depth_bound_faults_by_name() {
    // Q5 (b): a recursion that never ends is a panic naming the function, not a stack overflow
    let ir = Functions::function_library();
    let main = "fn main() {\n    let caught = std::panic::catch_unwind(|| forever(runtime::UnsignedInteger::<16>::new(0), runtime::ControlDepth::root()));\n    let payload = caught.err().expect(\"the recursion panics\");\n    println!(\"{}\", payload.downcast_ref::<String>().expect(\"text\"));\n}\n";
    let out = Probe::run(&Functions::printed(&ir), main);
    assert!(out.contains("forever") && out.contains("1024"), "{out}");
}
