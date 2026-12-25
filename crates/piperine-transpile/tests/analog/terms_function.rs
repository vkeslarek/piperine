//! The `terms` function of a body on the compiled modules (edge case 4): one walk of the `analog` block writes each
//! term as the signed sum of its addends, probes reading pin differences and ground 0; every seeded partial is the
//! dual derivative through operators, methods, calls and locals, an unseeded one stays zero; `temperature()` comes
//! from the `TEMPERATURE` pin and `gmin()`, `source_scale()` from the ambients; two equal calls write equal bytes. An
//! affine `FLOW` term is written as its constant plus the products of its pin partials folded from `0.0` in declared
//! order. A `limit` site's `terms` reads its input's `VALUE` with derivative 1, its `x`, `f` and seed unevaluated. A
//! cell the function does not declare never steers its walk: dead code branching on an unread `bool` or comparing an
//! unread real runs no arm and the declared writes are exact (C45). And the shape tests that call the module: a value
//! of the wrong layout refused naming the param, the `where` of a param (a private `BIT` check pin, flagged a where
//! condition, and a function that writes it), and the binding of a body that contributes nothing. The resistor's bit
//! for bit products and the one ulp of an affine constant are held by `residue.rs`, a non-finite value written as it
//! is by `compiled_functions.rs`.

use piperine_abi::caller::{CallError, DeviceHandle};
use piperine_abi::raw::{RawWrite, aspect, discrete_pin_flag, linkage_kind};
use piperine_device_fixtures::shapes::View;
use piperine_ir::{
    Addend, BinaryOp, BodyNode, BodySpec, Branch, BranchKind, TypeConstant, Expression, InstanceSpec, IrBuilder, Local, NodeRef, NodeRole, Operator, IrOrigin, BodyParam, QuantityRole, IrReal, Statement, Terminal, ValueType, HistoryOperator, HistorySite,
};
use piperine_ir_fixtures::circuits::HandCircuits;

use piperine_ir_fixtures::devices;
use crate::compiled_bodies;

use compiled_bodies::{CompiledBodies, RandomNumberGenerator, Written};
use devices::{Devices, ExpressionBuilder};

/// What one call wrote: each write as `F64`s in write order, and the partials.
#[derive(Debug, Clone, PartialEq)]
struct Out {
    values: Vec<f64>,
    jacobian: Vec<f64>,
}

/// One read cell's bytes.
enum In {
    F64(f64),
    Byte(u8),
}

/// The call of one function of a compiled instance, its reads and writes as plain values.
struct Terms;

impl Terms {
    /// Runs function `k` of `h` on `input`, every partial seeded unless `seed` is given. Every write of these bodies
    /// is a whole number of `F64`s, read out in write order.
    fn eval(h: &DeviceHandle, k: u32, input: &[In], seed: Option<&[u8]>) -> Result<Out, CallError> {
        let reads: Vec<Vec<u8>> = input
            .iter()
            .map(|x| match x {
                In::F64(v) => v.to_le_bytes().to_vec(),
                In::Byte(b) => vec![*b],
            })
            .collect();
        let written = Written::eval(h, k, &reads, seed)?;
        assert!(written.cells.iter().all(|cell| !cell.is_empty() && cell.len() % 8 == 0), "every write of these bodies is a whole number of f64s");
        Ok(Out { values: written.reals(), jacobian: written.jacobian })
    }

    /// The bytes of `eval`'s writes and partials, for bit-for-bit comparison.
    fn bits(out: &Out) -> (Vec<u64>, Vec<u64>) {
        (out.values.iter().map(|v| v.to_bits()).collect(), out.jacobian.iter().map(|v| v.to_bits()).collect())
    }
}

/// The physical constants `vt()` folds (`std/analog.msl`).
const K_B: f64 = 1.380649e-23;
const Q: f64 = 1.602176634e-19;

/// Closed forms and hand-built bodies.
struct TermsLaboratory;

impl TermsLaboratory {
    fn close(a: f64, b: f64, rel: f64) -> bool {
        (a - b).abs() <= rel * a.abs().max(b.abs())
    }

    /// The index of the `terms` function of `body`.
    fn terms(m: &CompiledBodies, body: &str) -> u32 {
        let names = View { shape: m.compiled_module(body).default_shape() }.function_names().iter().map(|s| s.to_string()).collect::<Vec<_>>();
        names.iter().position(|n| n == "terms").expect("a terms function") as u32
    }

