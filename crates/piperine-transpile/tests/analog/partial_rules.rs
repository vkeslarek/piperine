//! The written partials of each operation and method (`Differentiation::with_partials`, derivatives design 6.2), evaluated and
//! held bit for bit to the lane of the dual numbers of the runtime (`RealDual<1>`), at the points of the runtime's own tests
//! and at the edges: a tangent that is 0 at run time under an infinite slope, the exponent 0, ties of `min` and `max`, signed
//! zeros and a NaN operand. Where one operand of a function of two has no tangent by the column, the written code holds no
//! product with it: there the two may differ in the sign of a zero, or the dual number be NaN (a value that is not finite
//! times the absent 0), and nowhere else (design 5.4).

use piperine_ir::{BinaryOp, Differentiation, Expression, ExpressionId, IrBuilder, Local, ReadColumn, Statement, Terminal, UnaryOp, ValueMethod, ValueType};
use piperine_ir_fixtures::machine::{Machine, EvaluationPoint, Value};
use piperine_ir_fixtures::operators::{OperatorWrites, Operators};
use piperine_transpile::runtime::real::{RealDual, RuntimeReal};

/// An operation or a method: its name, how many operands it has, and the number it gives over dual numbers.
type Row = (&'static str, usize, fn(&[RealDual<1>]) -> RealDual<1>);

/// The rows of the table of the design.
const ROWS: &[Row] = &[
    ("add", 2, |v| v[0] + v[1]),
    ("sub", 2, |v| v[0] - v[1]),
    ("mul", 2, |v| v[0] * v[1]),
    ("div", 2, |v| v[0] / v[1]),
    ("rem", 2, |v| v[0] % v[1]),
    ("neg", 1, |v| -v[0]),
    ("exp", 1, |v| v[0].exp()),
    ("ln", 1, |v| v[0].ln()),
    ("sqrt", 1, |v| v[0].sqrt()),
    ("abs", 1, |v| v[0].abs()),
    ("sin", 1, |v| v[0].sin()),
    ("cos", 1, |v| v[0].cos()),
    ("tan", 1, |v| v[0].tan()),
    ("asin", 1, |v| v[0].asin()),
    ("acos", 1, |v| v[0].acos()),
    ("atan", 1, |v| v[0].atan()),
    ("sinh", 1, |v| v[0].sinh()),
    ("cosh", 1, |v| v[0].cosh()),
    ("tanh", 1, |v| v[0].tanh()),
    ("log10", 1, |v| v[0].log10()),
    ("log2", 1, |v| v[0].log2()),
    ("floor", 1, |v| v[0].floor()),
    ("ceil", 1, |v| v[0].ceil()),
    ("round", 1, |v| v[0].round()),
    ("trunc", 1, |v| v[0].trunc()),
    ("fract", 1, |v| v[0].fract()),
    ("signum", 1, |v| v[0].signum()),
    ("to_degrees", 1, |v| v[0].to_degrees()),
    ("to_radians", 1, |v| v[0].to_radians()),
    ("cbrt", 1, |v| v[0].cbrt()),
    ("exp_m1", 1, |v| v[0].exp_m1()),
    ("ln_1p", 1, |v| v[0].ln_1p()),
    ("finite_or_zero", 1, |v| v[0].finite_or_zero()),
    ("powi_0", 1, |v| v[0].powi(0)),
    ("powi_2", 1, |v| v[0].powi(2)),
    ("powi_-3", 1, |v| v[0].powi(-3)),
    ("atan2", 2, |v| v[0].atan2(v[1])),
    ("powf", 2, |v| v[0].powf(v[1])),
    ("hypot", 2, |v| v[0].hypot(v[1])),
    ("min", 2, |v| v[0].min(v[1])),
    ("max", 2, |v| v[0].max(v[1])),
    ("rem_euclid", 2, |v| v[0].rem_euclid(v[1])),
    ("copysign", 2, |v| v[0].copysign(v[1])),
    ("div_euclid", 2, |v| v[0].div_euclid(v[1])),
    ("mul_add", 2, |v| v[0].mul_add(v[1], v[0])),
    ("clamp", 2, |v| v[0].clamp(v[1], v[1] + RealDual::constant(10.0))),
];

/// Which operands move with the column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moving {
    Both,
    First,
    Second,
}

/// The points `(a, b, k)`: the potentials of the two nodes and the param that scales the operands.
const POINTS: &[(f64, f64, f64)] = &[
    (0.5, 2.0, 1.0),
    (1.7, -0.3, 1.0),
    (3.0, 4.5, 1.0),
    (0.0, 0.5, 1.0),
    (1.0, 2.0, 0.0),
    (2.0, 2.0, 1.0),
    (0.0, -0.0, 1.0),
    (-0.0, 0.0, 1.0),
    (f64::NAN, 1.0, 1.0),
    (0.5, f64::NAN, 1.0),
    (1.0, 0.0, 1.0),
    (-2.5, 0.5, 1.0),
    (0.0, 0.0, 1.0),
];

