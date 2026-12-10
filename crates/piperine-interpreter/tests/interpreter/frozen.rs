//! The interpreter is frozen at the M1 analog subset (R1, spec): an `Ir` that holds a
//! body with a carrier, a drive or a reaction is `Rejected` by `Interpreter::new`, one entry
//! naming each such body; an analog body beside them is not named. So is an `Ir` that holds a
//! form of the msl-digital amendments (the clock, the analysis, an `at` event, an emit site, a
//! branch flow, a previous value): one entry per body and form, by name.

use std::sync::Arc;

use piperine_interpreter::Interpreter;
use piperine_ir::{
    Addend, ValueAnalysisKind, BinaryOp, BodyNode, BodySpec, Branch, BranchKind, Carrier, CarrierRole, Child, EmitField, ValueEnvironment, Event, EventSource, Expression, ExpressionId, BuildFunctionSpec, Hoisted,
    Inflow, InstanceSpec, Ir, IrBuilder, Local, BuildNetSpec, NodeRef, NodeRole, NodeSpec, Operator, IrOrigin, BodyParam, Place, QuantityRole, Reach, ReachedItem, AnalogSite, Statement, Stream,
    StreamField, StatementId, Terminal, ValueType,
};
use piperine_ir::{Derives, TypeFieldsForm, GenericInstance, ReprForm, TypeData, ModelTypeKind, TypeVariantData};
use piperine_ir::ValueMethod as M;

use piperine_ir_fixtures::devices;
use piperine_ir_fixtures::digital;
use crate::models;
use piperine_ir_fixtures::structure;
use piperine_ir_fixtures::operators;

use devices::Devices;
use digital::{Buck, DigitalExpressionBuilder, ValueAliases};
use models::{In, Models};
use piperine_device_fixtures::shapes::View;
use operators::Operators;
use structure::{ParamEvents, Switching, SwitchingWrites};

#[test]
fn a_digital_body_is_rejected_by_name() {
    let mut b = IrBuilder::new();
    Devices::resistor(&mut b);
    Buck::oscillator(&mut b); // a carrier and a reaction
    Buck::gate_driver(&mut b); // carriers and drives
    Buck::switch(&mut b); // an `analog` block reading a carrier
    let top_body = b.body(BodySpec {
        name: "Top".into(),
        origin: IrOrigin { file: "top.msl".into(), line: 1, column: 1 },
        params: vec![],
        nodes: vec![],
        branches: vec![],
        limits: vec![],
        stimuli: vec![],
        locals: vec![],
        analog: None,
        children: vec![],
    });
    let top = b.instance(InstanceSpec {
        path: "Top".into(),
        name: "Top".into(),
        body: top_body,
        parent: None,
        nodes: vec![],
        params: vec![],
        origin: IrOrigin { file: "top.msl".into(), line: 1, column: 1 },
    });
    let ir = b.finish(top);
    assert_eq!(ir.check(), vec![], "the design itself is well formed");

    let Err(rejected) = Interpreter::new(Arc::new(ir)) else { panic!("a digital design was accepted") };
    let named: Vec<(&str, &str, u32)> = rejected.entries.iter().map(|e| (e.item.as_str(), e.origin.file.as_str(), e.origin.line)).collect();
    assert_eq!(named, vec![("body Osc", "dpwm.msl", 7), ("body GateDriver", "power.msl", 74), ("body Switch", "switch.msl", 1)]);
    for entry in &rejected.entries {
        assert!(entry.what.contains(&entry.item[5..]), "{entry:?}");
        assert!(entry.what.contains("carriers, drives or reactions"), "{entry:?}");
    }
}

/// The bodies of the msl-digital amendments, each holding one form (or two), built by hand.
struct Amended;

impl Amended {
    const F: &'static str = "amended.msl";

    fn at(line: u32) -> IrOrigin {
        IrOrigin { file: Amended::F.into(), line, column: 1 }
    }

    fn ports(b: &mut IrBuilder) -> Vec<BodyNode> {
        let el = Buck::electrical(b);
        ["p", "n"].iter().map(|n| BodyNode { name: (*n).into(), nature: el, role: NodeRole::Port, initial_value: None, origin: Amended::at(1) }).collect()
    }

    /// `i(p, n) +> v(p, n) * if is_static() { 0.0 } else { now() };`
    fn clocked(b: &mut IrBuilder) {
        let mut x = DigitalExpressionBuilder::new(b, Amended::F, 2, 10);
        let v = x.probe(Terminal::Node(0), Terminal::Node(1));
        let o = x.origin();
        let stat = x.builder.expression(Expression::Environment(ValueEnvironment::Static), ValueType::Bool, o.clone());
        let zero = x.real(0.0);
        let now = x.builder.expression(Expression::Environment(ValueEnvironment::Time), ValueType::F64, o);
        let level = x.if_(stat, zero, now, ValueType::F64);
        let value = x.bin(BinaryOp::Mul, v, level, ValueType::F64);
        let stmt = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![Addend { operator: Operator::Direct, negated: false, value }],
        });
        let nodes = Amended::ports(b);
        b.body(BodySpec {
            nodes,
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            analog: Some(vec![stmt]),
            ..Buck::spec("Clocked", Amended::F, 1)
        });
    }

    /// The shape of the elaborator's host source: `v(p, gnd) +> now() + ac_stim(1.0);`
    fn host_source(b: &mut IrBuilder) {
        let mut x = DigitalExpressionBuilder::new(b, Amended::F, 30, 10);
        let o = x.origin();
        let now = x.builder.expression(Expression::Environment(ValueEnvironment::Time), ValueType::F64, o.clone());
        let mag = x.real(1.0);
        let stim = x.builder.expression(Expression::Stimulus { site: 0, magnitude: mag, phase: None }, ValueType::F64, o);
        let value = x.bin(BinaryOp::Add, now, stim, ValueType::F64);
        let stmt = b.statement(Statement::Contribute { branch: 0, quantity: QuantityRole::Potential, addends: vec![Addend { operator: Operator::Direct, negated: false, value }] });
        let el = Buck::electrical(b);
        b.body(BodySpec {
            nodes: vec![BodyNode { name: "p".into(), nature: el, role: NodeRole::Port, initial_value: None, origin: Amended::at(1) }],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Ground, kind: BranchKind::Potential }],
            stimuli: vec![AnalogSite { name: "ac".into(), origin: Amended::at(30), enabled: None }],
            analog: Some(vec![stmt]),
            ..Buck::spec("HostSource", Amended::F, 29)
        });
    }

    /// `v(p, n) +> ddt(i(p, n));`
    fn inductor(b: &mut IrBuilder) {
        let x = DigitalExpressionBuilder::new(b, Amended::F, 12, 10);
        let o = x.origin();
        let flow = x.builder.expression(Expression::Flow { branch: 0 }, ValueType::F64, o);
        let stmt = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Potential,
            addends: vec![Addend { operator: Operator::Ddt, negated: false, value: flow }],
        });
        let nodes = Amended::ports(b);
        b.body(BodySpec {
            nodes,
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Potential }],
            analog: Some(vec![stmt]),
            ..Buck::spec("Inductor", Amended::F, 11)
        });
    }

    /// `on at(1.0) { q <- true; }`
    fn timer(b: &mut IrBuilder) {
        let body = b.body(Buck::spec("Timer", Amended::F, 21));
        b.carrier(body, Buck::carrier("q", ValueType::Bool, CarrierRole::Out, None, Amended::F, 21, 20)).expect("a body this builder handed out");
        let when = DigitalExpressionBuilder::new(b, Amended::F, 22, 10).real(1.0);
        let event = b.event(body, Event { source: EventSource::At(when), guard: None, origin: Amended::at(22) }).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, Amended::F, 22, 20);
        let yes = x.boolean(true);
        let commit = x.commit(0, yes, None);
        Buck::reaction(b, body, vec![event], vec![commit], vec![], Amended::F, 22);
    }

    /// `on settle() { q <- true; }`
    fn settling(b: &mut IrBuilder) {
        let body = b.body(Buck::spec("Settling", Amended::F, 51));
        b.carrier(body, Buck::carrier("q", ValueType::Bool, CarrierRole::Out, None, Amended::F, 51, 20)).expect("a body this builder handed out");
        let event = b.event(body, Event { source: EventSource::Settle, guard: None, origin: Amended::at(52) }).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, Amended::F, 52, 20);
        let yes = x.boolean(true);
        let commit = x.commit(0, yes, None);
        Buck::reaction(b, body, vec![event], vec![commit], vec![], Amended::F, 52);
    }

    /// `on q.changed() { emit("sim", finish: true); }`
    fn monitor(b: &mut IrBuilder) {
        let body = b.body(Buck::spec("Monitor", Amended::F, 31));
        b.carrier(body, Buck::carrier("q", ValueType::Bool, CarrierRole::Out, None, Amended::F, 31, 20)).expect("a body this builder handed out");
        let sim = b.stream(body, Stream { name: "sim".into(), fields: vec![StreamField { name: "finish".into(), value_type: ValueType::Bool }] }).expect("a body this builder handed out");
        let event = b.event(body, Event { source: EventSource::Changed(0), guard: None, origin: Amended::at(32) }).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, Amended::F, 32, 20);
        let yes = x.boolean(true);
        let emit = x.builder.statement(Statement::Emit { stream: sim, fields: vec![EmitField::Value { field: 0, value: yes }] });
        Buck::reaction(b, body, vec![event], vec![emit], vec![], Amended::F, 32);
    }

    /// `i(p, n) +> if clk.prev() { 1.0 } else { 0.0 };`
    fn edge(b: &mut IrBuilder) {
        let mut x = DigitalExpressionBuilder::new(b, Amended::F, 42, 10);
        let o = x.origin();
        let was_high = x.builder.expression(Expression::Previous(0), ValueType::Bool, o);
        let one = x.real(1.0);
        let zero = x.real(0.0);
        let value = x.if_(was_high, one, zero, ValueType::F64);
        let stmt = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![Addend { operator: Operator::Direct, negated: false, value }],
        });
        let nodes = Amended::ports(b);
        let body = b.body(BodySpec {
            nodes,
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            analog: Some(vec![stmt]),
            ..Buck::spec("Edge", Amended::F, 41)
        });
        b.carrier(body, Buck::carrier("clk", ValueType::Bool, CarrierRole::In, None, Amended::F, 41, 30)).expect("a body this builder handed out");
    }
}

