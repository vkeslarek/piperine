//! Scope: the static dependency sets and the affine test. `Body::dependencies` on the
//! five hand-built device bodies (direct addends, `ddt` addends, `limit` and `ac_stim` sites,
//! `where` checks), reached through locals and function calls; the fixed order of each set;
//! `Body::is_affine` with one row per operator of the affine rule.

use piperine_ir_fixtures::devices;

use devices::{Devices, ExpressionBuilder};
use piperine_ir::{
    Addend, BinaryOp, BodyId, BodyNode, BodySpec, Branch, BranchKind, Dependencies, ValueEnvironment, ExpressionId,
    BuildFunctionSpec, Ir, IrBuilder, Local, ValueMethod, NodeRole, Operator, IrOrigin, BodyParam, QuantityRole,
    AnalogSite, Statement, DependencyTarget, Terminal, UnaryOp, ValueType, Expression, Place,
};

/// One device body alone in an IR, with a top instance on ground.
struct One;

impl One {
    fn ir(build: fn(&mut IrBuilder) -> BodyId, params: Vec<f64>) -> (Ir, BodyId) {
        let mut b = IrBuilder::new();
        let body = build(&mut b);
        let top = Devices::alone(&mut b, body, "Top", 1, params);
        (b.finish(top), body)
    }
}

/// An expected set, written field by field.
struct Want;

impl Want {
    fn dependencies(nodes: &[u32], params: &[u32], environment: &[ValueEnvironment], limits: &[u32], stimuli: &[u32]) -> Dependencies {
        Dependencies {
            nodes: nodes.to_vec(),
            params: params.to_vec(),
            environment: environment.to_vec(),
            limits: limits.to_vec(),
            stimuli: stimuli.to_vec(),
            histories: Vec::new(),
            noise_sources: Vec::new(),
            session_parameters: Vec::new(),
        }
    }
}

#[test]
fn dependencies_follow_locals_and_calls() {
    // Resistor: i(p, n) +> v(p, n) / r.
    let (ir, id) = One::ir(Devices::resistor, vec![1000.0]);
    let r = ir.body(id);
    assert_eq!(r.dependencies(DependencyTarget::Flow(0)), Want::dependencies(&[0, 1], &[0], &[], &[], &[]));
    assert_eq!(r.dependencies(DependencyTarget::Charge(0)), Dependencies::default());
    assert!(r.is_affine(0));
    // the `where r > 0.0` check reads r alone
    assert_eq!(r.dependencies(DependencyTarget::Check(0)), Want::dependencies(&[], &[0], &[], &[], &[]));

    // Capacitor: i(p, n) +> ddt(c * v(p, n)).
    let (ir, id) = One::ir(Devices::capacitor, vec![1e-12]);
    let c = ir.body(id);
    assert_eq!(c.dependencies(DependencyTarget::Charge(0)), Want::dependencies(&[0, 1], &[0], &[], &[], &[]));
    assert_eq!(c.dependencies(DependencyTarget::Flow(0)), Dependencies::default());

    // Vsource: v(p, n) +> dc * source_scale() + ac_stim(ac); the potential branch's direct part.
    let (ir, id) = One::ir(Devices::voltage_source, vec![1.0, 0.0]);
    let v = ir.body(id);
    assert_eq!(v.dependencies(DependencyTarget::Flow(0)), Want::dependencies(&[], &[0, 1], &[ValueEnvironment::SourceScale], &[], &[0]));
    assert_eq!(v.dependencies(DependencyTarget::Charge(0)), Dependencies::default());
    assert_eq!(v.dependencies(DependencyTarget::Stimulus(0)), Want::dependencies(&[], &[1], &[], &[], &[]));
    assert!(v.is_affine(0));

    // Isource: the same reads on a flow branch.
    let (ir, id) = One::ir(Devices::current_source, vec![1.0, 0.0]);
    let i = ir.body(id);
    assert_eq!(i.dependencies(DependencyTarget::Flow(0)), Want::dependencies(&[], &[0, 1], &[ValueEnvironment::SourceScale], &[], &[0]));

    // Diode: the direct part reads the limit site, not the nodes behind it; `Temperature`
    // reaches it only through the callee `vt`, `n` only through the local `nvt`.
    let (ir, id) = One::ir(Devices::diode, vec![1e-14, 1.0, 0.0]);
    let d = ir.body(id);
    let (is, n, cj0) = (0, 1, 2);
    assert_eq!(
        d.dependencies(DependencyTarget::Flow(0)),
        Want::dependencies(&[], &[is, n], &[ValueEnvironment::Temperature, ValueEnvironment::Gmin, ValueEnvironment::TemperatureGiven], &[0], &[])
    );
    assert!(!d.is_affine(0));
    assert_eq!(d.dependencies(DependencyTarget::Charge(0)), Want::dependencies(&[], &[cj0], &[], &[0], &[]));
    // The limit site: its input v(a, k), its function (pnjlim over nvt and vcrit) and its seed.
    assert_eq!(
        d.dependencies(DependencyTarget::Limit(0)),
        Want::dependencies(&[0, 1], &[is, n], &[ValueEnvironment::Temperature, ValueEnvironment::TemperatureGiven], &[], &[])
    );
    // A param with no check depends on nothing.
    let (ir, id) = One::ir(Devices::voltage_source, vec![1.0, 0.0]);
    assert_eq!(ir.body(id).dependencies(DependencyTarget::Check(0)), Dependencies::default());
}

