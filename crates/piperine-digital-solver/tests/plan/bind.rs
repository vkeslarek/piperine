//! The discrete half of bind (ABI §9.2, §10, §8.6, §8.2, §8.3): one writer per net, equal
//! layouts, an unbound session pin, a minimum delay against the resolution and shape
//! validation. Fixtures are bare shapes: no device stands behind them.

use piperine_abi::layout::{BIT, F64};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::DiscretePinIndex;
use piperine_abi::shape::specification::{
    CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read, ReactionSpecification, Write,
};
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
    let (f, st) = (BindDesigns::inverter(), BindDesigns::setter(false));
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
    let mut builder = ShapeBuilder::new();
    let q = builder.discrete_pin(DiscretePinSpecification::new("q", &BIT, Linkage::port(0)));
    let t = builder.event_pin(EventPinSpecification::new("t", Linkage::private()));
    for _ in 0..2 {
        let mut reaction = ReactionSpecification::new("");
        reaction.triggered_by(t);
        reaction.commit_site(CommitSiteSpecification::discrete_pin(q, 0, 1));
        builder.reaction(reaction);
    }
    let s = builder.freeze().expect("the shape freezes");
    let mut specs = BindReading::nets(1);
    specs.push(DigitalNetSpec::event("t"));
    let a = BindReading::analyze_of(&specs, &[("u", &s, vec![BindReading::net(0), BindReading::net(1)])], TickResolution::default()).expect("one writer");
    assert_eq!(a.writer(DigitalNetId(0)), NetWriter::Statements { instance: 0 });
}

#[test]
fn unequal_layouts_on_one_net_are_refused() {
    // C9, P4: a BIT pin and an F64 pin on one net
    let (a, b) = (BindDesigns::inverter(), BindDesigns::reader_of_global(false));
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
    let required = BindDesigns::reader_of_global(false);
    let r = BindReading::analyze_of(&BindReading::nets(1), &[("u", &required, vec![DigitalBinding::Absent, BindReading::net(0)])], TickResolution::default());
    let (rule, what) = BindReading::bind_error(r);
    assert_eq!(rule, "unbound");
    assert!(what.join(" ").contains("u.temperature"), "the pin is named: {what:?}");

    let optional = BindDesigns::reader_of_global(true);
    let a = BindReading::analyze_of(&BindReading::nets(1), &[("u", &optional, vec![DigitalBinding::Absent, BindReading::net(0)])], TickResolution::default())
        .expect("an OPTIONAL pin may be unbound");
    assert_eq!(a.writer(DigitalNetId(0)), NetWriter::Function { instance: 0, function_index: 0 });
    // an absent pin names no net, so the function's dependency list has none of it
    assert_eq!(a.functions()[0].reads, []);
    assert_eq!(a.functions()[0].writes, [DigitalNetId(0)]);
}

#[test]
fn later_is_dropped_when_its_bound_is_under_one_tick() {
    // C18: a minimum delay of 1 ps, a constant the pin's net starts with
    let s = BindDesigns::setter(true);
    let mut specs = BindReading::nets(2);
    specs.push(DigitalNetSpec { initial_value: 1e-12_f64.to_le_bytes().to_vec(), ..DigitalNetSpec::discrete("least", 8, 8) });
    specs.push(DigitalNetSpec::event("trig"));
    let pins = vec![BindReading::net(0), BindReading::net(1), BindReading::net(2), BindReading::net(3)];

    let fs = TickResolution { seconds_per_tick: 1e-15, discrete_alone: false };
    let a = BindReading::analyze_of(&specs, &[("u", &s, pins.clone())], fs).expect("binds");
    assert!(a.later(0, 0, 0), "1 ps is 1000 ticks of 1 fs: the promise holds");

    let ns = TickResolution { seconds_per_tick: 1e-9, discrete_alone: false };
    let a = BindReading::analyze_of(&specs, &[("u", &s, pins)], ns).expect("no error when the flag is lost");
    assert!(!a.later(0, 0, 0), "1 ps is under 1 ns: the flag is dropped");

    // a commit site without a minimum delay is never `LATER`
    let plain = BindDesigns::setter(false);
    let pins = vec![BindReading::net(0), BindReading::net(1), BindReading::net(3)];
    let a = BindReading::analyze_of(&specs, &[("u", &plain, pins)], fs).expect("binds");
    assert!(!a.later(0, 0, 0));
}

