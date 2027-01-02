//! Scope: the IR forms of `analog-operators` (delay sites, convolution sites, noise sources, session parameters,
//! trace sites and symbolic differentiation), built by hand through `IrBuilder`, checked,
//! printed and round-tripped through serde.

use piperine_ir_fixtures::devices;

use piperine_ir_fixtures::operators;

use operators::{Operators, OperatorWrites};

/// A design after a serde round trip.
struct RoundTrip;

impl RoundTrip {
    /// The text of `ir` after a serde round trip, which must equal `ir`.
    fn of(ir: &Ir) -> Ir {
        serde_json::from_str(&serde_json::to_string(ir).expect("serialize")).expect("deserialize")
    }
}

use devices::Devices;

use crate::machine::{Machine, EvaluationPoint};
use crate::tangents::Bench;
use piperine_ir::{
    BodySpec, Branch, BranchKind, EmitField, Expression, ExpressionId, BuildFunctionSpec, Ir, IrBuilder, InstanceSpec, NodeRef, NodeRole, IrReal, Statement, DependencyTarget, Terminal, ValueType, BodyNode, PartialDerivative, TableControl, TableDegree, ValueExtrapolation, BinaryOp as Op2, ValueEnvironment, ValueMethod, NotDifferentiable, Variable, UnaryOp, Local, HistoryOperator, HistoryRole,
};

#[test]
fn a_delay_site_is_built_checked_printed_and_round_tripped() {
    // `i(a, gnd) +> 0.5 * delay_within(a, td, 2e-9)`: one site read once.
    let ir = Operators::ir(|b| {
        let site = Operators::delay_site(b, Some(2e-9));
        OperatorWrites { analog: vec![Operators::contribute_half_the_delay(b, 0)], histories: vec![site], ..OperatorWrites::default() }
    });
    assert_eq!(ir.check(), vec![], "{}", ir);
    let text = ir.to_string();
    assert!(text.contains("delay0(probe(a, gnd), td, 2e-9) \"d\""), "{text}");
    assert!(text.contains("(0.5 * delay0.value)"), "{text}");
    let body = ir.bodies().next().expect("a body");
    assert_eq!(body.history_sites().of(HistoryOperator::Delay).len(), 1);
    assert_eq!(RoundTrip::of(&ir), ir);
    // The site's three parts and the read are dependencies, as a derivative's are.
    assert_eq!(body.dependencies(DependencyTarget::History(HistoryOperator::Delay.site(0), HistoryRole::Input)).nodes, vec![0]);
    assert_eq!(body.dependencies(DependencyTarget::History(HistoryOperator::Delay.site(0), HistoryRole::Time)).params, vec![0]);
    assert!(body.dependencies(DependencyTarget::History(HistoryOperator::Delay.site(0), HistoryRole::Maximum)).nodes.is_empty());
    assert_eq!(body.history_reads(DependencyTarget::Flow(0)), vec![HistoryOperator::Delay.site(0)]);
    assert_eq!(body.dependencies(DependencyTarget::Flow(0)).histories, vec![HistoryOperator::Delay.site(0)]);
    // The output is an unknown of the system: it reaches a sum affinely.
    assert!(body.is_affine(0));
}

#[test]
fn a_delay_input_that_reads_a_site_local_prints_over_the_site_locals_and_round_trips() {
    // the input of a delay site indexes the site's own table: the printer names its local, lists it, and serde keeps it
    let ir = Operators::ir(|b| {
        let mut site = Operators::delay_site(b, Some(2e-9));
        site.input = b.expression(Expression::Local(0), ValueType::F64, Operators::at());
        site.locals = vec![Local { name: "held".into(), value_type: ValueType::F64, mutable: false }];
        OperatorWrites { analog: vec![Operators::contribute_half_the_delay(b, 0)], histories: vec![site], ..OperatorWrites::default() }
    });
    let text = ir.to_string();
    assert!(text.contains("delay0(held, td, 2e-9) \"d\""), "{text}");
    assert!(text.contains("local held: f64"), "the site's local is listed: {text}");
    assert!(!text.contains("<bad local"), "{text}");
    assert_eq!(RoundTrip::of(&ir), ir);
}

#[test]
fn a_convolution_input_prints_over_the_site_locals() {
    // the input and the steady gain of a convolution site index the site's table too, as its closures do
    let ir = Operators::ir(|b| {
        let mut site = Operators::convolution_site(b, None);
        site.input = b.expression(Expression::Local(0), ValueType::F64, Operators::at());
        OperatorWrites { analog: vec![Operators::contribute_the_convolution(b, 0)], histories: vec![site], ..OperatorWrites::default() }
    });
    let text = ir.to_string();
    assert!(text.contains("convolution0(lag, |lag| (lag * td)"), "{text}");
    assert!(text.contains("local lag: f64") && text.contains("local f: f64"), "the site's locals are listed: {text}");
    assert_eq!(RoundTrip::of(&ir), ir);
}