    /// `Signs(p, n)`: `i(p, n) +> 3·v(p, n) − 1.0` then `charge(q) +> 5·v(p, n); i(p, n) +> −ddt(q)`, written as
    /// the addends `[3·v, −(1.0)]` and `[−ddt(5·v)]`.
    fn signs() -> CompiledBodies {
        let mut b = IrBuilder::new();
        let el = Devices::electrical(&mut b);
        let mut e = ExpressionBuilder::new(&mut b, "signs.msl", 3, 5);
        let v = e.probe(Terminal::Node(0), Terminal::Node(1));
        let three = e.real(3.0);
        let scaled = e.binary(BinaryOp::Mul, three, v);
        let one = e.real(1.0);
        let v2 = e.probe(Terminal::Node(0), Terminal::Node(1));
        let five = e.real(5.0);
        let charge = e.binary(BinaryOp::Mul, five, v2);
        let first = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![
                Addend { operator: Operator::Direct, negated: false, value: scaled },
                Addend { operator: Operator::Direct, negated: true, value: one },
            ],
        });
        let second = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![Addend { operator: Operator::Ddt, negated: true, value: charge }],
        });
        let at = |line: u32| IrOrigin { file: "signs.msl".into(), line, column: 1 };
        let port = |name: &str| BodyNode { name: name.into(), nature: el, role: NodeRole::Port, initial_value: None, origin: at(1) };
        let body = b.body(BodySpec {
            name: "Signs".into(),
            origin: at(1),
            params: vec![],
            nodes: vec![port("p"), port("n")],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: Some(vec![first, second]),
            children: vec![],
        });
        let top = Devices::alone(&mut b, body, "S", 1, vec![]);
        CompiledBodies::of(b.finish(top))
    }

    /// `Remember(a, n)`: `i(a, gnd) +> 0.5 * last_accepted(a, gnd)`, one last-accepted site.
    fn last_accepted_body() -> CompiledBodies {
        let mut b = IrBuilder::new();
        let el = Devices::electrical(&mut b);
        let at = IrOrigin { file: "remember.msl".into(), line: 1, column: 1 };
        let mut e = ExpressionBuilder::new(&mut b, "remember.msl", 2, 5);
        let probe = e.probe(Terminal::Node(0), Terminal::Ground);
        let half = e.real(0.5);
        let remembered = b.expression(Expression::History(HistoryOperator::LastAccepted.site(0)), ValueType::F64, at.clone());
        let halved = ExpressionBuilder::new(&mut b, "remember.msl", 2, 5).binary(BinaryOp::Mul, half, remembered);
        let contribution = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![Addend { operator: Operator::Direct, negated: false, value: halved }],
        });
        let body = b.body(BodySpec {
            name: "Remember".into(),
            origin: at.clone(),
            params: vec![],
            nodes: ["a", "n"].map(|name| BodyNode { name: name.into(), nature: el, role: NodeRole::Port, initial_value: None, origin: at.clone() }).to_vec(),
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Ground, kind: BranchKind::Flow }],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: Some(vec![contribution]),
            children: vec![],
        });
        b.history(body, HistorySite::new(HistoryOperator::LastAccepted, "last_accepted0", probe, at)).expect("a body this builder handed out");
        let top = Devices::alone(&mut b, body, "R", 1, vec![]);
        CompiledBodies::of(b.finish(top))
    }

    /// `Mixed(p, n)`: branch 0 `i(p, n) +> v(p, n)·3 + 0.3` (affine), branch 1
    /// `i(p, ground) +> exp(v(p))` (not affine).
    fn mixed() -> CompiledBodies {
        let mut b = IrBuilder::new();
        let el = Devices::electrical(&mut b);
        let mut e = ExpressionBuilder::new(&mut b, "mixed.msl", 2, 5);
        let v = e.probe(Terminal::Node(0), Terminal::Node(1));
        let three = e.real(3.0);
        let scaled = e.binary(BinaryOp::Mul, v, three);
        let c = e.real(0.3);
        let linear = e.binary(BinaryOp::Add, scaled, c);
        let vp = e.probe(Terminal::Node(0), Terminal::Ground);
        let curved = e.math(piperine_ir::ValueMethod::Exp, vp);
        let direct = |value| Addend { operator: Operator::Direct, negated: false, value };
        let first = b.statement(Statement::Contribute { branch: 0, quantity: QuantityRole::Flow, addends: vec![direct(linear)] });
        let second = b.statement(Statement::Contribute { branch: 1, quantity: QuantityRole::Flow, addends: vec![direct(curved)] });
        let at = IrOrigin { file: "mixed.msl".into(), line: 1, column: 1 };
        let port = |name: &str| BodyNode { name: name.into(), nature: el, role: NodeRole::Port, initial_value: None, origin: at.clone() };
        let flow = |plus, minus| Branch { plus, minus, kind: BranchKind::Flow };
        let body = b.body(BodySpec {
            name: "Mixed".into(),
            origin: at.clone(),
            params: vec![],
            nodes: vec![port("p"), port("n")],
            branches: vec![flow(Terminal::Node(0), Terminal::Node(1)), flow(Terminal::Node(0), Terminal::Ground)],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: Some(vec![first, second]),
            children: vec![],
        });
        let top = Devices::alone(&mut b, body, "M", 1, vec![]);
        CompiledBodies::of(b.finish(top))
    }

    /// `Flag(p, n; flag: bool = true, k: f64 = 2.0)`: `let g = if flag { 1.0 } else { 2.0 };` and
    /// `let h = if k > 1.0 { 1.0 } else { 2.0 };`, both dead, then `i(p, n) +> v(p, n)`. Neither
    /// param reaches the write, so the `terms` function reads neither.
    fn flag() -> CompiledBodies {
        let mut b = IrBuilder::new();
        let el = Devices::electrical(&mut b);
        let flag = b.expression(Expression::Param(0), ValueType::Bool, IrOrigin { file: "flag.msl".into(), line: 2, column: 13 });
        let mut e = ExpressionBuilder::new(&mut b, "flag.msl", 2, 5);
        let (one, two) = (e.real(1.0), e.real(2.0));
        let pick = e.if_f64(flag, one, two);
        let k = e.param(1);
        let threshold = e.real(1.0);
        let above = e.binary(BinaryOp::GreaterThan, k, threshold);
        let (one, two) = (e.real(1.0), e.real(2.0));
        let pick_k = e.if_f64(above, one, two);
        let v = e.probe(Terminal::Node(0), Terminal::Node(1));
        let let_g = b.statement(Statement::Let { local: 0, initial_value: pick });
        let let_h = b.statement(Statement::Let { local: 1, initial_value: pick_k });
        let direct = Addend { operator: Operator::Direct, negated: false, value: v };
        let contribute = b.statement(Statement::Contribute { branch: 0, quantity: QuantityRole::Flow, addends: vec![direct] });
        let at = IrOrigin { file: "flag.msl".into(), line: 1, column: 1 };
        let port = |name: &str| BodyNode { name: name.into(), nature: el, role: NodeRole::Port, initial_value: None, origin: at.clone() };
        let param = |name: &str, ty, default| BodyParam { name: name.into(), value_type: ty, default: Some(default), check: None, check_label: None, structural: false, source: Default::default(), origin: at.clone() };
        let local = |name: &str| Local { name: name.into(), value_type: ValueType::F64, mutable: false };
        let body = b.body(BodySpec {
            name: "Flag".into(),
            origin: at.clone(),
            params: vec![param("flag", ValueType::Bool, TypeConstant::Bool(true)), param("k", ValueType::F64, TypeConstant::Real(IrReal::new(2.0)))],
            nodes: vec![port("p"), port("n")],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            limits: vec![],
            stimuli: vec![],
            locals: vec![local("g"), local("h")],
            analog: Some(vec![let_g, let_h, contribute]),
            children: vec![],
        });
        let top = b.instance(InstanceSpec {
            path: "F".into(),
            name: "F".into(),
            body,
            parent: None,
            nodes: vec![NodeRef::Ground, NodeRef::Ground],
            params: vec![TypeConstant::Bool(true), TypeConstant::Real(IrReal::new(2.0))],
            origin: at,
        });
        let ir = b.finish(top);
        assert!(ir.check().is_empty(), "{:?}", ir.check());
        CompiledBodies::of(ir)
    }

    /// The diode's `terms` reads: `[vd, is, n, cj0, temperature, temperature given, GMIN]`, and the prepared pin
    /// `Written::eval` computes; the run set its temperature.
    fn diode_reads(vd: f64, is: f64, n: f64, cj0: f64, t: f64, gmin: f64) -> Vec<In> {
        [In::F64(vd), In::F64(is), In::F64(n), In::F64(cj0), In::F64(t), In::Byte(1), In::F64(gmin)].into()
    }
}

