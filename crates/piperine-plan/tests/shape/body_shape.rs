//! The shape of a body: pins in the
//! declared order with their defaults, tolerances and holds; the terms of flow and potential
//! branches; one input per site; the two
//! edge-case shapes (an `analog` block that contributes nothing, a held node with no `analog`);
//! one function per site and one for the terms, each reading exactly its dependency set with
//! partials against its differentiable reads, every entry with its origin, every shape valid
//! and no function writing both a limit and a term. Each is read off `BodyPlan::build(body).shape()`.

use piperine_abi::raw::{RawPartial, RawRead, RawShape, RawWrite, aspect, linkage_kind, small_signal_source_kind, term_operator};
use piperine_abi::validate::Validator;
use piperine_plan::BodyPlan;
use piperine_ir::Ir;

use piperine_ir_fixtures::devices;
use piperine_ir_fixtures::circuits;

use circuits::HandCircuits;
use devices::Devices;
use piperine_device_fixtures::shapes::View;

/// The plan of every body of a design, found by the body's name.
struct Bodies {
    plans: Vec<(String, BodyPlan)>,
}

impl Bodies {
    /// The plans of every body of `ir`.
    fn of(ir: &Ir) -> Bodies {
        let plans = ir.bodies().map(|body| (body.name().to_string(), BodyPlan::build(body).unwrap_or_else(|refused| panic!("body `{}` does not plan: {refused}", body.name())))).collect();
        Bodies { plans }
    }

    /// The five devices of `Devices::design_of_every_device`: `Resistor`, `Capacitor`, `Vsource`, `Isource`, `Diode`.
    fn all() -> Bodies {
        Bodies::of(&Devices::design_of_every_device())
    }

    /// The shape of the body `name`.
    fn shape(&self, name: &str) -> &RawShape<'_> {
        self.plans.iter().find(|(body, _)| body == name).unwrap_or_else(|| panic!("no body `{name}`")).1.shape()
    }
}

#[test]
fn a_held_node_gives_has_initial_value() {
    // `RcHeld.out` is held at 0 V; `Quiet.s` at 0.25 V.
    let held = Bodies::of(&HandCircuits::rc_held());
    let shape = held.shape("RcHeld");
    let view = View { shape };
    assert_eq!(view.continuous_pin_names(), ["vin", "out"]);
    let (vin, out) = (shape.continuous_pins.get(0).unwrap(), shape.continuous_pins.get(1).unwrap());
    assert_eq!(vin.present & Cells::HOLD, 0, "vin has no initial potential");
    assert_eq!(out.present & Cells::HOLD, Cells::HOLD);
    assert_eq!(out.hold_potential.to_le_bytes(), 0.0f64.to_le_bytes());

    let quiet = Bodies::of(&HandCircuits::quiet());
    let s = quiet.shape("Quiet").continuous_pins.get(0).copied().unwrap();
    assert_eq!(s.present & Cells::HOLD, Cells::HOLD);
    assert_eq!(s.hold_potential.to_le_bytes(), 0.25f64.to_le_bytes());
}