#[test]
fn a_delay_read_out_of_range_or_in_a_function_is_broken() {
    // `delay1` with one site, and `delay0` in a body with none.
    let one_site = Operators::ir(|b| {
        let site = Operators::delay_site(b, None);
        OperatorWrites { analog: vec![Operators::contribute_half_the_delay(b, 1)], histories: vec![site], ..OperatorWrites::default() }
    });
    assert!(Operators::names(&one_site.check(), "delay read of site 1, out of range (1 sites)"), "{:?}", one_site.check());
    let none = Operators::ir(|b| OperatorWrites { analog: vec![Operators::contribute_half_the_delay(b, 0)], histories: vec![], ..OperatorWrites::default() });
    assert!(Operators::names(&none.check(), "delay read of site 0, out of range (0 sites)"), "{:?}", none.check());
    // A function that reads a delay: a function has no body to own the site.
    let in_function = Operators::ir(|b| {
        let read = b.expression(Expression::History(HistoryOperator::Delay.site(0)), ValueType::F64, Operators::at());
        b.function(BuildFunctionSpec { name: "late".into(), origin: Operators::at(), params: vec![], return_type: ValueType::F64, locals: vec![], body: read });
        let site = Operators::delay_site(b, None);
        OperatorWrites { analog: vec![Operators::contribute_half_the_delay(b, 0)], histories: vec![site], ..OperatorWrites::default() }
    });
    assert!(Operators::names(&in_function.check(), "a delay read outside a body"), "{:?}", in_function.check());
}


#[test]
fn a_convolution_site_is_built_checked_printed_and_round_tripped() {
    // `i(a, gnd) +> convolve(a, |lag| lag * td, 1.0, |f| (1.0, f * td), 1e-4)`: one site read once, whose
    // closures read the site's own locals
    let ir = Operators::ir(|b| {
        let site = Operators::convolution_site(b, Some(1e-4));
        OperatorWrites { analog: vec![Operators::contribute_the_convolution(b, 0)], histories: vec![site], ..OperatorWrites::default() }
    });
    assert_eq!(ir.check(), vec![], "{}", ir);
    let text = ir.to_string();
    assert!(text.contains("convolution0(probe(a, gnd), |lag| (lag * td), 1.0, |f| (1.0, (f * td)), 0.0001) \"c\""), "{text}");
    assert!(text.contains("convolution0.value"), "{text}");
    let body = ir.bodies().next().expect("a body");
    assert_eq!(body.history_sites().of(HistoryOperator::Convolution).len(), 1);
    assert_eq!(RoundTrip::of(&ir), ir);
    // each part is a dependency of its own; the closures read the param through their own locals
    assert_eq!(body.dependencies(DependencyTarget::History(HistoryOperator::Convolution.site(0), HistoryRole::Input)).nodes, vec![0]);
    assert_eq!(body.dependencies(DependencyTarget::History(HistoryOperator::Convolution.site(0), HistoryRole::SecondIntegral)).params, vec![0]);
    assert_eq!(body.dependencies(DependencyTarget::History(HistoryOperator::Convolution.site(0), HistoryRole::Response)).params, vec![0]);
    assert!(body.dependencies(DependencyTarget::History(HistoryOperator::Convolution.site(0), HistoryRole::Steady)).params.is_empty());
    assert!(body.dependencies(DependencyTarget::History(HistoryOperator::Convolution.site(0), HistoryRole::AbsoluteTolerance)).params.is_empty());
    assert_eq!(body.history_reads(DependencyTarget::Flow(0)), vec![HistoryOperator::Convolution.site(0)]);
    assert_eq!(body.dependencies(DependencyTarget::Flow(0)).histories, vec![HistoryOperator::Convolution.site(0)]);
    // the output is an unknown of the system: it reaches a sum affinely
    assert!(body.is_affine(0));
}

#[test]
fn a_convolution_read_out_of_range_or_a_closure_local_out_of_its_table_is_broken() {
    // `convolution1` with one site; a site whose closures read locals its table does not hold
    let one_site = Operators::ir(|b| {
        let site = Operators::convolution_site(b, None);
        OperatorWrites { analog: vec![Operators::contribute_the_convolution(b, 1)], histories: vec![site], ..OperatorWrites::default() }
    });
    assert!(Operators::names(&one_site.check(), "convolution read of site 1, out of range (1 sites)"), "{:?}", one_site.check());
    let no_locals = Operators::ir(|b| {
        let mut site = Operators::convolution_site(b, None);
        site.locals.clear();
        OperatorWrites { analog: vec![Operators::contribute_the_convolution(b, 0)], histories: vec![site], ..OperatorWrites::default() }
    });
    assert!(no_locals.check().iter().any(|b| b.item == "body Op convolution 0" && b.what == "closure parameter local 0 out of range"), "{:?}", no_locals.check());
}

#[test]
fn a_noise_source_is_built_checked_printed_and_round_tripped() {
    // `i(a, gnd) +> noise(4e-21, "thermal")`: one source N0 read once.
    let ir = Operators::ir(|b| {
        let source = Operators::noise_site(b, Some("thermal"));
        OperatorWrites { analog: vec![Operators::contribute_the_noise(b, 0)], noise_sources: vec![source], ..OperatorWrites::default() }
    });
    assert_eq!(ir.check(), vec![], "{}", ir);
    let text = ir.to_string();
    assert!(text.contains("noise0(4e-21, \"thermal\") \"n\""), "{text}");
    assert!(text.contains("noise0.value"), "{text}");
    let body = ir.bodies().next().expect("a body");
    assert_eq!(body.noise_sources().len(), 1);
    assert_eq!(RoundTrip::of(&ir), ir);
    assert!(body.dependencies(DependencyTarget::NoiseDensity(0)).nodes.is_empty());
    assert_eq!(body.noise_reads(DependencyTarget::Flow(0)), vec![0]);
    assert_eq!(body.dependencies(DependencyTarget::Flow(0)).noise_sources, vec![0]);
    // An unnamed source prints its group as `none` and round-trips too.
    let unnamed = Operators::ir(|b| {
        let source = Operators::noise_site(b, None);
        OperatorWrites { analog: vec![Operators::contribute_the_noise(b, 0)], noise_sources: vec![source], ..OperatorWrites::default() }
    });
    assert!(unnamed.to_string().contains("noise0(4e-21, none)"), "{unnamed}");
    assert_eq!(RoundTrip::of(&unnamed), unnamed);
}