/// A two-port body whose single direct addend is built by `value`; params `k0`, `k1`, `k2`;
/// one `limit` site and two `ac_stim` sites; locals 0..4 free for the row.
struct Row;

impl Row {
    const FILE: &'static str = "row.msl";

    fn origin() -> IrOrigin {
        IrOrigin { file: Self::FILE.into(), line: 1, column: 1 }
    }

    /// `value` returns the statements before the contribution and the direct addend.
    fn ir(value: impl FnOnce(&mut IrBuilder) -> (Vec<piperine_ir::StatementId>, ExpressionId)) -> Ir {
        let mut b = IrBuilder::new();
        let el = Devices::electrical(&mut b);
        let (mut statements, value) = value(&mut b);
        statements.push(b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![Addend { operator: Operator::Direct, negated: false, value }],
        }));
        let param = |name: &str| BodyParam {
            name: name.into(),
            value_type: ValueType::F64,
            default: None,
            check: None,
            check_label: None,
            structure: Default::default(),
            source: Default::default(),
            origin: Self::origin(),
        };
        let port = |name: &str| BodyNode { name: name.into(), nature: el, role: NodeRole::Port, initial_value: None, origin: Self::origin() };
        let local = |name: &str| Local { name: name.into(), value_type: ValueType::F64, mutable: false };
        let site = |name: &str| AnalogSite { name: name.into(), origin: Self::origin(), enabled: None };
        let body = b.body(BodySpec {
            name: "Row".into(),
            origin: Self::origin(),
            params: vec![param("k0"), param("k1"), param("k2")],
            nodes: vec![port("p"), port("n")],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            limits: vec![site("l0"), site("l1")],
            stimuli: vec![site("s0"), site("s1")],
            locals: vec![local("x"), local("y"), local("new"), local("old")],
            analog: Some(statements),
            children: vec![],
        });
        let top = Devices::alone(&mut b, body, "Top", 1, vec![1.0, 2.0, 3.0]);
        b.finish(top)
    }

    fn affine(value: impl FnOnce(&mut IrBuilder) -> (Vec<piperine_ir::StatementId>, ExpressionId)) -> bool {
        let ir = Self::ir(value);
        ir.body(BodyId(0)).is_affine(0)
    }

    fn expression_builder(b: &mut IrBuilder) -> ExpressionBuilder<'_> {
        ExpressionBuilder::new(b, Self::FILE, 1, 1)
    }

    fn value(e: &mut ExpressionBuilder<'_>) -> ExpressionId {
        e.probe(Terminal::Node(0), Terminal::Node(1))
    }

    /// `identity(x) = x`.
    fn identity(b: &mut IrBuilder) -> piperine_ir::FunctionId {
        let x = Self::expression_builder(b).local(0);
        b.function(BuildFunctionSpec {
            name: "identity".into(),
            origin: Self::origin(),
            params: vec![Local { name: "x".into(), value_type: ValueType::F64, mutable: false }],
            return_type: ValueType::F64,
            locals: vec![Local { name: "x".into(), value_type: ValueType::F64, mutable: false }],
            body: x,
        })
    }
}