#[test]
fn pins_come_in_the_declared_order() {
    let m = Bodies::all();
    let names = |body: &str| {
        let view = View { shape: m.shape(body) };
        let continuous = view.continuous_pin_names().iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let discrete = view.discrete_pin_names().iter().map(|s| s.to_string()).collect::<Vec<_>>();
        (continuous, discrete)
    };
    let pair = |continuous: &[&str], discrete: &[&str]| (continuous.iter().map(|s| s.to_string()).collect::<Vec<_>>(), discrete.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(names("Resistor"), pair(&["p", "n"], &["r", "check:r"]));
    assert_eq!(names("Capacitor"), pair(&["p", "n"], &["c", "check:c"]));
    assert_eq!(names("Vsource"), pair(&["p", "n", "b0.flow"], &["dc", "ac"]));
    assert_eq!(names("Isource"), pair(&["p", "n"], &["dc", "ac"]));
    assert_eq!(names("Diode"), pair(&["a", "k"], &["is", "n", "cj0", "temperature", "temperature_given", "check:is", "check:n", "check:cj0", "prepared:values"]));

    let diode = m.shape("Diode");
    let discrete = |i: usize| diode.discrete_pins.get(i).copied().unwrap();
    // params: discrete parameters of F64 with their defaults
    for (i, default) in [(0, 1e-14), (1, 1.0), (2, 0.0)] {
        let p = discrete(i);
        assert_eq!((p.linkage.linkage_kind, p.layout.size), (linkage_kind::PARAMETER, 8));
        assert_eq!(p.present & Cells::INITIAL, Cells::INITIAL);
        assert_eq!(p.initial_value.as_slice(), f64::to_le_bytes(default));
    }
    // ports: continuous with the Electrical tolerances
    for i in [0, 1] {
        let p = diode.continuous_pins.get(i).copied().unwrap();
        assert_eq!(p.linkage.linkage_kind, linkage_kind::PORT);
        assert_eq!(p.present & (Cells::POTENTIAL | Cells::FLOW), Cells::POTENTIAL | Cells::FLOW);
        assert_eq!([p.potential_tolerance, p.flow_tolerance], [1e-6, 1e-12]);
        assert_eq!(p.present & Cells::HOLD, 0);
    }
    let t = discrete(3);
    assert_eq!((t.linkage.linkage_kind, t.layout.size), (linkage_kind::TEMPERATURE, 8));

    // a param with no default has no initial value
    let r = m.shape("Resistor").discrete_pins.get(0).copied().unwrap();
    assert_eq!((r.linkage.linkage_kind, r.present & Cells::INITIAL), (linkage_kind::PARAMETER, 0));
    assert!(r.initial_value.is_empty());

    // the private flow pin of a potential branch
    let f = m.shape("Vsource").continuous_pins.get(2).copied().unwrap();
    assert_eq!(f.linkage.linkage_kind, linkage_kind::PRIVATE);
}

#[test]
fn a_flow_branch_declares_flow_and_ddt_terms() {
    let m = Bodies::all();
    let terms = |body: &str| View { shape: m.shape(body) }.terms();
    let t = |name: &str, o: u32, p: &str, n: &str| (name.to_string(), o, p.to_string(), n.to_string());
    assert_eq!(terms("Resistor"), [t("b0.flow", term_operator::DIRECT, "p", "n")]);
    assert_eq!(terms("Capacitor"), [t("b0.charge", term_operator::TIME_DERIVATIVE, "p", "n")]);
    assert_eq!(terms("Isource"), [t("b0.flow", term_operator::DIRECT, "p", "n")]);
    assert_eq!(terms("Diode"), [t("b0.flow", term_operator::DIRECT, "a", "k"), t("b0.charge", term_operator::TIME_DERIVATIVE, "a", "k")]);
}

#[test]
fn a_potential_branch_declares_its_pin_and_two_terms() {
    let m = Bodies::all();
    let view = View { shape: m.shape("Vsource") };
    let t = |name: &str, p: &str, n: &str| (name.to_string(), term_operator::DIRECT, p.to_string(), n.to_string());
    assert_eq!(view.terms(), [t("b0.flow", "p", "n"), t("b0.eq", "b0.flow", "GROUND")]);
}

#[test]
fn sites_declare_limit_and_stimulus_inputs() {
    let m = Bodies::all();
    let limits = |body: &str| View { shape: m.shape(body) }.limit_names().iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let sources = |body: &str| View { shape: m.shape(body) }.small_signal_sources();
    assert_eq!((limits("Diode"), sources("Diode")), (vec!["vd".to_string()], vec![]));
    assert_eq!((limits("Vsource"), sources("Vsource")), (vec![], vec![("ac".to_string(), small_signal_source_kind::STIMULUS)]));
    assert_eq!((limits("Isource"), sources("Isource")), (vec![], vec![("ac".to_string(), small_signal_source_kind::STIMULUS)]));
    assert_eq!((limits("Resistor"), sources("Resistor")), (vec![], vec![]));
    assert_eq!((limits("Capacitor"), sources("Capacitor")), (vec![], vec![]));
}

#[test]
fn a_block_without_contributions_gives_no_term() {
    let quiet = Bodies::of(&HandCircuits::quiet());
    let shape = quiet.shape("Quiet");
    assert_eq!((shape.terms.len(), shape.functions.len(), shape.limits.len() + shape.small_signal_sources.len()), (0, 0, 0));
}

#[test]
fn a_held_node_without_analog_is_ports_only() {
    let ir = HandCircuits::rc_held();
    let held = Bodies::of(&ir);
    assert!(ir.top().body().analog().is_none());
    let shape = held.shape("RcHeld");
    assert_eq!((shape.continuous_pins.len(), shape.discrete_pins.len(), shape.event_pins.len()), (2, 0, 0));
    assert!(shape.continuous_pins.iter().all(|p| p.linkage.linkage_kind == linkage_kind::PORT));
    let inputs = shape.limits.len() + shape.small_signal_sources.len();
    assert_eq!((shape.terms.len(), inputs, shape.functions.len(), shape.reactions.len()), (0, 0, 0, 0));
    // a top with no held node and no analog block has nothing to run (the supplier of modules gives it none)
    let ir = HandCircuits::divider();
    let top = ir.top().body();
    assert!(top.analog().is_none() && top.nodes().iter().all(|node| node.initial_value.is_none()));
}

/// Reads, writes and partials written short, and the presence bits of a pin.
struct Cells;

impl Cells {
    /// The presence bit of a continuous pin's hold potential.
    const HOLD: u32 = 1;
    /// The presence bit of a continuous pin's potential tolerance.
    const POTENTIAL: u32 = 2;
    /// The presence bit of a continuous pin's flow tolerance.
    const FLOW: u32 = 4;
    /// The presence bit of a discrete pin's initial value.
    const INITIAL: u32 = 1;

    /// A read of aspect `aspect` at `index`.
    fn read(aspect: u32, index: u32) -> RawRead {
        RawRead { aspect, index, element: 0 }
    }

    /// The value of a continuous pin.
    fn continuous(i: u32) -> RawRead {
        Cells::read(aspect::CONTINUOUS_PIN_VALUE, i)
    }

    /// The value of a discrete pin.
    fn discrete(i: u32) -> RawRead {
        Cells::read(aspect::DISCRETE_PIN_VALUE, i)
    }

    /// A value of the call environment.
    fn ambient(aspect: u32) -> RawRead {
        Cells::read(aspect, 0)
    }

    /// A write of aspect `aspect` at `index`.
    fn write(aspect: u32, index: u32) -> RawWrite {
        RawWrite { aspect, index }
    }

    /// The partial of write `write` against read `read`, both at offset 0.
    fn partial(write: u32, read: u32) -> RawPartial {
        RawPartial { write, write_offset: 0, read, read_offset: 0 }
    }

    /// Every shape these tests plan: the five devices and the two edge-case shapes.
    fn every_shape<'s>(m: &'s Bodies, quiet: &'s Bodies, held: &'s Bodies) -> Vec<(String, &'s RawShape<'s>)> {
        let mut shapes: Vec<(String, &RawShape<'_>)> = ["Resistor", "Capacitor", "Vsource", "Isource", "Diode"].iter().map(|n| (n.to_string(), m.shape(n))).collect();
        shapes.push(("Quiet".into(), quiet.shape("Quiet")));
        shapes.push(("RcHeld".into(), held.shape("RcHeld")));
        shapes
    }
}

#[test]
fn one_function_per_site_and_one_for_terms() {
    let m = Bodies::all();
    let names = |body: &str| View { shape: m.shape(body) }.function_names().iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(names("Diode"), ["limit:vd", "terms", "check:is", "check:n", "check:cj0", "prepared:values"]);
    assert_eq!(names("Vsource"), ["stim:0", "terms"]);
    assert_eq!(names("Isource"), ["stim:0", "terms"]);
    assert_eq!(names("Resistor"), ["terms", "check:r"]);
    assert_eq!(names("Capacitor"), ["terms", "check:c"]);
    // what each writes
    let diode = View { shape: m.shape("Diode") };
    assert_eq!(diode.function("limit:vd").1, [Cells::write(aspect::LIMIT_PROPOSED, 0), Cells::write(aspect::LIMIT_VALUE, 0)]);
    assert_eq!(diode.function("terms").1, [Cells::write(aspect::TERM_VALUE, 0), Cells::write(aspect::TERM_VALUE, 1)]);
    let vsource = View { shape: m.shape("Vsource") };
    assert_eq!(vsource.function("stim:0").1, [Cells::write(aspect::SMALL_SIGNAL_SOURCE_STRENGTH, 0)], "the strength, real and imaginary parts");
    assert_eq!(vsource.function("terms").1, [Cells::write(aspect::TERM_VALUE, 0), Cells::write(aspect::TERM_VALUE, 1)]);
}

#[test]
fn reads_and_partials_are_the_dependency_sets() {
    let m = Bodies::all();
    // Diode continuous pins: a=0 k=1; discrete pins: is=0 n=1 cj0=2 temperature=3 temperature_given=4, the pin of `nvt` and `vcrit`, which read those
    // alone, prepared:values=8; limit vd=0.
    let diode = View { shape: m.shape("Diode") };
    let (reads, _, partials) = diode.function("limit:vd");
    assert_eq!(
        reads,
        [
            Cells::continuous(0),
            Cells::continuous(1),
            Cells::discrete(0),
            Cells::discrete(1),
            Cells::discrete(3),
            Cells::discrete(4),
            Cells::discrete(8),
            Cells::read(aspect::LIMIT_PREVIOUS, 0),
            Cells::read(aspect::LIMIT_AGE, 0),
            Cells::ambient(aspect::EQUILIBRIUM),
        ]
    );
    assert_eq!(partials, [Cells::partial(0, 0), Cells::partial(0, 1)], "the proposed value against a and k");
    let (reads, _, partials) = diode.function("terms");
    assert_eq!(
        reads,
        [
            Cells::read(aspect::LIMIT_VALUE, 0),
            Cells::discrete(0),
            Cells::discrete(1),
            Cells::discrete(2),
            Cells::discrete(3),
            Cells::discrete(4),
            Cells::ambient(aspect::MINIMUM_CONDUCTANCE),
            Cells::discrete(8),
        ]
    );
    assert_eq!(partials, [Cells::partial(0, 0), Cells::partial(1, 0)], "flow and charge against vd");

    // Resistor continuous pins: p=0 n=1; discrete pins: r=0. No partial against the param.
    let (reads, _, partials) = View { shape: m.shape("Resistor") }.function("terms");
    assert_eq!(reads, [Cells::continuous(0), Cells::continuous(1), Cells::discrete(0)]);
    assert_eq!(partials, [Cells::partial(0, 0), Cells::partial(0, 1)]);

    // Capacitor continuous pins: p=0 n=1; discrete pins: c=0.
    let (reads, _, partials) = View { shape: m.shape("Capacitor") }.function("terms");
    assert_eq!(reads, [Cells::continuous(0), Cells::continuous(1), Cells::discrete(0)]);
    assert_eq!(partials, [Cells::partial(0, 0), Cells::partial(0, 1)]);

    // Vsource continuous pins: p=0 n=1 b0.flow=2; discrete pins: dc=0 ac=1; source ac=0. The stimulus reads its
    // magnitude.
    let vsource = View { shape: m.shape("Vsource") };
    let (reads, _, partials) = vsource.function("stim:0");
    assert_eq!(reads, [Cells::discrete(1)]);
    assert!(partials.is_empty());
    let (reads, _, partials) = vsource.function("terms");
    assert_eq!(
        reads,
        [
            Cells::continuous(0),
            Cells::continuous(1),
            Cells::continuous(2),
            Cells::read(aspect::SMALL_SIGNAL_SOURCE_VALUE, 0),
            Cells::discrete(0),
            Cells::discrete(1),
            Cells::ambient(aspect::SOURCE_SCALE),
        ]
    );
    // b0.flow against the private pin; b0.eq against p, n and the stimulus
    assert_eq!(partials, [Cells::partial(0, 2), Cells::partial(1, 0), Cells::partial(1, 1), Cells::partial(1, 3)]);

    // Isource continuous pins: p=0 n=1; discrete pins: dc=0 ac=1: its flow term reads no pin.
    let (reads, _, partials) = View { shape: m.shape("Isource") }.function("terms");
    assert_eq!(reads, [Cells::read(aspect::SMALL_SIGNAL_SOURCE_VALUE, 0), Cells::discrete(0), Cells::discrete(1), Cells::ambient(aspect::SOURCE_SCALE)]);
    assert_eq!(partials, [Cells::partial(0, 0)]);
}

#[test]
fn every_entry_carries_its_origin() {
    let m = Bodies::all();
    let diode = m.shape("Diode");
    let continuous: Vec<&str> = diode.continuous_pins.iter().map(|p| p.origin.as_str()).collect();
    assert_eq!(continuous, ["devices.msl:31:18", "devices.msl:31:33"]);
    let discrete: Vec<&str> = diode.discrete_pins.iter().map(|p| p.origin.as_str()).collect();
    assert_eq!(discrete, ["devices.msl:32:5", "devices.msl:33:5", "devices.msl:34:5", "devices.msl:31:1", "devices.msl:31:1", "devices.msl:32:5", "devices.msl:33:5", "devices.msl:34:5", "devices.msl:31:1"]);
    let terms: Vec<&str> = diode.terms.iter().map(|t| t.origin.as_str()).collect();
    assert_eq!(terms, ["devices.msl:41:17", "devices.msl:41:17"], "the contribution that writes the branch");
    assert_eq!(diode.limits.get(0).unwrap().origin.as_str(), "devices.msl:39:17", "the site");
    let functions: Vec<&str> = diode.functions.iter().map(|f| f.origin.as_str()).collect();
    assert_eq!(
        functions,
        ["devices.msl:39:17", "devices.msl:31:1", "devices.msl:32:5", "devices.msl:33:5", "devices.msl:34:5", "devices.msl:31:1"],
        "the site, the body, then each param with a where, and the body for the prepared values"
    );

    let vsource = m.shape("Vsource");
    assert_eq!(vsource.continuous_pins.get(2).unwrap().origin.as_str(), "devices.msl:21:30", "the private pin: its contribution");
    assert_eq!(vsource.small_signal_sources.get(0).unwrap().origin.as_str(), "devices.msl:21:62");
    assert_eq!(vsource.functions.get(0).unwrap().origin.as_str(), "devices.msl:21:62");

    // nothing is left without an origin
    let (quiet, held) = (Bodies::of(&HandCircuits::quiet()), Bodies::of(&HandCircuits::rc_held()));
    for (name, shape) in Cells::every_shape(&m, &quiet, &held) {
        let origins = shape
            .continuous_pins
            .iter()
            .map(|p| p.origin)
            .chain(shape.discrete_pins.iter().map(|p| p.origin))
            .chain(shape.event_pins.iter().map(|p| p.origin))
            .chain(shape.terms.iter().map(|t| t.origin))
            .chain(shape.limits.iter().map(|x| x.origin))
            .chain(shape.small_signal_sources.iter().map(|x| x.origin))
            .chain(shape.functions.iter().map(|f| f.origin));
        for o in origins {
            assert!(!o.as_str().is_empty(), "{name}: an entry without an origin");
        }
    }
}

#[test]
fn every_core_shape_validates() {
    let (m, quiet) = (Bodies::all(), Bodies::of(&HandCircuits::quiet()));
    let held = Bodies::of(&HandCircuits::rc_held());
    let shapes = Cells::every_shape(&m, &quiet, &held);
    assert_eq!(shapes.len(), 7);
    for (name, shape) in shapes {
        assert_eq!(Validator::check(shape), Ok(()), "{name}");
    }
}

#[test]
fn no_function_writes_a_limit_and_a_term() {
    let (m, quiet) = (Bodies::all(), Bodies::of(&HandCircuits::quiet()));
    let held = Bodies::of(&HandCircuits::rc_held());
    let mut limit_writers = 0;
    for (name, shape) in Cells::every_shape(&m, &quiet, &held) {
        for f in shape.functions.iter() {
            let limit = f.writes.iter().any(|w| matches!(w.aspect, aspect::LIMIT_PROPOSED | aspect::LIMIT_VALUE));
            let term = f.writes.iter().any(|w| matches!(w.aspect, aspect::TERM_VALUE | aspect::TERM_DELAY));
            assert!(!(limit && term), "{name}: function {} writes a limit and a term", f.name.as_str());
            limit_writers += usize::from(limit);
        }
    }
    assert_eq!(limit_writers, 1, "the diode's limit function is among those checked");
}