#[test]
fn a_noise_read_out_of_range_or_in_a_function_is_broken() {
    let none = Operators::ir(|b| OperatorWrites { analog: vec![Operators::contribute_the_noise(b, 0)], ..OperatorWrites::default() });
    assert!(Operators::names(&none.check(), "noise read of source 0, out of range (0 sources)"), "{:?}", none.check());
    let in_function = Operators::ir(|b| {
        let read = b.expression(Expression::Noise(0), ValueType::F64, Operators::at());
        b.function(BuildFunctionSpec { name: "hiss".into(), origin: Operators::at(), params: vec![], return_type: ValueType::F64, locals: vec![], body: read });
        let source = Operators::noise_site(b, None);
        OperatorWrites { analog: vec![Operators::contribute_the_noise(b, 0)], noise_sources: vec![source], ..OperatorWrites::default() }
    });
    assert!(Operators::names(&in_function.check(), "a noise read outside a body"), "{:?}", in_function.check());
}


#[test]
fn a_session_parameter_is_built_checked_printed_and_round_tripped() {
    // `i(a, gnd) +> simparam("gmin").unwrap_or_default()`: one parameter S0, an `Option<f64>` read
    // through its `Value` part.
    let ir = Operators::ir(|b| OperatorWrites { analog: vec![Operators::contribute_the_session_parameter(b, 0)], session_parameters: vec![Operators::gmin()], ..OperatorWrites::default() });
    assert_eq!(ir.check(), vec![], "{}", ir);
    let text = ir.to_string();
    assert!(text.contains("session S0 \"gmin\""), "{text}");
    assert!(text.contains("simparam(\"gmin\")"), "{text}");
    let body = ir.bodies().next().expect("a body");
    assert_eq!(body.session_parameters().len(), 1);
    assert_eq!(RoundTrip::of(&ir), ir);
    // A discrete read: a constant of the sum, listed among the dependencies.
    assert_eq!(body.session_parameter_reads(DependencyTarget::Flow(0)), vec![0]);
    assert_eq!(body.dependencies(DependencyTarget::Flow(0)).session_parameters, vec![0]);
    assert!(body.is_affine(0));
}

#[test]
fn a_session_parameter_read_out_of_range_or_typed_as_a_real_is_broken() {
    let none = Operators::ir(|b| OperatorWrites { analog: vec![Operators::contribute_the_session_parameter(b, 0)], ..OperatorWrites::default() });
    assert!(Operators::names(&none.check(), "session parameter read 0, out of range (0 parameters)"), "{:?}", none.check());
    // the read of whether the run gave the parameter is a `bool`: an `f64` type on it is a mismatch (T250, C148: the read is
    // of one part, the presence or the value, where it was the `Option<f64>` pair)
    let typed = Operators::ir(|b| {
        let read = b.expression(Expression::SessionParameter { parameter: 0, part: piperine_ir::PresencePart::Present }, ValueType::F64, Operators::at());
        OperatorWrites { analog: vec![Operators::contribute(b, read)], session_parameters: vec![Operators::gmin()], ..OperatorWrites::default() }
    });
    assert!(!typed.check().is_empty(), "{typed}");
}

#[test]
fn a_trace_site_is_built_checked_printed_and_round_tripped() {
    let ir = Operators::tracing();
    assert_eq!(ir.check(), vec![], "{}", ir);
    let text = ir.to_string();
    assert!(text.contains("trace0 \"newton\""), "{text}");
    assert!(text.contains("trace0 {f0 = probe(a, gnd), who = \"diode\"}"), "{text}");
    let body = ir.bodies().next().expect("a body");
    assert_eq!(body.traces().len(), 1);
    assert_eq!(RoundTrip::of(&ir), ir);
    // A trace reads what its fields read, and writes no row.
    assert_eq!(body.dependencies(DependencyTarget::Trace(0)).nodes, vec![0]);
}

#[test]
fn a_trace_of_no_value_reads_the_condition_it_stands_under() {
    // whether the record is written is all it has: with no field and with a text alone, its site reads the time
    for text in [false, true] {
        let ir = Operators::tracing_no_value(text);
        assert_eq!(ir.check(), vec![], "{ir}");
        let body = ir.bodies().next().expect("a body");
        let read = body.dependencies(DependencyTarget::Trace(0));
        assert_eq!((read.environment, read.nodes), (vec![ValueEnvironment::Time], vec![]), "{ir}");
    }
}

#[test]
fn the_queries_of_a_body_hold_its_traces_and_its_noise_densities() {
    // a value only one of them reads has a pin because its query is among those of the body
    let traced = Operators::tracing();
    assert!(traced.bodies().next().expect("a body").targets().contains(&DependencyTarget::Trace(0)), "{traced}");
    let noisy = Operators::ir(|b| {
        let source = Operators::noise_site(b, None);
        OperatorWrites { analog: vec![Operators::contribute_the_noise(b, 0)], noise_sources: vec![source], ..OperatorWrites::default() }
    });
    let targets = noisy.bodies().next().expect("a body").targets();
    assert!(targets.contains(&DependencyTarget::NoiseDensity(0)) && targets.contains(&DependencyTarget::Fault), "{noisy}");
}

