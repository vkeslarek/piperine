//! The discrete half of bind (abi.md §3.1 P1 and P4, §6 C1, §9): one writer per net, equal
//! layouts, an unbound global, `LATER` against the resolution and shape
//! validation. Fixtures are bare shapes: no device stands behind them.

use piperine_abi::layout::{BIT, F64};
use piperine_abi::raw::{
    ShapeCell, ShapeStatement, cell, global, kind, part, pin_flag, role, statement_flag,
};
use piperine_abi::shape::{ShapeFunctionSpec, PinSpec, ReactionSpec, ShapeBuffer, ShapeRef};
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};
use piperine_digital_solver::pin_tables::PinTables;
use piperine_digital_solver::plan::{PlanAnalysis, DigitalBinding, NetWriter, DigitalPlan, ShapeInput};
use piperine_digital_solver::tick::TickResolution;
use piperine_digital_solver::error::DigitalError;

#[test]
fn two_writers_of_one_net_are_refused_naming_both() {
    // C8, P1: function against function
    let (a, b) = (BindDesigns::inverter(), BindDesigns::inverter());
    let r = BindReading::analyze_of(&BindReading::nets(3), &[("u1", &a, vec![BindReading::net(0), BindReading::net(2)]), ("u2", &b, vec![BindReading::net(1), BindReading::net(2)])], TickResolution::default());
    let (rule, what) = BindReading::bind_error(r);
    assert_eq!(rule, "P1");
    let text = what.join(" | ");
    assert!(text.contains("u1.y") && text.contains("u2.y"), "both pins named: {text}");

    // function against statement
    let (f, st) = (BindDesigns::inverter(), BindDesigns::setter(0, 0.0));
    let mut specs = BindReading::nets(3);
    specs.push(DigitalNetSpec::event("trig"));
    let r = BindReading::analyze_of(&specs, &[("inv", &f, vec![BindReading::net(0), BindReading::net(2)]), ("ff", &st, vec![BindReading::net(1), BindReading::net(2), BindReading::net(3)])], TickResolution::default());
    let (rule, what) = BindReading::bind_error(r);
    assert_eq!(rule, "P1");
    let text = what.join(" | ");
    assert!(text.contains("inv.y") && text.contains("ff.q"), "both pins named: {text}");
}

#[test]
fn one_instance_writing_a_net_twice_is_one_writer() {
    // two statements of one instance naming one pin are one writer
    let mut s = ShapeBuffer::new();
    let q = s.pin(PinSpec::discrete("q", role::PORT, &BIT));
    let t = s.pin(PinSpec::event("t", role::PRIVATE));
    for _ in 0..2 {
        s.reaction(ReactionSpec {
            on: vec![t],
            writes: vec![ShapeStatement { pin: q, offset: 0, len: 1, flags: 0, min_after: 0.0 }],
            ..ReactionSpec::default()
        });
    }
    let s = s.freeze();
    let mut specs = BindReading::nets(1);
    specs.push(DigitalNetSpec::event("t"));
    let a = BindReading::analyze_of(&specs, &[("u", &s, vec![BindReading::net(0), BindReading::net(1)])], TickResolution::default()).expect("one writer");
    assert_eq!(a.writer(DigitalNetId(0)), NetWriter::Statements { instance: 0 });
}

#[test]
fn unequal_layouts_on_one_net_are_refused() {
    // C9, P4: a BIT pin and an F64 pin on one net
    let (a, b) = (BindDesigns::inverter(), BindDesigns::reader_of_global(0));
    let r = BindReading::analyze_of(
        &BindReading::nets(3),
        &[("u1", &a, vec![BindReading::net(0), BindReading::net(1)]), ("u2", &b, vec![BindReading::net(1), BindReading::net(2)])],
        TickResolution::default(),
    );
    let (rule, what) = BindReading::bind_error(r);
    assert_eq!(rule, "P4");
    let text = what.join(" | ");
    assert!(text.contains("u1.y") && text.contains("u2.temperature"), "both pins named: {text}");
}

#[test]
fn equal_layouts_with_other_names_are_accepted() {
    // P4: names do not count
    let (a, b) = (BindDesigns::inverter(), BindDesigns::inverter());
    let r = BindReading::analyze_of(&BindReading::nets(3), &[("u1", &a, vec![BindReading::net(0), BindReading::net(1)]), ("u2", &b, vec![BindReading::net(1), BindReading::net(2)])], TickResolution::default());
    assert!(r.is_ok(), "u1.y feeds u2.a: {:?}", r.err());
}