/// The block of one row: `let x = ..; let y = ..;` and the root, the operation over `x` and `y`.
struct RowBlock;

impl RowBlock {
    /// Adds `kind` of type `f64`.
    fn add(b: &mut IrBuilder, kind: Expression) -> ExpressionId {
        b.expression(kind, ValueType::F64, Operators::at())
    }

    /// The potential of node `node`.
    fn probe(b: &mut IrBuilder, node: u32) -> ExpressionId {
        Self::add(b, Expression::Probe { plus: Terminal::Node(node), minus: Terminal::Ground })
    }

    /// `left operator right`.
    fn binary(b: &mut IrBuilder, operator: BinaryOp, left: ExpressionId, right: ExpressionId) -> ExpressionId {
        Self::add(b, Expression::Binary { operator, left, right })
    }

    /// The read of local `local`.
    fn local(b: &mut IrBuilder, local: u32) -> ExpressionId {
        Self::add(b, Expression::Local(local))
    }

    /// `receiver.method(arguments)`.
    fn method(b: &mut IrBuilder, method: ValueMethod, receiver: ExpressionId, arguments: Vec<ExpressionId>) -> ExpressionId {
        Self::add(b, Expression::Method { method, receiver, arguments })
    }

    /// The operation `name` over the locals 0 and 1.
    fn root(b: &mut IrBuilder, name: &str) -> ExpressionId {
        let (x, y) = (Self::local(b, 0), Self::local(b, 1));
        let operator = match name {
            "add" => Some(BinaryOp::Add),
            "sub" => Some(BinaryOp::Sub),
            "mul" => Some(BinaryOp::Mul),
            "div" => Some(BinaryOp::Div),
            "rem" => Some(BinaryOp::Rem),
            _ => None,
        };
        if let Some(operator) = operator {
            return Self::binary(b, operator, x, y);
        }
        if name == "neg" {
            return Self::add(b, Expression::Unary { operator: UnaryOp::Neg, expression: x });
        }
        if let Some(exponent) = name.strip_prefix("powi_") {
            let n = b.expression(Expression::Integer(exponent.parse().expect("an exponent")), ValueType::Integer(32), Operators::at());
            return Self::method(b, ValueMethod::Powi, x, vec![n]);
        }
        let (method, arguments) = match name {
            "exp" => (ValueMethod::Exp, vec![]),
            "ln" => (ValueMethod::Ln, vec![]),
            "sqrt" => (ValueMethod::Sqrt, vec![]),
            "abs" => (ValueMethod::Abs, vec![]),
            "sin" => (ValueMethod::Sin, vec![]),
            "cos" => (ValueMethod::Cos, vec![]),
            "tan" => (ValueMethod::Tan, vec![]),
            "asin" => (ValueMethod::Asin, vec![]),
            "acos" => (ValueMethod::Acos, vec![]),
            "atan" => (ValueMethod::Atan, vec![]),
            "sinh" => (ValueMethod::Sinh, vec![]),
            "cosh" => (ValueMethod::Cosh, vec![]),
            "tanh" => (ValueMethod::Tanh, vec![]),
            "log10" => (ValueMethod::Log10, vec![]),
            "log2" => (ValueMethod::Log2, vec![]),
            "floor" => (ValueMethod::Floor, vec![]),
            "ceil" => (ValueMethod::Ceil, vec![]),
            "round" => (ValueMethod::Round, vec![]),
            "trunc" => (ValueMethod::Trunc, vec![]),
            "fract" => (ValueMethod::Fract, vec![]),
            "signum" => (ValueMethod::Signum, vec![]),
            "to_degrees" => (ValueMethod::ToDegrees, vec![]),
            "to_radians" => (ValueMethod::ToRadians, vec![]),
            "cbrt" => (ValueMethod::Cbrt, vec![]),
            "exp_m1" => (ValueMethod::ExpM1, vec![]),
            "ln_1p" => (ValueMethod::Ln1p, vec![]),
            "finite_or_zero" => (ValueMethod::FiniteOrZero, vec![]),
            "atan2" => (ValueMethod::Atan2, vec![y]),
            "powf" => (ValueMethod::Powf, vec![y]),
            "hypot" => (ValueMethod::Hypot, vec![y]),
            "min" => (ValueMethod::Min, vec![y]),
            "max" => (ValueMethod::Max, vec![y]),
            "rem_euclid" => (ValueMethod::RemEuclid, vec![y]),
            "copysign" => (ValueMethod::Copysign, vec![y]),
            "div_euclid" => (ValueMethod::DivEuclid, vec![y]),
            "mul_add" => {
                let again = Self::local(b, 0);
                (ValueMethod::MulAdd, vec![y, again])
            }
            "clamp" => {
                let ten = Self::add(b, Expression::Real(piperine_ir::IrReal::new(10.0)));
                let again = Self::local(b, 1);
                let high = Self::binary(b, BinaryOp::Add, again, ten);
                (ValueMethod::Clamp, vec![y, high])
            }
            other => panic!("no row {other}"),
        };
        Self::method(b, method, x, arguments)
    }