#[test]
fn a_trace_out_of_range_in_a_function_or_mistyped_is_broken() {
    // A trace of a site the body does not have.
    let none = Operators::ir(|b| OperatorWrites { analog: vec![Operators::trace_the_probe(b, 0)], streams: vec![Operators::newton()], ..OperatorWrites::default() });
    assert!(Operators::names(&none.check(), "trace of site 0, out of range (0 sites)"), "{:?}", none.check());
    // A trace in a function: the analog block alone writes one.
    let in_function = Operators::ir(|b| {
        let trace = Operators::trace_the_probe(b, 0);
        let unit = Operators::expression_builder(b).unit();
        let body = Operators::expression_builder(b).block(vec![trace], Some(unit), ValueType::Unit);
        b.function(BuildFunctionSpec { name: "log".into(), origin: Operators::at(), params: vec![], return_type: ValueType::Unit, locals: vec![], body });
        OperatorWrites { analog: vec![], streams: vec![Operators::newton()], traces: vec![Operators::trace_site()], ..OperatorWrites::default() }
    });
    assert!(Operators::names(&in_function.check(), "a trace outside the analog block of a body"), "{:?}", in_function.check());
    // A field of the wrong type: `x: f64` written a `bool`.
    let mistyped = Operators::ir(|b| {
        let flag = Operators::expression_builder(b).boolean(true);
        let trace = b.statement(Statement::Trace { site: 0, fields: vec![EmitField::Value { field: 0, value: flag }] });
        OperatorWrites { analog: vec![trace], streams: vec![Operators::newton()], traces: vec![Operators::trace_site()], ..OperatorWrites::default() }
    });
    assert!(Operators::names(&mistyped.check(), "the value of a trace field"), "{:?}", mistyped.check());
}

/// Symbolic differentiation: each derivative is built through `Differentiation`, put in
/// an `analog` block and evaluated by a small reference evaluator against its closed form.
struct Calculus;

impl Calculus {
    /// `∂(build)/∂v(a, gnd)` evaluated at `point`: the derivative, and `ir.check()` of the design
    /// that contains it.
    fn derivative_at(variable: Variable, point: EvaluationPoint, build: impl FnOnce(&mut IrBuilder) -> ExpressionId) -> f64 {
        let mut b = IrBuilder::new();
        let expression = build(&mut b);
        let (derivative, locals) = Bench::resolved(&mut b, expression, variable).expect("differentiable");
        let count = locals.len();
        let ir = Bench::finished_in(b, derivative, locals, vec![]);
        Machine::new(&ir, point).value_in_block(derivative, count).real()
    }

    /// The potential variable of the probe `v(a, gnd)`.
    fn with_respect_to_a() -> Variable {
        Variable::Potential { plus: Terminal::Node(0), minus: Terminal::Ground }
    }

    fn at(x: f64) -> EvaluationPoint {
        EvaluationPoint { abscissa: x, other: 0.3, factor: 1.5, flow: 0.0 }
    }

    /// The probe `v(a, gnd)`.
    fn variable(b: &mut IrBuilder) -> ExpressionId {
        Operators::expression_builder(b).probe(Terminal::Node(0), Terminal::Ground)
    }

    /// The param `k`.
    fn gain(b: &mut IrBuilder) -> ExpressionId {
        b.expression(Expression::Param(0), ValueType::F64, Operators::at())
    }

    fn literal(b: &mut IrBuilder, v: f64) -> ExpressionId {
        Operators::expression_builder(b).real(v)
    }

    fn math(b: &mut IrBuilder, f: ValueMethod, arg: ExpressionId) -> ExpressionId {
        Operators::expression_builder(b).math(f, arg)
    }

    fn binary(b: &mut IrBuilder, op: Op2, l: ExpressionId, r: ExpressionId) -> ExpressionId {
        Operators::expression_builder(b).binary(op, l, r)
    }

    fn method(b: &mut IrBuilder, method: ValueMethod, receiver: ExpressionId, args: Vec<ExpressionId>) -> ExpressionId {
        b.expression(Expression::Method { method, receiver, arguments: args }, ValueType::F64, Operators::at())
    }

    /// Whether `actual` equals `expected` to a relative 1e-12.
    fn agree(row: &str, actual: f64, expected: f64) {
        let bound = 1e-12 * expected.abs().max(1.0);
        assert!((actual - expected).abs() <= bound, "{row}: derivative {actual}, closed form {expected}");
    }
}