#[test]
fn evaluating_twice_writes_the_same_bytes() {
    let m = CompiledBodies::five();
    let h = m.instance("Diode");
    let k = TermsLaboratory::terms(&m, "Diode");
    let reads = TermsLaboratory::diode_reads(0.62, 1e-14, 1.3, 2e-12, 310.0, 1e-12);
    let first = Terms::eval(&h, k, &reads, None).expect("terms");
    let second = Terms::eval(&h, k, &reads, None).expect("terms");
    assert_eq!(Terms::bits(&first), Terms::bits(&second));
    // a second instance of the body writes the same bytes too
    let other = m.instance("Diode");
    assert_eq!(Terms::bits(&Terms::eval(&other, k, &reads, None).expect("terms")), Terms::bits(&first));
    // an unseeded partial is left zero
    let only_charge = Terms::eval(&h, k, &reads, Some(&[0, 1])).expect("terms");
    assert_eq!(only_charge.jacobian[0], 0.0);
    assert_eq!(only_charge.jacobian[1], 2e-12);
    assert_eq!(only_charge.values, first.values, "the values do not depend on the seed");
}

#[test]
fn the_terms_function_sums_addends_with_signs() {
    // Signs at v(p, n) = 0.75: flow 3·0.75 − 1, charge −5·0.75.
    let s = TermsLaboratory::signs();
    let h = s.instance("Signs");
    let out = Terms::eval(&h, 0, &[In::F64(1.25), In::F64(0.5)], None).expect("terms");
    assert!(TermsLaboratory::close(out.values[0], 3.0 * 0.75 - 1.0, 1e-12), "{}", out.values[0]);
    assert!(TermsLaboratory::close(out.values[1], -5.0 * 0.75, 1e-12), "{}", out.values[1]);
    assert_eq!(out.jacobian, [3.0, -3.0, -5.0, 5.0]);

    // A probe to ground reads the node alone: Signs bound with n read as 0.
    let out = Terms::eval(&h, 0, &[In::F64(2.0), In::F64(0.0)], None).expect("terms");
    assert!(TermsLaboratory::close(out.values[0], 5.0, 1e-12));

    // The capacitor at v = 2, c = 1e-9: charge 2e-9, partials c and −c.
    let m = CompiledBodies::five();
    let c = m.instance("Capacitor");
    let out = Terms::eval(&c, TermsLaboratory::terms(&m, "Capacitor"), &[In::F64(3.0), In::F64(1.0), In::F64(1e-9)], None).expect("terms");
    assert_eq!(out.values, [2e-9]);
    assert_eq!(out.jacobian, [1e-9, -1e-9]);

    // The diode's one contribution has a direct and a ddt addend: flow and charge.
    let d = m.instance("Diode");
    let out = Terms::eval(&d, TermsLaboratory::terms(&m, "Diode"), &TermsLaboratory::diode_reads(0.6, 1e-14, 1.0, 1e-12, 300.15, 1e-12), None)
        .expect("terms");
    let nvt = 1.0 * (K_B * 300.15 / Q);
    let flow = 1e-14 * ((0.6 / nvt).exp() - 1.0) + 1e-12 * 0.6;
    assert!(TermsLaboratory::close(out.values[0], flow, 1e-12), "{} vs {flow}", out.values[0]);
    assert!(TermsLaboratory::close(out.values[1], 1e-12 * 0.6, 1e-12));
}

