//! The shapes of the digital and mixed bodies: carriers as discrete
//! pins, drives and events as discrete functions, reactions and their statements, `cross`
//! watches and analog reads of carriers. Expected entries are written from the transpiler spec and
//! the device ABI specification (ABI §4.2, §6.4, §7, §8.5, §8.6), cited at each assertion; the bodies are the
//! hand-built buck slice of `piperine-ir/tests/support/digital.rs`.

use super::shape_entry::{Promise, ShapeEntry};
use piperine_abi::layout::{BIT, BYTE, F64, LOW};
use piperine_abi::raw::{RawDiscretePin, RawRead, RawShape, RawWrite, ShapeLayout, aspect, discrete_pin_flag, leaf, linkage_kind};
use piperine_abi::validate::Validator;
use piperine_ir::{
    BodyId, BodySpec, CarrierRole, TypeConstant, Event, EventSource, InstanceSpec, Ir, IrBuilder, IrOrigin, IrReal, Stream, StreamField, ValueType,
};
use piperine_digital_solver::dag::{Dag, DagStep};
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};
use piperine_digital_solver::plan::FnNode;
use piperine_abi::shape::builder::SharedShape;
use piperine_plan::{BodyPlan, PlanMode, RecordLayout, PlanSource, PlanTarget};

use piperine_ir_fixtures::digital;
use super::composite_shape::DerivedOption;

use digital::{Buck, DigitalExpressionBuilder, ValueAliases};

/// One body alone in a design, under an empty top body, as the IR's own tests place it.
struct Alone;

impl Alone {
    fn origin(file: &str, line: u32, col: u32) -> IrOrigin {
        IrOrigin { file: file.into(), line, column: col }
    }

    /// The design holding the body `make` builds, which must pass `check()`.
    fn design(make: fn(&mut IrBuilder) -> BodyId) -> (Ir, BodyId) {
        let mut b = IrBuilder::new();
        let body = make(&mut b);
        let top_body = b.body(BodySpec {
            name: "Top".into(),
            origin: Alone::origin("top.msl", 1, 1),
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
            origin: Alone::origin("top.msl", 1, 1),
        });
        let ir = b.finish(top);
        assert_eq!(ir.check(), vec![], "the fixture passes check()");
        (ir, body)
    }
}

/// Entries of a shape the digital tests list by name.
struct Find;

impl Find {
    fn function_names(shape: &RawShape<'_>) -> Vec<String> {
        shape.functions.iter().map(|f| f.name.as_str().to_string()).collect()
    }
}

/// Readers of the digital shape: arms, delays, guards and widths.
struct DigitalShapeProbe;

impl DigitalShapeProbe {
    /// The presence bit of a discrete pin's initial value (ABI §4.2).
    const INITIAL_VALUE_PRESENT: u32 = 1;

    /// The read of `aspect` of the pin at row `index` of the table the aspect names.
    fn pin(index: u32, aspect: u32) -> RawRead {
        ShapeEntry::read(aspect, index)
    }

    /// The firing of the event pin at row `index`.
    fn fire(index: u32) -> RawWrite {
        ShapeEntry::write(aspect::EVENT_PIN_FIRED, index)
    }

    /// The write of the value of the discrete pin at row `index`.
    fn set(index: u32) -> RawWrite {
        ShapeEntry::write(aspect::DISCRETE_PIN_VALUE, index)
    }

    /// A commit site on the value of the discrete pin at row `index`, as `ShapeEntry::reaction` lists it.
    fn commit(index: u32, length: u32, minimum_delay: Promise) -> (RawWrite, u32, u32, u32, Promise) {
        (DigitalShapeProbe::set(index), 0, length, 0, minimum_delay)
    }

    /// The name of the discrete pin at row `index`.
    fn discrete_name<'s>(shape: &'s RawShape<'_>, index: u32) -> &'s str {
        shape.discrete_pins.get(index as usize).map_or("?", |p| p.name.as_str())
    }

    /// A layout as the assertions read it: size, align and, per field, name, leaf, offset and count.
    fn layout(l: &ShapeLayout<'_>) -> (u32, u32, Vec<(String, u32, u32, u32)>) {
        (l.size, l.align, l.fields.iter().map(|f| (f.name.as_str().to_string(), f.leaf, f.offset, f.count)).collect())
    }

    /// The layout the transpiler spec gives an integer: one field `v` of `leaf` at 0, the size the value's own
    /// (as `BIT`, `BYTE`, `F64`).
    fn integer(leaf: u32, width: u32) -> (u32, u32, Vec<(String, u32, u32, u32)>) {
        (width, width, vec![("v".to_string(), leaf, 0, 1)])
    }

    /// Whether the shape has a pin called `name`, in any of its three tables.
    fn has_pin(shape: &RawShape<'_>, name: &str) -> bool {
        shape.continuous_pins.iter().any(|p| p.name.as_str() == name)
            || shape.discrete_pins.iter().any(|p| p.name.as_str() == name)
            || shape.event_pins.iter().any(|p| p.name.as_str() == name)
    }
}

/// A discrete pin as the assertions read it.
#[derive(Debug, PartialEq)]
struct PinView {
    /// The pin's name.
    name: String,
    /// The kind of its linkage.
    linkage_kind: u32,
    /// Its discrete pin flags.
    flags: u32,
    /// Its initial value, empty when it has none.
    initial_value: Vec<u8>,
    /// Its origin.
    origin: String,
}

impl PinView {
    /// The view of a discrete pin.
    fn of(p: &RawDiscretePin<'_>) -> PinView {
        PinView {
            name: p.name.as_str().to_string(),
            linkage_kind: p.linkage.linkage_kind,
            flags: p.flags,
            initial_value: p.initial_value.as_slice().to_vec(),
            origin: p.origin.as_str().to_string(),
        }
    }
}

/// The bodies the digital shape tests lay out, one per shape they read, each beside the MSL it transcribes.
struct ShapeBodies;

impl ShapeBodies {
    // EU-16 AC 4 (C68), ABI §4.2, ABI §5.2, as H.4 amends it (C148): `Option<T>` is the arena enum `std` declares, so the pin
    // `piperine-plan` lays out for a carrier of `Option<u8>` is the derived-enum layout, the presence tag `tag` at 0 and the payload
    // `Some.0` (`U8`) at 1, two bytes with no field that holds a flag; an `Option<f64>` is the tag then the eight bytes of the real
    fn options(b: &mut IrBuilder) -> BodyId {
        let body = b.body(Buck::spec("Options", "options.msl", 1));
        let (byte, real) = (DerivedOption::add(b, "Option_u8", ValueAliases::unsigned(8)), DerivedOption::add(b, "Option_f64", ValueType::F64));
        let carriers = [("o", ValueType::Enum(byte)), ("x", ValueType::Enum(real))];
        for (k, (name, ty)) in carriers.into_iter().enumerate() {
            b.carrier(body, Buck::carrier(name, ty, CarrierRole::Signal, None, "options.msl", 2 + k as u32, 5)).expect("a body this builder handed out");
        }
        body
    }

    // A body with one carrier of each width class, built for this test: names are the type.
    fn widths(b: &mut IrBuilder) -> BodyId {
        let body = b.body(Buck::spec("Widths", "widths.msl", 1));
        let carriers: [(&str, ValueType, CarrierRole, Option<TypeConstant>); 16] = [
            ("b", ValueType::Bool, CarrierRole::In, None),
            ("r", ValueType::F64, CarrierRole::Out, Some(TypeConstant::Real(IrReal::new(1.5)))),
            ("u1", ValueAliases::unsigned(1), CarrierRole::Out, Some(TypeConstant::Integer(1))),
            ("u8", ValueAliases::unsigned(8), CarrierRole::Signal, Some(TypeConstant::Integer(255))),
            ("u9", ValueAliases::unsigned(9), CarrierRole::Signal, Some(TypeConstant::Integer(300))),
            ("u16", ValueAliases::unsigned(16), CarrierRole::Signal, None),
            ("u17", ValueAliases::unsigned(17), CarrierRole::Signal, None),
            ("u32", ValueAliases::unsigned(32), CarrierRole::Signal, None),
            ("u33", ValueAliases::unsigned(33), CarrierRole::Signal, None),
            ("u64", ValueAliases::unsigned(64), CarrierRole::Signal, Some(TypeConstant::Integer(u64::MAX as i128))),
            ("i1", ValueAliases::signed(1), CarrierRole::Signal, Some(TypeConstant::Integer(-1))),
            ("i8", ValueAliases::signed(8), CarrierRole::Signal, Some(TypeConstant::Integer(-128))),
            ("i9", ValueAliases::signed(9), CarrierRole::Signal, Some(TypeConstant::Integer(-2))),
            ("i32", ValueAliases::signed(32), CarrierRole::Signal, None),
            ("i33", ValueAliases::signed(33), CarrierRole::Signal, None),
            ("i64", ValueAliases::signed(64), CarrierRole::Signal, Some(TypeConstant::Integer(i64::MIN as i128))),
        ];
        for (k, (name, ty, role, init)) in carriers.into_iter().enumerate() {
            b.carrier(body, Buck::carrier(name, ty, role, init, "widths.msl", 2 + k as u32, 5)).expect("a body this builder handed out");
        }
        body
    }