#[test]
fn dependency_sets_have_a_fixed_order() {
    // Reads made in reverse order: v(n, p), then k2, k0; source_scale(), gmin(), temperature();
    // ac_stim site 1 before site 0.
    let ir = Row::ir(|b| {
        let mut e = Row::expression_builder(b);
        let v = e.probe(Terminal::Node(1), Terminal::Node(0));
        let k2 = e.param(2);
        let k0 = e.param(0);
        let a = e.binary(BinaryOp::Mul, v, k2);
        let a = e.binary(BinaryOp::Mul, a, k0);
        let s = e.environment(ValueEnvironment::SourceScale);
        let g = e.environment(ValueEnvironment::Gmin);
        let t = e.environment(ValueEnvironment::Temperature);
        let a = e.binary(BinaryOp::Add, a, s);
        let a = e.binary(BinaryOp::Add, a, g);
        let a = e.binary(BinaryOp::Add, a, t);
        let one = e.real(1.0);
        let s1 = e.stimulus(1, one, None);
        let one = e.real(1.0);
        let s0 = e.stimulus(0, one, None);
        let a = e.binary(BinaryOp::Add, a, s1);
        (vec![], e.binary(BinaryOp::Add, a, s0))
    });
    let dependencies = ir.body(BodyId(0)).dependencies(DependencyTarget::Flow(0));
    assert_eq!(dependencies.nodes, vec![0, 1]);
    assert_eq!(dependencies.params, vec![0, 2]);
    assert_eq!(dependencies.environment, vec![ValueEnvironment::Temperature, ValueEnvironment::Gmin, ValueEnvironment::SourceScale]);
    assert_eq!(dependencies.limits, Vec::<u32>::new());
    assert_eq!(dependencies.stimuli, vec![0, 1]);
    // The same query twice gives the same value (the walk is memoized, not repeated differently).
    assert_eq!(ir.body(BodyId(0)).dependencies(DependencyTarget::Flow(0)), dependencies);
}