#[test]
fn a_shape_that_fails_validation_fails_bind() {
    // a function that reads a pin the shape does not have
    let mut builder = ShapeBuilder::new();
    let y = builder.discrete_pin(DiscretePinSpecification::new("y", &BIT, Linkage::port(0)));
    let mut bad = FunctionSpecification::new("bad");
    bad.read_bytes(Read::discrete_pin_value(DiscretePinIndex::at(7)), 1);
    bad.write_bytes(Write::discrete_pin_value(y), 1);
    builder.function(bad);
    let s = builder.written_unchecked();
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

/// The designs the bind tests place: an inverter, a setter and a reader of the session temperature.
struct BindDesigns;

impl BindDesigns {
    /// discrete pins: a, y (port BIT); fn 0 reads a, writes y.
    fn inverter() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let a = builder.discrete_pin(DiscretePinSpecification::new("a", &BIT, Linkage::port(0)));
        let y = builder.discrete_pin(DiscretePinSpecification::new("y", &BIT, Linkage::port(1)));
        let mut inverse = FunctionSpecification::new("inv");
        inverse.read_bytes(Read::discrete_pin_value(a), 1);
        inverse.write_bytes(Write::discrete_pin_value(y), 1);
        builder.function(inverse);
        builder.freeze().expect("the inverter freezes")
    }

    /// discrete pins: d, q (port BIT), and least (private F64) when `promises`; event pins: trig (private); reaction 0
    /// on trig reads d, commits q no sooner than the seconds least holds.
    fn setter(promises: bool) -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let d = builder.discrete_pin(DiscretePinSpecification::new("d", &BIT, Linkage::port(0)));
        let q = builder.discrete_pin(DiscretePinSpecification::new("q", &BIT, Linkage::port(1)));
        let least = promises.then(|| builder.discrete_pin(DiscretePinSpecification::new("least", &F64, Linkage::private())));
        let trig = builder.event_pin(EventPinSpecification::new("trig", Linkage::private()));
        let mut set = ReactionSpecification::new("set");
        set.triggered_by(trig);
        set.read_bytes(Read::discrete_pin_value(d), 1);
        let site = CommitSiteSpecification::discrete_pin(q, 0, 1);
        set.commit_site(least.map_or(site, |pin| site.minimum_delay(pin)));
        builder.reaction(set);
        builder.freeze().expect("the setter freezes")
    }

    /// discrete pins: temperature (the session temperature, F64, optional when `optional`), y (port BIT); fn 0 reads the
    /// temperature, writes y.
    fn reader_of_global(optional: bool) -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let linkage = if optional { Linkage::temperature().optional() } else { Linkage::temperature() };
        let temperature = builder.discrete_pin(DiscretePinSpecification::new("temperature", &F64, linkage));
        let y = builder.discrete_pin(DiscretePinSpecification::new("y", &BIT, Linkage::port(0)));
        let mut read = FunctionSpecification::new("f");
        read.read::<f64>(Read::discrete_pin_value(temperature));
        read.write_bytes(Write::discrete_pin_value(y), 1);
        builder.function(read);
        builder.freeze().expect("the reader freezes")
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
    fn analyze_of(specs: &[DigitalNetSpec], inputs: &[(&str, &SharedShape, Vec<DigitalBinding>)], r: TickResolution) -> Result<PlanAnalysis, DigitalError> {
        let tables: Vec<PinTables<DigitalBinding>> = inputs.iter().map(|(_, shape, pins)| BindReading::by_table(shape, pins)).collect();
        let inputs: Vec<ShapeInput<'_>> =
            inputs.iter().zip(&tables).map(|((path, shape, _), pins)| ShapeInput { path, shape: shape.raw(), pins }).collect();
        DigitalPlan::analyze(specs, &inputs, r)
    }

    /// The bindings `pins`, listed table by table (continuous, discrete, then event pins), put in the table of each.
    fn by_table(shape: &SharedShape, pins: &[DigitalBinding]) -> PinTables<DigitalBinding> {
        let raw = shape.raw();
        let (continuous, discrete) = (raw.continuous_pins.len(), raw.discrete_pins.len());
        PinTables {
            continuous: pins[..continuous].to_vec(),
            discrete: pins[continuous..continuous + discrete].to_vec(),
            event: pins[continuous + discrete..].to_vec(),
        }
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