    // A guard reading another carrier and a param: `on clk.changed() if en && k > 0.0`
    // reads the VALUE of `en` and the param `k` besides `clk`'s two cells.
    fn event_guarded(b: &mut IrBuilder) -> BodyId {
        let body = b.body(BodySpec { params: vec![Buck::param("k", "g.msl", 1, Some(1.0), None)], ..Buck::spec("Guarded", "g.msl", 1) });
        b.carrier(body, Buck::carrier("clk", ValueType::Bool, CarrierRole::In, None, "g.msl", 1, 20)).expect("a body this builder handed out");
        b.carrier(body, Buck::carrier("en", ValueType::Bool, CarrierRole::In, None, "g.msl", 1, 30)).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, "g.msl", 2, 22);
        let en = x.carrier(1, ValueType::Bool);
        let k = x.param(0, ValueType::F64);
        let zero = x.real(0.0);
        let positive = x.bin(piperine_ir::BinaryOp::GreaterThan, k, zero, ValueType::Bool);
        let guard = x.bin(piperine_ir::BinaryOp::And, en, positive, ValueType::Bool);
        b.event(body, Event { source: EventSource::Changed(0), guard: Some(guard), origin: Buck::origin("g.msl", 2, 8) }).expect("a body this builder handed out");
        body
    }

    // RS-12 AC 4 "one statement per commit in source order": `then` is written before `else`, so
    // its commit is the earlier statement. The two arms commit to one carrier with different
    // literal delays, so each statement's `LATER` bound tells the arms apart (verification F-B3):
    //   on clk.changed() {
    //       if c { b <- 2 after 1n; } else { b <- 3 after 2n; }
    //   }
    fn arms(b: &mut IrBuilder) -> BodyId {
        let body = b.body(Buck::spec("Arms", "a.msl", 1));
        b.carrier(body, Buck::carrier("clk", ValueType::Bool, CarrierRole::In, None, "a.msl", 1, 20)).expect("a body this builder handed out");
        b.carrier(body, Buck::carrier("c", ValueType::Bool, CarrierRole::In, Some(TypeConstant::Bool(false)), "a.msl", 1, 30)).expect("a body this builder handed out");
        b.carrier(body, Buck::carrier("b", ValueAliases::unsigned(8), CarrierRole::Out, None, "a.msl", 1, 40)).expect("a body this builder handed out");
        let changed = b.event(body, Event { source: EventSource::Changed(0), guard: None, origin: Buck::origin("a.msl", 2, 8) }).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, "a.msl", 3, 9);
        let c = x.carrier(1, ValueType::Bool);
        let two = x.integer(2, ValueAliases::unsigned(8));
        let one_ns = x.real(1e-9);
        let then = x.commit(2, two, Some(one_ns));
        let three = x.integer(3, ValueAliases::unsigned(8));
        let two_ns = x.real(2e-9);
        let otherwise = x.commit(2, three, Some(two_ns));
        let otherwise = x.block(vec![otherwise], None, ValueType::Unit);
        let branch = x.when(c, vec![then], Some(otherwise));
        let branch = x.statement(branch);
        Buck::reaction(b, body, vec![changed], vec![branch], vec![], "a.msl", 2);
        body
    }

    // ABI §8.6 and RS-12 AC 4: `LATER` with `min_after` only when the delay is a literal
    // constant greater than 0. A body committing `q` six ways, and a drive with a literal delay:
    //   on clk.changed() {
    //       q <- x after 2n;  q <- x after 0.0;  q <- x after -1n;  q <- x;
    //       q <- x after t;   q <- x after 0.5 / t;
    //   }
    //   y = x after 3n;
    fn delays(b: &mut IrBuilder) -> BodyId {
        let body = b.body(BodySpec { params: vec![Buck::param("t", "d.msl", 1, Some(1e-9), None)], ..Buck::spec("Delays", "d.msl", 1) });
        b.carrier(body, Buck::carrier("clk", ValueType::Bool, CarrierRole::In, None, "d.msl", 1, 20)).expect("a body this builder handed out");
        b.carrier(body, Buck::carrier("x", ValueType::Bool, CarrierRole::In, None, "d.msl", 1, 30)).expect("a body this builder handed out");
        b.carrier(body, Buck::carrier("q", ValueType::Bool, CarrierRole::Out, None, "d.msl", 1, 40)).expect("a body this builder handed out");
        b.carrier(body, Buck::carrier("y", ValueType::Bool, CarrierRole::Out, None, "d.msl", 1, 50)).expect("a body this builder handed out");
        let changed = b.event(body, Event { source: EventSource::Changed(0), guard: None, origin: Buck::origin("d.msl", 2, 8) }).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, "d.msl", 3, 9);
        let mut stmts = Vec::new();
        for delay in 0..6 {
            let value = x.carrier(1, ValueType::Bool);
            let after = match delay {
                0 => Some(x.real(2e-9)),
                1 => Some(x.real(0.0)),
                2 => Some(x.real(-1e-9)),
                3 => None,
                4 => Some(x.param(0, ValueType::F64)),
                _ => {
                    let half = x.real(0.5);
                    let t = x.param(0, ValueType::F64);
                    Some(x.bin(piperine_ir::BinaryOp::Div, half, t, ValueType::F64))
                }
            };
            stmts.push(x.commit(2, value, after));
        }
        Buck::reaction(b, body, vec![changed], stmts, vec![], "d.msl", 2);
        let mut x = DigitalExpressionBuilder::new(b, "d.msl", 5, 9);
        let value = x.carrier(1, ValueType::Bool);
        let after = x.real(3e-9);
        b.drive(body, piperine_ir::Drive { carrier: 3, value, after: Some(after), origin: Buck::origin("d.msl", 5, 5), element: None, path: vec![] }).expect("a body this builder handed out");
        body
    }

    // A guarded `cross` (`on cross(a) if en`): the watch fires a private event pin
    // `cross:0`, and the event function fires the event pin when that pin fired and the guard
    // holds (R1: the non-probing part of a guard is a discrete function).
    fn watch_guarded(b: &mut IrBuilder) -> BodyId {
        let el = Buck::electrical(b);
        let body = b.body(BodySpec {
            nodes: vec![piperine_ir::BodyNode { name: "a".into(), nature: el, role: piperine_ir::NodeRole::Port, initial_value: None, origin: Buck::origin("gc.msl", 1, 10) }],
            ..Buck::spec("GuardedCross", "gc.msl", 1)
        });
        b.carrier(body, Buck::carrier("en", ValueType::Bool, CarrierRole::In, None, "gc.msl", 1, 30)).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, "gc.msl", 2, 12);
        let v = x.probe(piperine_ir::Terminal::Node(0), piperine_ir::Terminal::Ground);
        let en = x.carrier(0, ValueType::Bool);
        let guard = en;
        b.event(body, Event { source: EventSource::Cross { expression: v, ttol: None, etol: None }, guard: Some(guard), origin: Buck::origin("gc.msl", 2, 8) }).expect("a body this builder handed out");
        body
    }
}

#[test]
fn an_option_carrier_pin_is_presence_then_payload() {
    let (ir, body) = Alone::design(ShapeBodies::options);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let pins: Vec<&RawDiscretePin<'_>> = shape.discrete_pins.iter().collect();
    assert_eq!(pins.len(), 2, "one pin per carrier");
    assert!(shape.continuous_pins.is_empty() && shape.event_pins.is_empty(), "each a discrete pin");
    // re-pinned by T250 (C148): the presence is the enum's `tag` (the derived-enum tag leaf, `U8`) and the payload is `Some.0`, at
    // the offsets and widths the `some`/`value` pair had
    let tag = ("tag".to_string(), leaf::U8, 0, 1);
    assert_eq!(DigitalShapeProbe::layout(&pins[0].layout), (2, 1, vec![tag.clone(), ("Some.0".to_string(), leaf::U8, 1, 1)]), "`Option<u8>`");
    assert_eq!(DigitalShapeProbe::layout(&pins[1].layout), (9, 1, vec![tag, ("Some.0".to_string(), leaf::F64, 1, 1)]), "`Option<f64>`: the payload follows the presence byte");
    for pin in pins {
        assert!(pin.layout.fields.iter().all(|f| f.name.as_str() == "tag" || f.name.as_str() == "Some.0"), "pin {}: the value only", pin.name.as_str());
    }
}

