//! The shapes of the forms the IR amendments of msl-digital add (design "Amendments behind the
//! IR", A1 to A7): the ambient reads `now()` and `is_static()`, timers, record pins, the
//! flow of a potential branch, and the previous value of a carrier. Each test builds a small body
//! by hand and reads its shape entry by entry; every expected entry is written from the device ABI specification (the
//! section cited at its assertion), and every shape passes the validator.

use super::shape_entry::{Promise, ShapeEntry};
use piperine_abi::raw::{
    RawRead, RawWrite, aspect, commit_site_flag, discrete_pin_flag, leaf, linkage_kind, term_operator,
};
use piperine_abi::validate::Validator;
use piperine_ir::{
    Addend, ValueAnalysisKind, BodyId, BodyNode, BodySpec, Branch, BranchKind, CarrierRole, EmitField, ValueEnvironment, Event, EventSource, Expression, InstanceSpec, Ir,
    IrBuilder, NodeRole, Operator, IrOrigin, QuantityRole, Statement, Stream, StreamField, Terminal, ValueType,
};
use piperine_plan::{BodyPlan, PlanMode, PlanSource, PlanTarget};

use piperine_ir_fixtures::digital;

use digital::{Buck, DigitalExpressionBuilder};

const F: &str = "amended.msl";

/// One body alone in a design, under an empty top body, as the IR's own tests place it.
struct Alone;

impl Alone {
    /// The design holding the body `make` builds, which must pass `check()`.
    fn design(make: impl FnOnce(&mut IrBuilder) -> BodyId) -> (Ir, BodyId) {
        let mut b = IrBuilder::new();
        let body = make(&mut b);
        let at = IrOrigin { file: "top.msl".into(), line: 1, column: 1 };
        let top_body = b.body(BodySpec { origin: at.clone(), ..Buck::spec("Top", "top.msl", 1) });
        let top = b.instance(InstanceSpec {
            path: "Top".into(),
            name: "Top".into(),
            body: top_body,
            parent: None,
            nodes: vec![],
            params: vec![],
            origin: at,
        });
        let ir = b.finish(top);
        assert_eq!(ir.check(), vec![], "the fixture passes check()");
        (ir, body)
    }
}

/// Pin and port readers of the amended shape.
struct AmendedShapeProbe;

impl AmendedShapeProbe {
    /// The read of a continuous pin's value.
    fn continuous(index: u32) -> RawRead {
        ShapeEntry::read(aspect::CONTINUOUS_PIN_VALUE, index)
    }

    /// The read of `aspect` of a discrete pin.
    fn discrete(index: u32, aspect: u32) -> RawRead {
        ShapeEntry::read(aspect, index)
    }

    /// The read of whether an event pin fired.
    fn fired(index: u32) -> RawRead {
        ShapeEntry::read(aspect::EVENT_PIN_FIRED, index)
    }

    /// The firing of an event pin, as a function writes it.
    fn fire(index: u32) -> RawWrite {
        ShapeEntry::write(aspect::EVENT_PIN_FIRED, index)
    }

    /// A read of the call (ABI §6: no table, named by its aspect alone).
    fn ambient(aspect: u32) -> RawRead {
        ShapeEntry::read(aspect, 0)
    }

    /// A commit site on the value of a discrete pin, as `ShapeEntry::reaction` lists it.
    fn commit(index: u32, length: u32) -> (RawWrite, u32, u32, u32, Promise) {
        (ShapeEntry::write(aspect::DISCRETE_PIN_VALUE, index), 0, length, 0, Promise::Never)
    }

    /// Two `Electrical` ports `p`, `n` of a body declared at line 1.
    fn ports(b: &mut IrBuilder) -> Vec<BodyNode> {
        let el = Buck::electrical(b);
        ["p", "n"]
            .iter()
            .zip([10, 18])
            .map(|(name, col)| BodyNode { name: (*name).into(), nature: el, role: NodeRole::Port, initial_value: None, origin: Buck::origin(F, 1, col) })
            .collect()
    }

    /// `module <name>(p, n) { <param>: f64 = 1.0; analog { v(p, n) +> <operator>(<param> * i(p, n)); } }`:
    /// a potential branch whose one addend reads the branch's own flow.
    fn reads_its_flow(b: &mut IrBuilder, name: &str, param: &str, operator: Operator) -> BodyId {
        let nodes = AmendedShapeProbe::ports(b);
        let mut x = DigitalExpressionBuilder::new(b, F, 3, 30);
        let k = x.param(0, ValueType::F64);
        let o = x.origin();
        let flow = x.builder.expression(Expression::Flow { branch: 0 }, ValueType::F64, o);
        let value = x.bin(piperine_ir::BinaryOp::Mul, k, flow, ValueType::F64);
        let contribution = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Potential,
            addends: vec![Addend { operator, negated: false, value }],
        });
        b.body(BodySpec {
            params: vec![Buck::param(param, F, 2, Some(1.0), None)],
            nodes,
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Potential }],
            analog: Some(vec![contribution]),
            ..Buck::spec(name, F, 1)
        })
    }
}