#[test]
fn affine_means_probes_meet_only_linear_operators() {
    // `+`: v + v, and v + k0
    assert!(Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let (l, r) = (Row::value(&mut e), Row::value(&mut e));
        (vec![], e.binary(BinaryOp::Add, l, r))
    }));
    assert!(Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let (l, r) = (Row::value(&mut e), e.param(0));
        (vec![], e.binary(BinaryOp::Add, l, r))
    }));
    // `-`: k0 - v
    assert!(Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let (l, r) = (e.param(0), Row::value(&mut e));
        (vec![], e.binary(BinaryOp::Sub, l, r))
    }));
    // unary `-`: -v
    assert!(Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let v = Row::value(&mut e);
        (vec![], e.unary(UnaryOp::Neg, v))
    }));
    // `*` by a constant, on either side: k0 * v, v * 2.0
    assert!(Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let (l, r) = (e.param(0), Row::value(&mut e));
        (vec![], e.binary(BinaryOp::Mul, l, r))
    }));
    assert!(Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let (l, r) = (Row::value(&mut e), e.real(2.0));
        (vec![], e.binary(BinaryOp::Mul, l, r))
    }));
    // `/` by a constant: v / (k0 * gmin()) — params and environment reads are constants
    assert!(Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let v = Row::value(&mut e);
        let (k, g) = (e.param(0), e.environment(ValueEnvironment::Gmin));
        let d = e.binary(BinaryOp::Mul, k, g);
        (vec![], e.binary(BinaryOp::Div, v, d))
    }));
    // ... and through locals: let x = v; x * k0
    assert!(Row::affine(|b| {
        let v = Row::value(&mut Row::expression_builder(b));
        let let_x = b.statement(Statement::Let { local: 0, initial_value: v });
        let mut e = Row::expression_builder(b);
        let (x, k) = (e.local(0), e.param(0));
        (vec![let_x], e.binary(BinaryOp::Mul, x, k))
    }));
    // `*` by a probe: v * v; also through a local
    assert!(!Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let (l, r) = (Row::value(&mut e), Row::value(&mut e));
        (vec![], e.binary(BinaryOp::Mul, l, r))
    }));
    assert!(!Row::affine(|b| {
        let v = Row::value(&mut Row::expression_builder(b));
        let let_x = b.statement(Statement::Let { local: 0, initial_value: v });
        let mut e = Row::expression_builder(b);
        let (x, v) = (e.local(0), Row::value(&mut e));
        (vec![let_x], e.binary(BinaryOp::Mul, x, v))
    }));
    // `/` by a probe: k0 / v
    assert!(!Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let (l, r) = (e.param(0), Row::value(&mut e));
        (vec![], e.binary(BinaryOp::Div, l, r))
    }));
    // `*` by an expression that reads a limit site: v * limit(v, |new, old| new, 0.0)
    assert!(!Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let v = Row::value(&mut e);
        let x = Row::value(&mut e);
        let new = e.local(2);
        let f = e.closure(vec![2, 3], new);
        let seed = e.real(0.0);
        let lim = e.limit(0, x, f, Some(seed));
        (vec![], e.binary(BinaryOp::Mul, v, lim))
    }));
    // a call of a probe: identity(v)
    assert!(!Row::affine(|b| {
        let f = Row::identity(b);
        let mut e = Row::expression_builder(b);
        let v = Row::value(&mut e);
        (vec![], e.call(f, vec![v]))
    }));
    // a call of constants is a constant: identity(k0) * v
    assert!(Row::affine(|b| {
        let f = Row::identity(b);
        let mut e = Row::expression_builder(b);
        let k = e.param(0);
        let c = e.call(f, vec![k]);
        let v = Row::value(&mut e);
        (vec![], e.binary(BinaryOp::Mul, c, v))
    }));
    // a catalogue method of a probe: exp(v)
    assert!(!Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let v = Row::value(&mut e);
        (vec![], e.math(ValueMethod::Exp, v))
    }));
    // an `if` on a constant: if k0 > 0.0 { v } else { -v }
    assert!(Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let (k, z) = (e.param(0), e.real(0.0));
        let cond = e.binary(BinaryOp::GreaterThan, k, z);
        let v = Row::value(&mut e);
        let v2 = Row::value(&mut e);
        let neg = e.unary(UnaryOp::Neg, v2);
        (vec![], e.if_f64(cond, v, neg))
    }));
    // an `if` on a probe: if v > 0.0 { v } else { 0.0 }
    assert!(!Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let (v, z) = (Row::value(&mut e), e.real(0.0));
        let cond = e.binary(BinaryOp::GreaterThan, v, z);
        let v = Row::value(&mut e);
        let z = e.real(0.0);
        (vec![], e.if_f64(cond, v, z))
    }));
    // an addend that reads no probe at all is affine (a constant): k0 * gmin()
    assert!(Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let (k, g) = (e.param(0), e.environment(ValueEnvironment::Gmin));
        (vec![], e.binary(BinaryOp::Mul, k, g))
    }));
}

/// `limit(p, |new, old| new, 0.0, b: n)` at `site`: the limited iterate of the branch potential.
struct Limited;

impl Limited {
    fn read(e: &mut ExpressionBuilder<'_>, site: u32) -> ExpressionId {
        let x = Row::value(e);
        let new = e.local(2);
        let f = e.closure(vec![2, 3], new);
        let seed = e.real(0.0);
        e.limit(site, x, f, Some(seed))
    }
}