#[test]
fn each_form_differentiates_by_the_rule_of_its_row() {
    let k = 1.5f64;
    // (row, x, build over x and k, the closed form of the derivative)
    type Build = fn(&mut IrBuilder) -> ExpressionId;
    let rows: Vec<(&str, f64, Build, fn(f64, f64) -> f64)> = vec![
        ("x*x", 0.7, |b| { let (x, y) = (Calculus::variable(b), Calculus::variable(b)); Calculus::binary(b, Op2::Mul, x, y) }, |x, _| 2.0 * x),
        ("x*k + k", 0.7, |b| { let (x, k) = (Calculus::variable(b), Calculus::gain(b)); let p = Calculus::binary(b, Op2::Mul, x, k); let k2 = Calculus::gain(b); Calculus::binary(b, Op2::Add, p, k2) }, |_, k| k),
        ("x - k", 0.7, |b| { let (x, k) = (Calculus::variable(b), Calculus::gain(b)); Calculus::binary(b, Op2::Sub, x, k) }, |_, _| 1.0),
        ("x / k", 0.7, |b| { let (x, k) = (Calculus::variable(b), Calculus::gain(b)); Calculus::binary(b, Op2::Div, x, k) }, |_, k| 1.0 / k),
        ("k / x", 0.7, |b| { let (k, x) = (Calculus::gain(b), Calculus::variable(b)); Calculus::binary(b, Op2::Div, k, x) }, |x, k| -k / (x * x)),
        ("x / (x + k)", 0.7, |b| { let (x, y, k) = (Calculus::variable(b), Calculus::variable(b), Calculus::gain(b)); let s = Calculus::binary(b, Op2::Add, y, k); Calculus::binary(b, Op2::Div, x, s) }, |x, k| k / ((x + k) * (x + k))),
        ("-x", 0.7, |b| { let x = Calculus::variable(b); b.expression(Expression::Unary { operator: UnaryOp::Neg, expression: x }, ValueType::F64, Operators::at()) }, |_, _| -1.0),
        ("exp(k*x)", 0.7, |b| { let (k, x) = (Calculus::gain(b), Calculus::variable(b)); let p = Calculus::binary(b, Op2::Mul, k, x); Calculus::math(b, ValueMethod::Exp, p) }, |x, k| k * (k * x).exp()),
        ("ln(x)", 0.7, |b| { let x = Calculus::variable(b); Calculus::math(b, ValueMethod::Ln, x) }, |x, _| 1.0 / x),
        ("sqrt(x)", 0.7, |b| { let x = Calculus::variable(b); Calculus::math(b, ValueMethod::Sqrt, x) }, |x, _| 0.5 / x.sqrt()),
        ("abs(x), x > 0", 0.7, |b| { let x = Calculus::variable(b); Calculus::math(b, ValueMethod::Abs, x) }, |_, _| 1.0),
        ("abs(x), x < 0", -0.7, |b| { let x = Calculus::variable(b); Calculus::math(b, ValueMethod::Abs, x) }, |_, _| -1.0),
        ("sin", 0.7, |b| { let x = Calculus::variable(b); Calculus::method(b, ValueMethod::Sin, x, vec![]) }, |x, _| x.cos()),
        ("cos", 0.7, |b| { let x = Calculus::variable(b); Calculus::method(b, ValueMethod::Cos, x, vec![]) }, |x, _| -x.sin()),
        ("tan", 0.7, |b| { let x = Calculus::variable(b); Calculus::method(b, ValueMethod::Tan, x, vec![]) }, |x, _| 1.0 / (x.cos() * x.cos())),
        ("asin", 0.7, |b| { let x = Calculus::variable(b); Calculus::method(b, ValueMethod::Asin, x, vec![]) }, |x, _| 1.0 / (1.0 - x * x).sqrt()),
        ("acos", 0.7, |b| { let x = Calculus::variable(b); Calculus::method(b, ValueMethod::Acos, x, vec![]) }, |x, _| -1.0 / (1.0 - x * x).sqrt()),
        ("atan", 0.7, |b| { let x = Calculus::variable(b); Calculus::method(b, ValueMethod::Atan, x, vec![]) }, |x, _| 1.0 / (1.0 + x * x)),
        ("atan2(x, k)", 0.7, |b| { let (x, k) = (Calculus::variable(b), Calculus::gain(b)); Calculus::method(b, ValueMethod::Atan2, x, vec![k]) }, |x, k| k / (x * x + k * k)),
        ("atan2(k, x)", 0.7, |b| { let (k, x) = (Calculus::gain(b), Calculus::variable(b)); Calculus::method(b, ValueMethod::Atan2, k, vec![x]) }, |x, k| -k / (x * x + k * k)),
        ("sinh", 0.7, |b| { let x = Calculus::variable(b); Calculus::method(b, ValueMethod::Sinh, x, vec![]) }, |x, _| x.cosh()),
        ("cosh", 0.7, |b| { let x = Calculus::variable(b); Calculus::method(b, ValueMethod::Cosh, x, vec![]) }, |x, _| x.sinh()),
        ("tanh", 0.7, |b| { let x = Calculus::variable(b); Calculus::method(b, ValueMethod::Tanh, x, vec![]) }, |x, _| 1.0 - x.tanh() * x.tanh()),
        ("log10", 0.7, |b| { let x = Calculus::variable(b); Calculus::method(b, ValueMethod::Log10, x, vec![]) }, |x, _| 1.0 / (x * std::f64::consts::LN_10)),
        ("log2", 0.7, |b| { let x = Calculus::variable(b); Calculus::method(b, ValueMethod::Log2, x, vec![]) }, |x, _| 1.0 / (x * std::f64::consts::LN_2)),
        ("hypot(x, k)", 0.7, |b| { let (x, k) = (Calculus::variable(b), Calculus::gain(b)); Calculus::method(b, ValueMethod::Hypot, x, vec![k]) }, |x, k| x / x.hypot(k)),
        ("powf(x, 3)", 0.7, |b| { let (x, e) = (Calculus::variable(b), Calculus::literal(b, 3.0)); Calculus::method(b, ValueMethod::Powf, x, vec![e]) }, |x, _| 3.0 * x * x),
        ("powf(k, x)", 0.7, |b| { let (k, x) = (Calculus::gain(b), Calculus::variable(b)); Calculus::method(b, ValueMethod::Powf, k, vec![x]) }, |x, k| k.powf(x) * k.ln()),
        ("powf(x, x)", 0.7, |b| { let (x, y) = (Calculus::variable(b), Calculus::variable(b)); Calculus::method(b, ValueMethod::Powf, x, vec![y]) }, |x, _| x.powf(x) * (x.ln() + 1.0)),
        ("min(x, k), below", 0.7, |b| { let (x, k) = (Calculus::variable(b), Calculus::gain(b)); Calculus::method(b, ValueMethod::Min, x, vec![k]) }, |_, _| 1.0),
        ("min(x, k), above", 2.5, |b| { let (x, k) = (Calculus::variable(b), Calculus::gain(b)); Calculus::method(b, ValueMethod::Min, x, vec![k]) }, |_, _| 0.0),
        ("max(x, k), below", 0.7, |b| { let (x, k) = (Calculus::variable(b), Calculus::gain(b)); Calculus::method(b, ValueMethod::Max, x, vec![k]) }, |_, _| 0.0),
        ("max(x, k), above", 2.5, |b| { let (x, k) = (Calculus::variable(b), Calculus::gain(b)); Calculus::method(b, ValueMethod::Max, x, vec![k]) }, |_, _| 1.0),
        ("clamp(x, -1, 1), inside", 0.7, |b| { let (x, lo, hi) = (Calculus::variable(b), Calculus::literal(b, -1.0), Calculus::literal(b, 1.0)); Calculus::method(b, ValueMethod::Clamp, x, vec![lo, hi]) }, |_, _| 1.0),
        ("clamp(x, -1, 1), above", 2.5, |b| { let (x, lo, hi) = (Calculus::variable(b), Calculus::literal(b, -1.0), Calculus::literal(b, 1.0)); Calculus::method(b, ValueMethod::Clamp, x, vec![lo, hi]) }, |_, _| 0.0),
        ("floor(x)", 0.7, |b| { let x = Calculus::variable(b); Calculus::method(b, ValueMethod::Floor, x, vec![]) }, |_, _| 0.0),
        ("signum(x)", 0.7, |b| { let x = Calculus::variable(b); Calculus::method(b, ValueMethod::Signum, x, vec![]) }, |_, _| 0.0),
        ("if x > 0 { x*x } else { -x }, then", 0.7, |b| { let (c, p, q) = (Calculus::variable(b), Calculus::variable(b), Calculus::variable(b)); let z = Calculus::literal(b, 0.0); let cond = Calculus::binary(b, Op2::GreaterThan, c, z); let sq = Calculus::binary(b, Op2::Mul, p, q); let r = Calculus::variable(b); let neg = b.expression(Expression::Unary { operator: UnaryOp::Neg, expression: r }, ValueType::F64, Operators::at()); Operators::expression_builder(b).if_f64(cond, sq, neg) }, |x, _| 2.0 * x),
        ("if x > 0 { x*x } else { -x }, else", -0.7, |b| { let (c, p, q) = (Calculus::variable(b), Calculus::variable(b), Calculus::variable(b)); let z = Calculus::literal(b, 0.0); let cond = Calculus::binary(b, Op2::GreaterThan, c, z); let sq = Calculus::binary(b, Op2::Mul, p, q); let r = Calculus::variable(b); let neg = b.expression(Expression::Unary { operator: UnaryOp::Neg, expression: r }, ValueType::F64, Operators::at()); Operators::expression_builder(b).if_f64(cond, sq, neg) }, |_, _| -1.0),
    ];
    for (row, x, build, closed) in rows {
        Calculus::agree(row, Calculus::derivative_at(Calculus::with_respect_to_a(), Calculus::at(x), build), closed(x, k));
    }
    // powi(x, 3) with an integer exponent: 3·x²
    let powi = Calculus::derivative_at(Calculus::with_respect_to_a(), Calculus::at(0.7), |b| {
        let x = Calculus::variable(b);
        let three = b.expression(Expression::Integer(3), ValueType::Integer(32), Operators::at());
        Calculus::method(b, ValueMethod::Powi, x, vec![three])
    });
    Calculus::agree("powi(x, 3)", powi, 3.0 * 0.7 * 0.7);
}