#[test]
fn carriers_are_discrete_pins_that_hold_the_value_only() {
    let (ir, body) = Alone::design(ShapeBodies::widths);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let pins: Vec<&RawDiscretePin<'_>> = shape.discrete_pins.iter().collect();
    assert_eq!(pins.len(), 16, "one pin per carrier, nothing else");
    // a discrete pin (RS-12 AC 1): no other table holds a pin
    assert!(shape.continuous_pins.is_empty() && shape.event_pins.is_empty());

    // RS-12 AC 1: the layouts. `BIT`, `F64` and `BYTE` are ABI §4.2's shipped layouts; the
    // rest is the narrowest leaf that holds N bits.
    let expected = [
        DigitalShapeProbe::layout(&BIT),
        DigitalShapeProbe::layout(&F64),
        DigitalShapeProbe::layout(&BYTE),
        DigitalShapeProbe::layout(&BYTE),
        DigitalShapeProbe::integer(leaf::U16, 2),
        DigitalShapeProbe::integer(leaf::U16, 2),
        DigitalShapeProbe::integer(leaf::U32, 4),
        DigitalShapeProbe::integer(leaf::U32, 4),
        DigitalShapeProbe::integer(leaf::U64, 8),
        DigitalShapeProbe::integer(leaf::U64, 8),
        DigitalShapeProbe::integer(leaf::I8, 1),
        DigitalShapeProbe::integer(leaf::I8, 1),
        DigitalShapeProbe::integer(leaf::I16, 2),
        DigitalShapeProbe::integer(leaf::I32, 4),
        DigitalShapeProbe::integer(leaf::I64, 8),
        DigitalShapeProbe::integer(leaf::I64, 8),
    ];
    for (p, want) in pins.iter().zip(&expected) {
        assert_eq!(&DigitalShapeProbe::layout(&p.layout), want, "pin {}: layout", p.name.as_str());
    }

    // RS-12 AC 1: a port for `in` and `out`, private for a signal; declaration order.
    let names: Vec<&str> = pins.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["b", "r", "u1", "u8", "u9", "u16", "u17", "u32", "u33", "u64", "i1", "i8", "i9", "i32", "i33", "i64"]);
    assert_eq!(pins[0].linkage.linkage_kind, linkage_kind::PORT);
    assert_eq!(pins[1].linkage.linkage_kind, linkage_kind::PORT);
    assert_eq!(pins[2].linkage.linkage_kind, linkage_kind::PORT);
    assert!(pins[3..].iter().all(|p| p.linkage.linkage_kind == linkage_kind::PRIVATE));

    // RS-12 AC 1: an initial value is present with its bytes; ABI §3: the value little-endian and nothing else.
    // No initial value: not present, no bytes.
    let init = |i: usize| pins[i].initial_value.as_slice().to_vec();
    assert_eq!(init(1), 1.5f64.to_le_bytes(), "r = 1.5");
    assert_eq!(init(2), [1], "u1 = 1");
    assert_eq!(init(3), [255], "u8 = 255");
    assert_eq!(init(4), [44, 1], "u9 = 300 = 0x012C");
    assert_eq!(init(9), [255, 255, 255, 255, 255, 255, 255, 255], "u64 = 2^64 - 1");
    assert_eq!(init(10), [255], "i1 = -1 in two's complement, one byte");
    assert_eq!(init(11), [128], "i8 = -128");
    assert_eq!(init(12), [254, 255], "i9 = -2 in an I16");
    assert_eq!(init(15), [0, 0, 0, 0, 0, 0, 0, 128], "i64 = -2^63");
    for (i, p) in pins.iter().enumerate() {
        let given = !p.initial_value.is_empty();
        assert_eq!(p.present & DigitalShapeProbe::INITIAL_VALUE_PRESENT != 0, given, "pin {}: present exactly when it has an initial value", p.name.as_str());
        assert_eq!((p.present & !DigitalShapeProbe::INITIAL_VALUE_PRESENT, p.flags), (0, 0), "pin {}: nothing else present, no flag", p.name.as_str());
        if given {
            assert_eq!(p.initial_value.len(), p.layout.size as usize, "pin {}: init fills the layout", p.name.as_str());
        }
        assert_eq!(p.origin.as_str(), format!("widths.msl:{}:5", 2 + i), "pin {}: origin of the carrier", p.name.as_str());
    }
    assert!([0, 5, 6, 7, 8, 13, 14].iter().all(|i| pins[*i].initial_value.is_empty()));

    // Carrier pins come after the M1 pins, and every M1 pin keeps its row: in the switch
    // (params `ron`, `roff` with a `where` each, ports `p`, `n`, carrier `g`) the M1 order of
    // `plan.rs` is params, nodes, check pins; `g` follows them.
    let (ir, body) = Alone::design(Buck::switch);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let pins: Vec<PinView> = plan.shape().discrete_pins.iter().map(PinView::of).collect();
    let names: Vec<&str> = pins.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["ron", "roff", "check:ron", "check:roff", "g"]);
    let nodes: Vec<&str> = plan.shape().continuous_pins.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(nodes, ["p", "n"]);
    assert_eq!(pins[4], PinView { name: "g".into(), linkage_kind: linkage_kind::PORT, flags: 0, initial_value: vec![], origin: "switch.msl:1:52".into() });
    assert_eq!(DigitalShapeProbe::layout(&plan.shape().discrete_pins.get(4).expect("pin g").layout), DigitalShapeProbe::layout(&BIT));

    // The Dpwm: ports first, then signals, each with its `= 0` or `= false`.
    let (ir, body) = Alone::design(Buck::dpwm);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let carrier_pins: Vec<PinView> = shape
        .discrete_pins
        .iter()
        .filter(|p| matches!(p.linkage.linkage_kind, linkage_kind::PORT | linkage_kind::PRIVATE))
        .map(PinView::of)
        .collect();
    assert!(!DigitalShapeProbe::has_pin(shape, "resolution"), "no reaction decides on an unknown, so no `RESOLUTION` pin");
    let summary: Vec<(&str, u32, Vec<u8>)> = carrier_pins.iter().map(|p| (p.name.as_str(), p.linkage_kind, p.initial_value.clone())).collect();
    let (port, private) = (linkage_kind::PORT, linkage_kind::PRIVATE);
    assert_eq!(
        summary,
        [
            ("clk", port, vec![]),
            ("run", port, vec![]),
            ("duty", port, vec![]),
            ("oc", port, vec![]),
            ("sink_oc", port, vec![]),
            ("hs", port, vec![0]),
            ("ls", port, vec![0]),
            ("sample", port, vec![]),
            ("cut", port, vec![0]),
            ("count", private, vec![0, 0]),
            ("width", private, vec![0, 0]),
            ("frame", private, vec![0]),
            ("hs_off", private, vec![0, 0]),
            ("hs_cut", private, vec![0]),
            ("ls_cut", private, vec![0]),
        ]
    );
}

#[test]
fn a_drive_is_a_discrete_function() {
    // RS-12 AC 2: `at_target = reference == target;` (control.msl:24) is one discrete function
    // reading the pins of its dependency set (`reference`, `target`) and writing the carrier's.
    let (ir, body) = Alone::design(Buck::ref_ramp);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (target, reference, at_target) = (ShapeEntry::discrete_pin(shape, "target"), ShapeEntry::discrete_pin(shape, "reference"), ShapeEntry::discrete_pin(shape, "at_target"));
    let (reads, writes, partials) = ShapeEntry::function(shape, "drive:at_target");
    let value = aspect::DISCRETE_PIN_VALUE;
    assert_eq!(reads, [DigitalShapeProbe::pin(target, value), DigitalShapeProbe::pin(reference, value)], "reads the value of each carrier it reaches");
    assert_eq!(writes, [DigitalShapeProbe::set(at_target)], "writes the carrier's pin");
    assert_eq!(partials, [], "no real field: no partial");
    let f = shape.functions.iter().find(|f| f.name.as_str() == "drive:at_target").expect("drive:at_target");
    assert_eq!(f.origin.as_str(), "control.msl:24:5", "the drive's origin");
    let k = Find::function_names(shape).iter().position(|n| n == "drive:at_target").expect("its index");
    assert_eq!(plan.functions()[k].mode, PlanMode::Drive(0));
    assert_eq!(plan.functions()[k].writes, [PlanTarget::Carrier(4)]);
    // A discrete function writes a discrete pin (F2): no term, input or watch.
    assert!(shape.discrete_pins.get(at_target as usize).is_some_and(|p| p.name.as_str() == "at_target"));

    // The Dpwm's `sample = count == SAMPLE_COUNT;` (dpwm.msl:51) reads `count` alone.
    let (ir, body) = Alone::design(Buck::dpwm);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (reads, writes, _) = ShapeEntry::function(shape, "drive:sample");
    assert_eq!(reads, [DigitalShapeProbe::pin(ShapeEntry::discrete_pin(shape, "count"), aspect::DISCRETE_PIN_VALUE)]);
    assert_eq!(writes, [DigitalShapeProbe::set(ShapeEntry::discrete_pin(shape, "sample"))]);
}

#[test]
fn an_event_is_an_event_pin_and_its_function() {
    // the D flip-flop of the device ABI (ABI §8.5, §8.6):
    //   pins: clk, d (PORT BIT);  q (PORT BIT, init LOW);  rise (PRIVATE event)
    //   fn 0 "rise":  reads [clk.VALUE, clk.PREVIOUS, clk.CHANGED]   writes [rise]
    // The IR's `rise()` is `changed` guarded by `high()` (RS-12 AC 3: the function reads `VALUE`
    // and `CHANGED` of its carrier and the guard's pins); `PREVIOUS` is msl-digital's A7.
    let (ir, body) = Alone::design(Buck::dff);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let pins: Vec<(u32, u32, u32, Vec<u8>)> =
        shape.discrete_pins.iter().map(|p| (p.linkage.linkage_kind, p.flags, p.present, p.initial_value.as_slice().to_vec())).collect();
    let (port, initial) = (linkage_kind::PORT, DigitalShapeProbe::INITIAL_VALUE_PRESENT);
    assert_eq!(pins, [(port, 0, 0, vec![]), (port, 0, 0, vec![]), (port, 0, initial, LOW.to_vec())], "clk, d, q (init LOW)");
    for p in shape.discrete_pins.iter() {
        assert_eq!(DigitalShapeProbe::layout(&p.layout), DigitalShapeProbe::layout(&BIT), "{}: BIT", p.name.as_str());
    }
    // the event pin `rise`: an event pin holds nothing, so its table has no layout
    assert_eq!(shape.event_pins.len(), 1);
    let rise = shape.event_pins.get(0).expect("the event pin");
    assert_eq!((rise.name.as_str(), rise.linkage.linkage_kind), ("event:0", linkage_kind::PRIVATE));
    assert_eq!(Find::function_names(shape), ["event:0"], "one function: the event's");
    let (reads, writes, partials) = ShapeEntry::function(shape, "event:0");
    assert_eq!(reads, [DigitalShapeProbe::pin(0, aspect::DISCRETE_PIN_VALUE), DigitalShapeProbe::pin(0, aspect::DISCRETE_PIN_CHANGED)]);
    assert_eq!(writes, [DigitalShapeProbe::fire(0)], "fires the event pin: ABI §7.1, an event pin is written by firing it");
    assert_eq!(partials, []);
    assert_eq!(plan.functions()[0].mode, PlanMode::Event(0));

    // The oscillator's bare `clk.changed()` (no guard) reads the same two cells of `clk`.
    let (ir, body) = Alone::design(Buck::oscillator);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let clk = ShapeEntry::discrete_pin(shape, "clk");
    let (reads, writes, _) = ShapeEntry::function(shape, "event:0");
    assert_eq!(reads, [DigitalShapeProbe::pin(clk, aspect::DISCRETE_PIN_VALUE), DigitalShapeProbe::pin(clk, aspect::DISCRETE_PIN_CHANGED)]);
    assert_eq!(writes, [DigitalShapeProbe::fire(ShapeEntry::event_pin(shape, "event:0"))]);

    let (ir, body) = Alone::design(ShapeBodies::event_guarded);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (k, clk, en) = (ShapeEntry::discrete_pin(shape, "k"), ShapeEntry::discrete_pin(shape, "clk"), ShapeEntry::discrete_pin(shape, "en"));
    let (reads, writes, _) = ShapeEntry::function(shape, "event:0");
    let mut got = reads.clone();
    got.sort_by_key(|c| (c.index, c.aspect));
    let (value, changed) = (aspect::DISCRETE_PIN_VALUE, aspect::DISCRETE_PIN_CHANGED);
    let mut want = vec![DigitalShapeProbe::pin(k, value), DigitalShapeProbe::pin(clk, value), DigitalShapeProbe::pin(clk, changed), DigitalShapeProbe::pin(en, value)];
    want.sort_by_key(|c| (c.index, c.aspect));
    assert_eq!(got, want, "the carrier's value and changed byte and every pin of the guard, once each");
    let event = ShapeEntry::event_pin(shape, "event:0");
    assert_eq!(writes, [DigitalShapeProbe::fire(event)]);
    assert!(shape.event_pins.get(event as usize).is_some_and(|p| p.linkage.linkage_kind == linkage_kind::PRIVATE));
    assert_eq!(plan.functions()[0].reads.iter().filter(|r| matches!(r, PlanSource::CarrierChanged(_))).count(), 1);
}