#[test]
fn a_limit_read_and_a_constant_if_keep_the_class() {
    // IR-10 AC 1: a `limit` read stands for the limited iterate of its input, an ABI read
    // (ABI §6.2, ABI §6.3): it is classed like a probe. `k0 * limit(v)` is affine...
    assert!(Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let k = e.param(0);
        let lim = Limited::read(&mut e, 0);
        (vec![], e.binary(BinaryOp::Mul, k, lim))
    }));
    // ... `limit(v) + v` is affine ...
    assert!(Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let lim = Limited::read(&mut e, 0);
        let v = Row::value(&mut e);
        (vec![], e.binary(BinaryOp::Add, lim, v))
    }));
    // ... and `limit(v) * limit(v)`, a product of two reads, is not.
    assert!(!Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let l0 = Limited::read(&mut e, 0);
        let l1 = Limited::read(&mut e, 1);
        (vec![], e.binary(BinaryOp::Mul, l0, l1))
    }));
    // `gmin() * limit(v)` reads the environment and the site, not the probed nodes: the input is
    // the site's own dependency.
    let ir = Row::ir(|b| {
        let mut e = Row::expression_builder(b);
        let g = e.environment(ValueEnvironment::Gmin);
        let lim = Limited::read(&mut e, 0);
        (vec![], e.binary(BinaryOp::Mul, g, lim))
    });
    let body = ir.body(BodyId(0));
    assert!(body.is_affine(0));
    assert_eq!(body.dependencies(DependencyTarget::Flow(0)), Want::dependencies(&[], &[], &[ValueEnvironment::Gmin], &[0], &[]));
    assert_eq!(body.dependencies(DependencyTarget::Limit(0)), Want::dependencies(&[0, 1], &[], &[], &[], &[]));

    // IR-10 AC 2: an `if` whose condition reads no probe and no `limit` site joins its arms.
    // Both arms affine: affine.
    assert!(Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let (k, z) = (e.param(0), e.real(0.0));
        let cond = e.binary(BinaryOp::GreaterThan, k, z);
        let (v, k1) = (Row::value(&mut e), e.param(1));
        let then = e.binary(BinaryOp::Mul, k1, v);
        let other = Row::value(&mut e);
        (vec![], e.if_f64(cond, then, other))
    }));
    // One arm nonlinear: not affine.
    assert!(!Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let (k, z) = (e.param(0), e.real(0.0));
        let cond = e.binary(BinaryOp::GreaterThan, k, z);
        let v = Row::value(&mut e);
        let then = e.math(ValueMethod::Exp, v);
        let other = Row::value(&mut e);
        (vec![], e.if_f64(cond, then, other))
    }));
    // A condition on a `limit` read: not affine, though both arms are.
    assert!(!Row::affine(|b| {
        let mut e = Row::expression_builder(b);
        let lim = Limited::read(&mut e, 0);
        let z = e.real(0.0);
        let cond = e.binary(BinaryOp::GreaterThan, lim, z);
        let (v, w) = (Row::value(&mut e), Row::value(&mut e));
        (vec![], e.if_f64(cond, v, w))
    }));
}

#[test]
fn a_shared_expression_is_walked_once() {
    // `acc = acc + acc` 40 times on one id: 2^40 paths through 41 expressions.
    let ir = Row::ir(|b| {
        let mut e = Row::expression_builder(b);
        let mut acc = Row::value(&mut e);
        for _ in 0..40 {
            acc = e.binary(BinaryOp::Add, acc, acc);
        }
        (vec![], acc)
    });
    let started = std::time::Instant::now();
    let body = ir.body(BodyId(0));
    assert_eq!(body.dependencies(DependencyTarget::Flow(0)), Want::dependencies(&[0, 1], &[], &[], &[], &[]));
    assert!(body.is_affine(0));
    assert!(started.elapsed() < std::time::Duration::from_secs(5), "took {:?}", started.elapsed());
}

#[test]
fn a_deep_expression_is_walked_without_native_stack() {
    // `v(p, n) + 1.0 + ... + 1.0`, 10 000 terms left-associated, asked on a 2 MiB thread (the
    // test harness default) in the debug profile: the walk must not grow the native stack.
    let dependencies = std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            let ir = Row::ir(|b| {
                let mut e = Row::expression_builder(b);
                let mut acc = Row::value(&mut e);
                for _ in 0..10_000 {
                    let one = e.real(1.0);
                    acc = e.binary(BinaryOp::Add, acc, one);
                }
                (vec![], acc)
            });
            let body = ir.body(BodyId(0));
            (body.dependencies(DependencyTarget::Flow(0)), body.is_affine(0))
        })
        .expect("spawn")
        .join()
        .expect("the walk returns");
    assert_eq!(dependencies, (Want::dependencies(&[0, 1], &[], &[], &[], &[]), true));
}