#[test]
fn a_body_with_an_amended_form_is_rejected_by_name() {
    let mut b = IrBuilder::new();
    Devices::resistor(&mut b); // M1 analog: not named
    Amended::clocked(&mut b);
    Amended::inductor(&mut b);
    Amended::timer(&mut b);
    Amended::monitor(&mut b);
    Amended::edge(&mut b);
    let top_body = b.body(Buck::spec("Top", "top.msl", 1));
    let top = b.instance(InstanceSpec {
        path: "Top".into(),
        name: "Top".into(),
        body: top_body,
        parent: None,
        nodes: vec![],
        params: vec![],
        origin: IrOrigin { file: "top.msl".into(), line: 1, column: 1 },
    });
    let ir = b.finish(top);
    assert_eq!(ir.check(), vec![], "the design itself is well formed");

    let Err(rejected) = Interpreter::new(Arc::new(ir)) else { panic!("a design with amended forms was accepted") };
    // One entry per body and form, in body order; the carriers of `Timer`, `Monitor` and `Edge`
    // are named too, as in `a_digital_body_is_rejected_by_name`. The resistor and the empty top
    // are not.
    let named: Vec<(&str, &str)> = rejected
        .entries
        .iter()
        .map(|e| (e.item.as_str(), e.what.split_once(": ").map_or(e.what.as_str(), |(head, _)| head)))
        .collect();
    assert_eq!(
        named,
        vec![
            ("body Clocked", "body Clocked holds now()"),
            ("body Clocked", "body Clocked holds analysis(Static)"),
            ("body Inductor", "body Inductor holds the flow of a potential branch"),
            ("body Timer", "body Timer has carriers, drives or reactions"),
            ("body Timer", "body Timer holds at(t)"),
            ("body Monitor", "body Monitor has carriers, drives or reactions"),
            ("body Monitor", "body Monitor holds emit"),
            ("body Edge", "body Edge has carriers, drives or reactions"),
            ("body Edge", "body Edge holds the previous value of a carrier"),
        ]
    );
    for entry in &rejected.entries {
        assert_eq!(entry.origin.file, Amended::F, "{entry:?}");
    }
}

/// §13 rule 17: the event `settle` is a form the interpreter
/// refuses by name, as it refuses `at(t)` (codegen context R1).
#[test]
fn a_settle_event_is_refused_by_name() {
    let mut b = IrBuilder::new();
    Amended::settling(&mut b);
    let top_body = b.body(Buck::spec("Top", "top.msl", 1));
    let top = b.instance(InstanceSpec {
        path: "Top".into(),
        name: "Top".into(),
        body: top_body,
        parent: None,
        nodes: vec![],
        params: vec![],
        origin: IrOrigin { file: "top.msl".into(), line: 1, column: 1 },
    });
    let ir = b.finish(top);
    assert_eq!(ir.check(), vec![], "the design itself is well formed");
    let Err(rejected) = Interpreter::new(Arc::new(ir)) else { panic!("a design with a settle event was accepted") };
    let named: Vec<&str> = rejected.entries.iter().map(|e| e.what.split_once(": ").map_or(e.what.as_str(), |(head, _)| head)).collect();
    assert!(named.contains(&"body Settling holds settle"), "{named:?}");
}

/// Bodies that hold one form msl-fixes added, each in a design of its own.
struct Added;

impl Added {
    /// The names `Interpreter::new` refuses a design that `build` fills with, one per entry of
    /// its bodies (`holds <name>`).
    fn refused(build: impl FnOnce(&mut IrBuilder)) -> Vec<String> {
        let mut b = IrBuilder::new();
        build(&mut b);
        let top_body = b.body(Buck::spec("Top", "top.msl", 1));
        let top = b.instance(InstanceSpec {
            path: "Top".into(),
            name: "Top".into(),
            body: top_body,
            parent: None,
            nodes: vec![],
            params: vec![],
            origin: IrOrigin { file: "top.msl".into(), line: 1, column: 1 },
        });
        let ir = b.finish(top);
        assert_eq!(ir.check(), vec![], "the design itself is well formed");
        let Err(rejected) = Interpreter::new(Arc::new(ir)) else { panic!("a design with a form of msl-fixes was accepted") };
        rejected.entries.iter().filter_map(|e| e.what.split_once(" holds ").map(|(_, rest)| rest.split(':').next().unwrap_or("").to_string())).collect()
    }

    /// Build the design `build` adds to and open it on the interpreter, which must accept it.
    fn accepted(build: impl FnOnce(&mut IrBuilder)) {
        let mut b = IrBuilder::new();
        build(&mut b);
        let top_body = b.body(Buck::spec("Top", "top.msl", 1));
        let top = b.instance(InstanceSpec {
            path: "Top".into(),
            name: "Top".into(),
            body: top_body,
            parent: None,
            nodes: vec![],
            params: vec![],
            origin: IrOrigin { file: "top.msl".into(), line: 1, column: 1 },
        });
        let ir = b.finish(top);
        assert_eq!(ir.check(), vec![], "the design itself is well formed");
        if let Err(rejected) = Interpreter::new(Arc::new(ir)) {
            panic!("the interpreter refused a form it runs: {:?}", rejected.entries);
        }
    }