#[test]
fn time_and_static_are_ambient_reads() {
    // ```text
    // module Clocked(p, n, out t: Bit<f64>, out s: Bit) {
    //     analog { i(p, n) +> v(p, n) * now() + if is_static() { 1.0 } else { 0.0 }; }
    // }
    // signal over: Tracked; analog for Clocked { potential(over) +> v(p, n) - now(); }
    // digital for Clocked { on cross(over) { t <- now(); s <- is_static(); } }
    // ```
    let (ir, body) = Alone::design(|b| {
        let nodes = AmendedShapeProbe::ports(b);
        let mut x = DigitalExpressionBuilder::new(b, F, 2, 20);
        let v = x.probe(Terminal::Node(0), Terminal::Node(1));
        let o = x.origin();
        let now = x.builder.expression(Expression::Environment(ValueEnvironment::Time), ValueType::F64, o.clone());
        let product = x.bin(piperine_ir::BinaryOp::Mul, v, now, ValueType::F64);
        let stat = x.builder.expression(Expression::Environment(ValueEnvironment::Static), ValueType::Bool, o);
        let (one, zero) = (x.real(1.0), x.real(0.0));
        let level = x.if_(stat, one, zero, ValueType::F64);
        let sum = x.bin(piperine_ir::BinaryOp::Add, product, level, ValueType::F64);
        let contribution = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![Addend { operator: Operator::Direct, negated: false, value: sum }],
        });
        let body = b.body(BodySpec {
            nodes,
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            analog: Some(vec![contribution]),
            ..Buck::spec("Clocked", F, 1)
        });
        b.carrier(body, Buck::carrier("t", ValueType::F64, CarrierRole::Out, None, F, 1, 30)).expect("a body this builder handed out");
        b.carrier(body, Buck::carrier("s", ValueType::Bool, CarrierRole::Out, None, F, 1, 45)).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, F, 4, 30);
        let v = x.probe(Terminal::Node(0), Terminal::Node(1));
        let o = x.origin();
        let now = x.builder.expression(Expression::Environment(ValueEnvironment::Time), ValueType::F64, o);
        let crossed = x.bin(piperine_ir::BinaryOp::Sub, v, now, ValueType::F64);
        let cross = b.event(body, Event { source: EventSource::Cross { expression: crossed, ttol: None, etol: None }, guard: None, origin: Buck::origin(F, 4, 25) }).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, F, 4, 60);
        let o = x.origin();
        let now = x.builder.expression(Expression::Environment(ValueEnvironment::Time), ValueType::F64, o.clone());
        let t = x.commit(0, now, None);
        let stat = x.builder.expression(Expression::Environment(ValueEnvironment::Static), ValueType::Bool, o);
        let s = x.commit(1, stat, None);
        Buck::reaction(b, body, vec![cross], vec![t, s], vec![], F, 4);
        body
    });
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (p, n) = (ShapeEntry::continuous_pin(shape, "p"), ShapeEntry::continuous_pin(shape, "n"));
    let (time, stat) = (AmendedShapeProbe::ambient(aspect::TIME), AmendedShapeProbe::ambient(aspect::EQUILIBRIUM));

    // ABI §6: `TIME` and `EQUILIBRIUM` are aspects of the call an analog function reads by aspect;
    // they are no differentiable read, so `terms` declares its partials against p and n only
    let (reads, writes, partials) = ShapeEntry::function(shape, "terms");
    assert_eq!(reads, [AmendedShapeProbe::continuous(p), AmendedShapeProbe::continuous(n), stat, time]);
    assert_eq!(writes, [ShapeEntry::write(aspect::TERM_VALUE, 0)]);
    assert_eq!(partials, [(0, 0), (0, 1)], "no partial against TIME or STATIC");
    let terms = plan.functions().iter().find(|f| f.mode == PlanMode::Terms).expect("terms");
    assert_eq!(terms.reads, [PlanSource::Node(0), PlanSource::Node(1), PlanSource::Static, PlanSource::Time]);
    assert_eq!(terms.slots, 2, "two tangent slots: p and n");

    // the `cross:0` function is analog too: it reads TIME beside the pins, differentiated
    // against the pins only
    let (reads, writes, partials) = ShapeEntry::function(shape, "cross:0");
    assert_eq!(reads, [AmendedShapeProbe::continuous(p), AmendedShapeProbe::continuous(n), time]);
    assert_eq!(writes, [ShapeEntry::write(aspect::CROSSING_VALUE, 0)]);
    assert_eq!(partials, [(0, 0), (0, 1)]);

    // ABI §7.2: a reaction reads pins and the aspects TIME, EQUILIBRIUM, TICK and HORIZON of the call: the
    // reaction reads both, and commits t then s
    let (t, s, event) = (ShapeEntry::discrete_pin(shape, "t"), ShapeEntry::discrete_pin(shape, "s"), ShapeEntry::event_pin(shape, "event:0"));
    assert_eq!(ShapeEntry::reaction(shape, "reaction:0"), (vec![event], vec![stat, time], vec![AmendedShapeProbe::commit(t, 8), AmendedShapeProbe::commit(s, 1)]));
    assert_eq!(plan.reactions()[0].reads, [PlanSource::Static, PlanSource::Time]);

    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn an_at_event_is_a_pin_an_arming_reaction_and_a_replace_statement() {
    // ```text
    // module Timer(out fired: Bit) {
    //     signal t0: Bit<f64> = 10n;  signal dt: Bit<f64> = 5n;
    // }
    // digital for Timer {
    //     on at(t0 + dt) { fired <- true; }
    //     on at(dt) if dt > 0.0 { fired <- false; }
    // }
    // ```
    let (ir, body) = Alone::design(|b| {
        let body = b.body(Buck::spec("Timer", F, 1));
        let init = |v: f64| Some(piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(v)));
        b.carrier(body, Buck::carrier("t0", ValueType::F64, CarrierRole::Signal, init(10e-9), F, 2, 5)).expect("a body this builder handed out");
        b.carrier(body, Buck::carrier("dt", ValueType::F64, CarrierRole::Signal, init(5e-9), F, 2, 30)).expect("a body this builder handed out");
        b.carrier(body, Buck::carrier("fired", ValueType::Bool, CarrierRole::Out, None, F, 1, 14)).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, F, 5, 11);
        let (t0, dt) = (x.carrier(0, ValueType::F64), x.carrier(1, ValueType::F64));
        let sum = x.bin(piperine_ir::BinaryOp::Add, t0, dt, ValueType::F64);
        let at = b.event(body, Event { source: EventSource::At(sum), guard: None, origin: Buck::origin(F, 5, 8) }).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, F, 5, 22);
        let yes = x.boolean(true);
        let commit = x.commit(2, yes, None);
        Buck::reaction(b, body, vec![at], vec![commit], vec![], F, 5);
        let mut x = DigitalExpressionBuilder::new(b, F, 6, 11);
        let dt = x.carrier(1, ValueType::F64);
        let dt_guard = x.carrier(1, ValueType::F64);
        let zero = x.real(0.0);
        let positive = x.bin(piperine_ir::BinaryOp::GreaterThan, dt_guard, zero, ValueType::Bool);
        let guarded = b.event(body, Event { source: EventSource::At(dt), guard: Some(positive), origin: Buck::origin(F, 6, 8) }).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, F, 6, 40);
        let no = x.boolean(false);
        let commit = x.commit(2, no, None);
        Buck::reaction(b, body, vec![guarded], vec![commit], vec![], F, 6);
        body
    });
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (t0, dt, fired) = (ShapeEntry::discrete_pin(shape, "t0"), ShapeEntry::discrete_pin(shape, "dt"), ShapeEntry::discrete_pin(shape, "fired"));
    let (event0, event1) = (ShapeEntry::event_pin(shape, "event:0"), ShapeEntry::event_pin(shape, "event:1"));
    let (timer1, start) = (ShapeEntry::event_pin(shape, "at:1"), ShapeEntry::event_pin(shape, "start"));
    let (rearm_t0, rearm_dt, rearm1_dt) = (ShapeEntry::event_pin(shape, "at:0.t0"), ShapeEntry::event_pin(shape, "at:0.dt"), ShapeEntry::event_pin(shape, "at:1.dt"));
    let linkage = |p: u32| shape.event_pins.get(p as usize).map(|x| x.linkage.linkage_kind);

    // a timer is a delayed commit to an event pin, and START is an event pin linked to the start of an analysis:
    // each event has its private event pin; a guarded one's timer fires a private pin of its own, which the event
    // function gates as a guarded `cross` is gated
    for p in [event0, event1, timer1, rearm_t0, rearm_dt, rearm1_dt] {
        assert_eq!(linkage(p), Some(linkage_kind::PRIVATE), "{}", shape.event_pins.get(p as usize).map_or("", |x| x.name.as_str()));
    }
    assert_eq!(linkage(start), Some(linkage_kind::START), "the START pin (ABI §4.1, linkage START)");

    // the `changed` event function of each carrier a time reads: its changed byte in (ABI §7.1: only a function
    // that writes event pins only may read it), its event pin out
    for (name, carrier, out) in [("at:0.t0", t0, rearm_t0), ("at:0.dt", dt, rearm_dt), ("at:1.dt", dt, rearm1_dt)] {
        assert_eq!(
            ShapeEntry::function(shape, name),
            (vec![AmendedShapeProbe::discrete(carrier, aspect::DISCRETE_PIN_CHANGED)], vec![AmendedShapeProbe::fire(out)], vec![]),
            "{name}"
        );
    }
    // the guarded timer's event function: the guard's carrier and whether the timer pin fired
    assert_eq!(
        ShapeEntry::function(shape, "event:1"),
        (vec![AmendedShapeProbe::discrete(dt, aspect::DISCRETE_PIN_VALUE), AmendedShapeProbe::fired(timer1)], vec![AmendedShapeProbe::fire(event1)], vec![])
    );
    assert!(shape.functions.iter().all(|f| f.name.as_str() != "event:0"), "an unguarded timer fires its event pin itself");
    assert_eq!(plan.functions().iter().filter(|f| matches!(f.mode, PlanMode::Rearm { .. })).count(), 3);

    // the arming reactions: on START and the re-arming pins; they read what the time reads,
    // TIME and TICK (ABI §7.2: a reaction reads both); one commit site that replaces what is pending on the pin the timer
    // fires, length 0 (a commit site on an event pin), no minimum delay (a delay of 0 is legal)
    let (time, tick) = (AmendedShapeProbe::ambient(aspect::TIME), AmendedShapeProbe::ambient(aspect::TICK));
    let rearm = |pin: u32| (AmendedShapeProbe::fire(pin), 0, 0, commit_site_flag::REPLACES_PENDING, Promise::Never);
    let value = |pin: u32| AmendedShapeProbe::discrete(pin, aspect::DISCRETE_PIN_VALUE);
    // and whether a transient is running: an `at` is armed in one alone (§16.1 rule 3)
    let timed = value(ShapeEntry::discrete_pin(shape, "analysis:tran"));
    // a carrier moves both times, so each keeps the one its timer fired for, a second commit site due with the firing, and reads
    // it back with the resolution: a time is armed once (§13 rule 4)
    let (reached0, reached1) = (ShapeEntry::discrete_pin(shape, "at:0:reached"), ShapeEntry::discrete_pin(shape, "at:1:reached"));
    let resolution = value(ShapeEntry::discrete_pin(shape, "at:resolution"));
    let keep = |pin: u32| (ShapeEntry::write(aspect::DISCRETE_PIN_VALUE, pin), 0, 8, commit_site_flag::REPLACES_PENDING, Promise::Never);
    assert_eq!(
        ShapeEntry::reaction(shape, "at:0"),
        (vec![start, rearm_t0, rearm_dt], vec![value(t0), value(dt), value(reached0), time, resolution, tick, timed], vec![rearm(event0), keep(reached0)])
    );
    assert_eq!(ShapeEntry::reaction(shape, "at:1"), (vec![start, rearm1_dt], vec![value(dt), value(reached1), time, resolution, tick, timed], vec![rearm(timer1), keep(reached1)]));
    // the body's own reactions listen to the event pins and commit `fired`
    assert_eq!(ShapeEntry::reaction(shape, "reaction:0"), (vec![event0], vec![], vec![AmendedShapeProbe::commit(fired, 1)]));
    assert_eq!(ShapeEntry::reaction(shape, "reaction:1"), (vec![event1], vec![], vec![AmendedShapeProbe::commit(fired, 1)]));
    let names: Vec<&str> = shape.reactions.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["reaction:0", "reaction:1", "at:0", "at:1"], "the arming reactions follow the body's");

    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_timer_is_armed_again_by_the_params_and_the_elements_its_time_reads() {
    // ```text
    // module Timer() {
    //     due: f64 = 10n;
    //     signal times: [Bit<f64>; 2] = 5n;  signal chosen: Bit<u8> = 0;
    // }
    // digital for Timer { on at(due + times[1]) {} on at(times[chosen]) {} }
    // ```
    let (ir, body) = Alone::design(|b| {
        let due = Buck::param("due", F, 2, Some(10e-9), None);
        let body = b.body(BodySpec { params: vec![due], ..Buck::spec("Timer", F, 1) });
        let start = Some(piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(5e-9)));
        b.carrier(body, piperine_ir::Carrier { count: Some(2), ..Buck::carrier("times", ValueType::F64, CarrierRole::Signal, start, F, 3, 5) }).expect("a body this builder handed out");
        b.carrier(body, Buck::carrier("chosen", ValueType::UnsignedInteger(8), CarrierRole::Signal, Some(piperine_ir::TypeConstant::Integer(0)), F, 3, 40)).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, F, 5, 11);
        let (due, one, chosen) = (x.param(0, ValueType::F64), x.integer(1, ValueType::UnsignedInteger(8)), x.carrier(1, ValueType::UnsignedInteger(8)));
        let second = b.expression(Expression::CarrierElement { carrier: 0, index: one }, ValueType::F64, Buck::origin(F, 5, 17));
        let any = b.expression(Expression::CarrierElement { carrier: 0, index: chosen }, ValueType::F64, Buck::origin(F, 5, 40));
        let sum = DigitalExpressionBuilder::new(b, F, 5, 11).bin(piperine_ir::BinaryOp::Add, due, second, ValueType::F64);
        for time in [sum, any] {
            let at = b.event(body, Event { source: EventSource::At(time), guard: None, origin: Buck::origin(F, 5, 8) }).expect("a body this builder handed out");
            Buck::reaction(b, body, vec![at], vec![], vec![], F, 5);
        }
        body
    });
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    // §13 rule 4: one function for each thing that moves the time, which reads its `CHANGED`: the param's, the constant element's,
    // that of the carrier an index reads, and those of every element an index may choose
    let element = |element| PlanSource::Element(0, element, aspect::DISCRETE_PIN_CHANGED);
    let expected = [
        ("at:0.times[1]", vec![element(1)]),
        ("at:0.due", vec![PlanSource::ParamChanged(0)]),
        ("at:1.times", vec![element(0), element(1)]),
        ("at:1.chosen", vec![PlanSource::CarrierChanged(1)]),
    ];
    let functions: Vec<_> = plan.functions().iter().enumerate().filter(|(_, function)| matches!(function.mode, PlanMode::Rearm { .. })).collect();
    let found: Vec<(&str, Vec<PlanSource>)> = functions.iter().map(|(k, function)| (shape.functions.get(*k).expect("a function of the shape").name.as_str(), function.reads.clone())).collect();
    assert_eq!(found, expected);
    // each arming reaction hears the start and its own causes, and keeps the time it fires for
    for (reaction, causes) in [("at:0", ["at:0.times[1]", "at:0.due"]), ("at:1", ["at:1.times", "at:1.chosen"])] {
        let heard = std::iter::once("start").chain(causes).map(|name| ShapeEntry::event_pin(shape, name)).collect::<Vec<_>>();
        let (on, _, commits) = ShapeEntry::reaction(shape, reaction);
        assert_eq!((on, commits.len()), (heard, 2), "{reaction}");
    }
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_stream_is_a_record_pin_with_one_field_per_value() {
    // ```text
    // module Probe(in go: Bit, out x: Bit) {}
    // digital for Probe {
    //     on go.changed() {
    //         emit("trace", code: 7u8, level: 1.5);
    //         x <- true;
    //         emit("trace", ok: true, note: "hi");
    //     }
    // }
    // ```
    let (ir, body) = Alone::design(|b| {
        let body = b.body(Buck::spec("Probe", F, 1));
        b.carrier(body, Buck::carrier("go", ValueType::Bool, CarrierRole::In, None, F, 1, 14)).expect("a body this builder handed out");
        b.carrier(body, Buck::carrier("x", ValueType::Bool, CarrierRole::Out, None, F, 1, 26)).expect("a body this builder handed out");
        let fields = vec![
            StreamField { name: "code".into(), value_type: ValueType::UnsignedInteger(8) },
            StreamField { name: "level".into(), value_type: ValueType::F64 },
            StreamField { name: "ok".into(), value_type: ValueType::Bool },
        ];
        let trace = b.stream(body, Stream { name: "trace".into(), operator: None, fields }).expect("a body this builder handed out");
        let changed = b.event(body, Event { source: EventSource::Changed(0), guard: None, origin: Buck::origin(F, 3, 8) }).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, F, 4, 9);
        let (code, level) = (x.integer(7, ValueType::UnsignedInteger(8)), x.real(1.5));
        let first = x.builder.statement(Statement::Emit {
            stream: trace,
            fields: vec![EmitField::Value { field: 0, value: code }, EmitField::Value { field: 1, value: level }],
        });
        x.at(5, 9);
        let yes = x.boolean(true);
        let commit = x.commit(1, yes, None);
        x.at(6, 9);
        let ok = x.boolean(true);
        let second = x.builder.statement(Statement::Emit {
            stream: trace,
            fields: vec![EmitField::Value { field: 2, value: ok }, EmitField::Text { name: "note".into(), text: "hi".into() }],
        });
        Buck::reaction(b, body, vec![changed], vec![first, commit, second], vec![], F, 3);
        body
    });
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (trace, x, event) = (ShapeEntry::discrete_pin(shape, "trace"), ShapeEntry::discrete_pin(shape, "x"), ShapeEntry::event_pin(shape, "event:0"));
    let p = shape.discrete_pins.get(trace as usize).expect("the record pin");

    // ABI §4.2: a stream is one private discrete pin per instance, flagged RECORD_STREAM, named by the stream
    assert_eq!((p.linkage.linkage_kind, p.flags), (linkage_kind::PRIVATE, discrete_pin_flag::RECORD_STREAM));
    // one field per value field, its value bytes (P3), laid out as a carrier of its type:
    // `code` a `BYTE` at 0, `level` an `F64` at the next multiple of 8, `ok` a `BIT` at 16; 17
    // bytes rounded up to the alignment 8. The text `note` is no field: text never crosses the
    // ABI (design "Amendments behind the IR")
    let fields: Vec<(String, u32, u32, u32)> = p.layout.fields.iter().map(|f| (f.name.as_str().to_string(), f.leaf, f.offset, f.count)).collect();
    assert_eq!(fields, [("code".into(), leaf::U8, 0, 1), ("level".into(), leaf::F64, 8, 1), ("ok".into(), leaf::BOOL, 16, 1)]);
    assert_eq!((p.layout.size, p.layout.align), (24, 8));

    // the two sites share the pin: each is a commit site over its whole layout, in the order of
    // the reaction's commits (a record is a commit to a RECORD_STREAM pin); a site writes the
    // fields it leaves out all zero, which the layout makes room for
    let (on, reads, statements) = ShapeEntry::reaction(shape, "reaction:0");
    assert_eq!((on, reads), (vec![event], vec![]));
    assert_eq!(statements, [AmendedShapeProbe::commit(trace, 24), AmendedShapeProbe::commit(x, 1), AmendedShapeProbe::commit(trace, 24)]);
    assert_eq!(plan.reactions()[0].statements.iter().map(|s| s.target).collect::<Vec<_>>(), [PlanTarget::Record(0), PlanTarget::Carrier(1), PlanTarget::Record(0)]);
    // nothing reads the pin (a record stream is never read)
    let read = |c: &RawRead| matches!(c.aspect, aspect::DISCRETE_PIN_VALUE | aspect::DISCRETE_PIN_PREVIOUS | aspect::DISCRETE_PIN_CHANGED) && c.index == trace;
    assert!(shape.functions.iter().all(|f| !f.reads.iter().any(read)) && shape.reactions.iter().all(|r| !r.reads.iter().any(read)));

    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_flow_read_is_the_branch_pin_and_a_potential_ddt_is_a_ddt_term() {
    // the inductor of the power stage: `flux(phi) +> l * i(p, n); v(p, n) +> ddt(phi)`
    let (ir, body) = Alone::design(|b| AmendedShapeProbe::reads_its_flow(b, "Inductor", "l", Operator::Ddt));
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (l, p, n, f) = (ShapeEntry::discrete_pin(shape, "l"), ShapeEntry::continuous_pin(shape, "p"), ShapeEntry::continuous_pin(shape, "n"), ShapeEntry::continuous_pin(shape, "b0.flow"));
    // ABI §6.1: a potential branch is its private flow pin `f`, the term `FLOW {p, n}` that
    // carries it into KCL, and its equation row `FLOW {f, GROUND}`; a `ddt` addend of a
    // potential contribution is a `DDT {f, GROUND}` term on that same row (ABI §6.1, the
    // DAC's `eq` row, with the charge as its own term)
    let terms: Vec<(String, u32, u32, u32)> = shape.terms.iter().map(|t| (t.name.as_str().to_string(), t.operator, t.positive, t.negative)).collect();
    let (flow, ddt, ground) = (term_operator::DIRECT, term_operator::TIME_DERIVATIVE, piperine_abi::raw::GROUND);
    assert_eq!(terms, [("b0.flow".into(), flow, p, n), ("b0.eq".into(), flow, f, ground), ("b0.charge".into(), ddt, f, ground)]);
    // `i(p, n)` is a read of the flow pin, differentiable like a node (a tangent slot of its
    // own, after the nodes): `terms` reads p, n, f, then l
    let (reads, _, partials) = ShapeEntry::function(shape, "terms");
    assert_eq!(reads, [AmendedShapeProbe::continuous(p), AmendedShapeProbe::continuous(n), AmendedShapeProbe::continuous(f), AmendedShapeProbe::discrete(l, aspect::DISCRETE_PIN_VALUE)]);
    let terms_plan = plan.functions().iter().find(|x| x.mode == PlanMode::Terms).expect("terms");
    assert_eq!(terms_plan.reads, [PlanSource::Node(0), PlanSource::Node(1), PlanSource::BranchFlow(0), PlanSource::Param(0)]);
    assert_eq!(terms_plan.slots, 3);
    // write 0 (KCL) against f; write 1 (the row, v(p, n) with no direct addend) against p and n;
    // write 2 (the charge `l·f`) against f
    assert_eq!(partials, [(0, 2), (1, 0), (1, 1), (2, 2)]);
    // INT-12: the row and the KCL term are affine in the pins, a charge never is
    assert_eq!(terms_plan.affine, [true, true, false]);
    assert_eq!(Validator::check(shape), Ok(()));

    // the same read in a direct addend (`v(p, n) +> r * i(p, n)`: a resistor written as a
    // potential): the row `v(p, n) - r·f` reads f, and stays affine in the pins
    let (ir, body) = Alone::design(|b| AmendedShapeProbe::reads_its_flow(b, "FlowResistor", "r", Operator::Direct));
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (_, _, partials) = ShapeEntry::function(shape, "terms");
    assert_eq!(partials, [(0, 2), (1, 0), (1, 1), (1, 2)], "the row against p, n and f");
    let terms_plan = plan.functions().iter().find(|x| x.mode == PlanMode::Terms).expect("terms");
    assert_eq!(terms_plan.affine, [true, true]);
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_previous_value_is_the_previous_part_of_the_pin() {
    // the D flip-flop of ABI §8.5 with `rise()` as the stdlib writes it (design A7, part IV
    // §22.1): the previous level is low and the level is high
    //
    // ```text
    // module Dff(in clk: Bit, in d: Bit, out q: Bit) {}
    // digital for Dff {
    //     on clk.changed() if !clk.prev() && clk { q <- d; }
    //     on d.changed() { q <- d.prev(); }
    // }
    // ```
    let (ir, body) = Alone::design(|b| {
        let body = b.body(Buck::spec("Dff", F, 1));
        for (name, role, col) in [("clk", CarrierRole::In, 12), ("d", CarrierRole::In, 25), ("q", CarrierRole::Out, 36)] {
            b.carrier(body, Buck::carrier(name, ValueType::Bool, role, None, F, 1, col)).expect("a body this builder handed out");
        }
        let mut x = DigitalExpressionBuilder::new(b, F, 3, 25);
        let o = x.origin();
        let prev = x.builder.expression(Expression::Previous(0), ValueType::Bool, o);
        let not_was_high = x.unary(piperine_ir::UnaryOp::Not, prev, ValueType::Bool);
        let clk = x.carrier(0, ValueType::Bool);
        let guard = x.bin(piperine_ir::BinaryOp::And, not_was_high, clk, ValueType::Bool);
        let rise = b.event(body, Event { source: EventSource::Changed(0), guard: Some(guard), origin: Buck::origin(F, 3, 8) }).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, F, 3, 90);
        let d = x.carrier(1, ValueType::Bool);
        let commit = x.commit(2, d, None);
        Buck::reaction(b, body, vec![rise], vec![commit], vec![], F, 3);
        let changed = b.event(body, Event { source: EventSource::Changed(1), guard: None, origin: Buck::origin(F, 4, 8) }).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, F, 4, 30);
        let o = x.origin();
        let prev = x.builder.expression(Expression::Previous(1), ValueType::Bool, o);
        let commit = x.commit(2, prev, None);
        Buck::reaction(b, body, vec![changed], vec![commit], vec![], F, 4);
        body
    });
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (clk, d, q, event) = (ShapeEntry::discrete_pin(shape, "clk"), ShapeEntry::discrete_pin(shape, "d"), ShapeEntry::discrete_pin(shape, "q"), ShapeEntry::event_pin(shape, "event:0"));

    // ABI Annex E, the flip-flop: fn "rise" reads [clk value, clk previous, clk changed] and fires [rise]
    let (reads, writes, _) = ShapeEntry::function(shape, "event:0");
    assert_eq!(
        reads,
        [
            AmendedShapeProbe::discrete(clk, aspect::DISCRETE_PIN_VALUE),
            AmendedShapeProbe::discrete(clk, aspect::DISCRETE_PIN_PREVIOUS),
            AmendedShapeProbe::discrete(clk, aspect::DISCRETE_PIN_CHANGED)
        ]
    );
    assert_eq!(writes, [AmendedShapeProbe::fire(event)]);
    assert_eq!(plan.functions().iter().find(|f| f.mode == PlanMode::Event(0)).map(|f| f.reads.clone()), Some(vec![
        PlanSource::Carrier(0),
        PlanSource::CarrierPrevious(0),
        PlanSource::CarrierChanged(0),
    ]));
    // the previous value changes exactly when the value does, so any function or reaction may read it: the
    // reaction reads d's previous value (not its value) and commits q
    let (_, reads, statements) = ShapeEntry::reaction(shape, "reaction:1");
    assert_eq!(reads, [AmendedShapeProbe::discrete(d, aspect::DISCRETE_PIN_PREVIOUS)]);
    assert_eq!(statements, [AmendedShapeProbe::commit(q, 1)]);
    // an UNTRACKED pin keeps no previous value, so a carrier whose previous value is read is not UNTRACKED
    for p in [clk, d] {
        assert_eq!(shape.discrete_pins.get(p as usize).map(|x| x.flags & discrete_pin_flag::UNTRACKED), Some(0));
    }

    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn frequency_reads_the_ambient_and_analysis_reads_its_global_pin() {
    // ```text
    // module Probe(p, n) {
    //     analog { i(p, n) +> v(p, n) * if analysis(Analysis::Dc) { 1.0 } else if analysis(Analysis::Ac) { freq() } else { 0.0 }; }
    // }
    // ```
    let (ir, body) = Alone::design(|b| {
        let nodes = AmendedShapeProbe::ports(b);
        let mut x = DigitalExpressionBuilder::new(b, F, 2, 20);
        let v = x.probe(Terminal::Node(0), Terminal::Node(1));
        let o = x.origin();
        let dc = x.builder.expression(Expression::Environment(ValueEnvironment::Analysis(ValueAnalysisKind::Dc)), ValueType::Bool, o.clone());
        let ac = x.builder.expression(Expression::Environment(ValueEnvironment::Analysis(ValueAnalysisKind::Ac)), ValueType::Bool, o.clone());
        let freq = x.builder.expression(Expression::Environment(ValueEnvironment::Frequency), ValueType::F64, o);
        let (one, zero) = (x.real(1.0), x.real(0.0));
        let inner = x.if_(ac, freq, zero, ValueType::F64);
        let level = x.if_(dc, one, inner, ValueType::F64);
        let value = x.bin(piperine_ir::BinaryOp::Mul, v, level, ValueType::F64);
        let contribution = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![Addend { operator: Operator::Direct, negated: false, value }],
        });
        b.body(BodySpec {
            nodes,
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            analog: Some(vec![contribution]),
            ..Buck::spec("Probe", F, 1)
        })
    });
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (p, n) = (ShapeEntry::continuous_pin(shape, "p"), ShapeEntry::continuous_pin(shape, "n"));

    // ABI §4.2: a discrete pin linked to an analysis names it; the host sets it to 1 during the analysis. One pin
    // per kind read, in kind order (`dc` before `ac`), each a `BIT`; a kind the body does not read has none.
    let (dc, ac) = (ShapeEntry::discrete_pin(shape, "analysis:dc"), ShapeEntry::discrete_pin(shape, "analysis:ac"));
    assert!(dc < ac, "the pins follow the order of the kinds");
    let linkage_of = |pin: u32| shape.discrete_pins.get(pin as usize).map(|x| x.linkage.linkage_kind);
    assert_eq!(linkage_of(dc), Some(linkage_kind::ANALYSIS_DC));
    assert_eq!(linkage_of(ac), Some(linkage_kind::ANALYSIS_AC));
    for name in ["analysis:tran", "analysis:noise"] {
        assert!(shape.discrete_pins.iter().all(|x| x.name.as_str() != name), "{name} is declared only when read");
    }

    // ABI §6: `FREQUENCY` is an aspect of the call, read by aspect and never differentiated; the analysis pins
    // are read as any pin is, after the continuous reads and the aspects of the call.
    let (reads, _, partials) = ShapeEntry::function(shape, "terms");
    assert_eq!(
        reads,
        [
            AmendedShapeProbe::continuous(p),
            AmendedShapeProbe::continuous(n),
            AmendedShapeProbe::ambient(aspect::FREQUENCY),
            AmendedShapeProbe::discrete(dc, aspect::DISCRETE_PIN_VALUE),
            AmendedShapeProbe::discrete(ac, aspect::DISCRETE_PIN_VALUE)
        ]
    );
    assert_eq!(partials, [(0, 0), (0, 1)], "no partial against FREQ or a global");
    let terms = plan.functions().iter().find(|f| f.mode == PlanMode::Terms).expect("terms");
    assert_eq!(
        terms.reads,
        [PlanSource::Node(0), PlanSource::Node(1), PlanSource::Frequency, PlanSource::Analysis(ValueAnalysisKind::Dc), PlanSource::Analysis(ValueAnalysisKind::Ac)]
    );
    assert_eq!(terms.slots, 2, "two tangent slots: p and n");
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn bound_step_is_a_cap_watch_and_cross_tolerances_are_pins() {
    // ```text
    // module Step(p, n, out q: Bit) {
    //     tt: f64 = 1p;
    //     et: f64 = 1u;
    //     analog { bound_step(1n * (1.0 + v(p, n))); }
    // }
    // digital for Step { on cross(p, n, tt, et) { q <- true; } }
    // ```
    let (ir, body) = Alone::design(|b| {
        let nodes = AmendedShapeProbe::ports(b);
        let mut x = DigitalExpressionBuilder::new(b, F, 3, 20);
        let v = x.probe(Terminal::Node(0), Terminal::Node(1));
        let (one, base) = (x.real(1.0), x.real(1e-9));
        let sum = x.bin(piperine_ir::BinaryOp::Add, one, v, ValueType::F64);
        let step = x.bin(piperine_ir::BinaryOp::Mul, base, sum, ValueType::F64);
        let cap = b.statement(Statement::BoundStep { site: 0, value: step, when: None });
        let body = b.body(BodySpec {
            nodes,
            params: vec![Buck::param("tt", F, 1, Some(1e-12), None), Buck::param("et", F, 1, Some(1e-6), None)],
            analog: Some(vec![cap]),
            ..Buck::spec("Step", F, 1)
        });
        b.carrier(body, Buck::carrier("q", ValueType::Bool, CarrierRole::Out, None, F, 1, 30)).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, F, 5, 30);
        let v = x.probe(Terminal::Node(0), Terminal::Node(1));
        let (tt, et) = (x.param(0, ValueType::F64), x.param(1, ValueType::F64));
        let cross = b.event(body, Event { source: EventSource::Cross { expression: v, ttol: Some(tt), etol: Some(et) }, guard: None, origin: Buck::origin(F, 5, 25) }).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, F, 5, 60);
        let yes = x.boolean(true);
        let commit = x.commit(0, yes, None);
        Buck::reaction(b, body, vec![cross], vec![commit], vec![], F, 5);
        body
    });
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (p, n) = (ShapeEntry::continuous_pin(shape, "p"), ShapeEntry::continuous_pin(shape, "n"));
    let (tt, et) = (ShapeEntry::discrete_pin(shape, "tt"), ShapeEntry::discrete_pin(shape, "et"));
    let (ttol, etol) = (ShapeEntry::discrete_pin(shape, "ttol:0"), ShapeEntry::discrete_pin(shape, "etol:0"));

    // C11: a private discrete pin per tolerance, no pin for a tolerance not given.
    let linkage = |pin: u32| shape.discrete_pins.get(pin as usize).map(|x| x.linkage.linkage_kind);
    assert_eq!(linkage(ttol), Some(linkage_kind::PRIVATE));
    assert_eq!(linkage(etol), Some(linkage_kind::PRIVATE));

    // C9, C11: the crossing names both pins and its event pin; a `bound_step` site is a step bound its function
    // writes, which fires no event (only a crossing has an event).
    // an unguarded crossing fires its event's own pin
    let event = ShapeEntry::event_pin(shape, "event:0");
    let crossings: Vec<(&str, u32, u32, u32)> = shape.crossings.iter().map(|w| (w.name.as_str(), w.event_pin, w.time_tolerance, w.value_tolerance)).collect();
    assert_eq!(crossings, [("cross:0", event, ttol, etol)]);
    assert!(shape.operating_point_variables.is_empty() && shape.traces.is_empty(), "no other watch");

    // The tolerances are written by discrete functions reading the params they name; the step bound by an
    // analog function reading the probe.
    let value = |pin: u32| AmendedShapeProbe::discrete(pin, aspect::DISCRETE_PIN_VALUE);
    let set = |pin: u32| ShapeEntry::write(aspect::DISCRETE_PIN_VALUE, pin);
    assert_eq!(ShapeEntry::function(shape, "ttol:0"), (vec![value(tt)], vec![set(ttol)], vec![]));
    assert_eq!(ShapeEntry::function(shape, "etol:0"), (vec![value(et)], vec![set(etol)], vec![]));
    assert_eq!(
        ShapeEntry::function(shape, "cap:0"),
        (vec![AmendedShapeProbe::continuous(p), AmendedShapeProbe::continuous(n)], vec![ShapeEntry::write(aspect::STEP_BOUND, 0)], vec![])
    );
    let modes: Vec<PlanMode> = plan.functions().iter().map(|f| f.mode).collect();
    assert!(modes.contains(&PlanMode::Cap(0)) && modes.contains(&PlanMode::Ttol(0)) && modes.contains(&PlanMode::Etol(0)), "{modes:?}");
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_fired_read_names_the_event_pin() {
    // ```text
    // module Which(in a: Bit, out q: Bit = false) {}
    // digital for Which {
    //     on a.changed(), cross(p, n) { q <- fired(0); }
    // }
    // ```
    let (ir, body) = Alone::design(|b| {
        let nodes = AmendedShapeProbe::ports(b);
        let body = b.body(BodySpec { nodes, ..Buck::spec("Which", F, 1) });
        b.carrier(body, Buck::carrier("a", ValueType::Bool, CarrierRole::In, None, F, 1, 30)).expect("a body this builder handed out");
        b.carrier(body, Buck::carrier("q", ValueType::Bool, CarrierRole::Out, None, F, 1, 45)).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, F, 3, 30);
        let v = x.probe(Terminal::Node(0), Terminal::Node(1));
        let cross = b.event(body, Event { source: EventSource::Cross { expression: v, ttol: None, etol: None }, guard: None, origin: Buck::origin(F, 3, 25) }).expect("a body this builder handed out");
        let changed = b.event(body, Event { source: EventSource::Changed(0), guard: None, origin: Buck::origin(F, 3, 8) }).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, F, 3, 60);
        let fired = x.builder.expression(Expression::Fired(0), ValueType::Bool, x.origin());
        let commit = x.commit(1, fired, None);
        Buck::reaction(b, body, vec![cross, changed], vec![commit], vec![], F, 3);
        body
    });
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (event0, event1, q) = (ShapeEntry::event_pin(shape, "event:0"), ShapeEntry::event_pin(shape, "event:1"), ShapeEntry::discrete_pin(shape, "q"));

    // ABI §7.2: a reaction reads whether an event pin fired: here event 0's, and nothing of event 1 (which the
    // reaction only waits on).
    assert_eq!(ShapeEntry::reaction(shape, "reaction:0"), (vec![event0, event1], vec![AmendedShapeProbe::fired(event0)], vec![AmendedShapeProbe::commit(q, 1)]));
    assert_eq!(plan.reactions()[0].reads, [PlanSource::Fired(0)]);
    assert_eq!(Validator::check(shape), Ok(()));
}