#[test]
fn the_reversed_probe_and_a_flow_have_their_own_rule() {
    // d v(gnd, a) / d v(a, gnd) = -1: the reversed probe of the same ends.
    let reversed = Calculus::derivative_at(Calculus::with_respect_to_a(), Calculus::at(0.7), |b| Operators::expression_builder(b).probe(Terminal::Ground, Terminal::Node(0)));
    assert_eq!(reversed, -1.0);
    // d (3 * i(b0)) / d i(b0) = 3, and the flow of another branch is held constant.
    let own = Calculus::derivative_at(Variable::Flow { branch: 0 }, Calculus::at(0.7), |b| {
        let (flow, three) = (b.expression(Expression::Flow { branch: 0 }, ValueType::F64, Operators::at()), Calculus::literal(b, 3.0));
        Calculus::binary(b, Op2::Mul, three, flow)
    });
    assert_eq!(own, 3.0);
    let other = Calculus::derivative_at(Variable::Flow { branch: 0 }, Calculus::at(0.7), |b| b.expression(Expression::Flow { branch: 1 }, ValueType::F64, Operators::at()));
    assert_eq!(other, 0.0);
    // a probe is not a flow, and a flow is not a probe
    let probe_of_flow = Calculus::derivative_at(Variable::Flow { branch: 0 }, Calculus::at(0.7), Calculus::variable);
    assert_eq!(probe_of_flow, 0.0);
}

#[test]
fn probes_of_other_branches_are_held_constant() {
    // d v(a, b) / d v(a, gnd) = 0 although v(a, b) moves with node a: another branch (§14.2.3).
    let other = Calculus::derivative_at(Calculus::with_respect_to_a(), Calculus::at(0.7), |b| Operators::expression_builder(b).probe(Terminal::Node(0), Terminal::Node(1)));
    assert_eq!(other, 0.0);
    // d (v(b, gnd) * v(a, gnd)) / d v(a, gnd) = v(b, gnd): the other probe stays a constant factor.
    let held = Calculus::derivative_at(Calculus::with_respect_to_a(), Calculus::at(0.7), |b| {
        let (other, x) = (Operators::expression_builder(b).probe(Terminal::Node(1), Terminal::Ground), Calculus::variable(b));
        Calculus::binary(b, Op2::Mul, other, x)
    });
    Calculus::agree("v(b)*v(a)", held, 0.3);
}