#[test]
fn a_delayed_drive_is_a_pin_an_event_and_a_reaction() {
    // RS-12 AC 5 on `hs_gate = (hs_cmd & !ls_cmd) after tpd;` (power.msl:76): a private pin
    // holding the undelayed value, a `changed` event on it, and a reaction committing that
    // value to `hs_gate` after `tpd`.
    let (ir, body) = Alone::design(Buck::gate_driver);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (tpd, hs_cmd, ls_cmd, hs_gate) =
        (ShapeEntry::discrete_pin(shape, "tpd"), ShapeEntry::discrete_pin(shape, "hs_cmd"), ShapeEntry::discrete_pin(shape, "ls_cmd"), ShapeEntry::discrete_pin(shape, "hs_gate"));
    let now = ShapeEntry::discrete_pin(shape, "drive:hs_gate.now");
    let changed = ShapeEntry::event_pin(shape, "drive:hs_gate.changed");
    let now_pin = shape.discrete_pins.get(now as usize).expect("the undelayed pin");
    assert_eq!((now_pin.linkage.linkage_kind, now_pin.flags), (linkage_kind::PRIVATE, 0), "a private discrete pin");
    assert_eq!(DigitalShapeProbe::layout(&now_pin.layout), DigitalShapeProbe::layout(&BIT), "in the carrier's layout");
    let event_pin = shape.event_pins.get(changed as usize).expect("the event pin");
    assert_eq!(event_pin.linkage.linkage_kind, linkage_kind::PRIVATE, "a private event pin");

    // The drive's function writes the undelayed pin, not the carrier.
    let (value, changed_byte) = (aspect::DISCRETE_PIN_VALUE, aspect::DISCRETE_PIN_CHANGED);
    let (reads, writes, _) = ShapeEntry::function(shape, "drive:hs_gate");
    assert_eq!(reads, [DigitalShapeProbe::pin(hs_cmd, value), DigitalShapeProbe::pin(ls_cmd, value)]);
    assert_eq!(writes, [DigitalShapeProbe::set(now)]);
    // The `changed` event on it: the value and changed byte of the undelayed pin (RS-12 AC 3).
    let (reads, writes, _) = ShapeEntry::function(shape, "drive:hs_gate.changed");
    assert_eq!(reads, [DigitalShapeProbe::pin(now, value), DigitalShapeProbe::pin(now, changed_byte)]);
    assert_eq!(writes, [DigitalShapeProbe::fire(changed)]);
    // The reaction: on that event, reading the undelayed value and what the delay reads (`tpd`),
    // one commit site on the whole of `hs_gate` (`BIT`); `tpd` is a param: a function computes the least delay from it.
    let (on, reads, statements) = ShapeEntry::reaction(shape, "drive:hs_gate");
    assert_eq!(on, [changed]);
    let mut got = reads.clone();
    got.sort_by_key(|c| c.index);
    assert_eq!(got, [DigitalShapeProbe::pin(tpd, value), DigitalShapeProbe::pin(now, value)]);
    assert_eq!(statements, [DigitalShapeProbe::commit(hs_gate, 1, Promise::Computed(vec!["tpd".into()]))]);
    assert_eq!(shape.reactions.len(), 2, "one reaction per delayed drive");
    assert!(plan.reactions().iter().all(|r| r.statements.len() == 1), "one statement each");

    // Nothing writes `hs_gate` but that reaction: no function writes the carrier's pin (P1).
    assert!(shape.functions.iter().all(|f| f.writes.iter().all(|w| *w != DigitalShapeProbe::set(hs_gate))));
}

#[test]
fn a_reaction_lists_its_events_reads_and_statements() {
    // reaction 0 of the D flip-flop (ABI §8.5): `on [rise]  reads [d]  writes [S0 {q}]`; the
    // statement commits the whole `BIT` of `q` (offset 0, 2 bytes) at the next microstep, so
    // without `LATER` (RS-12 AC 4).
    let (ir, body) = Alone::design(Buck::dff);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    assert_eq!(shape.reactions.len(), 1);
    let (on, reads, statements) = ShapeEntry::reaction(shape, "reaction:0");
    assert_eq!(on, [0], "on the event pin `rise`");
    assert_eq!(reads, [DigitalShapeProbe::pin(1, aspect::DISCRETE_PIN_VALUE)], "reads `d`");
    assert_eq!(statements, [DigitalShapeProbe::commit(2, 1, Promise::Never)], "S0 {{q}}");
    assert_eq!(shape.reactions.get(0).map(|r| (r.origin.as_str(), r.flags)), Some(("dff.msl:2:5", 0)));

    // The Dpwm's `on clk.rise()` (dpwm.msl:56-70): it reads the carriers its MSL text names and
    // no other (not `clk`, whose edge is the event's, nor `sample` or `cut`), and has one
    // statement per commit in source order: count, width, hs_off, hs_cut, ls_cut, hs, ls, then
    // under `if wrap`, frame and cut. Pin order would put `hs`, `ls`, `cut` first.
    let (ir, body) = Alone::design(Buck::dpwm);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (on, reads, statements) = ShapeEntry::reaction(shape, "reaction:0");
    assert_eq!(on, [ShapeEntry::event_pin(shape, "event:0")]);
    let mut read: Vec<&str> = reads
        .iter()
        .map(|c| {
            assert_eq!(c.aspect, aspect::DISCRETE_PIN_VALUE, "a reaction reads pin values");
            DigitalShapeProbe::discrete_name(shape, c.index)
        })
        .collect();
    read.sort_unstable();
    let mut named = ["count", "run", "duty", "frame", "width", "hs_cut", "hs", "oc", "ls_cut", "ls", "sink_oc", "hs_off"];
    named.sort_unstable();
    assert_eq!(read, named);
    assert!(statements.iter().all(|st| st.0.aspect == aspect::DISCRETE_PIN_VALUE), "each commit site writes a pin's value");
    let committed: Vec<&str> = statements.iter().map(|st| DigitalShapeProbe::discrete_name(shape, st.0.index)).collect();
    assert_eq!(committed, ["count", "width", "hs_off", "hs_cut", "ls_cut", "hs", "ls", "frame", "cut"]);
    // each statement covers its carrier's whole pin: `u9` is 2 bytes, `u3` and `bool` 1
    let lens: Vec<u32> = statements.iter().map(|st| st.2).collect();
    assert_eq!(lens, [2, 2, 2, 1, 1, 1, 1, 1, 1]);
    assert!(statements.iter().all(|st| st.1 == 0 && st.3 == 0));
    let carriers: Vec<PlanTarget> = plan.reactions()[0].statements.iter().map(|st| st.target).collect();
    assert_eq!(carriers, [9, 10, 12, 13, 14, 5, 6, 11, 8].map(PlanTarget::Carrier), "the plan's statements name the carriers, in the same order");

    // RefRamp: three commits to `reference` in one `if`/`else if` chain are three statements.
    let (ir, body) = Alone::design(Buck::ref_ramp);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let reference = ShapeEntry::discrete_pin(shape, "reference");
    let (_, reads, statements) = ShapeEntry::reaction(shape, "reaction:0");
    let value = |name| DigitalShapeProbe::pin(ShapeEntry::discrete_pin(shape, name), aspect::DISCRETE_PIN_VALUE);
    assert_eq!(reads, [value("run"), value("target"), value("reference")]);
    assert_eq!(statements, vec![DigitalShapeProbe::commit(reference, 2, Promise::Never); 3]);
}

#[test]
fn an_if_lists_its_then_statement_before_its_else() {
    let (ir, body) = Alone::design(ShapeBodies::arms);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let b = ShapeEntry::discrete_pin(shape, "b");
    // `b`'s `Bit<u8>` pin is 1 byte; commit site 0 is the `then` commit (at least 1 ns later), site 1 the `else`
    // commit (at least 2 ns later)
    let (_, _, statements) = ShapeEntry::reaction(shape, "reaction:0");
    assert_eq!(statements, [DigitalShapeProbe::commit(b, 1, Promise::Held(1e-9)), DigitalShapeProbe::commit(b, 1, Promise::Held(2e-9))]);
    let mins: Vec<(PlanTarget, Option<f64>)> = plan.reactions()[0].statements.iter().map(|st| (st.target, st.min_after)).collect();
    assert_eq!(mins, [(PlanTarget::Carrier(2), Some(1e-9)), (PlanTarget::Carrier(2), Some(2e-9))]);
}

#[test]
fn a_literal_positive_delay_and_a_delay_of_params_are_promised() {
    let (ir, body) = Alone::design(ShapeBodies::delays);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (_, _, statements) = ShapeEntry::reaction(shape, "reaction:0");
    let of_t = || Promise::Computed(vec!["t".into()]);
    let flags: Vec<(u32, Promise)> = statements.iter().map(|st| (st.3, st.4.clone())).collect();
    let never = || (0, Promise::Never);
    // `2e-9` is held from the start; `0.0`, `-1e-9` and no delay promise nothing; `t` and `0.5 / t` are computed
    assert_eq!(flags, [(0, Promise::Held(2e-9)), never(), never(), never(), (0, of_t()), (0, of_t())]);
    // fusion reads the literal alone
    let mins: Vec<Option<f64>> = plan.reactions()[0].statements.iter().map(|st| st.min_after).collect();
    assert_eq!(mins, [Some(2e-9), None, None, None, None, None]);
    // the delayed drive's reaction follows the same rule
    let (_, _, statements) = ShapeEntry::reaction(shape, "drive:y");
    assert_eq!(statements, [DigitalShapeProbe::commit(ShapeEntry::discrete_pin(shape, "y"), 1, Promise::Held(3e-9))]);
    // the oscillator's `after 0.5 / f` reads a param: its pin follows `f`
    let (ir, body) = Alone::design(Buck::oscillator);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let (_, _, statements) = ShapeEntry::reaction(plan.shape(), "reaction:0");
    assert_eq!(statements.iter().map(|st| (st.3, st.4.clone())).collect::<Vec<_>>(), [(0, Promise::Computed(vec!["f".into()]))]);
}