    /// `i(p, n) +> <value>` as the one statement of body `name`.
    fn contribution(b: &mut IrBuilder, name: &str, value: piperine_ir::ExpressionId, extra: Vec<piperine_ir::StatementId>) -> piperine_ir::BodyId {
        let stmt = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![Addend { operator: Operator::Direct, negated: false, value }],
        });
        let nodes = Amended::ports(b);
        let analog: Vec<_> = extra.into_iter().chain([stmt]).collect();
        b.body(BodySpec {
            nodes,
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            analog: Some(analog),
            ..Buck::spec(name, Amended::F, 1)
        })
    }

    /// `i(p, n) +> v(p, n) * <read>`, the read an environment form of `ty`.
    fn environment(b: &mut IrBuilder, name: &str, env: ValueEnvironment) {
        let mut x = DigitalExpressionBuilder::new(b, Amended::F, 2, 10);
        let v = x.probe(Terminal::Node(0), Terminal::Node(1));
        let o = x.origin();
        let read = match env {
            ValueEnvironment::Analysis(_) | ValueEnvironment::TemperatureGiven => {
                let on = x.builder.expression(Expression::Environment(env), ValueType::Bool, o);
                let (one, zero) = (x.real(1.0), x.real(0.0));
                x.if_(on, one, zero, ValueType::F64)
            }
            _ => x.builder.expression(Expression::Environment(env), ValueType::F64, o),
        };
        let value = x.bin(BinaryOp::Mul, v, read, ValueType::F64);
        Added::contribution(b, name, value, vec![]);
    }

    /// A body with a `cross` event of the given tolerances, and a reaction on it.
    fn cross(b: &mut IrBuilder, name: &str, ttol: bool, etol: bool) {
        let nodes = Amended::ports(b);
        let body = b.body(BodySpec { nodes, ..Buck::spec(name, Amended::F, 1) });
        b.carrier(body, Buck::carrier("q", ValueType::Bool, CarrierRole::Out, None, Amended::F, 1, 20)).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, Amended::F, 2, 10);
        let v = x.probe(Terminal::Node(0), Terminal::Node(1));
        let tol = x.real(1e-9);
        let event = b.event(
            body,
            Event { source: EventSource::Cross { expression: v, ttol: ttol.then_some(tol), etol: etol.then_some(tol) }, guard: None, origin: Amended::at(2) },
        ).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, Amended::F, 3, 10);
        let yes = x.boolean(true);
        let commit = x.commit(0, yes, None);
        Buck::reaction(b, body, vec![event], vec![commit], vec![], Amended::F, 3);
    }

    /// `Row(p, n)`: `i(p, n) +> <the row as an f64>`, run through its `terms` function.
    fn row(method: M, recv: &ValueType, args: &[ValueType], result: &ValueType) -> String {
        let mut b = IrBuilder::new();
        let mut x = DigitalExpressionBuilder::new(&mut b, Amended::F, 2, 10);
        let operand = |x: &mut DigitalExpressionBuilder<'_>, ty: &ValueType| match ty {
            ValueType::F64 => x.probe(Terminal::Node(0), Terminal::Node(1)),
            other => x.integer(1, other.clone()),
        };
        let r = operand(&mut x, recv);
        let a: Vec<_> = args.iter().map(|t| if *t == ValueType::F64 { x.real(0.5) } else { x.integer(1, t.clone()) }).collect();
        let call = x.method(method, r, a, result.clone());
        let value = match result {
            ValueType::F64 => call,
            ValueType::Bool => {
                let (one, zero) = (x.real(1.0), x.real(0.0));
                x.if_(call, one, zero, ValueType::F64)
            }
            // An integer row is compared with itself: the walk meets the row first (a cast or
            // an integer literal would be refused before it).
            _ => {
                let same = x.bin(BinaryOp::GreaterEqual, call, call, ValueType::Bool);
                let (one, zero) = (x.real(1.0), x.real(0.0));
                x.if_(same, one, zero, ValueType::F64)
            }
        };
        let body = Added::contribution(&mut b, "Row", value, vec![]);
        let top = Devices::alone(&mut b, body, "H", 1, vec![]);
        Added::terms(Models::of(b.finish(top)))
    }

    /// The message of the fault the `terms` function of body `Row` gives.
    fn terms(m: Models) -> String {
        let view = View { shape: m.module("Row").default_shape() };
        let k = view.function_names().iter().position(|n| *n == "terms").expect("a terms function") as u32;
        let reads = view.function("terms").0.len();
        let h = m.instance("Row");
        Models::eval(&h, k, &(0..reads).map(|_| In::F64(0.3)).collect::<Vec<_>>(), None).expect_err("the form is refused").message
    }
}

#[test]
fn the_interpreter_refuses_each_new_form_by_name() {
    // `Interpreter::new` names the body-level forms, one entry per body and form.
    assert_eq!(Added::refused(|b| Added::environment(b, "Freq", ValueEnvironment::Frequency)), ["freq()"]);
    for (kind, name) in [
        (ValueAnalysisKind::Dc, "analysis(Dc)"),
        (ValueAnalysisKind::Transient, "analysis(Transient)"),
        (ValueAnalysisKind::Ac, "analysis(Ac)"),
        (ValueAnalysisKind::Noise, "analysis(Noise)"),
    ] {
        assert_eq!(Added::refused(|b| Added::environment(b, "Kind", ValueEnvironment::Analysis(kind))), [name]);
    }
    assert_eq!(
        Added::refused(|b| {
            let mut x = DigitalExpressionBuilder::new(b, Amended::F, 2, 10);
            let step = x.real(1e-9);
            let cap = b.statement(Statement::BoundStep { site: 0, value: step, when: None });
            let value = DigitalExpressionBuilder::new(b, Amended::F, 3, 10).real(0.0);
            Added::contribution(b, "Cap", value, vec![cap]);
        }),
        ["bound_step"]
    );
    // a body with a `cross` is digital as well: its own refusal comes first, then the tolerance
    let named = |ttol, etol| Added::refused(|b| Added::cross(b, "Tol", ttol, etol)).into_iter().filter(|n| n.contains("cross")).collect::<Vec<_>>();
    assert_eq!(named(true, false), ["the ttol of a cross"]);
    assert_eq!(named(false, true), ["the etol of a cross"]);
    assert_eq!(named(true, true), ["the ttol of a cross", "the etol of a cross"]);
    assert_eq!(
        Added::refused(|b| {
            let body = b.body(Buck::spec("Which", Amended::F, 1));
            b.carrier(body, Buck::carrier("q", ValueType::Bool, CarrierRole::Out, None, Amended::F, 1, 20)).expect("a body this builder handed out");
            let changed = b.event(body, Event { source: EventSource::Changed(0), guard: None, origin: Amended::at(2) }).expect("a body this builder handed out");
            let mut x = DigitalExpressionBuilder::new(b, Amended::F, 3, 10);
            let fired = x.builder.expression(Expression::Fired(0), ValueType::Bool, x.origin());
            let commit = x.commit(0, fired, None);
            Buck::reaction(b, body, vec![changed], vec![commit], vec![], Amended::F, 3);
        })
        .into_iter()
        .filter(|n| n == "fired")
        .collect::<Vec<_>>(),
        ["fired"]
    );

    // The walk names a method row, `unwrap` and `expect` when it meets one: one case per row.
    let (f, i8_, u8_, u32_, i32_) = (ValueType::F64, ValueAliases::signed(8), ValueAliases::unsigned(8), ValueAliases::unsigned(32), ValueAliases::signed(32));
    let rows: Vec<(M, ValueType, Vec<ValueType>, ValueType)> = vec![
        (M::Sin, f.clone(), vec![], f.clone()),
        (M::Cos, f.clone(), vec![], f.clone()),
        (M::Tan, f.clone(), vec![], f.clone()),
        (M::Asin, f.clone(), vec![], f.clone()),
        (M::Acos, f.clone(), vec![], f.clone()),
        (M::Atan, f.clone(), vec![], f.clone()),
        (M::Atan2, f.clone(), vec![f.clone()], f.clone()),
        (M::Sinh, f.clone(), vec![], f.clone()),
        (M::Cosh, f.clone(), vec![], f.clone()),
        (M::Tanh, f.clone(), vec![], f.clone()),
        (M::Powf, f.clone(), vec![f.clone()], f.clone()),
        (M::Powi, f.clone(), vec![i32_], f.clone()),
        (M::Log10, f.clone(), vec![], f.clone()),
        (M::Log2, f.clone(), vec![], f.clone()),
        (M::Ceil, f.clone(), vec![], f.clone()),
        (M::Round, f.clone(), vec![], f.clone()),
        (M::Trunc, f.clone(), vec![], f.clone()),
        (M::Fract, f.clone(), vec![], f.clone()),
        (M::Signum, f.clone(), vec![], f.clone()),
        (M::RemEuclid, f.clone(), vec![f.clone()], f.clone()),
        (M::Hypot, f.clone(), vec![f.clone()], f.clone()),
        (M::IsNan, f.clone(), vec![], ValueType::Bool),
        (M::IsFinite, f.clone(), vec![], ValueType::Bool),
        (M::IsInfinite, f.clone(), vec![], ValueType::Bool),
        (M::IntegerAbs, i8_.clone(), vec![], i8_.clone()),
        (M::Pow, u8_.clone(), vec![u32_], u8_.clone()),
        (M::SaturatingAdd, u8_.clone(), vec![u8_.clone()], u8_.clone()),
        (M::SaturatingSub, i8_.clone(), vec![i8_.clone()], i8_.clone()),
        (M::SaturatingMul, i8_.clone(), vec![i8_.clone()], i8_.clone()),
        (M::AddOverflows, u8_.clone(), vec![u8_.clone()], ValueType::Bool),
        (M::SubOverflows, i8_.clone(), vec![i8_.clone()], ValueType::Bool),
        (M::MulOverflows, i8_.clone(), vec![i8_.clone()], ValueType::Bool),
    ];
    for (method, recv, args, result) in &rows {
        let message = Added::row(*method, recv, args, result);
        let want = format!("the IR method `{}` is not executed by this walk", method.name());
        assert!(message.contains(&want), "{want}: {message}");
        assert!(message.contains("amended.msl:2:10"), "the origin of the row: {message}");
    }
    for (message, name) in [(None, "unwrap"), (Some("no flag".to_string()), "expect")] {
        let mut b = IrBuilder::new();
        let mut x = DigitalExpressionBuilder::new(&mut b, Amended::F, 2, 10);
        let v = x.probe(Terminal::Node(0), Terminal::Node(1));
        let yes = x.boolean(true);
        let value = x.builder.expression(Expression::Unwrap { is: yes, value: v, message }, ValueType::F64, x.origin());
        let body = Added::contribution(&mut b, "Row", value, vec![]);
        let top = Devices::alone(&mut b, body, "H", 1, vec![]);
        let got = Added::terms(Models::of(b.finish(top)));
        assert!(got.contains(&format!("the IR form `{name}` is not executed by this walk")), "{name}: {got}");
    }
}