#[test]
fn limit_is_transparent_to_ddx() {
    // d limit(x*x, f) / dx = 2x (§18 rule 3): the limiter does not change the derivative.
    let through = Calculus::derivative_at(Calculus::with_respect_to_a(), Calculus::at(0.7), |b| {
        let (p, q, f) = (Calculus::variable(b), Calculus::variable(b), Calculus::gain(b));
        let square = Calculus::binary(b, Op2::Mul, p, q);
        b.expression(Expression::Limit { site: 0, unlimited: square, limiter: f, seed: None }, ValueType::F64, Operators::at())
    });
    Calculus::agree("limit", through, 1.4);
}

#[test]
fn results_of_other_instances_are_held_constant() {
    // a site's result, an environment read and a session parameter do not move with v(a, gnd)
    for (row, make) in [
        ("delay", Expression::History(HistoryOperator::Delay.site(0))),
        ("noise", Expression::Noise(0)),
        ("rate", Expression::History(HistoryOperator::Derivative.site(0))),
        ("env", Expression::Environment(ValueEnvironment::Temperature)),
        ("simparam", Expression::SessionParameter { parameter: 0, part: piperine_ir::PresencePart::Value }),
    ] {
        let mut b = IrBuilder::new();
        let read = b.expression(make, ValueType::F64, Operators::at());
        let derivative = Bench::resolved(&mut b, read, Calculus::with_respect_to_a()).expect("differentiable").0;
        assert!(matches!(b.expression_kind(derivative), Some(Expression::Real(r)) if r.get() == 0.0), "{row}");
    }
}

#[test]
fn a_call_a_block_with_lets_and_a_second_derivative_differentiate() {
    // g(u, w) = u * u * w; d g(x, k) / dx = 2·x·k, through the tangent function of g
    let call = Calculus::derivative_at(Calculus::with_respect_to_a(), Calculus::at(0.7), |b| {
        let mut e = Operators::expression_builder(b);
        let (u1, u2, w) = (e.local(0), e.local(0), e.local(1));
        let square = e.binary(Op2::Mul, u1, u2);
        let body = e.binary(Op2::Mul, square, w);
        let local = |name: &str| Local { name: name.into(), value_type: ValueType::F64, mutable: false };
        let g = b.function(BuildFunctionSpec { name: "g".into(), origin: Operators::at(), params: vec![local("u"), local("w")], return_type: ValueType::F64, locals: vec![local("u"), local("w")], body });
        let (x, k) = (Calculus::variable(b), Calculus::gain(b));
        Operators::expression_builder(b).call(g, vec![x, k])
    });
    Calculus::agree("g(x, k)", call, 2.0 * 0.7 * 1.5);
    // h(u) = { let t = u * u; t * t }: d h(x) / dx = 4·x³, forward through the `let`
    let block = Calculus::derivative_at(Calculus::with_respect_to_a(), Calculus::at(0.7), |b| {
        let mut e = Operators::expression_builder(b);
        let (u1, u2) = (e.local(0), e.local(0));
        let initial_value = e.binary(Op2::Mul, u1, u2);
        let (t1, t2) = (e.local(1), e.local(1));
        let value = e.binary(Op2::Mul, t1, t2);
        let bind = b.statement(Statement::Let { local: 1, initial_value });
        let body = Operators::expression_builder(b).block(vec![bind], Some(value), ValueType::F64);
        let local = |name: &str| Local { name: name.into(), value_type: ValueType::F64, mutable: false };
        let h = b.function(BuildFunctionSpec { name: "h".into(), origin: Operators::at(), params: vec![local("u")], return_type: ValueType::F64, locals: vec![local("u"), local("t")], body });
        let x = Calculus::variable(b);
        Operators::expression_builder(b).call(h, vec![x])
    });
    Calculus::agree("h(x)", block, 4.0 * 0.7f64.powi(3));
    // a second derivative needs no rule of its own: d²(x³)/dx² = 6x
    let curvature = Calculus::derivative_at(Calculus::with_respect_to_a(), Calculus::at(0.7), |b| {
        let (p, q, r) = (Calculus::variable(b), Calculus::variable(b), Calculus::variable(b));
        let square = Calculus::binary(b, Op2::Mul, p, q);
        let value = Calculus::binary(b, Op2::Mul, square, r);
        b.expression(Expression::Ddx { value, variable: Calculus::with_respect_to_a() }, ValueType::F64, Operators::at())
    });
    Calculus::agree("x^3''", curvature, 6.0 * 0.7);
}

#[test]
fn a_form_with_no_rule_is_not_differentiable_by_name() {
    let refused = |build: &dyn Fn(&mut IrBuilder) -> ExpressionId| -> NotDifferentiable {
        let mut b = IrBuilder::new();
        let expression = build(&mut b);
        Bench::resolved(&mut b, expression, Calculus::with_respect_to_a()).expect_err("refused")
    };
    // a call through a `fn` pointer, a value that is neither a named function nor a closure written in the block, whose
    // argument moves with the leaf
    let through_value = refused(&|b| {
        let callee = Operators::expression_builder(b).local(0);
        let moving = Calculus::variable(b);
        b.expression(Expression::CallValue { callee, arguments: vec![moving] }, ValueType::F64, Operators::at())
    });
    assert_eq!(through_value.form, "a call through a `fn` pointer with a tangent");
    assert_eq!(through_value.origin, Operators::at());
    // a form with no row is a named error, never a silent 0: the levels of a value cast where an `f64` is read
    let cast = refused(&|b| {
        let expression = Calculus::variable(b);
        b.expression(Expression::LevelCast { expression, to: ValueType::F64, tags: None, part: piperine_ir::PresencePart::Value }, ValueType::F64, Operators::at())
    });
    assert_eq!(cast.form, "an `unwrap` or a `cast::<..>`");
    assert_eq!(cast.origin, Operators::at());
}