#[test]
fn seeded_partials_are_the_dual_derivatives() {
    // INT-03's independent test: the diode at vd = 0.6 V, 300.15 K. The partial against the
    // limit's value runs through `vt()` (a call), the locals `nvt` and `id`, `exp` and `/`.
    let m = CompiledBodies::five();
    let d = m.instance("Diode");
    let k = TermsLaboratory::terms(&m, "Diode");
    for (vd, n, t) in [(0.6, 1.0, 300.15), (0.45, 1.8, 250.0), (-0.3, 1.2, 400.0)] {
        let (is, cj0, gmin) = (1e-14, 3e-12, 1e-12);
        let out = Terms::eval(&d, k, &TermsLaboratory::diode_reads(vd, is, n, cj0, t, gmin), None).expect("terms");
        let vt = n * (K_B * t / Q);
        let flow = is * ((vd / vt).exp() - 1.0) + gmin * vd;
        let g = is * (vd / vt).exp() / vt + gmin;
        assert!(TermsLaboratory::close(out.values[0], flow, 1e-12), "flow at {vd}: {} vs {flow}", out.values[0]);
        assert!(TermsLaboratory::close(out.jacobian[0], g, 1e-12), "∂flow/∂vd at {vd}: {} vs {g}", out.jacobian[0]);
        assert!(TermsLaboratory::close(out.jacobian[1], cj0, 1e-15), "∂charge/∂vd at {vd}");
    }

    // The resistor: ∂/∂p = 1/r, ∂/∂n = −1/r.
    let r = m.instance("Resistor");
    let out = Terms::eval(&r, TermsLaboratory::terms(&m, "Resistor"), &[In::F64(2.0), In::F64(0.5), In::F64(250.0)], None).expect("terms");
    assert!(TermsLaboratory::close(out.values[0], 1.5 / 250.0, 1e-15));
    assert_eq!(out.jacobian, [1.0 / 250.0, -(1.0 / 250.0)]);
}