#[test]
fn a_probing_reaction_reads_the_continuous_pin() {
    // RS-12 AC 8 on the Adc (sense.msl:28-33): `v(ain)` makes the continuous pin `ain` a read of
    // the reaction, beside the params its body reads (`vref`; `tconv`, `tstrobe` in the delays).
    let (ir, body) = Alone::design(Buck::adc);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let ain = ShapeEntry::continuous_pin(shape, "ain");
    let (on, reads, statements) = ShapeEntry::reaction(shape, "reaction:0");
    assert_eq!(on, [ShapeEntry::event_pin(shape, "event:0")]);
    let parameter = |name| DigitalShapeProbe::pin(ShapeEntry::discrete_pin(shape, name), aspect::DISCRETE_PIN_VALUE);
    assert_eq!(reads, [DigitalShapeProbe::pin(ain, aspect::CONTINUOUS_PIN_VALUE), parameter("vref"), parameter("tconv"), parameter("tstrobe")]);
    assert!(plan.reactions()[0].reads.contains(&PlanSource::Node(0)));
    // code (a `u10`: 4 bytes), done, done: the three commits in source order; each delay reads params alone, so each is
    // promised from a pin a function computes
    let (code, done) = (ShapeEntry::discrete_pin(shape, "code"), ShapeEntry::discrete_pin(shape, "done"));
    assert_eq!(statements, [
        DigitalShapeProbe::commit(code, 2, Promise::Computed(vec!["tconv".into()])),
        DigitalShapeProbe::commit(done, 1, Promise::Computed(vec!["tconv".into()])),
        DigitalShapeProbe::commit(done, 1, Promise::Computed(vec!["tconv".into(), "tstrobe".into()])),
    ]);
    // a reaction that probes nothing reads no continuous pin: the flip-flop's
    let (ir, body) = Alone::design(Buck::dff);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (_, reads, _) = ShapeEntry::reaction(shape, "reaction:0");
    assert!(reads.iter().all(|c| c.aspect != aspect::CONTINUOUS_PIN_VALUE));
}

#[test]
fn a_cross_event_is_a_watch_with_partials() {
    // the comparator (ABI §6.4): two `CROSS` watches, each firing its `PRIVATE` event pin,
    // written by an analog function with a partial against each continuous pin it reads; one
    // reaction per event, committing `HIGH` or `LOW` to `out` (init `LOW`) with no reads. The
    // buck's comparator is std `A2D` (convert.msl:9-13): one node `a` and the params `vth`,
    // `hyst` where §11.5 has `inp`, `inn`; one function per watch (F4: granularity is the
    // library's).
    let (ir, body) = Alone::design(Buck::comparator);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (a, vth, hyst, d) =
        (ShapeEntry::continuous_pin(shape, "a"), ShapeEntry::discrete_pin(shape, "vth"), ShapeEntry::discrete_pin(shape, "hyst"), ShapeEntry::discrete_pin(shape, "d"));
    let (up, down) = (ShapeEntry::event_pin(shape, "event:0"), ShapeEntry::event_pin(shape, "event:1"));
    let d_pin = shape.discrete_pins.get(d as usize).expect("d");
    assert_eq!((d_pin.linkage.linkage_kind, d_pin.initial_value.as_slice()), (linkage_kind::PORT, &LOW[..]), "out (PORT BIT, init LOW)");
    for e in [up, down] {
        let p = shape.event_pins.get(e as usize).expect("event pin");
        assert_eq!(p.linkage.linkage_kind, linkage_kind::PRIVATE, "up, down (private event pins)");
    }
    // crossings: C0 -> up, C1 -> down, each at the session's tolerances; a crossing's value is one F64 (ABI §5)
    let crossings: Vec<(String, u32, u32, u32)> =
        shape.crossings.iter().map(|w| (w.name.as_str().to_string(), w.event_pin, w.time_tolerance, w.value_tolerance)).collect();
    let default = piperine_abi::raw::SESSION_DEFAULT;
    assert_eq!(crossings, [("cross:0".into(), up, default, default), ("cross:1".into(), down, default, default)]);
    // the analog functions: each writes its crossing's value, with a partial against `a` only (the one
    // continuous pin of its set); `vth` and `hyst` are read, not differentiated
    let watch = |w: u32| ShapeEntry::write(aspect::CROSSING_VALUE, w);
    let parameter = |pin: u32| DigitalShapeProbe::pin(pin, aspect::DISCRETE_PIN_VALUE);
    for (k, w) in [(0, 0), (1, 1)] {
        let (reads, writes, partials) = ShapeEntry::function(shape, &format!("cross:{k}"));
        assert_eq!(reads, [DigitalShapeProbe::pin(a, aspect::CONTINUOUS_PIN_VALUE), parameter(vth), parameter(hyst)]);
        assert_eq!(writes, [watch(w)]);
        assert_eq!(partials, [(0, 0)], "(0 <- a)");
    }
    assert_eq!(Find::function_names(shape), ["cross:0", "cross:1"], "no function writes an event pin: the watches do (P1)");
    assert_eq!(plan.functions()[0].mode, PlanMode::Cross(0));
    // reaction 0: on [up] writes [S0 {out}]; reaction 1: on [down] writes [S0 {out}]
    assert_eq!(ShapeEntry::reaction(shape, "reaction:0"), (vec![up], vec![], vec![DigitalShapeProbe::commit(d, 1, Promise::Never)]));
    assert_eq!(ShapeEntry::reaction(shape, "reaction:1"), (vec![down], vec![], vec![DigitalShapeProbe::commit(d, 1, Promise::Never)]));

    let (ir, body) = Alone::design(ShapeBodies::watch_guarded);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (a, en) = (ShapeEntry::continuous_pin(shape, "a"), ShapeEntry::discrete_pin(shape, "en"));
    let (event, crossed) = (ShapeEntry::event_pin(shape, "event:0"), ShapeEntry::event_pin(shape, "cross:0"));
    assert!(shape.event_pins.get(crossed as usize).is_some_and(|p| p.linkage.linkage_kind == linkage_kind::PRIVATE));
    assert_eq!(shape.crossings.get(0).map(|w| w.event_pin), Some(crossed), "the crossing fires its own pin");
    let watch = |w: u32| ShapeEntry::write(aspect::CROSSING_VALUE, w);
    assert_eq!(ShapeEntry::function(shape, "cross:0"), (vec![DigitalShapeProbe::pin(a, aspect::CONTINUOUS_PIN_VALUE)], vec![watch(0)], vec![(0, 0)]));
    let (reads, writes, _) = ShapeEntry::function(shape, "event:0");
    assert_eq!(reads, [DigitalShapeProbe::pin(en, aspect::DISCRETE_PIN_VALUE), DigitalShapeProbe::pin(crossed, aspect::EVENT_PIN_FIRED)]);
    assert_eq!(writes, [DigitalShapeProbe::fire(event)]);
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn an_analog_read_of_a_carrier_is_a_read_of_terms() {
    // RS-12 AC 7 on the switch (`i(p, n) +> v(p, n) * if g { 1.0 / ron } else { 1.0 /
    // roff }`): `terms` reads the carrier `g`'s VALUE beside the nodes and params, with no
    // partial against it (a discrete value is no differentiable read); the term stays affine.
    let (ir, body) = Alone::design(Buck::switch);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let node = |name| DigitalShapeProbe::pin(ShapeEntry::continuous_pin(shape, name), aspect::CONTINUOUS_PIN_VALUE);
    let value = |name| DigitalShapeProbe::pin(ShapeEntry::discrete_pin(shape, name), aspect::DISCRETE_PIN_VALUE);
    let (reads, writes, partials) = ShapeEntry::function(shape, "terms");
    assert_eq!(reads, [node("p"), node("n"), value("ron"), value("roff"), value("g")]);
    assert_eq!(writes, [ShapeEntry::write(aspect::TERM_VALUE, 0)]);
    assert_eq!(partials, [(0, 0), (0, 1)], "against p and n only");
    let terms = plan.functions().iter().find(|f| f.mode == PlanMode::Terms).expect("terms");
    assert_eq!(terms.reads.last(), Some(&PlanSource::Carrier(0)));
    assert_eq!(terms.slots, 2, "two tangent slots: p and n");
    assert_eq!(terms.affine, [true], "a carrier read is constant in the node potentials");
}

#[test]
fn every_buck_slice_shape_validates() {
    // RS-12 AC 9: the ten bodies of the buck slice, each planned alone, pass the ABI's
    // shape-local rules.
    let bodies: [(&str, fn(&mut IrBuilder) -> BodyId); 10] = [
        ("osc", Buck::oscillator),
        ("dpwm", Buck::dpwm),
        ("setpoint_reg", Buck::setpoint_register),
        ("ref_ramp", Buck::ref_ramp),
        ("pid", Buck::pid),
        ("gate_driver", Buck::gate_driver),
        ("adc", Buck::adc),
        ("comparator", Buck::comparator),
        ("switch", Buck::switch),
        ("dff", Buck::dff),
    ];
    for (name, make) in bodies {
        let (ir, body) = Alone::design(make);
        let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
        let shape = plan.shape();
        assert_eq!(Validator::check(shape), Ok(()), "{name}");
        // the plan's tables run parallel to the shape's lists
        assert_eq!(plan.functions().len(), shape.functions.len(), "{name}: functions");
        assert_eq!(plan.reactions().len(), shape.reactions.len(), "{name}: reactions");
        // every event pin has exactly one writer (P1): a function or a crossing
        for (i, p) in shape.event_pins.iter().enumerate() {
            let by_functions = shape.functions.iter().filter(|f| f.writes.iter().any(|w| *w == DigitalShapeProbe::fire(i as u32))).count();
            let by_watches = shape.crossings.iter().filter(|w| w.event_pin == i as u32).count();
            assert_eq!(by_functions + by_watches, 1, "{name}: event pin {} has one writer", p.name.as_str());
        }
    }
}

#[test]
fn every_record_layout_holds_its_declared_fields_only() {
    // §19 rule 1 (EU-15 AC 1): a record layout is the stream's declared fields and no other; each
    // is a carrier (ABI §4.2: the value byte, then its known byte) at the next offset its
    // alignment allows, the size rounded up to the largest alignment, so the last field of the
    // pin is the stream's last field, for a stream of any shape.
    let streams: [(&str, Vec<(&str, ValueType)>); 3] = [
        ("none", vec![]),
        ("level", vec![("level", ValueType::F64)]),
        ("mixed", vec![("code", ValueType::UnsignedInteger(8)), ("ok", ValueType::Bool), ("count", ValueType::Integer(32))]),
    ];
    let (ir, body) = Alone::design(|b| {
        let body = b.body(Buck::spec("Streams", "streams.msl", 1));
        for (name, fields) in [
            ("none", vec![]),
            ("level", vec![StreamField { name: "level".into(), value_type: ValueType::F64 }]),
            (
                "mixed",
                vec![
                    StreamField { name: "code".into(), value_type: ValueType::UnsignedInteger(8) },
                    StreamField { name: "ok".into(), value_type: ValueType::Bool },
                    StreamField { name: "count".into(), value_type: ValueType::Integer(32) },
                ],
            ),
        ] {
            b.stream(body, Stream { name: name.into(), operator: None, fields }).expect("a body this builder handed out");
        }
        body
    });
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    // (field names, the size, the alignment) of each stream's pin
    let want = [
        (vec![], 0, 1),
        // `level`: an `F64` at 0, 8 bytes
        (vec!["level"], 8, 8),
        // `code` a `BYTE` at 0, `ok` a `BIT` at 1, `count` an `i32` at 4 (4 bytes), 8 bytes
        (vec!["code", "ok", "count"], 8, 4),
    ];
    for ((name, _), (names, size, align)) in streams.iter().zip(want.clone()) {
        let p = shape.discrete_pins.get(ShapeEntry::discrete_pin(shape, name) as usize).expect("the record pin");
        let fields: Vec<String> = p.layout.fields.iter().map(|f| f.name.as_str().to_string()).collect();
        assert_eq!(fields.iter().map(String::as_str).collect::<Vec<_>>(), names, "{name}: the declared fields and nothing after them");
        assert_eq!((p.layout.size, p.layout.align), (size, align), "{name}");
        assert_eq!(Validator::check(shape), Ok(()), "{name}");
    }
    // the plan's own layout names the same size, one field per field of the stream
    for (stream, (_, size, _)) in ir.body(body).streams().iter().zip(want) {
        let layout = RecordLayout::of(stream).expect("a layout");
        assert_eq!(layout.size, size, "{}", stream.name);
        assert_eq!(layout.fields.len(), stream.fields.len(), "{}", stream.name);
    }
}

/// Bodies for the reads of the merge of unknown control: an `in go`, an `in en`, an `out q`, all
/// `Bit`, and one reaction on `go.changed()` that commits to `q`.
struct Merging;

impl Merging {
    const F: &'static str = "merging.msl";

    /// `module <name>(in go: Bit, in en: Bit, out q: Bit)`.
    fn body(b: &mut IrBuilder, name: &str) -> BodyId {
        let body = b.body(Buck::spec(name, Merging::F, 1));
        for (carrier, role, col) in [("go", CarrierRole::In, 14), ("en", CarrierRole::In, 28), ("q", CarrierRole::Out, 42)] {
            b.carrier(body, Buck::carrier(carrier, ValueType::Bool, role, None, Merging::F, 1, col)).expect("a body this builder handed out");
        }
        body
    }

    /// `on go.changed() && <guard> { q <- <value>; }`.
    fn react(b: &mut IrBuilder, body: BodyId, guard: Option<piperine_ir::ExpressionId>, value: piperine_ir::ExpressionId) {
        let changed = b.event(body, Event { source: EventSource::Changed(0), guard, origin: Buck::origin(Merging::F, 2, 8) }).expect("a body this builder handed out");
        let commit = DigitalExpressionBuilder::new(b, Merging::F, 3, 9).commit(2, value, None);
        Buck::reaction(b, body, vec![changed], vec![commit], vec![], Merging::F, 2);
    }

    /// `on go.changed() && <guard> { q <- true; }` with the guard `en` when `guarded`, or none.
    fn guarded(b: &mut IrBuilder, name: &str, guarded: bool) -> BodyId {
        let body = Merging::body(b, name);
        let mut x = DigitalExpressionBuilder::new(b, Merging::F, 2, 20);
        let en = x.carrier(1, ValueType::Bool);
        let guard = guarded.then_some(en);
        let yes = DigitalExpressionBuilder::new(b, Merging::F, 3, 14).boolean(true);
        Merging::react(b, body, guard, yes);
        body
    }

    /// `on go.changed() { q <- if en { true } else { false }; }`.
    fn deciding(b: &mut IrBuilder, name: &str) -> BodyId {
        let body = Merging::body(b, name);
        let mut x = DigitalExpressionBuilder::new(b, Merging::F, 3, 14);
        let cond = x.carrier(1, ValueType::Bool);
        let (yes, no) = (x.boolean(true), x.boolean(false));
        let value = x.if_(cond, yes, no, ValueType::Bool);
        Merging::react(b, body, None, value);
        body
    }
}

#[test]
fn a_guard_or_a_decision_adds_no_read_and_no_resolution_pin() {
    // §3.3, §13 rule 1: a value is never unknown, so a guard and a decision on a `bool` leave the reads a reaction
    // had: what its body reads and nothing of the guard, and no `RESOLUTION` pin
    for (name, make) in [
        ("Sure", (|b: &mut IrBuilder| Merging::guarded(b, "Sure", true)) as fn(&mut IrBuilder) -> BodyId),
        ("Plain", |b: &mut IrBuilder| Merging::guarded(b, "Plain", false)),
    ] {
        let (ir, body) = Alone::design(make);
        let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
        let shape = plan.shape();
        assert_eq!(plan.reactions()[0].reads, [], "{name}");
        assert_eq!(ShapeEntry::reaction(shape, "reaction:0").1, [], "{name}");
        assert!(!DigitalShapeProbe::has_pin(shape, "resolution"), "{name}");
    }
    let (ir, body) = Alone::design(|b| Merging::deciding(b, "Known"));
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    assert_eq!(plan.reactions()[0].reads, [PlanSource::Carrier(1)]);
    assert!(!DigitalShapeProbe::has_pin(shape, "resolution"));
    assert_eq!((shape.discrete_pins.len(), shape.event_pins.len()), (3, 1), "go, en, q and the event pin");
}

/// Bodies with a `settle` event (§13 rule 17): an `in ready: Bit` and an `out q: Bit`.
struct Settling;

impl Settling {
    const F: &'static str = "settling.msl";

    /// `on settle() { q <- true; }`, or `on settle() && ready { q <- true; }` when `guarded`.
    fn body(b: &mut IrBuilder, guarded: bool) -> BodyId {
        let body = b.body(Buck::spec("Settling", Settling::F, 1));
        b.carrier(body, Buck::carrier("ready", ValueType::Bool, CarrierRole::In, None, Settling::F, 1, 14)).expect("a body this builder handed out");
        b.carrier(body, Buck::carrier("q", ValueType::Bool, CarrierRole::Out, None, Settling::F, 1, 28)).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, Settling::F, 2, 20);
        let ready = x.carrier(0, ValueType::Bool);
        let guard = guarded.then_some(ready);
        let event = b.event(body, Event { source: EventSource::Settle, guard, origin: Buck::origin(Settling::F, 2, 8) }).expect("a body this builder handed out");
        let yes = DigitalExpressionBuilder::new(b, Settling::F, 3, 14).boolean(true);
        let commit = DigitalExpressionBuilder::new(b, Settling::F, 3, 9).commit(1, yes, None);
        Buck::reaction(b, body, vec![event], vec![commit], vec![], Settling::F, 2);
        body
    }
}