#[test]
fn an_unbound_global_is_refused_unless_optional() {
    let required = BindDesigns::reader_of_global(0);
    let r = BindReading::analyze_of(&BindReading::nets(1), &[("u", &required, vec![DigitalBinding::Absent, BindReading::net(0)])], TickResolution::default());
    let (rule, what) = BindReading::bind_error(r);
    assert_eq!(rule, "unbound");
    assert!(what.join(" ").contains("u.temperature"), "the pin is named: {what:?}");

    let optional = BindDesigns::reader_of_global(pin_flag::OPTIONAL);
    let a = BindReading::analyze_of(&BindReading::nets(1), &[("u", &optional, vec![DigitalBinding::Absent, BindReading::net(0)])], TickResolution::default())
        .expect("an OPTIONAL pin may be unbound");
    assert_eq!(a.writer(DigitalNetId(0)), NetWriter::Function { instance: 0, function_index: 0 });
    // an absent pin names no net, so the function's dependency list has none of it
    assert_eq!(a.functions()[0].reads, []);
    assert_eq!(a.functions()[0].writes, [DigitalNetId(0)]);
}

#[test]
fn later_is_dropped_when_its_bound_is_under_one_tick() {
    // C18: a delay bound of 1 ps
    let s = BindDesigns::setter(statement_flag::LATER, 1e-12);
    let pins = vec![BindReading::net(0), BindReading::net(1), DigitalBinding::Net(DigitalNetId(2))];
    let mut specs = BindReading::nets(2);
    specs.push(DigitalNetSpec::event("trig"));

    let fs = TickResolution { seconds_per_tick: 1e-15 };
    let a = BindReading::analyze_of(&specs, &[("u", &s, pins.clone())], fs).expect("binds");
    assert!(a.later(0, 0, 0), "1 ps is 1000 ticks of 1 fs: the promise holds");

    let ns = TickResolution { seconds_per_tick: 1e-9 };
    let a = BindReading::analyze_of(&specs, &[("u", &s, pins.clone())], ns).expect("no error when the flag is lost");
    assert!(!a.later(0, 0, 0), "1 ps is under 1 ns: the flag is dropped");

    // a statement without the flag stays without it
    let plain = BindDesigns::setter(0, 1e-12);
    let a = BindReading::analyze_of(&specs, &[("u", &plain, pins)], fs).expect("binds");
    assert!(!a.later(0, 0, 0));
}

#[test]
fn a_shape_that_fails_validation_fails_bind() {
    // a function that reads a pin the shape does not have
    let mut s = ShapeBuffer::new();
    let y = s.pin(PinSpec::discrete("y", role::PORT, &BIT));
    s.function(ShapeFunctionSpec {
        name: "bad",
        reads: vec![BindDesigns::pin(7, part::VALUE)],
        writes: vec![BindDesigns::pin(y, part::VALUE)],
        ..ShapeFunctionSpec::default()
    });
    let s = s.freeze();
    let (rule, what) = BindReading::bind_error(BindReading::analyze_of(&BindReading::nets(1), &[("u", &s, vec![BindReading::net(0)])], TickResolution::default()));
    assert_eq!(rule, "validate");
    assert!(what.join(" ").contains("bad"), "the function is named: {what:?}");
}

#[test]
fn a_net_nobody_writes_is_written_by_the_host() {
    let a = BindDesigns::inverter();
    let an = BindReading::analyze_of(&BindReading::nets(2), &[("u", &a, vec![BindReading::net(0), BindReading::net(1)])], TickResolution::default()).expect("binds");
    assert_eq!(an.writer(DigitalNetId(0)), NetWriter::Host, "u.a is only read");
    assert_eq!(an.writer(DigitalNetId(1)), NetWriter::Function { instance: 0, function_index: 0 });
}

#[test]
fn a_pin_bound_to_a_net_of_the_wrong_size_or_kind_is_refused() {
    let a = BindDesigns::inverter();
    let mut specs = BindReading::nets(2);
    specs[0] = DigitalNetSpec::discrete("wide", 16, 8);
    let (rule, _) = BindReading::bind_error(BindReading::analyze_of(&specs, &[("u", &a, vec![BindReading::net(0), BindReading::net(1)])], TickResolution::default()));
    assert_eq!(rule, "P4", "a BIT pin on a 16-byte net");
    let mut specs = BindReading::nets(2);
    specs[1] = DigitalNetSpec::event("ev");
    let (rule, _) = BindReading::bind_error(BindReading::analyze_of(&specs, &[("u", &a, vec![BindReading::net(0), BindReading::net(1)])], TickResolution::default()));
    assert_eq!(rule, "P4", "a discrete pin on an event net");
}

/// The designs the bind tests place: an inverter, a setter and a reader of a global.
struct BindDesigns;