#[test]
fn environment_reads_come_from_pin_and_ambients() {
    let m = CompiledBodies::five();
    // Vsource terms reads [p, n, b0.flow, ac.VALUE, dc, ac, SOURCE_SCALE].
    let v = m.instance("Vsource");
    let k = TermsLaboratory::terms(&m, "Vsource");
    let reads = |scale: f64| [3.0, 0.5, 0.125, 0.0, 10.0, 0.0, scale].map(In::F64);
    for scale in [1.0, 0.5, 0.0] {
        let out = Terms::eval(&v, k, &reads(scale), None).expect("terms");
        assert_eq!(out.values[0], 0.125, "b0.flow is the private pin");
        assert_eq!(out.values[1], 3.0 - 0.5 - 10.0 * scale, "b0.eq at source_scale {scale}");
        assert_eq!(out.jacobian, [1.0, 1.0, -1.0, -1.0], "(flow←f) (eq←p) (eq←n) (eq←stim)");
    }

    // The diode's temperature comes from its pin, gmin from the ambient: change each alone.
    let d = m.instance("Diode");
    let kd = TermsLaboratory::terms(&m, "Diode");
    let flow = |t: f64, gmin: f64| Terms::eval(&d, kd, &TermsLaboratory::diode_reads(0.5, 1e-14, 1.0, 0.0, t, gmin), None).expect("terms").values[0];
    let at = |t: f64, gmin: f64| 1e-14 * ((0.5 / (K_B * t / Q)).exp() - 1.0) + gmin * 0.5;
    for (t, gmin) in [(300.0, 0.0), (350.0, 0.0), (300.0, 1e-3)] {
        assert!(TermsLaboratory::close(flow(t, gmin), at(t, gmin), 1e-12), "T {t}, gmin {gmin}");
    }
    assert!(flow(350.0, 0.0) < flow(300.0, 0.0), "a warmer junction has a larger vt");
    assert!(TermsLaboratory::close(flow(300.0, 1e-3) - flow(300.0, 0.0), 1e-3 * 0.5, 1e-9), "gmin·vd is added");
}