#[test]
fn a_settle_event_reads_the_global_settle_pin() {
    // §13 rule 17, design D5: the event function of `settle` reads the `CHANGED` byte of the
    // event pin linked to SETTLE (ABI §4.1) and fires the event's own pin; a guard adds its reads
    let (ir, body) = Alone::design(|b| Settling::body(b, false));
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let settle = ShapeEntry::event_pin(shape, "settle");
    let view = shape.event_pins.get(settle as usize).expect("the settle pin");
    assert_eq!(view.linkage.linkage_kind, linkage_kind::SETTLE);
    let event = ShapeEntry::event_pin(shape, "event:0");
    let (reads, writes, _) = ShapeEntry::function(shape, "event:0");
    assert_eq!(reads, [DigitalShapeProbe::pin(settle, aspect::EVENT_PIN_FIRED)], "an unguarded settle reads the settle pin alone");
    assert_eq!(writes, [DigitalShapeProbe::fire(event)]);
    assert_eq!(plan.functions()[0].reads, [PlanSource::Settle]);
    assert_eq!(ShapeEntry::reaction(shape, "reaction:0").0, vec![event], "the reaction listens to the event pin, never to SETTLE");
    assert_eq!(Validator::check(shape), Ok(()));

    let (ir, body) = Alone::design(|b| Settling::body(b, true));
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (ready, settle) = (ShapeEntry::discrete_pin(shape, "ready"), ShapeEntry::event_pin(shape, "settle"));
    let (reads, _, _) = ShapeEntry::function(shape, "event:0");
    assert_eq!(reads, [DigitalShapeProbe::pin(ready, aspect::DISCRETE_PIN_VALUE), DigitalShapeProbe::pin(settle, aspect::EVENT_PIN_FIRED)], "§13 rule 1: the guard is read in the same microstep");
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_body_without_settle_has_no_settle_pin() {
    // ABI §5.3: a session-net pin exists only for a body that asks for it
    for make in [Buck::dff, Buck::oscillator] {
        let (ir, body) = Alone::design(make);
        let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
        assert!(!DigitalShapeProbe::has_pin(plan.shape(), "settle"));
    }
}

/// A body whose first event is guarded by whether the second fired (§13 rule 9), declared as the
/// elaborator does: the guarded event of the head first, the event the guard reads appended after
/// it. An `in en: Bit`, an `in d: Bit` and an `out q: Bit`; `on d.changed() && !en.changed() { q <-
/// true; }`.
struct Guarding;

impl Guarding {
    const F: &'static str = "guarding.msl";

    fn body(b: &mut IrBuilder) -> BodyId {
        let body = b.body(Buck::spec("Guarding", Guarding::F, 1));
        b.carrier(body, Buck::carrier("en", ValueType::Bool, CarrierRole::In, None, Guarding::F, 1, 14)).expect("a body this builder handed out");
        b.carrier(body, Buck::carrier("d", ValueType::Bool, CarrierRole::In, None, Guarding::F, 1, 28)).expect("a body this builder handed out");
        b.carrier(body, Buck::carrier("q", ValueType::Bool, CarrierRole::Out, None, Guarding::F, 1, 40)).expect("a body this builder handed out");
        // the guard reads the event declared next: `Fired(1)`
        let mut x = DigitalExpressionBuilder::new(b, Guarding::F, 2, 30);
        let still = x.builder.expression(piperine_ir::Expression::Fired(1), ValueType::Bool, x.origin());
        let guard = x.unary(piperine_ir::UnaryOp::Not, still, ValueType::Bool);
        let d_changed = b.event(body, Event { source: EventSource::Changed(1), guard: Some(guard), origin: Buck::origin(Guarding::F, 2, 8) }).expect("a body this builder handed out");
        b.event(body, Event { source: EventSource::Changed(0), guard: None, origin: Buck::origin(Guarding::F, 2, 8) }).expect("a body this builder handed out");
        let yes = DigitalExpressionBuilder::new(b, Guarding::F, 3, 14).boolean(true);
        let commit = DigitalExpressionBuilder::new(b, Guarding::F, 3, 9).commit(2, yes, None);
        Buck::reaction(b, body, vec![d_changed], vec![commit], vec![], Guarding::F, 2);
        body
    }
}

/// The levelized order of a shape's discrete functions, by the dag the digital solver runs them in
/// (ABI §9.1): every discrete and event pin is a net, a function reads and writes the nets of its pins.
struct Levelized;

impl Levelized {
    /// The names of the functions of `shape` in the order the dag runs them.
    fn order(shape: &RawShape<'_>) -> Vec<String> {
        let discrete = shape.discrete_pins.len() as u32;
        let names = shape.discrete_pins.iter().map(|p| p.name.as_str()).chain(shape.event_pins.iter().map(|p| p.name.as_str()));
        let nets: Vec<DigitalNetSpec> = names.map(|name| DigitalNetSpec::discrete(name, 1, 1)).collect();
        let net = |aspect: u32, index: u32| match aspect {
            aspect::DISCRETE_PIN_VALUE | aspect::DISCRETE_PIN_PREVIOUS | aspect::DISCRETE_PIN_CHANGED => Some(DigitalNetId(index)),
            aspect::EVENT_PIN_FIRED => Some(DigitalNetId(discrete + index)),
            _ => None,
        };
        let nodes: Vec<FnNode> = shape
            .functions
            .iter()
            .enumerate()
            .map(|(k, f)| {
                let reads = f.reads.iter().filter_map(|c| net(c.aspect, c.index)).collect();
                let writes = f.writes.iter().filter_map(|c| net(c.aspect, c.index)).collect();
                FnNode::over_whole_nets(f.name.as_str(), 0, k as u32, reads, writes)
            })
            .collect();
        let dag = Dag::build(&nodes, &nets).expect("the functions have no cycle");
        dag.order()
            .iter()
            .map(|step| match step {
                DagStep::Run(f) => dag.function(*f).name.clone(),
                DagStep::Relax { .. } => panic!("no relaxation in this body"),
            })
            .collect()
    }
}

#[test]
fn an_event_function_reading_another_event_runs_after_it() {
    // §13 rule 9, design D8: the guarded event is declared first (`event:0`) and reads the
    // `CHANGED` byte of the event its guard names, declared after it (`PlanSource::Fired(1)`, `event:1`),
    // so the order of the shape's functions is the wrong one; the dependency of ABI §9.1, from
    // what each function reads and writes, runs `event:1` first; the shape validates (no cycle)
    let (ir, body) = Alone::design(Guarding::body);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (guarded, read) = (ShapeEntry::event_pin(shape, "event:0"), ShapeEntry::event_pin(shape, "event:1"));
    let (reads, writes, _) = ShapeEntry::function(shape, "event:0");
    assert!(reads.contains(&DigitalShapeProbe::pin(read, aspect::EVENT_PIN_FIRED)), "the guarded event reads the other event's pin: {reads:?}");
    assert_eq!(writes, [DigitalShapeProbe::fire(guarded)]);
    let (_, writes, _) = ShapeEntry::function(shape, "event:1");
    assert_eq!(writes, [DigitalShapeProbe::fire(read)], "the read event writes its own pin");
    assert_eq!(plan.functions()[0].reads.iter().filter(|s| **s == PlanSource::Fired(1)).count(), 1, "{:?}", plan.functions()[0].reads);
    let declared = Find::function_names(shape);
    assert!(declared.iter().position(|n| n == "event:0") < declared.iter().position(|n| n == "event:1"), "declaration order is the wrong one: {declared:?}");
    let levelized = Levelized::order(shape);
    assert!(levelized.iter().position(|n| n == "event:1") < levelized.iter().position(|n| n == "event:0"), "the dependency order runs the read event first: {levelized:?}");
    assert_eq!(Validator::check(shape), Ok(()));
}

/// Bodies of resolved nets, each beside the MSL it transcribes:
///
/// ```text
/// module Source() { signal w: Count; w = true; signal seen: Bit<u8> = 0; seen = w.others(); }
/// // Count: value u8, `impl Resolve<bool, u8>`; the resolver of two drives has the carriers `d0`, `d1` and `v`
/// ```
struct Resolved;

impl Resolved {
    const F: &'static str = "count.msl";

    fn at(line: u32) -> IrOrigin {
        Alone::origin(Resolved::F, line, 5)
    }

    /// The holder: `w` is resolved (value `u8`, driven `bool`), driven with `true`; `seen` follows `w.others()`.
    fn holder(b: &mut IrBuilder) -> BodyId {
        let body = b.body(Buck::spec("Source", Resolved::F, 1));
        b.carrier(body, Buck::carrier("w", ValueAliases::unsigned(8), CarrierRole::Resolved { driven: Some(ValueType::Bool), port: true }, None, Resolved::F, 2, 5)).expect("a body this builder handed out");
        b.carrier(body, Buck::carrier("seen", ValueAliases::unsigned(8), CarrierRole::Signal, None, Resolved::F, 3, 5)).expect("a body this builder handed out");
        let mut x = DigitalExpressionBuilder::new(b, Resolved::F, 2, 9);
        let drive = x.boolean(true);
        b.drive(body, piperine_ir::Drive { carrier: 0, value: drive, after: None, origin: Resolved::at(2), element: None, path: vec![] }).expect("a body this builder handed out");
        let others = b.expression(piperine_ir::Expression::Others(0), ValueAliases::unsigned(8), Resolved::at(3));
        b.drive(body, piperine_ir::Drive { carrier: 1, value: others, after: None, origin: Resolved::at(3), element: None, path: vec![] }).expect("a body this builder handed out");
        body
    }

    /// The resolver of two `bool` drives into a `u8`: `v = resolve(d0, d1)` over one instance per count.
    fn resolver(b: &mut IrBuilder) -> BodyId {
        let by_count: Vec<_> = (0..=2u64)
            .map(|count| {
                let zero = b.expression(piperine_ir::Expression::Integer(0), ValueAliases::unsigned(8), Resolved::at(4));
                b.function(piperine_ir::BuildFunctionSpec {
                    name: format!("resolve~{count}"),
                    origin: Resolved::at(4),
                    params: vec![piperine_ir::Local { name: "drives".into(), value_type: ValueType::Array(Box::new(ValueType::Bool), count), mutable: false }],
                    return_type: ValueAliases::unsigned(8),
                    locals: vec![],
                    body: zero,
                })
            })
            .collect();
        let body = b.body(Buck::spec("Count$resolve~2", Resolved::F, 4));
        for name in ["d0", "d1"] {
            b.carrier(body, Buck::carrier(name, ValueType::Bool, CarrierRole::In, None, Resolved::F, 4, 5)).expect("a body this builder handed out");
        }
        b.carrier(body, Buck::carrier("v", ValueAliases::unsigned(8), CarrierRole::Out, None, Resolved::F, 4, 5)).expect("a body this builder handed out");
        let resolve = b.expression(piperine_ir::Expression::Resolve { by_count, drives: vec![0, 1], except: None }, ValueAliases::unsigned(8), Resolved::at(4));
        b.drive(body, piperine_ir::Drive { carrier: 2, value: resolve, after: None, origin: Resolved::at(4), element: None, path: vec![] }).expect("a body this builder handed out");
        body
    }
}

#[test]
fn a_resolved_carrier_has_value_drive_and_others_pins() {
    // RN-03 (ABI §9.1): a resolved carrier is its value pin (`V`, read), one drive pin (`RELAX`, written) and,
    // because the body calls `others()`, one others pin (`V`, read); a definition of the carrier writes the drive pin.
    let (ir, body) = Alone::design(Resolved::holder);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let (value, drive, others) = (ShapeEntry::discrete_pin(shape, "w"), ShapeEntry::discrete_pin(shape, "w.drive"), ShapeEntry::discrete_pin(shape, "w.others"));
    assert!(value < drive && drive < others, "the value pin is the carrier's own; the drive and others pins follow every body pin");
    assert_eq!(shape.discrete_pins.iter().filter(|p| p.name.as_str() == "seen.drive" || p.name.as_str() == "seen.others").count(), 0, "a signal that is not resolved has neither");

    let pin = |row: u32| shape.discrete_pins.get(row as usize).expect("the pin");
    let (value_pin, drive_pin, others_pin) = (PinView::of(pin(value)), PinView::of(pin(drive)), PinView::of(pin(others)));
    assert_eq!((value_pin.linkage_kind, value_pin.flags), (linkage_kind::PORT, 0), "the value pin is a port the net's reader binds");
    assert_eq!((drive_pin.linkage_kind, drive_pin.flags), (linkage_kind::PORT, discrete_pin_flag::RELAXED_LOOP_ALLOWED), "the drive pin is a relaxing port");
    assert_eq!((others_pin.linkage_kind, others_pin.flags), (linkage_kind::PORT, 0), "the others pin is a port");
    assert_eq!(DigitalShapeProbe::layout(&pin(value).layout), DigitalShapeProbe::integer(leaf::U8, 1), "the value pin holds `V`");
    assert_eq!(DigitalShapeProbe::layout(&pin(others).layout), DigitalShapeProbe::integer(leaf::U8, 1), "the others pin holds `V`");
    assert_eq!(
        DigitalShapeProbe::layout(&pin(drive).layout),
        (2, 1, vec![("v".to_string(), leaf::BOOL, 0, 1), ("driving".to_string(), leaf::BOOL, 1, 1)]),
        "the drive pin holds `X` and a plain `driving` byte"
    );

    let (_, writes, _) = ShapeEntry::function(shape, "drive:w");
    assert_eq!(writes, [DigitalShapeProbe::set(drive)], "a definition of a resolved carrier writes its drive pin, not the value pin");
    let k = Find::function_names(shape).iter().position(|n| n == "drive:w").expect("its index");
    assert_eq!(plan.functions()[k].writes, [PlanTarget::ResolvedDrive(0)]);
    let (reads, _, _) = ShapeEntry::function(shape, "drive:seen");
    assert_eq!(reads, [DigitalShapeProbe::pin(others, aspect::DISCRETE_PIN_VALUE)], "`w.others()` reads the others pin");
    let k = Find::function_names(shape).iter().position(|n| n == "drive:seen").expect("its index");
    assert_eq!(plan.functions()[k].reads, [PlanSource::Others(0)]);
}

#[test]
fn the_drive_layout_appends_a_plain_driving_byte() {
    // ABI §9.1: the layout of a drive net is the driven type's fields followed by `driving: BOOL`; the resolver
    // reads each drive through a pin of that layout, so the nets of a resolved carrier have equal layouts (P4).
    let (ir, body) = Alone::design(Resolved::resolver);
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    for name in ["d0", "d1"] {
        let drive = shape.discrete_pins.get(ShapeEntry::discrete_pin(shape, name) as usize).expect("the pin");
        assert_eq!(
            DigitalShapeProbe::layout(&drive.layout),
            (2, 1, vec![("v".to_string(), leaf::BOOL, 0, 1), ("driving".to_string(), leaf::BOOL, 1, 1)]),
            "{name}: the drive input of a resolver is a drive layout"
        );
    }
    assert_eq!(DigitalShapeProbe::layout(&shape.discrete_pins.get(ShapeEntry::discrete_pin(shape, "v") as usize).expect("the pin").layout), DigitalShapeProbe::integer(leaf::U8, 1), "the value output is `V` alone");

    // the layout is a function of the driven type: an `f64` aligns the byte to 8 and rounds the size to 16
    let wide = piperine_plan::DriveLayout::of(&ir, &ValueType::F64).expect("an f64 is driven");
    assert_eq!((wide.driving_at(), wide.size(), wide.align()), (8, 16, 8));
    let fields = wide.fields();
    assert_eq!(
        fields.iter().map(|f| (f.name.as_str().to_string(), f.leaf, f.offset)).collect::<Vec<_>>(),
        [("v".to_string(), leaf::F64, 0), ("driving".to_string(), leaf::BOOL, 8)]
    );
    let u16 = piperine_plan::DriveLayout::of(&ir, &ValueAliases::unsigned(16)).expect("a u16 is driven");
    assert_eq!((u16.driving_at(), u16.size(), u16.align()), (2, 4, 2));
}

/// The stub devices of a resolved design: each serves the shape the plan gives its body, so the netlist binds the pins
/// the plan declared; neither runs anything.
struct Stub;

static HOLDER_SHAPE: std::sync::OnceLock<SharedShape> = std::sync::OnceLock::new();
static RESOLVER_SHAPE: std::sync::OnceLock<SharedShape> = std::sync::OnceLock::new();
static HOLDER: std::sync::OnceLock<piperine_abi::raw::RawDeviceType> = std::sync::OnceLock::new();
static RESOLVER: std::sync::OnceLock<piperine_abi::raw::RawDeviceType> = std::sync::OnceLock::new();

/// The stub of the holder body.
struct HolderDevice;
/// The stub of the resolver body.
struct ResolverDevice;

impl piperine_abi::device::DeviceImplementation for HolderDevice {
    fn default_shape() -> &'static SharedShape {
        HOLDER_SHAPE.get().expect("the holder plan is set before its module")
    }
    fn create(_: &piperine_abi::device::ParameterValues<'_>) -> Result<(Self, SharedShape), piperine_abi::device::Fault> {
        Ok((HolderDevice, HOLDER_SHAPE.get().expect("set").clone()))
    }
    fn evaluate(&self, _: piperine_abi::shape::index::FunctionIndex, _: &mut piperine_abi::lens::FunctionFrameLens<'_>) -> Result<(), piperine_abi::device::Fault> {
        Ok(())
    }
}