/// Resolved nets: the interpreter is frozen at the M1 analog subset, so a body that holds
/// `others()` of a resolved carrier or a `resolve` of drives is refused by the name of each form.
#[test]
fn resolved_forms_are_refused_by_name() {
    let named = Added::refused(|b| {
        let mut x = DigitalExpressionBuilder::new(b, Amended::F, 2, 10);
        let zero = x.integer(0, ValueAliases::unsigned(8));
        let instances: Vec<_> = (0..=1u64)
            .map(|count| {
                b.function(BuildFunctionSpec {
                    name: format!("resolve~{count}"),
                    origin: Amended::at(2),
                    params: vec![Local { name: "drives".into(), value_type: ValueType::Array(Box::new(ValueType::Bool), count), mutable: false }],
                    return_type: ValueAliases::unsigned(8),
                    locals: vec![],
                    body: zero,
                })
            })
            .collect();
        let resolver = b.body(Buck::spec("Resolver", Amended::F, 1));
        b.carrier(resolver, Buck::carrier("d0", ValueType::Bool, CarrierRole::In, None, Amended::F, 1, 20)).expect("a body this builder handed out");
        b.carrier(resolver, Buck::carrier("v", ValueAliases::unsigned(8), CarrierRole::Out, None, Amended::F, 1, 30)).expect("a body this builder handed out");
        let x = DigitalExpressionBuilder::new(b, Amended::F, 3, 10);
        let resolve = x.builder.expression(Expression::Resolve { by_count: instances, drives: vec![0], except: None }, ValueAliases::unsigned(8), x.origin());
        b.drive(resolver, piperine_ir::Drive { carrier: 1, value: resolve, after: None, origin: Amended::at(3), element: None, path: vec![] }).expect("a body this builder handed out");
        let holder = b.body(Buck::spec("Holder", Amended::F, 1));
        b.carrier(holder, Buck::carrier("w", ValueAliases::unsigned(8), CarrierRole::Resolved { driven: ValueType::Bool, port: true }, None, Amended::F, 1, 20)).expect("a body this builder handed out");
        b.carrier(holder, Buck::carrier("seen", ValueAliases::unsigned(8), CarrierRole::Signal, None, Amended::F, 1, 30)).expect("a body this builder handed out");
        let x = DigitalExpressionBuilder::new(b, Amended::F, 4, 10);
        let others = x.builder.expression(Expression::Others(0), ValueAliases::unsigned(8), x.origin());
        b.drive(holder, piperine_ir::Drive { carrier: 1, value: others, after: None, origin: Amended::at(4), element: None, path: vec![] }).expect("a body this builder handed out");
    });
    assert!(named.contains(&"others() of a resolved carrier".to_string()), "`others()` is named: {named:?}");
    assert!(named.contains(&"a resolve of drives".to_string()), "`resolve` is named: {named:?}");
}

#[test]
fn the_level_nodes_are_refused_by_name() {
    // The walk names `same` and `cast` when it meets one, as the source spells them (R1, the
    // interpreter is frozen at the M1 analog subset): `same(v, v)` of a value read from a probe,
    // in a statement of the block that gives the contribution its value.
    type Node = fn(&mut DigitalExpressionBuilder<'_>, piperine_ir::ExpressionId) -> piperine_ir::ExpressionId;
    let nodes: [(&str, Node); 2] = [
        ("same", |x, v| x.same(v, v)),
        ("cast", |x, v| x.level_cast(v, ValueAliases::unsigned(64), None, ValueType::Option(Box::new(ValueAliases::unsigned(64))))),
    ];
    for (name, node) in nodes {
        let mut b = IrBuilder::new();
        let mut x = DigitalExpressionBuilder::new(&mut b, Amended::F, 2, 10);
        let v = x.probe(Terminal::Node(0), Terminal::Node(1));
        let form = node(&mut x, v);
        let held = x.statement(form);
        let value = x.block(vec![held], Some(v), ValueType::F64);
        let body = Added::contribution(&mut b, "Row", value, vec![]);
        let top = Devices::alone(&mut b, body, "H", 1, vec![]);
        let got = Added::terms(Models::of(b.finish(top)));
        assert!(got.contains(&format!("the IR form `{name}` is not executed by this walk")), "{name}: {got}");
        assert!(got.contains("amended.msl:2:10"), "the origin of the form: {got}");
    }
}

/// Designs that hold one form of `analog-structure`, each refused by name (R1).
struct Structured;

impl Structured {
    /// The forms `Interpreter::new` refuses `ir` for, in the order it names them (`holds <form>`).
    fn refused(ir: Ir) -> Vec<String> {
        assert_eq!(ir.check(), vec![], "the design itself is well formed");
        let Err(rejected) = Interpreter::new(Arc::new(ir)) else { panic!("a design with a form of analog-structure was accepted") };
        rejected.entries.iter().filter_map(|e| e.what.split_once(" holds ").map(|(_, rest)| rest.split(": ").next().unwrap_or("").to_string())).collect()
    }

    /// `Top` reads `mid`, the `signal s` of its child `leaf`, and the carrier `q` as `seen`.
    fn reaching() -> Ir {
        let at = |line: u32| IrOrigin { file: "reach.msl".into(), line, column: 1 };
        let mut b = IrBuilder::new();
        let el = Buck::electrical(&mut b);
        let node = |name: &str, role| BodyNode { name: name.into(), nature: el, role, initial_value: None, origin: at(1) };
        let spec = |name: &str, nodes, children| BodySpec { name: name.into(), origin: at(1), params: vec![], nodes, branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children };
        let leaf = b.body(spec("Leaf", vec![node("p", NodeRole::Port), node("s", NodeRole::Signal)], vec![]));
        let leaf_q = b.carrier(leaf, Carrier { name: "q".into(), value_type: ValueType::Bool, role: CarrierRole::Signal, initial_value: None, origin: at(2), count: None }).expect("a body this builder handed out");
        let child = Child { name: "leaf".into(), body: leaf, nodes: vec![Terminal::Node(0), Terminal::Own(1)], params: vec![], origin: at(5) };
        let top_body = b.body(spec("Top", vec![node("a", NodeRole::Signal), node("mid", NodeRole::Reached)], vec![child]));
        let seen = b.carrier(top_body, Carrier { name: "seen".into(), value_type: ValueType::Bool, role: CarrierRole::Reached, initial_value: None, origin: at(4), count: None }).expect("a body this builder handed out");
        b.reach(top_body, Reach { child: 0, item: ReachedItem::Node { node: 1, child_node: 1 } }).expect("a body this builder handed out");
        b.reach(top_body, Reach { child: 0, item: ReachedItem::Carrier { carrier: seen, child_carrier: leaf_q } }).expect("a body this builder handed out");
        let top = b.next_instance_id();
        let a = b.node(NodeSpec { path: "Top.a".into(), nature: el, declared_by: top, initial_value: None, origin: at(4) });
        let top_net = b.net(BuildNetSpec { path: "Top.seen".into(), value_type: ValueType::Bool, declared_by: top, initial_value: None, origin: at(4) });
        let top = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body: top_body, parent: None, nodes: vec![NodeRef::Node(a), NodeRef::Ground], params: vec![], origin: at(4) });
        b.bind_nets(top, vec![top_net]).unwrap();
        let leaf_id = b.next_instance_id();
        let s = b.node(NodeSpec { path: "Top.leaf.s".into(), nature: el, declared_by: leaf_id, initial_value: None, origin: at(2) });
        let q = b.net(BuildNetSpec { path: "Top.leaf.q".into(), value_type: ValueType::Bool, declared_by: leaf_id, initial_value: None, origin: at(2) });
        let leaf_instance = b.instance(InstanceSpec { path: "Top.leaf".into(), name: "leaf".into(), body: leaf, parent: Some(top), nodes: vec![NodeRef::Node(a), NodeRef::Node(s)], params: vec![], origin: at(5) });
        b.bind_nets(leaf_instance, vec![q]).unwrap();
        b.bind_reached_node(top, 1, NodeRef::Node(s)).unwrap();
        b.bind_reached_net(top, seen, q).unwrap();
        b.finish(top)
    }
}