#[test]
fn an_affine_term_is_constant_plus_folded_products() {
    // Mixed: the affine term is c + (0.0 + g_p·vp + g_n·vn) with c = 0.3 at pins 0, g = 3, −3
    // (not `(vp − vn)·3 + 0.3`, which rounds differently);
    // the exp term is evaluated at the iterate.
    let m = TermsLaboratory::mixed();
    let h = m.instance("Mixed");
    let mut rng = RandomNumberGenerator(0x9e37_79b9_7f4a_7c15);
    let mut differs = 0;
    for _ in 0..200 {
        let (vp, vn) = (rng.range(-5.0, 5.0), rng.range(-5.0, 5.0));
        let out = Terms::eval(&h, 0, &[In::F64(vp), In::F64(vn)], None).expect("terms");
        let c = (0.0 - 0.0) * 3.0 + 0.3;
        let fold = 0.0 + 3.0 * vp + -3.0 * vn;
        assert_eq!(out.values[0].to_bits(), (c + fold).to_bits(), "affine at ({vp}, {vn})");
        assert_eq!(out.values[1].to_bits(), vp.exp().to_bits(), "exp at the iterate");
        // partials: (b0←p) (b0←n) (b1←p)
        assert_eq!(out.jacobian, [3.0, -3.0, vp.exp()]);
        differs += usize::from((vp - vn) * 3.0 + 0.3 != c + fold);
    }
    assert!(differs > 0, "the sweep holds points where the two roundings differ");

    // Vsource: b0.flow = 0 + (0.0 + 1·f); b0.eq = c + (0.0 + 1·vp + (−1)·vn) with
    // c = 0 − 0 − (dc·scale + stim); its partial against the stimulus comes from the iterate.
    let all = CompiledBodies::five();
    let v = all.instance("Vsource");
    let k = TermsLaboratory::terms(&all, "Vsource");
    for _ in 0..200 {
        let (vp, vn, f, dc, scale) =
            (rng.range(-20.0, 20.0), rng.range(-20.0, 20.0), rng.range(-1.0, 1.0), rng.range(-10.0, 10.0), rng.next());
        let out = Terms::eval(&v, k, &[vp, vn, f, 0.0, dc, 1.0, scale].map(In::F64), None).expect("terms");
        assert_eq!(out.values[0].to_bits(), (0.0 + (0.0 + 1.0 * f)).to_bits());
        let c = 0.0 - 0.0 - (dc * scale + 0.0);
        assert_eq!(out.values[1].to_bits(), (c + (0.0 + 1.0 * vp + -1.0 * vn)).to_bits(), "eq at ({vp}, {vn}, {dc}, {scale})");
        assert_eq!(out.jacobian, [1.0, 1.0, -1.0, -1.0]);
    }

    // The diode's flow is not affine: its value is the iterate's, as in the terms walk.
    let d = all.instance("Diode");
    let out = Terms::eval(&d, TermsLaboratory::terms(&all, "Diode"), &TermsLaboratory::diode_reads(0.6, 1e-14, 1.0, 0.0, 300.15, 1e-12), None)
        .expect("terms");
    let nvt = 1.0 * (K_B * 300.15 / Q);
    let id = 1e-14 * ((0.6 / nvt).exp() - 1.0);
    assert_eq!(out.values[0].to_bits(), (id + 1e-12 * 0.6).to_bits());
}

#[test]
fn the_terms_function_reads_the_limit_value_untouched() {
    // Hold's terms function reads the limit's VALUE alone and writes it with partial 1, so `x`,
    // `f` and the seed are not evaluated: a compiled function reads only the cells it declares.
    let m = CompiledBodies::of(HandCircuits::hold(Some(0.25)));
    let h = m.instance("Hold");
    let view = View { shape: m.compiled_module("Hold").default_shape() };
    assert_eq!(view.function_names(), ["limit:y", "terms"]);
    let (reads, _, _) = view.function("terms");
    assert_eq!(reads.len(), 1, "terms reads the limit's VALUE alone: {reads:?}");
    for value in [0.42, -3.0, 0.0] {
        let out = Terms::eval(&h, 1, &[In::F64(value)], None).expect("terms does not evaluate x");
        assert_eq!(out.values, [value]);
        assert_eq!(out.jacobian, [1.0]);
    }
    // the site's own function does evaluate x: it reads the pins p and n, and writes x as PROPOSED
    let (site, _, _) = view.function("limit:y");
    let pins: Vec<(u32, u32)> = site.iter().take(2).map(|read| (read.aspect, read.index)).collect();
    assert_eq!(pins, [(piperine_abi::raw::aspect::CONTINUOUS_PIN_VALUE, 0), (piperine_abi::raw::aspect::CONTINUOUS_PIN_VALUE, 1)]);
    let out = Terms::eval(&h, 0, &[In::F64(0.5), In::F64(0.0), In::F64(0.0), In::Byte(0), In::Byte(1)], None).expect("limit");
    assert_eq!(out.values, [0.5, 0.25], "PROPOSED is v(p, n); LIMITED is the seed at AGE 0");

    // The diode's terms read the VALUE, never the pins: the flow follows VALUE alone.
    let all = CompiledBodies::five();
    let d = all.instance("Diode");
    let k = TermsLaboratory::terms(&all, "Diode");
    let (reads, _, partials) = View { shape: all.compiled_module("Diode").default_shape() }.function("terms");
    assert_eq!(reads[0].aspect, piperine_abi::raw::aspect::LIMIT_VALUE);
    assert!(partials.iter().all(|p| p.read == 0), "every partial is against the VALUE");
    let flow = |vd: f64| Terms::eval(&d, k, &TermsLaboratory::diode_reads(vd, 1e-14, 1.0, 0.0, 300.0, 0.0), None).expect("terms").values[0];
    assert!(TermsLaboratory::close(flow(0.55), 1e-14 * ((0.55 / (K_B * 300.0 / Q)).exp() - 1.0), 1e-12));
}

