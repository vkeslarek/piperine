//! Scope: the tangents of a power whose exponent is known only in the run (H.2, `powi` and `powf`): at 0 and beside it, to the third
//! order, against `e (e - 1) .. (e - n + 1) x^(e - n)`, which is 0 where a factor is 0 and infinite where `x` is 0 and the power is
//! negative; and which powers carry the choice that says so.

use crate::machine::EvaluationPoint;
use crate::tangent_pass::{Program, TangentPass};
use crate::tangents::Writer;
use piperine_ir::{BinaryOp, Expression, ExpressionId, IrBuilder, Local, Terminal, UnaryOp, ValueMethod, ValueType, Variable};

/// How a power names its exponent.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Exponent {
    /// The param `k`.
    Param,
    /// A local bound to twice half of the param.
    Name,
    /// The potential of node `b`, which another variable moves.
    Potential,
    /// The literal itself, a negative one as the negation of its magnitude.
    Literal(f64),
}

/// The powers under test.
struct Powers;

impl Powers {
    /// The exponents of every row.
    const EXPONENTS: [f64; 5] = [0.0, 1.0, 2.0, 0.5, -1.0];

    /// The point `v(a) = x` where the exponent, however named, is `exponent`.
    fn at(x: f64, exponent: f64) -> EvaluationPoint {
        EvaluationPoint { abscissa: x, other: exponent, factor: exponent, flow: 0.0 }
    }

    /// The program `v(a).method(exponent)`.
    fn program(b: &mut IrBuilder, method: ValueMethod, exponent: Exponent) -> Program {
        let mut s = Writer::new(b);
        let base = s.variable();
        Self::of_base(&mut s, method, base, exponent)
    }

    /// The program `base.method(exponent)`.
    fn of_base(s: &mut Writer<'_>, method: ValueMethod, base: ExpressionId, exponent: Exponent) -> Program {
        let (mut locals, mut statements) = (vec![], vec![]);
        let real = match exponent {
            Exponent::Param => s.gain(),
            Exponent::Potential => s.add(Expression::Probe { plus: Terminal::Node(1), minus: Terminal::Ground }, ValueType::F64),
            Exponent::Literal(value) if value < 0.0 => {
                let magnitude = s.real(-value);
                s.add(Expression::Unary { operator: UnaryOp::Neg, expression: magnitude }, ValueType::F64)
            }
            Exponent::Literal(value) => s.real(value),
            Exponent::Name => {
                let (gain, half, two) = (s.gain(), s.real(0.5), s.real(2.0));
                let halved = s.binary(BinaryOp::Mul, gain, half);
                let whole = s.binary(BinaryOp::Mul, halved, two);
                statements.push(s.bind(0, whole));
                locals.push(Local { name: "m".into(), value_type: ValueType::F64, mutable: false });
                s.local(0, ValueType::F64)
            }
        };
        let exponent = if method == ValueMethod::Powi { s.add(Expression::Cast { expression: real, to: ValueType::Integer(32) }, ValueType::Integer(32)) } else { real };
        Program { locals, statements, value: s.add(Expression::Method { method, receiver: base, arguments: vec![exponent] }, ValueType::F64) }
    }

    /// The derivative of order `order` of `x^e`.
    fn analytic(x: f64, e: f64, order: i32) -> f64 {
        let factor: f64 = (0..order).map(|n| e - f64::from(n)).product();
        if factor == 0.0 { 0.0 } else { factor * x.powf(e - f64::from(order)) }
    }

    /// Holds the program of `method` and `exponent` to [`Powers::analytic`] at each of `points`.
    fn hold(method: ValueMethod, exponent: Exponent, points: &[f64]) {
        for order in 1..=3 {
            let (pass, at) = TangentPass::derivatives(&vec![TangentPass::OWN; order as usize], |b| Self::program(b, method, exponent));
            for e in Self::EXPONENTS {
                if (method == ValueMethod::Powi && e.fract() != 0.0) || matches!(exponent, Exponent::Literal(literal) if literal != e) {
                    continue;
                }
                for x in points {
                    let row = format!("{method:?} {exponent:?} = {e} at {x}, order {order}");
                    let locals = pass.locals_at_point(Self::at(*x, e));
                    assert_eq!(locals[at].real(), if method == ValueMethod::Powi { x.powi(e as i32) } else { x.powf(e) }, "{row}: the value");
                    let (tangent, expected) = (locals[at + 1].real(), Self::analytic(*x, e, order));
                    if expected == 0.0 || expected.is_infinite() {
                        assert_eq!(tangent, expected, "{row}");
                    } else {
                        assert!((tangent - expected).abs() <= 1e-14 * expected.abs(), "{row}: {tangent} and {expected}");
                    }
                }
            }
        }
    }