#[test]
fn the_interpreter_refuses_each_analog_structure_form_by_name() {
    let held = |forms: &[String], form: &str| assert!(forms.iter().any(|f| f == form), "{form} among {forms:?}");

    // a contribution under an `if` (a selector), and the same in a nested block
    let nested = Switching::ir(BranchKind::Flow, |b| {
        let (cond, taken) = (Switching::compare(b, BinaryOp::GreaterThan, 0.5), Switching::contribute(b, QuantityRole::Flow, 1.0));
        SwitchingWrites { analog: vec![Switching::branch_on(b, cond, vec![taken], vec![])], ..SwitchingWrites::default() }
    });
    held(&Structured::refused(nested), "a contribution under a selector");

    // a switch branch: both quantities written at the top of the block, so no selector is named
    let switch = Switching::ir(BranchKind::Switch, |b| {
        let (potential, flow) = (Switching::contribute(b, QuantityRole::Potential, 1.0), Switching::contribute(b, QuantityRole::Flow, 2.0));
        SwitchingWrites { analog: vec![potential, flow], ..SwitchingWrites::default() }
    });
    assert_eq!(Structured::refused(switch), ["a switch branch"]);

    // a module placed in an expression whose node or `analog` block joined the body
    let hoisted = Added::refused(|b| {
        let body = Devices::resistor(b);
        b.hoisted(body, Hoisted { name: "lag".into(), module: "Lag".into(), origin: Amended::at(7) }).expect("a body this builder handed out");
    });
    assert_eq!(hoisted, ["a module placed in an expression with a node or an analog block"]);

    // a `ddt` that is not a whole addend: a derivative site
    let derivative = Switching::ir(BranchKind::Flow, |b| {
        let site = Switching::site(b, None);
        SwitchingWrites { analog: vec![Switching::contribute_twice_the_rate(b, QuantityRole::Flow, 0)], derivatives: vec![site], ..SwitchingWrites::default() }
    });
    assert_eq!(Structured::refused(derivative), ["a ddt off a whole addend or with abstol"]);

    // a node and a carrier of a child, read as `inst.name`
    held(&Structured::refused(Structured::reaching()), "a reached node or carrier (inst.name)");

    // `p.inflow()`: the ammeter branch `(n, p)` measuring port `p`
    let inflow = Added::refused(|b| {
        let nodes = Amended::ports(b);
        let body = b.body(BodySpec {
            nodes,
            branches: vec![Branch { plus: Terminal::Node(1), minus: Terminal::Node(0), kind: BranchKind::Potential }],
            ..Buck::spec("Ammeter", Amended::F, 1)
        });
        b.inflow(body, Inflow { port: 0, branch: 0 }).expect("a body this builder handed out");
    });
    assert_eq!(inflow, ["inflow()"]);

    // `changed()` of a param, and `prev()` of one
    let changed = ParamEvents::ir(ValueType::Bool, |b| b.expression(Expression::Fired(0), ValueType::Bool, ParamEvents::at()));
    held(&Structured::refused(changed), "changed() or prev() on a param");
    held(&Structured::refused(ParamEvents::previous_drive()), "changed() or prev() on a param");

    // a `limit` read under a condition (the site has an `enabled`), and a `bound_step ... when`
    let limit = Switching::ir(BranchKind::Flow, |b| {
        let read = Switching::halving_limit(b);
        let (cond, enabled) = (Switching::compare(b, BinaryOp::GreaterThan, 0.5), Switching::compare(b, BinaryOp::GreaterThan, 0.5));
        let taken = Switching::contribute_expression(b, QuantityRole::Flow, Operator::Direct, read);
        let site = AnalogSite { name: "lim".into(), origin: Switching::at(), enabled: Some(enabled) };
        SwitchingWrites { analog: vec![Switching::branch_on(b, cond, vec![taken], vec![])], limits: vec![site], locals: Switching::limit_locals(), ..SwitchingWrites::default() }
    });
    held(&Structured::refused(limit), "a guarded limit");
    let capped = Switching::ir(BranchKind::Flow, |b| {
        let (step, when) = (Switching::expression_builder(b).real(0.5), Switching::compare(b, BinaryOp::GreaterThan, 0.5));
        let cap = b.statement(Statement::BoundStep { site: 0, value: step, when: Some(when) });
        SwitchingWrites { analog: vec![cap, Switching::contribute(b, QuantityRole::Flow, 1.0)], ..SwitchingWrites::default() }
    });
    held(&Structured::refused(capped), "a bound_step under a selector");
}

#[test]
fn the_interpreter_refuses_each_analog_operator_by_name() {
    // AO-11: a body that holds a `ddx`, a `delay`, a `convolve`, a `noise`, a `simparam` or an `emit` in `analog`
    // is rejected, one entry naming the form; the compiled backend runs each (R1).
    let held = |ir: Ir, form: &str| {
        let Err(rejected) = Interpreter::new(Arc::new(ir)) else { panic!("{form}: the design was accepted") };
        let named: Vec<&str> = rejected.entries.iter().filter_map(|e| e.what.split_once(" holds ").map(|(_, rest)| rest.split(':').next().unwrap_or(""))).collect();
        // a `simparam` is also an `Option` part, which the composite forms name: the form is among them
        assert!(named.contains(&form), "{form} among {named:?}");
    };
    held(Operators::ir(|b| operators::OperatorWrites { analog: vec![Operators::contribute_half_the_delay(b, 0)], delays: vec![Operators::delay_site(b, None)], ..operators::OperatorWrites::default() }), "delay");
    // compiled only, per MD-92 of interpreter-removal: a `convolve` site is refused by name, never run wrong
    held(Operators::ir(|b| operators::OperatorWrites { analog: vec![Operators::contribute_the_convolution(b, 0)], convolutions: vec![Operators::convolution_site(b, None)], ..operators::OperatorWrites::default() }), "convolve");
    held(Operators::ir(|b| operators::OperatorWrites { analog: vec![Operators::contribute_the_noise(b, 0)], noise_sources: vec![Operators::noise_site(b, None)], ..operators::OperatorWrites::default() }), "noise");
    held(Operators::ir(|b| operators::OperatorWrites { analog: vec![Operators::contribute_the_session_parameter(b, 0)], session_parameters: vec![Operators::gmin()], ..operators::OperatorWrites::default() }), "simparam");
    held(Operators::tracing(), "emit in analog");
    // the record of a `ddx` is a `PartialDerivative`: the body holds it though its value is an expression
    let mut b = IrBuilder::new();
    let body = Devices::resistor(&mut b);
    b.partial_derivative(body, piperine_ir::PartialDerivative { name: "v(p, n)".into(), origin: IrOrigin { file: "ddx.msl".into(), line: 3, column: 5 } }).expect("a body this builder handed out");
    let top = Devices::alone(&mut b, body, "R", 1, vec![1000.0]);
    held(b.finish(top), "ddx");
    // a body with none of them is not named: the five M1 bodies still run
    let mut b = IrBuilder::new();
    let resistor = Devices::resistor(&mut b);
    let top = Devices::alone(&mut b, resistor, "R", 1, vec![1000.0]);
    assert!(Interpreter::new(Arc::new(b.finish(top))).is_ok());
}

#[test]
fn an_analog_body_without_new_forms_still_runs_on_the_interpreter() {
    // The five M1 bodies hold none of the forms: the interpreter accepts them and plans each.
    let mut b = IrBuilder::new();
    let resistor = Devices::resistor(&mut b);
    Devices::capacitor(&mut b);
    Devices::diode(&mut b);
    let top = Devices::alone(&mut b, resistor, "R", 1, vec![1000.0]);
    let ir = b.finish(top);
    assert_eq!(ir.check(), vec![], "the design itself is well formed");
    let interpreter = Interpreter::new(Arc::new(ir)).expect("a body of the M1 subset is accepted");
    assert!(interpreter.module(resistor).is_some(), "the resistor has a module");
}