#[test]
fn the_terms_function_reads_the_stimulus_value() {
    // Vsource: `v(p, n) +> dc * source_scale() + ac_stim(ac)`. The branch equation is
    // `v(p, n) - Σ`, so its partial against the stim's VALUE is -1; the stim's arguments are not evaluated.
    let m = CompiledBodies::five();
    let h = m.instance("Vsource");
    let view = View { shape: m.compiled_module("Vsource").default_shape() };
    assert_eq!(view.function("terms").2.len(), 4, "b0.flow against its pin; b0.eq against p, n and the stim");
    // reads: p, n, b0.flow, stim VALUE, dc, ac, source_scale
    let reads = [0.3, 0.1, 0.0, 0.4, 1.5, 9.0, 0.5].map(In::F64);
    let out = Terms::eval(&h, 1, &reads, None).expect("terms");
    assert_eq!(out.jacobian[3], -1.0, "b0.eq against the stim VALUE");
    assert_eq!(out.jacobian[1..3], [1.0, -1.0], "b0.eq against p and n");
    assert!(TermsLaboratory::close(out.values[1], 0.2 - (1.5 * 0.5 + 0.4), 1e-12), "{}", out.values[1]);
}

#[test]
fn an_undeclared_read_never_steers_the_walk() {
    // `flag` (bool) and `k` (real) reach no write: the terms function reads neither, the dead
    // `if`s over them run no arm, and the flow is v(p, n) with partials 1, -1.
    let m = TermsLaboratory::flag();
    let k = TermsLaboratory::terms(&m, "Flag");
    let (reads, _, _) = View { shape: m.compiled_module("Flag").default_shape() }.function("terms");
    assert_eq!(reads.len(), 2, "the terms function reads the two pins only: {reads:?}");
    let h = m.instance("Flag");
    for (vp, vn) in [(0.75, -0.25), (-3.0, 2.0), (0.0, 0.0)] {
        let out = Terms::eval(&h, k, &[In::F64(vp), In::F64(vn)], None).expect("an unread param in dead code is no fault");
        assert_eq!(out.values[0].to_bits(), (vp - vn).to_bits());
        assert_eq!(out.jacobian, [1.0, -1.0]);
    }
}

/// Reads and writes written short.
struct Cells;

impl Cells {
    /// The value of a discrete pin.
    fn discrete(i: u32) -> piperine_abi::raw::RawRead {
        piperine_abi::raw::RawRead { aspect: aspect::DISCRETE_PIN_VALUE, index: i, element: 0 }
    }

    /// A write of aspect `aspect` at `index`.
    fn write(aspect: u32, index: u32) -> RawWrite {
        RawWrite { aspect, index }
    }
}

#[test]
fn a_value_of_the_wrong_layout_faults_naming_the_param() {
    let m = CompiledBodies::five();
    let err = DeviceHandle::create(m.compiled_module("Resistor"), &[(0, &[0u8; 4][..])]).expect_err("4 bytes for an F64 param");
    assert!(err.message.contains("(r)"), "the fault names the param: {}", err.message);
    let err = DeviceHandle::create(m.compiled_module("Diode"), &[(2, &[0u8; 4][..])]).expect_err("4 bytes for an F64 param");
    assert!(err.message.contains("(cj0)"), "the fault names the param: {}", err.message);
    // the right layout binds
    assert!(DeviceHandle::create(m.compiled_module("Resistor"), &[(0, &1e3f64.to_le_bytes()[..])]).is_ok());
}