impl BindDesigns {
    /// The pin helper `pin`.
    fn pin(index: u32, part: u32) -> ShapeCell {
        ShapeCell { kind: cell::PIN, index, part }
    }

    /// pins: a, y (PORT BIT); fn 0 reads a, writes y.
    fn inverter() -> ShapeRef {
        let mut s = ShapeBuffer::new();
        let a = s.pin(PinSpec::discrete("a", role::PORT, &BIT));
        let y = s.pin(PinSpec::discrete("y", role::PORT, &BIT));
        s.function(ShapeFunctionSpec {
            name: "inv",
            reads: vec![BindDesigns::pin(a, part::VALUE)],
            writes: vec![BindDesigns::pin(y, part::VALUE)],
            ..ShapeFunctionSpec::default()
        });
        s.freeze()
    }

    /// pins: d, q (PORT BIT), trig (PRIVATE event); reaction 0 on trig reads d, S0 {q}.
    fn setter(flags: u32, min_after: f64) -> ShapeRef {
        let mut s = ShapeBuffer::new();
        let d = s.pin(PinSpec::discrete("d", role::PORT, &BIT));
        let q = s.pin(PinSpec::discrete("q", role::PORT, &BIT));
        let trig = s.pin(PinSpec::event("trig", role::PRIVATE));
        s.reaction(ReactionSpec {
            name: "set",
            on: vec![trig],
            reads: vec![BindDesigns::pin(d, part::VALUE)],
            writes: vec![ShapeStatement { pin: q, offset: 0, len: 1, flags, min_after }],
            ..ReactionSpec::default()
        });
        s.freeze()
    }

    /// pins: g (GLOBAL TEMPERATURE F64, flags); fn 0 reads g, writes nothing a net names but y.
    fn reader_of_global(flags: u32) -> ShapeRef {
        let mut s = ShapeBuffer::new();
        let g = s.pin(PinSpec {
            global: global::TEMPERATURE,
            flags,
            ..PinSpec::discrete("temperature", role::GLOBAL, &F64)
        });
        let y = s.pin(PinSpec::discrete("y", role::PORT, &BIT));
        s.function(ShapeFunctionSpec {
            name: "f",
            reads: vec![BindDesigns::pin(g, part::VALUE)],
            writes: vec![BindDesigns::pin(y, part::VALUE)],
            ..ShapeFunctionSpec::default()
        });
        s.freeze()
    }
}

/// The nets and the analysis a bind gives, or its error.
struct BindReading;

impl BindReading {
    /// The nets helper `nets`.
    fn nets(n: usize) -> Vec<DigitalNetSpec> {
        (0..n).map(|i| DigitalNetSpec::discrete(&format!("n{i}"), 1, 1)).collect()
    }

    /// The net helper `net`.
    fn net(i: u32) -> DigitalBinding {
        DigitalBinding::Net(DigitalNetId(i))
    }

    /// The bind rules over `inputs`, each a path, a raw shape and its bindings in the order of its raw pins, which are
    /// put in the table of each pin's kind.
    fn analyze_of(specs: &[DigitalNetSpec], inputs: &[(&str, &ShapeRef, Vec<DigitalBinding>)], r: TickResolution) -> Result<PlanAnalysis, DigitalError> {
        let tables: Vec<PinTables<DigitalBinding>> = inputs.iter().map(|(_, shape, pins)| BindReading::by_table(shape, pins)).collect();
        let inputs: Vec<ShapeInput<'_>> =
            inputs.iter().zip(&tables).map(|((path, shape, _), pins)| ShapeInput { path, shape: shape.shape(), pins }).collect();
        DigitalPlan::analyze(specs, &inputs, r)
    }

    /// The bindings `pins`, listed in the order of the raw pins of `shape`, put in the table of each pin's kind.
    fn by_table(shape: &ShapeRef, pins: &[DigitalBinding]) -> PinTables<DigitalBinding> {
        let mut tables = PinTables::default();
        for (pin, binding) in shape.shape().pins.iter().zip(pins) {
            match pin.kind {
                kind::CONTINUOUS => tables.continuous.push(*binding),
                kind::DISCRETE => tables.discrete.push(*binding),
                _ => tables.event.push(*binding),
            }
        }
        tables
    }

    /// The bind error helper `bind_error`.
    fn bind_error(e: Result<PlanAnalysis, DigitalError>) -> (&'static str, Vec<String>) {
        match e {
            Err(DigitalError::Bind { rule, what }) => (rule, what),
            Err(other) => panic!("expected a bind error, got {other:?}"),
            Ok(_) => panic!("expected a bind error, bind succeeded"),
        }
    }
}