/// Designs that hold one form of `composite-values`, each refused by name (R1).
struct Composite;

impl Composite {
    /// The design whose `analog` block runs what `write` returns (with its locals) and then
    /// contributes `1.0`; `Structured::refused` names the forms the interpreter refuses it for.
    fn refused(write: impl FnOnce(&mut IrBuilder) -> (Vec<Local>, Vec<StatementId>)) -> Vec<String> {
        let ir = Switching::ir(BranchKind::Flow, |b| {
            let (locals, mut analog) = write(b);
            analog.push(Switching::contribute(b, QuantityRole::Flow, 1.0));
            SwitchingWrites { analog, locals, ..SwitchingWrites::default() }
        });
        Structured::refused(ir)
    }

    /// A statement that evaluates a form of type `ty`.
    fn run(b: &mut IrBuilder, kind: Expression, ty: ValueType) -> StatementId {
        let form = b.expression(kind, ty, Switching::at());
        b.statement(Statement::Expression(form))
    }

    /// `fn name(x: f64) -> f64 { body }` over the one local `x`.
    fn function(b: &mut IrBuilder, name: &str, body: ExpressionId) -> piperine_ir::FunctionId {
        let x = Local { name: "x".into(), value_type: ValueType::F64, mutable: false };
        b.function(BuildFunctionSpec { name: name.into(), origin: Switching::at(), params: vec![x.clone()], return_type: ValueType::F64, locals: vec![x], body })
    }
}

#[test]
fn each_composite_values_form_is_refused_by_name() {
    // `let mut x = 0.0; x = 1.0;` (T2)
    let assignment = Composite::refused(|b| {
        let (zero, one) = (Switching::expression_builder(b).real(0.0), Switching::expression_builder(b).real(1.0));
        let declare = b.statement(Statement::Let { local: 0, initial_value: zero });
        let set = b.statement(Statement::Assign { place: Place { local: 0, path: vec![] }, operator: None, value: one });
        (vec![Local { name: "x".into(), value_type: ValueType::F64, mutable: true }], vec![declare, set])
    });
    assert_eq!(assignment, ["an assignment"]);

    // `loop { break }`, `while true { continue }`, `for k in 0..2 { }` (T3)
    let looped = Composite::refused(|b| {
        let stop = Composite::run(b, Expression::Break(None), ValueType::Unit);
        (vec![], vec![Composite::run(b, Expression::Loop { body: vec![stop] }, ValueType::Unit)])
    });
    assert_eq!(looped, ["a loop", "break"]);
    let whiled = Composite::refused(|b| {
        let (always, skip) = (Switching::expression_builder(b).boolean(true), Composite::run(b, Expression::Continue, ValueType::Unit));
        (vec![], vec![Composite::run(b, Expression::While { condition: always, body: vec![skip] }, ValueType::Unit)])
    });
    assert_eq!(whiled, ["a while loop", "continue"]);
    let ranged = Composite::refused(|b| {
        let (low, high) = {
            let mut x = DigitalExpressionBuilder::new(b, "composite.msl", 2, 5);
            (x.integer(0, ValueAliases::unsigned(8)), x.integer(2, ValueAliases::unsigned(8)))
        };
        let kind = Expression::ForRange { local: 0, low, high, inclusive: false, reverse: false, body: vec![] };
        (vec![Local { name: "k".into(), value_type: ValueAliases::unsigned(8), mutable: false }], vec![Composite::run(b, kind, ValueType::Unit)])
    });
    assert_eq!(ranged, ["a for loop"]);

    // `fn early(x) -> f64 { return x }` called from the block (T4), and the same function named
    // and called through its value (T5)
    let returned = Composite::refused(|b| {
        let result = Switching::expression_builder(b).local(0);
        let exit = Composite::run(b, Expression::Return(Some(result)), ValueType::F64);
        let fallthrough = Switching::expression_builder(b).real(0.0);
        let body = Switching::expression_builder(b).block(vec![exit], Some(fallthrough), ValueType::F64);
        let early = Composite::function(b, "early", body);
        let argument = Switching::expression_builder(b).real(1.0);
        let call = Switching::expression_builder(b).call(early, vec![argument]);
        (vec![], vec![b.statement(Statement::Expression(call))])
    });
    assert_eq!(returned, ["return"]);
    let through_a_value = Composite::refused(|b| {
        let read = Switching::expression_builder(b).local(0);
        let identity = Composite::function(b, "identity", read);
        let reference = b.expression(Expression::FunctionRef(identity), ValueType::Fn(vec![ValueType::F64], Box::new(ValueType::F64)), Switching::at());
        let argument = Switching::expression_builder(b).real(1.0);
        let call = b.expression(Expression::CallValue { callee: reference, arguments: vec![argument] }, ValueType::F64, Switching::at());
        (vec![], vec![b.statement(Statement::Expression(call))])
    });
    assert_eq!(through_a_value, ["a function value", "a call through a function value"]);

    // `let t = (1.0, 2.0); let a = [t.0; 2]; a[0]; a.len()` and the struct and variant
    // expressions (T31): each form is named, in the order of the list.
    let aggregates = Composite::refused(|b| {
        let (one, two) = (Switching::expression_builder(b).real(1.0), Switching::expression_builder(b).real(2.0));
        let pair = ValueType::Tuple(vec![ValueType::F64, ValueType::F64]);
        let tuple = b.expression(Expression::Tuple(vec![one, two]), pair, Switching::at());
        let field = b.expression(Expression::Field { expression: tuple, index: 0 }, ValueType::F64, Switching::at());
        let array_type = ValueType::Array(Box::new(ValueType::F64), 2);
        let repeated = b.expression(Expression::ArrayRepeat { element: field, count: 2 }, array_type.clone(), Switching::at());
        let listed = b.expression(Expression::Array(vec![one, two]), array_type, Switching::at());
        let zero = DigitalExpressionBuilder::new(b, "composite.msl", 2, 5).integer(0, ValueAliases::unsigned(8));
        let element = b.expression(Expression::Index { expression: listed, index: zero }, ValueType::F64, Switching::at());
        let length = b.expression(Expression::Length(repeated), ValueType::UnsignedInteger(64), Switching::at());
        let shape = b.type_data(TypeData {
            name: "S".into(),
            path: "S".into(),
            origin: Switching::at(),
            kind: ModelTypeKind::Struct { form: TypeFieldsForm::Tuple, fields: vec![("0".into(), ValueType::F64)] },
            derives: Derives::default(),
            instance: None,
            repr: Default::default(),
        });
        let built = b.expression(Expression::StructOf { value_type: shape, fields: vec![element] }, ValueType::Struct(shape), Switching::at());
        let choice = b.type_data(TypeData {
            name: "E".into(),
            path: "E".into(),
            origin: Switching::at(),
            kind: ModelTypeKind::Enum { tag_levels: 1, variants: vec![TypeVariantData { name: "A".into(), discriminant: 0, form: TypeFieldsForm::Unit, fields: vec![] }] },
            derives: Derives::default(),
            instance: None,
            repr: Default::default(),
        });
        let variant = b.expression(Expression::VariantOf { value_type: choice, variant: 0, fields: vec![] }, ValueType::Enum(choice), Switching::at());
        (vec![], [length, built, variant].into_iter().map(|e| b.statement(Statement::Expression(e))).collect())
    });
    assert_eq!(
        aggregates,
        ["a tuple", "an array", "an array repeat", "a struct expression", "a variant expression", "a field read", "an element read", "a length read"]
    );

    // `matches!(e, E::A)`, `e.0` of a variant, an option from its pair and back, `default` (T32)
    let variants = Composite::refused(|b| {
        let (yes, one) = (Switching::expression_builder(b).boolean(true), Switching::expression_builder(b).real(1.0));
        let choice = b.type_data(TypeData {
            name: "E".into(),
            path: "E".into(),
            origin: Switching::at(),
            kind: ModelTypeKind::Enum { tag_levels: 1, variants: vec![TypeVariantData { name: "A".into(), discriminant: 0, form: TypeFieldsForm::Tuple, fields: vec![("0".into(), ValueType::F64)] }] },
            derives: Derives::default(),
            instance: None,
            repr: Default::default(),
        });
        let built = b.expression(Expression::VariantOf { value_type: choice, variant: 0, fields: vec![one] }, ValueType::Enum(choice), Switching::at());
        let test = b.expression(Expression::IsVariant { expression: built, variant: 0 }, ValueType::Bool, Switching::at());
        let payload = b.expression(Expression::VariantField { expression: built, variant: 0, field: 0 }, ValueType::F64, Switching::at());
        let packed = b.expression(Expression::OptionPack { is: yes, value: one }, ValueType::Option(Box::new(ValueType::F64)), Switching::at());
        let part = b.expression(Expression::OptionPart { option: packed, part: piperine_ir::LevelPart::Is }, ValueType::Bool, Switching::at());
        let fresh = b.expression(Expression::Default(ValueType::F64), ValueType::F64, Switching::at());
        (vec![], [test, payload, part, fresh].into_iter().map(|e| b.statement(Statement::Expression(e))).collect())
    });
    assert_eq!(variants, ["a variant expression", "a variant test", "a variant field read", "an option pack", "an option part", "a default value"]);

    // `mem[1]`, `mem[1].prev()` and `mem[1].changed()` read in the `analog` block, and `on mem[1].changed()` (CV-34,
    // T70): each is named, after the carrier the body holds
    let reads = CarrierArrays::refused(true, |b| {
        let one = DigitalExpressionBuilder::new(b, "ram.msl", 4, 5).integer(1, ValueAliases::unsigned(8));
        let value = b.expression(Expression::CarrierElement { carrier: 0, index: one }, ValueAliases::unsigned(8), Switching::at());
        let before = b.expression(Expression::ElementPrevious { carrier: 0, index: one }, ValueAliases::unsigned(8), Switching::at());
        let flag = b.expression(Expression::ElementChanged { carrier: 0, index: one }, ValueType::Bool, Switching::at());
        vec![value, before, flag]
    });
    for name in ["an element read of an array of carriers", "an element's previous value", "an element's changed()", "an element event"] {
        assert!(reads.iter().any(|entry| entry == name), "{name} is named: {reads:?}");
    }
    // `mem[2] = 1;` and `mem[1] <- 7;` (T71)
    let writes = CarrierArrays::refused_with(false, true, false, |_| vec![]);
    for name in ["an element or field commit", "an element or field definition"] {
        assert!(writes.iter().any(|entry| entry == name), "{name} is named: {writes:?}");
    }
    // `Leaf(mem[2])` hands element 2 of `mem` to a child's port (T71): the window is named
    let windowed = CarrierArrays::refused_with(false, false, true, |_| vec![]);
    assert!(windowed.iter().any(|entry| entry == "a window of an array of carriers"), "a window is named: {windowed:?}");
}