#[test]
fn a_block_without_contributions_binds() {
    let quiet = CompiledBodies::of(HandCircuits::quiet());
    assert!(DeviceHandle::create(quiet.compiled_module("Quiet"), &[]).is_ok(), "the instance binds");
}

#[test]
fn a_where_declares_a_check_pin_and_function() {
    let m = CompiledBodies::five();
    let resistor = m.compiled_module("Resistor").default_shape();
    let view = View { shape: resistor };
    assert_eq!((view.continuous_pin_names(), view.discrete_pin_names()), (vec!["p", "n"], vec!["r", "check:r"]));
    let r = resistor.discrete_pins.get(0).copied().unwrap();
    assert_eq!(r.flags & discrete_pin_flag::WHERE_CONDITION, 0, "the param is no where condition");
    let check = resistor.discrete_pins.get(1).copied().unwrap();
    assert_eq!((check.linkage.linkage_kind, check.layout.size), (linkage_kind::PRIVATE, 1), "a private BIT");
    // the check pin is a where condition
    assert_eq!(check.flags & discrete_pin_flag::WHERE_CONDITION, discrete_pin_flag::WHERE_CONDITION, "the check pin is a where condition");
    // `check:r` reads the param alone and writes the check pin
    let (reads, writes, partials) = view.function("check:r");
    assert_eq!(reads, [Cells::discrete(0)]);
    assert_eq!(writes, [Cells::write(aspect::DISCRETE_PIN_VALUE, 1)]);
    assert!(partials.is_empty());
    // a param with no `where` has neither
    let vsource = m.compiled_module("Vsource").default_shape();
    assert!(vsource.discrete_pins.iter().all(|p| p.flags & discrete_pin_flag::WHERE_CONDITION == 0));
    assert!(View { shape: vsource }.function_names().iter().all(|n| !n.starts_with("check:")));
    // the diode's three
    let diode = View { shape: m.compiled_module("Diode").default_shape() };
    for p in ["is", "n", "cj0"] {
        let (reads, writes, _) = diode.function(&format!("check:{p}"));
        assert_eq!(reads, [Cells::discrete(diode.discrete_pin_index(p))]);
        assert_eq!(writes, [Cells::write(aspect::DISCRETE_PIN_VALUE, diode.discrete_pin_index(&format!("check:{p}")))]);
    }
    // the function writes the bit: r > 0 is true, r <= 0 false
    let h = m.instance("Resistor");
    let k = Check::index(&m);
    for (r, want) in [(1000.0, [1u8]), (-1.0, [0]), (0.0, [0])] {
        let bytes = Check::bytes(r);
        let mut out = [0u8; 1];
        h.evaluate(k, &[&bytes[..]], &mut [&mut out[..]], &[], &mut []).expect("check");
        assert_eq!(out, want, "r = {r}");
    }
}

/// Small readers for the check function's call.
struct Check;

impl Check {
    fn bytes(v: f64) -> [u8; 8] {
        v.to_le_bytes()
    }

    /// The index of `check:r` among the resistor's functions.
    fn index(m: &CompiledBodies) -> u32 {
        let names: Vec<String> = View { shape: m.compiled_module("Resistor").default_shape() }.function_names().iter().map(|s| s.to_string()).collect();
        names.iter().position(|n| n == "check:r").expect("check:r") as u32
    }
}

#[test]
fn last_accepted_prints_its_term() {
    // ABI §6.1, §6.1.2: the terms of a last-accepted site write the output pin's own value `u`, and `-x`, `x` being the
    // site's input `v(a, gnd)`; the flow `0.5 * u` reads the pin. With a = 0.5 and u = 0.25 the writes are the flow
    // 0.125, the term u = 0.25 and the history term -0.5.
    let m = TermsLaboratory::last_accepted_body();
    let h = m.instance("Remember");
    let view = View { shape: m.compiled_module("Remember").default_shape() };
    assert_eq!(view.function_names(), ["terms"]);
    let out = Terms::eval(&h, 0, &[In::F64(0.5), In::F64(0.25)], None).expect("terms");
    assert_eq!(out.values, [0.125, 0.25, -0.5]);
}