    /// The operand that moves, `v(a)·k` for `moved` and `v(b)·k` for a still one; both moving, the second is `v(a)·v(b)`.
    fn operand(b: &mut IrBuilder, node: u32, times_node: Option<u32>) -> ExpressionId {
        let left = Self::probe(b, node);
        let right = match times_node {
            Some(other) => Self::probe(b, other),
            None => Self::add(b, Expression::Param(0)),
        };
        Self::binary(b, BinaryOp::Mul, left, right)
    }

    /// The value and the tangent by the pin of node `a` the written code of `name` gives at `point`.
    fn written(name: &str, moving: Moving, (a, b, k): (f64, f64, f64)) -> (f64, f64) {
        let mut outcome = None;
        let ir = Operators::ir(|builder| {
            let x = match moving {
                Moving::Both | Moving::First => Self::operand(builder, 0, None),
                Moving::Second => Self::operand(builder, 1, None),
            };
            let y = match moving {
                Moving::First => Self::operand(builder, 1, None),
                Moving::Both | Moving::Second => Self::operand(builder, 0, Some(1)),
            };
            let statements = vec![builder.statement(Statement::Let { local: 0, initial_value: x }), builder.statement(Statement::Let { local: 1, initial_value: y })];
            let locals = ["x", "y"].map(|name| Local { name: name.into(), value_type: ValueType::F64, mutable: false }).to_vec();
            let root = Self::root(builder, name);
            let code = Differentiation::with_partials(builder, locals, &statements, &[root], &[ReadColumn::Node(0)]).unwrap_or_else(|error| panic!("{name}: {error}"));
            outcome = Some((root, code.partials.get(&(root, ReadColumn::Node(0))).copied(), code.locals.len()));
            OperatorWrites { analog: code.statements, locals: code.locals, ..OperatorWrites::default() }
        });
        let (root, tangent, count) = outcome.expect("written");
        let machine = Machine::new(&ir, EvaluationPoint { abscissa: a, other: b, factor: k, flow: 0.0 });
        let body = ir.top().body();
        let locals = machine.locals_after(body.analog().expect("a block"), count);
        let real = |value: Value| value.real();
        (real(machine.value_with(root, &locals)), tangent.map_or(0.0, |tangent| real(machine.value_with(tangent, &locals))))
    }

    /// The same two numbers over dual numbers: the operands with the derivative each has against `v(a)`.
    fn dual(row: &Row, moving: Moving, (a, b, k): (f64, f64, f64)) -> (f64, f64) {
        let dual = |value: f64, derivative: f64| RealDual::<1> { value, derivatives: [derivative] };
        let x = match moving {
            Moving::Both | Moving::First => dual(a * k, k),
            Moving::Second => dual(b * k, 0.0),
        };
        let y = match moving {
            Moving::First => dual(b * k, 0.0),
            Moving::Both | Moving::Second => dual(a * b, b),
        };
        let result = (row.2)(&[x, y][..row.1]);
        (result.value, result.derivatives[0])
    }
}

/// How a written number is held to the dual's.
struct Bits;

impl Bits {
    /// The bits equal, or both NaN.
    fn same(a: f64, b: f64) -> bool {
        a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
    }

    /// Whether a tangent may differ so where one of two operands does not move: two zeros, or a NaN of the dual.
    fn absent_operand(written: f64, dual: f64) -> bool {
        (written == 0.0 && dual == 0.0) || (dual.is_nan() && !written.is_nan())
    }
}

#[test]
fn every_written_partial_is_the_lane_of_the_dual_number() {
    let mut wrong = Vec::new();
    for row in ROWS {
        for moving in [Moving::Both, Moving::First, Moving::Second] {
            for point in POINTS {
                let (a, b, k) = *point;
                // `clamp` panics on a NaN bound, in both
                if row.0 == "clamp" && ((moving == Moving::First && (b * k).is_nan()) || (moving != Moving::First && (a * b).is_nan())) {
                    continue;
                }
                // the second operand of a function of one is not there to move
                if row.1 == 1 && moving == Moving::Second {
                    continue;
                }
                let written = RowBlock::written(row.0, moving, *point);
                let dual = RowBlock::dual(row, moving, *point);
                let absent = row.1 == 2 && moving != Moving::Both && Bits::absent_operand(written.1, dual.1);
                if !(Bits::same(written.0, dual.0) && (Bits::same(written.1, dual.1) || absent)) {
                    wrong.push(format!("{} {moving:?} at {:?}: written {written:?}, dual {dual:?}", row.0, (a, b, k)));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} rows differ:\n{}", wrong.len(), wrong.join("\n"));
}