#[test]
fn a_closure_has_the_tangent_of_what_it_captured_a_function_of_its_own_type() {
    // §14.2.3, the tangent of a function value is that of its environment: the closure `|| x` has the tangent `|| 1`, a
    // closure of its own type, and a closure that reads nothing that moves has the zero tangent `|| 0`
    let mut b = IrBuilder::new();
    let function_type = ValueType::Fn(Vec::new(), Box::new(ValueType::F64));
    let body = Calculus::variable(&mut b);
    let closure = b.expression(Expression::Closure { params: vec![], body }, function_type.clone(), Operators::at());
    let tangent = Bench::resolved(&mut b, closure, Calculus::with_respect_to_a()).expect("a closure differentiates").0;
    assert_eq!(b.expression_type(tangent), Some(&function_type));
    let Some(Expression::Closure { params, body }) = b.expression_kind(tangent).cloned() else { panic!("the tangent is not a closure: {:?}", b.expression_kind(tangent)) };
    assert!(params.is_empty());
    assert!(matches!(b.expression_kind(body), Some(Expression::Real(r)) if r.get() == 1.0), "{:?}", b.expression_kind(body));
    let fixed = Calculus::gain(&mut b);
    let still = b.expression(Expression::Closure { params: vec![], body: fixed }, function_type.clone(), Operators::at());
    let zero = Bench::resolved(&mut b, still, Calculus::with_respect_to_a()).expect("a closure of a constant").0;
    let Some(Expression::Closure { body, .. }) = b.expression_kind(zero).cloned() else { panic!("the zero tangent is not a closure: {:?}", b.expression_kind(zero)) };
    assert!(matches!(b.expression_kind(body), Some(Expression::Real(r)) if r.get() == 0.0), "{:?}", b.expression_kind(body));
}

#[test]
fn the_derivative_of_a_table_is_its_slope_then_each_next_derivative() {
    // §22.2.15 rule 5: the derivative of `table_model(x, ..)` is the slope of its interpolant at `x`, and the derivative of
    // a slope is the derivative of the next order, each times the tangent of the abscissa
    let mut b = IrBuilder::new();
    let abscissa = Calculus::variable(&mut b);
    let control = TableControl { degree: TableDegree::Cubic, low: ValueExtrapolation::Constant, high: ValueExtrapolation::Constant };
    let table = vec![(IrReal::new(0.0), IrReal::new(0.0)), (IrReal::new(1.0), IrReal::new(2.0)), (IrReal::new(2.0), IrReal::new(3.0))];
    let value = b.expression(Expression::Table { abscissa, order: 0, table: table.clone(), control }, ValueType::F64, Operators::at());
    let mut current = value;
    let mut orders = Vec::new();
    for _ in 0..3 {
        current = Bench::resolved(&mut b, current, Calculus::with_respect_to_a()).expect("a table differentiates").0;
        orders.push(match b.expression_kind(current) {
            Some(Expression::Table { order, .. }) => *order,
            other => panic!("the derivative is not an interpolant derivative: {other:?}"),
        });
    }
    assert_eq!(orders, [1, 2, 3]);
    // the abscissa that does not move with the variable has the derivative 0
    let fixed = Calculus::gain(&mut b);
    let still = b.expression(Expression::Table { abscissa: fixed, order: 0, table, control }, ValueType::F64, Operators::at());
    let zero = Bench::resolved(&mut b, still, Calculus::with_respect_to_a()).expect("a fixed table").0;
    assert!(matches!(b.expression_kind(zero), Some(Expression::Real(r)) if r.get() == 0.0));
}

#[test]
fn a_partial_derivative_is_recorded_printed_and_round_tripped() {
    // The derivative itself is an ordinary expression; the record says where `ddx` stood.
    let mut b = IrBuilder::new();
    let el = Devices::electrical(&mut b);
    let origin = Operators::at();
    let value = Operators::expression_builder(&mut b).real(1.0);
    let analog = vec![Operators::contribute(&mut b, value)];
    let body = b.body(BodySpec {
        name: "Op".into(),
        origin: origin.clone(),
        params: vec![],
        nodes: vec![BodyNode { name: "a".into(), nature: el, role: NodeRole::Port, initial_value: None, origin: origin.clone() }],
        branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Ground, kind: BranchKind::Flow }],
        limits: vec![],
        stimuli: vec![],
        locals: vec![],
        analog: Some(analog),
        children: vec![],
    });
    assert_eq!(b.partial_derivative(body, PartialDerivative { name: "v(a, gnd)".into(), origin: origin.clone() }).expect("a body this builder handed out"), 0);
    let top = b.instance(InstanceSpec { path: "Op".into(), name: "Op".into(), body, parent: None, nodes: vec![NodeRef::Ground], params: vec![], origin });
    let ir = b.finish(top);
    assert_eq!(ir.check(), vec![], "{ir}");
    assert!(ir.to_string().contains("ddx0 \"v(a, gnd)\""), "{ir}");
    assert_eq!(ir.bodies().next().expect("a body").partial_derivatives().len(), 1);
    assert_eq!(RoundTrip::of(&ir), ir);
}