#[test]
fn a_doubling_call_chain_is_walked_once_per_signature() {
    // 25 functions: `f24(x) = x`, `f_i(x) = f_{i+1}(x) + f_{i+1}(x)`, `f0` called once from the
    // addend: 2^25 call paths, one per distinct (function, argument) pair to walk.
    let ir = Row::ir(|b| {
        let x = Local { name: "x".into(), value_type: ValueType::F64, mutable: false };
        let function = |b: &mut IrBuilder, name: String, body: ExpressionId| {
            b.function(BuildFunctionSpec {
                name,
                origin: Row::origin(),
                params: vec![x.clone()],
                return_type: ValueType::F64,
                locals: vec![x.clone()],
                body,
            })
        };
        let mut e = Row::expression_builder(b);
        let body = e.local(0);
        let mut callee = function(b, "f24".into(), body);
        for i in (0..24).rev() {
            let mut e = Row::expression_builder(b);
            let (a, c) = (e.local(0), e.local(0));
            let (l, r) = (e.call(callee, vec![a]), e.call(callee, vec![c]));
            let sum = e.binary(BinaryOp::Add, l, r);
            callee = function(b, format!("f{i}"), sum);
        }
        let mut e = Row::expression_builder(b);
        let v = Row::value(&mut e);
        (vec![], e.call(callee, vec![v]))
    });
    let started = std::time::Instant::now();
    let body = ir.body(BodyId(0));
    assert_eq!(body.dependencies(DependencyTarget::Flow(0)), Want::dependencies(&[0, 1], &[], &[], &[], &[]));
    assert!(!body.is_affine(0));
    assert!(started.elapsed() < std::time::Duration::from_secs(1), "took {:?}", started.elapsed());
}

/// `let x = v(p, n); for y in 0..4 { if <exit> { break; } x = x * 2.0; }`, the contribution `x`: the loop's exit decides
/// how many doublings run.
struct ExitRow;

impl ExitRow {
    /// The statements and the addend of the row, the exit's condition built by `condition` (the `break` is a `continue` when
    /// `continues`).
    fn build(b: &mut IrBuilder, condition: fn(&mut ExpressionBuilder<'_>) -> ExpressionId, continues: bool) -> (Vec<piperine_ir::StatementId>, ExpressionId) {
        let mut e = Row::expression_builder(b);
        let start = Row::value(&mut e);
        let cond = condition(&mut e);
        let (read, two) = (e.local(0), e.real(2.0));
        let doubled = e.binary(BinaryOp::Mul, read, two);
        let (low, high) = (e.real(0.0), e.real(4.0));
        let unit = e.unit();
        let declare = b.statement(Statement::Let { local: 0, initial_value: start });
        let exit = b.expression(if continues { Expression::Continue } else { Expression::Break(None) }, ValueType::Unit, Row::origin());
        let exit = b.statement(Statement::Expression(exit));
        let arm = Row::expression_builder(b).block(vec![exit], None, ValueType::Unit);
        let guarded = b.expression(Expression::If { condition: cond, then: arm, otherwise: unit }, ValueType::Unit, Row::origin());
        let guarded = b.statement(Statement::Expression(guarded));
        let assign = b.statement(Statement::Assign { place: Place { local: 0, path: vec![] }, operator: None, value: doubled });
        let looped = b.expression(Expression::ForRange { local: 1, low, high, inclusive: false, reverse: false, body: vec![guarded, assign] }, ValueType::Unit, Row::origin());
        let looped = b.statement(Statement::Expression(looped));
        let value = Row::expression_builder(b).local(0);
        (vec![declare, looped], value)
    }

    /// `v(p, n) > 1.0`: a condition on a potential.
    fn on_potential(e: &mut ExpressionBuilder<'_>) -> ExpressionId {
        let (v, one) = (Row::value(e), e.real(1.0));
        e.binary(BinaryOp::GreaterThan, v, one)
    }

    /// `k0 > 1.0`: a condition on a param.
    fn on_param(e: &mut ExpressionBuilder<'_>) -> ExpressionId {
        let (k, one) = (e.param(0), e.real(1.0));
        e.binary(BinaryOp::GreaterThan, k, one)
    }
}

/// `let x = v(p, n); if k0 > 1.0 { x = v(n, p); } while k1 > 0.0 { x = 1.0; }`, and the same with `x += 1.0` in the loop, `x`
/// read nowhere else. The loop can fault (its trip bound), so the function that reports faults runs it, and with it the
/// statements that wrote `x` before: it reads `k0`, the param of the condition of the `if`, besides the `k1` of the loop.
#[test]
fn a_faulting_statement_that_assigns_a_local_reads_what_the_writes_before_it_read() {
    for operator in [None, Some(BinaryOp::Add)] {
        let ir = Row::ir(|b| {
            let mut e = Row::expression_builder(b);
            let (start, other, value) = (Row::value(&mut e), e.probe(Terminal::Node(1), Terminal::Node(0)), Row::value(&mut e));
            let (k0, one, k1, zero, step) = (e.param(0), e.real(1.0), e.param(1), e.real(0.0), e.real(1.0));
            let condition = e.binary(BinaryOp::GreaterThan, k0, one);
            let running = e.binary(BinaryOp::GreaterThan, k1, zero);
            let unit = e.unit();
            let declare = b.statement(Statement::Let { local: 0, initial_value: start });
            let set = b.statement(Statement::Assign { place: Place { local: 0, path: vec![] }, operator: None, value: other });
            let arm = Row::expression_builder(b).block(vec![set], None, ValueType::Unit);
            let guarded = b.expression(Expression::If { condition, then: arm, otherwise: unit }, ValueType::Unit, Row::origin());
            let guarded = b.statement(Statement::Expression(guarded));
            let written = b.statement(Statement::Assign { place: Place { local: 0, path: vec![] }, operator, value: step });
            let looped = b.expression(Expression::While { condition: running, body: vec![written] }, ValueType::Unit, Row::origin());
            let looped = b.statement(Statement::Expression(looped));
            (vec![declare, guarded, looped], value)
        });
        assert_eq!(ir.body(BodyId(0)).dependencies(DependencyTarget::Fault).params, vec![0, 1], "{operator:?}");
    }
}

/// A body whose `analog` block is a chain of `let`s, each reading the one before it twice and a param of its own,
/// and the direct scan of what its contribution reads, through the `let`s.
struct LetChain;

impl LetChain {
    const FILE: &'static str = "chain.msl";