    /// How many choices the first derivative of a power against `variable` holds.
    fn choices(method: ValueMethod, exponent: Exponent, variable: Variable) -> usize {
        TangentPass::derivatives(&[variable], |b| Self::program(b, method, exponent)).0.choices()
    }
}

#[test]
fn a_power_whose_exponent_is_fixed_in_the_run_has_its_analytic_derivatives() {
    // beside 0 the powers of negative exponents overflow too: `1e-200` to the -2 is infinite
    for exponent in [Exponent::Param, Exponent::Name] {
        for method in [ValueMethod::Powi, ValueMethod::Powf] {
            Powers::hold(method, exponent, &[0.0, 1e-3, 0.7, 1e-200]);
        }
    }
}

#[test]
fn a_power_whose_exponent_may_move_has_its_analytic_derivatives() {
    Powers::hold(ValueMethod::Powf, Exponent::Potential, &[0.0, 1e-3, 0.7]);
    Powers::hold(ValueMethod::Powi, Exponent::Potential, &[0.0, 1e-3, 0.7, 1e-200]);
    // `∂²(a^b)/∂a∂b` at `b = 0` is `1/a`, in both orders: the derivative against `a` is 0 there and moves with `b`
    for variables in [[TangentPass::OWN, TangentPass::OTHER], [TangentPass::OTHER, TangentPass::OWN]] {
        let (pass, at) = TangentPass::derivatives(&variables, |b| Powers::program(b, ValueMethod::Powf, Exponent::Potential));
        assert_eq!(pass.locals_at_point(Powers::at(0.5, 0.0))[at + 1].real(), 2.0, "{variables:?}");
    }
}

#[test]
fn a_power_whose_exponent_is_written_has_its_analytic_derivatives() {
    for e in Powers::EXPONENTS {
        for method in [ValueMethod::Powi, ValueMethod::Powf] {
            Powers::hold(method, Exponent::Literal(e), &[0.0, 1e-3, 0.7, 1e-200]);
        }
    }
}

#[test]
fn a_constant_power_of_a_value_that_bends_has_no_derivative() {
    // `sin(v)^0` at 0, where `0 · powf(0, -1) · cos(0)` is NaN
    for method in [ValueMethod::Powi, ValueMethod::Powf] {
        for order in 1..=3 {
            let (pass, at) = TangentPass::derivatives(&vec![TangentPass::OWN; order], |b| {
                let mut s = Writer::new(b);
                let read = s.variable();
                let base = s.add(Expression::Method { method: ValueMethod::Sin, receiver: read, arguments: vec![] }, ValueType::F64);
                Powers::of_base(&mut s, method, base, Exponent::Param)
            });
            for x in [0.0, 0.3] {
                assert_eq!(pass.locals_at_point(Powers::at(x, 0.0))[at + 1].real(), 0.0, "{method:?} at {x}, order {order}");
            }
        }
    }
}

#[test]
fn only_a_power_whose_exponent_is_known_in_the_run_alone_carries_a_choice() {
    for method in [ValueMethod::Powi, ValueMethod::Powf] {
        for e in Powers::EXPONENTS.into_iter().filter(|e| method == ValueMethod::Powf || e.fract() == 0.0) {
            assert_eq!(Powers::choices(method, Exponent::Literal(e), TangentPass::OWN), 0, "{method:?} to the {e}");
        }
        assert_eq!(Powers::choices(method, Exponent::Param, TangentPass::OWN), 1, "{method:?} to a param");
    }
    // the base does not move: no power is lowered
    assert_eq!(Powers::choices(ValueMethod::Powf, Exponent::Potential, TangentPass::OTHER), 0);
}