impl piperine_abi::device::DeviceImplementation for ResolverDevice {
    fn default_shape() -> &'static SharedShape {
        RESOLVER_SHAPE.get().expect("the resolver plan is set before its module")
    }
    fn create(_: &piperine_abi::device::ParameterValues<'_>) -> Result<(Self, SharedShape), piperine_abi::device::Fault> {
        Ok((ResolverDevice, RESOLVER_SHAPE.get().expect("set").clone()))
    }
    fn evaluate(&self, _: piperine_abi::shape::index::FunctionIndex, _: &mut piperine_abi::lens::FunctionFrameLens<'_>) -> Result<(), piperine_abi::device::Fault> {
        Ok(())
    }
}

impl piperine_plan::Modules for Stub {
    fn module(&self, body: BodyId) -> Option<&'static piperine_abi::raw::RawDeviceType> {
        // body 0 is the resolver and body 1 the holder: the order `Resolved::design` adds them in
        match body.index() {
            0 => Some(RESOLVER.get_or_init(|| piperine_abi::raw::RawDeviceType::implemented_by::<ResolverDevice>("resolver"))),
            1 => Some(HOLDER.get_or_init(|| piperine_abi::raw::RawDeviceType::implemented_by::<HolderDevice>("holder"))),
            _ => None,
        }
    }
}