    fn origin() -> IrOrigin {
        IrOrigin { file: Self::FILE.into(), line: 1, column: 1 }
    }

    /// `let c0 = v(p, n) * k0; let ci = c(i-1) * ki + c(i-1); i(p, n) +> c(links-1)`.
    fn ir(links: u32) -> Ir {
        let mut b = IrBuilder::new();
        let el = Devices::electrical(&mut b);
        let mut statements = Vec::new();
        for link in 0..links {
            let mut e = ExpressionBuilder::new(&mut b, Self::FILE, 1, 1);
            let own = e.param(link);
            let value = if link == 0 {
                let v = e.probe(Terminal::Node(0), Terminal::Node(1));
                e.binary(BinaryOp::Mul, v, own)
            } else {
                let (first, second) = (e.local(link - 1), e.local(link - 1));
                let scaled = e.binary(BinaryOp::Mul, first, own);
                e.binary(BinaryOp::Add, scaled, second)
            };
            statements.push(b.statement(Statement::Let { local: link, initial_value: value }));
        }
        let last = ExpressionBuilder::new(&mut b, Self::FILE, 1, 1).local(links - 1);
        statements.push(b.statement(Statement::Contribute { branch: 0, quantity: QuantityRole::Flow, addends: vec![Addend { operator: Operator::Direct, negated: false, value: last }] }));
        let params = (0..links).map(|link| BodyParam { name: format!("k{link}"), value_type: ValueType::F64, default: None, check: None, check_label: None, structure: Default::default(), source: Default::default(), origin: Self::origin() }).collect();
        let port = |name: &str| BodyNode { name: name.into(), nature: el, role: NodeRole::Port, initial_value: None, origin: Self::origin() };
        let body = b.body(BodySpec {
            name: "Chain".into(),
            origin: Self::origin(),
            params,
            nodes: vec![port("p"), port("n")],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            limits: vec![],
            stimuli: vec![],
            locals: (0..links).map(|link| Local { name: format!("c{link}"), value_type: ValueType::F64, mutable: false }).collect(),
            analog: Some(statements),
            children: vec![],
        });
        let top = Devices::alone(&mut b, body, "Top", 1, vec![1.0; links as usize]);
        b.finish(top)
    }