/// A design with a body `Ram` that holds an array carrier `mem` of four `u8`, for the forms of arrays of carriers.
struct CarrierArrays;

impl CarrierArrays {
    /// What the interpreter names in `Ram` when its `analog` block runs `forms` (expressions over `mem`, built by
    /// the caller) and an `on mem[1].changed()` event is added when `event` is set.
    fn refused(event: bool, forms: impl FnOnce(&mut IrBuilder) -> Vec<ExpressionId>) -> Vec<String> {
        Self::refused_with(event, false, false, forms)
    }

    /// [`refused`](Self::refused), when `writes` is set the body also defines `mem[2] = 1` and commits
    /// `mem[1] <- 7` in a reaction, and when `window` is set it places a child `Leaf` whose carrier port `q` is
    /// given element 2 of `mem`.
    fn refused_with(event: bool, writes: bool, window: bool, forms: impl FnOnce(&mut IrBuilder) -> Vec<ExpressionId>) -> Vec<String> {
        let mut b = IrBuilder::new();
        let el = Devices::electrical(&mut b);
        let at = |line: u32| IrOrigin { file: "ram.msl".into(), line, column: 1 };
        let leaf = window.then(|| {
            let leaf = b.body(BodySpec { name: "Leaf".into(), origin: at(8), params: vec![], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
            b.carrier(leaf, Carrier { name: "q".into(), value_type: ValueAliases::unsigned(8), role: CarrierRole::Out, initial_value: None, origin: at(8), count: None }).expect("a body this builder handed out");
            leaf
        });
        let mut analog: Vec<StatementId> = forms(&mut b).into_iter().map(|e| b.statement(Statement::Expression(e))).collect();
        analog.push(Switching::contribute(&mut b, QuantityRole::Flow, 1.0));
        let body = b.body(BodySpec {
            name: "Ram".into(),
            origin: at(1),
            params: vec![],
            nodes: vec![BodyNode { name: "a".into(), nature: el, role: NodeRole::Port, initial_value: None, origin: at(1) }],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Ground, kind: BranchKind::Flow }],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: Some(analog),
            children: leaf.map(|body| vec![piperine_ir::Child { name: "leaf".into(), body, nodes: vec![], params: vec![], origin: at(9) }]).unwrap_or_default(),
        });
        b.carrier(body, Carrier { name: "mem".into(), value_type: ValueAliases::unsigned(8), role: CarrierRole::Signal, initial_value: None, origin: at(2), count: Some(4) }).expect("a body this builder handed out");
        if event {
            b.event(body, Event { source: EventSource::ElementChanged { carrier: 0, element: 1 }, guard: None, origin: at(3) }).expect("a body this builder handed out");
        }
        if writes {
            let one = DigitalExpressionBuilder::new(&mut b, "ram.msl", 5, 5).integer(1, ValueAliases::unsigned(8));
            let seven = DigitalExpressionBuilder::new(&mut b, "ram.msl", 5, 9).integer(7, ValueAliases::unsigned(8));
            b.drive(body, piperine_ir::Drive { carrier: 0, value: one, after: None, origin: at(5), element: Some(2), path: vec![] }).expect("a body this builder handed out");
            let at_one = DigitalExpressionBuilder::new(&mut b, "ram.msl", 6, 5).integer(1, ValueAliases::unsigned(8));
            let commit = b.statement(Statement::Commit { carrier: 0, value: seven, after: None, target: Some(piperine_ir::CommitTarget { element: Some(at_one), path: vec![] }) });
            let go = b.event(body, Event { source: EventSource::Settle, guard: None, origin: at(6) }).expect("a body this builder handed out");
            b.reaction(body, piperine_ir::DigitalReaction { on: vec![go], statements: vec![commit], locals: vec![], origin: at(6) }).expect("a body this builder handed out");
        }
        if leaf.is_some() {
            b.bind_child_carriers(body, 0, vec![Some(0)]).expect("a body this builder handed out");
            b.bind_child_windows(body, 0, vec![Some(piperine_ir::CarrierWindow { first: 2, length: None })]).expect("a body this builder handed out");
        }
        let top = b.next_instance_id();
        let net = b.net(BuildNetSpec { path: "Ram.mem".into(), value_type: ValueAliases::unsigned(8), declared_by: top, initial_value: None, origin: at(2) });
        let top = b.instance(InstanceSpec { path: "Ram".into(), name: "Ram".into(), body, parent: None, nodes: vec![NodeRef::Ground], params: vec![], origin: at(1) });
        b.bind_nets(top, vec![net]).unwrap();
        let ir = b.finish(top);
        assert_eq!(ir.check(), vec![], "the design itself is well formed");
        let Err(rejected) = Interpreter::new(Arc::new(ir)) else { panic!("a design with an array of carriers was accepted") };
        rejected.entries.iter().filter_map(|e| e.what.split_once(" holds ").map(|(_, rest)| rest.split(": ").next().unwrap_or("").to_string())).collect()
    }
}

#[test]
fn a_host_source_body_is_rejected_by_name() {
    // PI-07, design R2: the host source reads the clock, which the frozen interpreter does not
    // run; it is refused naming the body and the form, never run wrongly
    let mut b = IrBuilder::new();
    Amended::host_source(&mut b);
    let top_body = b.body(Buck::spec("Top", "top.msl", 1));
    let top = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body: top_body, parent: None, nodes: vec![], params: vec![], origin: IrOrigin { file: "top.msl".into(), line: 1, column: 1 } });
    let ir = b.finish(top);
    assert_eq!(ir.check(), vec![], "the design itself is well formed");
    let Err(rejected) = Interpreter::new(Arc::new(ir)) else { panic!("a host source was accepted") };
    let named: Vec<&str> = rejected.entries.iter().map(|e| e.what.split_once(": ").map_or(e.what.as_str(), |(head, _)| head)).collect();
    assert_eq!(named, ["body HostSource holds now()"]);
}