impl Resolved {
    /// The design of `resolved_design`: the holder `Source` as the top, its resolver the child `Source.w$resolve` over two
    /// drive nets (the first held by `Source`, the second by the host) and an others net of the first drive, with the
    /// net `Source.w` recording them.
    fn design() -> Ir {
        let mut b = IrBuilder::new();
        let resolver = Resolved::resolver(&mut b);
        let holder = Resolved::holder(&mut b);
        let top = b.next_instance_id();
        let at = || Resolved::at(1);
        let net = |b: &mut IrBuilder, path: &str, ty: ValueType| b.net(piperine_ir::BuildNetSpec { path: path.into(), value_type: ty, declared_by: top, initial_value: None, origin: at() });
        let value = net(&mut b, "Source.w", ValueAliases::unsigned(8));
        let seen = net(&mut b, "Source.seen", ValueAliases::unsigned(8));
        let first = net(&mut b, "Source.w$drive0", ValueType::Bool);
        let second = net(&mut b, "Source.w$drive1", ValueType::Bool);
        let others = net(&mut b, "Source.w$others0", ValueAliases::unsigned(8));
        let root = b.instance(InstanceSpec { path: "Source".into(), name: "Source".into(), body: holder, parent: None, nodes: vec![], params: vec![], origin: at() });
        b.bind_nets(root, vec![value, seen]).unwrap();
        let child = b.instance(InstanceSpec { path: "Source.w$resolve".into(), name: "w$resolve".into(), body: resolver, parent: Some(root), nodes: vec![], params: vec![], origin: at() });
        b.bind_nets(child, vec![first, second, value]).unwrap();
        b.resolve_net(
            value,
            piperine_ir::IrResolution { resolver: child, driven: ValueType::Bool, drives: vec![first, second], holders: vec![Some(piperine_ir::Holder { instance: root, carrier: 0 }), None], others: vec![(0, others)] },
        ).unwrap();
        let ir = b.finish(root);
        assert_eq!(ir.check(), vec![], "the fixture passes check()");
        ir
    }
}

#[test]
fn a_resolved_net_binds_drives_value_and_others() {
    // RN-04 (ABI §9.1, spec §5.2.11): the holder's drive pin is the net of its drive and its others pin the net of that
    // drive's others; the resolver reads each drive net and writes the value net, which every reader's value pin meets.
    let ir = Resolved::design();
    for (cell, body) in [(&HOLDER_SHAPE, "Source"), (&RESOLVER_SHAPE, "Count$resolve~2")] {
        let body = ir.bodies().find(|b| b.name() == body).expect("the body");
        let _ = cell.set(BodyPlan::build(body).expect("the body plans").shared_shape().clone());
    }
    let circuit = piperine_plan::PlanNetlist::new(&ir).circuit(&Stub).unwrap_or_else(|e| panic!("circuit: {e}"));
    let names = &circuit.bound().names;
    let net_of = |instance: &str, pin: &str| -> String {
        let i = names.instances.iter().position(|p| p == instance).unwrap_or_else(|| panic!("no instance {instance}"));
        let k = names.pin_names[i].iter().find(|(_, n)| *n == pin).map(|(place, _)| place).unwrap_or_else(|| panic!("no pin {pin} on {instance}"));
        // a site is a net when it prints as `Net(<id>)`; the design-wide net of that name is the one it prints as
        let site = format!("{:?}", names.pins[i][k]);
        names.nets.iter().find(|(_, id)| format!("Net({id:?})") == site).map(|(key, _)| match key { piperine_solver::prelude::NetKey::Wire(name) => name.clone(), other => format!("{other:?}") }).unwrap_or(site)
    };
    assert_eq!(net_of("Source", "w"), "Source.w", "the value pin meets the value net");
    assert_eq!(net_of("Source", "w.drive"), "Source.w$drive0", "the holder's drive pin is the net of its drive (the first, in instance-path order)");
    assert_eq!(net_of("Source", "w.others"), "Source.w$others0", "the holder's others pin is the others net of its drive");
    assert_eq!(net_of("Source.w$resolve", "d0"), "Source.w$drive0", "the resolver reads the first drive net");
    assert_eq!(net_of("Source.w$resolve", "d1"), "Source.w$drive1", "and the second, the host's");
    assert_eq!(net_of("Source.w$resolve", "v"), "Source.w", "and writes the value net, the one the readers meet");
}