    /// The params and nodes the expression `e` reads, through the `let`s of the block, by a scan of the expressions.
    fn scan(ir: &Ir, e: ExpressionId, params: &mut std::collections::BTreeSet<u32>, nodes: &mut std::collections::BTreeSet<u32>) {
        let mut stack = vec![e];
        let mut seen = std::collections::BTreeSet::new();
        let lets: std::collections::BTreeMap<u32, ExpressionId> = ir
            .body(BodyId(0))
            .analog()
            .unwrap_or(&[])
            .iter()
            .filter_map(|id| match ir.statement(*id) {
                Statement::Let { local, initial_value } => Some((*local, *initial_value)),
                _ => None,
            })
            .collect();
        while let Some(e) = stack.pop() {
            if !seen.insert(e) {
                continue;
            }
            match ir.expression(e) {
                piperine_ir::Expression::Param(p) => {
                    params.insert(*p);
                }
                piperine_ir::Expression::Probe { plus, minus } => nodes.extend([plus, minus].into_iter().filter_map(|t| match t {
                    Terminal::Node(i) => Some(*i),
                    _ => None,
                })),
                piperine_ir::Expression::Local(local) => stack.extend(lets.get(local)),
                other => stack.extend(other.operands()),
            }
        }
    }
}

#[test]
fn what_follows_a_break_or_a_continue_under_a_potential_is_not_affine() {
    // R3-1: the doublings after the exit run only while `v(p, n) <= 1`, a switch; evaluated as an affine sum at 0 V they
    // would all run
    for continues in [false, true] {
        let ir = Row::ir(|b| ExitRow::build(b, ExitRow::on_potential, continues));
        let body = ir.body(BodyId(0));
        assert!(!body.is_affine(0), "continue: {continues}");
        assert_eq!(body.dependencies(DependencyTarget::Flow(0)), Want::dependencies(&[0, 1], &[], &[], &[], &[]));
    }
    // under a param the trip count is a constant of the solve: the sum stays affine and reads the param
    let ir = Row::ir(|b| ExitRow::build(b, ExitRow::on_param, false));
    let body = ir.body(BodyId(0));
    assert!(body.is_affine(0));
    assert_eq!(body.dependencies(DependencyTarget::Flow(0)), Want::dependencies(&[0, 1], &[0], &[], &[], &[]));
}

#[test]
fn the_dependencies_of_a_long_let_chain_are_those_of_the_scan() {
    // FS-28 (the compact profile's site): a chain of 2 000 `let`s, each read twice by the next; what the contribution
    // reads is every param and both nodes, as the scan of the expressions finds, and the walk's sets are shared, not
    // copied at each expression
    let links = 2_000;
    let ir = LetChain::ir(links);
    let Statement::Contribute { addends, .. } = ir.statement(*ir.body(BodyId(0)).analog().and_then(|block| block.last()).expect("the contribution")) else {
        panic!("the last statement contributes")
    };
    let (mut params, mut nodes) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    LetChain::scan(&ir, addends[0].value, &mut params, &mut nodes);
    assert_eq!(params.len(), links as usize, "the scan reads every param");
    let walked = ir.body(BodyId(0)).dependencies(DependencyTarget::Flow(0));
    assert_eq!(walked, Want::dependencies(&nodes.into_iter().collect::<Vec<_>>(), &params.into_iter().collect::<Vec<_>>(), &[], &[], &[]));
}

#[test]
fn the_locals_an_expression_writes_are_walked_for_once() {
    // a printer asks it of the same expressions once for each site whose inputs it writes
    let ir = piperine_ir_fixtures::circuits::HandCircuits::diode();
    assert_eq!(ir.written_local_walks(), 0);
    let first = ir.written_locals(piperine_ir::ExpressionId(0));
    assert_eq!(ir.written_locals(piperine_ir::ExpressionId(0)), first);
    assert_eq!(ir.written_local_walks(), 1);
}