#[test]
fn each_generics_form_is_refused_by_name() {
    // `swap::<f64>(1.0)` called from `analog` (GN-02, T8): a function that is a generic instance is
    // named with its instantiation, and the same function written without one still refuses nothing
    let instance = Composite::refused(|b| {
        let read = Switching::expression_builder(b).local(0);
        let swap = Composite::function(b, "swap::<f64>", read);
        b.mark_instance(swap, GenericInstance { item: "swap".into(), arguments: vec!["f64".into()] });
        let argument = Switching::expression_builder(b).real(1.0);
        let call = Switching::expression_builder(b).call(swap, vec![argument]);
        (vec![], vec![b.statement(Statement::Expression(call))])
    });
    assert_eq!(instance, ["a generic instantiation `swap::<f64>`"]);
    let plain = Composite::refused(|b| {
        let read = Switching::expression_builder(b).local(0);
        let identity = Composite::function(b, "identity", read);
        let argument = Switching::expression_builder(b).real(1.0);
        let call = Switching::expression_builder(b).call(identity, vec![argument]);
        (vec![], vec![b.statement(Statement::Expression(call))])
    });
    assert_eq!(plain, Vec::<String>::new());
    // whether the run set its temperature (GN-29 AC 1, the given half of `temperature()`) is a flag of the frame: it runs
    Added::accepted(|b| Added::environment(b, "Given", ValueEnvironment::TemperatureGiven));
    // a body that lowers an instance of a generic module (GN-15, T66) is named with its instance
    let module = {
        let mut b = IrBuilder::new();
        let ladder = b.body(Buck::spec("Ladder::<3>", "top.msl", 1));
        b.mark_body_instance(ladder, GenericInstance { item: "Ladder".into(), arguments: vec!["3".into()] }).expect("a body this builder handed out");
        let top = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body: ladder, parent: None, nodes: vec![], params: vec![], origin: IrOrigin { file: "top.msl".into(), line: 1, column: 1 } });
        Structured::refused(b.finish(top))
    };
    assert_eq!(module, ["a generic module instance `Ladder::<3>`"]);
    // `impl Repr for OneHot`, written by the author (GN-05, T9): the type is named, never laid out wrongly
    let ir = Switching::ir(BranchKind::Flow, |b| {
        let one_hot = b.type_data(TypeData {
            name: "OneHot".into(),
            path: "OneHot".into(),
            origin: Switching::at(),
            kind: ModelTypeKind::Enum { tag_levels: 1, variants: vec![TypeVariantData { name: "A".into(), discriminant: 0, form: TypeFieldsForm::Unit, fields: vec![] }] },
            derives: Derives::default(),
            instance: None,
            repr: Default::default(),
        });
        let levels = ValueType::Array(Box::new(ValueType::Bool), 4);
        let x = Local { name: "x".into(), value_type: ValueType::Enum(one_hot), mutable: false };
        let l = Local { name: "l".into(), value_type: levels.clone(), mutable: false };
        let falses: Vec<ExpressionId> = (0..4).map(|_| Switching::expression_builder(b).boolean(false)).collect();
        let written = b.expression(Expression::Array(falses), levels.clone(), Switching::at());
        let variant = b.expression(Expression::VariantOf { value_type: one_hot, variant: 0, fields: vec![] }, ValueType::Enum(one_hot), Switching::at());
        let present = Switching::expression_builder(b).boolean(true);
        let read = b.expression(Expression::OptionPack { is: present, value: variant }, ValueType::Option(Box::new(ValueType::Enum(one_hot))), Switching::at());
        let encode = b.function(BuildFunctionSpec { name: "OneHot::encode".into(), origin: Switching::at(), params: vec![x.clone()], return_type: levels.clone(), locals: vec![x], body: written });
        let decode = b.function(BuildFunctionSpec { name: "OneHot::decode".into(), origin: Switching::at(), params: vec![l.clone()], return_type: ValueType::Option(Box::new(ValueType::Enum(one_hot))), locals: vec![l], body: read });
        b.set_repr(one_hot, ReprForm::HandWritten { width: 4, encode, decode });
        SwitchingWrites::default()
    });
    let Err(rejected) = Interpreter::new(Arc::new(ir)) else { panic!("a hand-written Repr was accepted") };
    assert_eq!(rejected.entries.iter().filter(|e| e.item.starts_with("type ")).map(|e| e.what.as_str()).collect::<Vec<_>>(), ["type OneHot holds a hand-written Repr: the interpreter runs the M1 analog subset only"]);
}

#[test]
fn a_param_of_another_type_is_refused_naming_the_transpiled_backend() {
    // PI-05 AC 1, R1: a body with an integer param (an enum or an `Option` param likewise: only `f64` and `bool` pass) is refused by `Interpreter::new`, one entry
    // for each param naming it, its type and the transpiled backend; a body of `f64` and `bool` params is not.
    let origin = IrOrigin { file: "top.msl".into(), line: 1, column: 1 };
    let param = |name: &str, ty: ValueType| BodyParam { name: name.into(), value_type: ty, default: None, check: None, structural: false, origin: origin.clone() };
    let build = |params: Vec<BodyParam>| {
        let mut b = IrBuilder::new();
        let bound = vec![piperine_ir::TypeConstant::Integer(0); params.len()];
        let body = b.body(BodySpec { name: "Top".into(), origin: origin.clone(), params, nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
        let top = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body, parent: None, nodes: vec![], params: bound, origin: origin.clone() });
        Arc::new(b.finish(top))
    };
    let Err(rejected) = Interpreter::new(build(vec![param("r", ValueType::F64), param("n", ValueType::UnsignedInteger(8)), param("m", ValueType::Integer(16))])) else { panic!("a typed param was accepted") };
    assert_eq!(rejected.entries.len(), 2, "one entry per param: {:?}", rejected.entries);
    for (entry, name) in rejected.entries.iter().zip(["n", "m"]) {
        assert!(entry.what.contains(&format!("`{name}`")) && entry.what.contains("transpiled backend"), "{}", entry.what);
    }
    assert!(Interpreter::new(build(vec![param("r", ValueType::F64), param("on", ValueType::Bool)])).is_ok(), "`f64` and `bool` params run");
}

#[test]
fn a_table_expression_is_refused_by_name() {
    // PI-10 AC 8 (T40, R1): a body that holds a `table_model` is refused by `Interpreter::new` naming the form, once for the
    // value and the slope together.
    let named = Composite::refused(|b| {
        let x = Switching::expression_builder(b).real(0.5);
        let table = vec![(piperine_ir::IrReal::new(0.0), piperine_ir::IrReal::new(0.0)), (piperine_ir::IrReal::new(1.0), piperine_ir::IrReal::new(2.0))];
        let control = piperine_ir::TableControl { degree: piperine_ir::TableDegree::Linear, low: piperine_ir::ValueExtrapolation::Constant, high: piperine_ir::ValueExtrapolation::Constant };
        let value = Composite::run(b, Expression::Table { abscissa: x, table: table.clone(), control }, ValueType::F64);
        let slope = Composite::run(b, Expression::TableSlope { abscissa: x, table, control }, ValueType::F64);
        (vec![], vec![value, slope])
    });
    assert_eq!(named, ["a table model"]);
}

#[test]
fn each_number_width_is_refused_by_name() {
    // CV-34 AC 1 (R1): the interpreter is frozen at the M1 analog subset, so a body that holds a
    // value of `f32`, `f16`, `f128` or an integer wider than 64 bits is refused, the entry naming the
    // type; a `u64` and an `f64` are not number widths and name nothing.
    let local = |name: &str, ty: ValueType| Local { name: name.into(), value_type: ty, mutable: false };
    for (ty, name) in [
        (ValueType::F32, "a value of type f32"),
        (ValueType::F16, "a value of type f16"),
        (ValueType::F128, "a value of type f128"),
        (ValueType::UnsignedInteger(200), "a value of type u200"),
        (ValueType::Integer(65), "a value of type i65"),
    ] {
        let refused = Composite::refused(|_| (vec![local("x", ty.clone())], vec![]));
        assert_eq!(refused, [name], "a local of {ty}");
    }
    // inside a tuple and an array the type is still named, once
    let nested = Composite::refused(|_| (vec![local("x", ValueType::Tuple(vec![ValueType::F16, ValueType::Array(Box::new(ValueType::F16), 3)]))], vec![]));
    assert_eq!(nested, ["a value of type f16"]);
    let none = Composite::refused(|_| (vec![local("x", ValueType::UnsignedInteger(64)), local("y", ValueType::F64)], vec![]));
    assert!(none.is_empty(), "a u64 and an f64 are run: {none:?}");
}
