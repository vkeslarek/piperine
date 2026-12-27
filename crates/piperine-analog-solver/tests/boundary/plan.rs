//! The analog half of bind: `AnalogPlan::bind` takes analog functions only (F2), resolves term
//! targets to rows (a `GROUND` side has none), names the entry of a broken
//! rule, and builds the matrix pattern as terms × partials, through a
//! `LIMIT`'s `PROPOSED` partials (C13). It also holds the fixture devices to
//! the contract: every shape validates and every declared partial agrees with
//! the finite-difference verifier of ABI §7.4.

use piperine_device_fixtures::analog::{FixtureModules};
use piperine_device_fixtures::assembly::{Circuits, AssemblySolves};
use std::collections::HashSet;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::FunctionIndex;
use piperine_abi::shape::index::ContinuousPinIndex;
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, CrossingSpecification, EventPinSpecification, FunctionSpecification, LimitSpecification, Linkage,
    OperatingPointVariableSpecification, SmallSignalSourceKind, SmallSignalSourceSpecification, TermEnd, TermOperator, TermSpecification, Write,
};
use piperine_device_fixtures::examples::ShapeParts;
use std::sync::OnceLock;
use piperine_abi::validate::{Rule, Validator};
use piperine_abi::verify::VerifyVerdict;
use piperine_analog_solver::device::AnalogBinding::{Discrete, Ground};
use piperine_analog_solver::device::{AnalogPlan, Assembly};
use piperine_analog_solver::netlist::AnalogReference;

#[test]
fn the_pattern_is_terms_times_partials() {
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(4, &[]);
    // The diode reaches its pins only through the limit's PROPOSED partials.
    let diode = Circuits::instance(
        "d1",
        m.diode,
        vec![Circuits::at(&n[0]), Circuits::at(&n[1])],
        vec![Discrete(0), Discrete(1), Discrete(2), Discrete(3)],
    );
    let plan = AnalogPlan::bind(vec![diode], &mut net).expect("bind");
    let (a, k) = (PlanCircuits::index(&n[0]), PlanCircuits::index(&n[1]));
    let want = HashSet::from([(a, a), (a, k), (k, a), (k, k)]);
    assert_eq!(PlanCircuits::positions(&plan), want);
    let mut assembly = Assembly::new(plan);
    for (slot, value) in [(0, 1e-14), (1, 1.0), (2, 1e-12), (3, 300.15)] {
        assembly.set_discrete(slot, &Circuits::real_bytes(value));
    }
    for bias in [0.0, 0.3, 2.0] {
        let stamps = assembly.assemble_dc(&[bias, 0.0, 0.0, 0.0], AssemblySolves::at_rest()).expect("assemble");
        assert_eq!(AssemblySolves::matrix_positions(&stamps), want, "the diode at bias {bias}");
        assembly.end_iteration();
    }

    // The cubic's partials vanish at zero bias; its positions are declared,
    // and an equilibrium solve stamps every one of them at any bias.
    let cubic = Circuits::instance("c1", m.cubic, vec![Circuits::at(&n[2]), Circuits::at(&n[3])], vec![Discrete(0)]);
    let plan = AnalogPlan::bind(vec![cubic], &mut net).expect("bind");
    let (p, q) = (PlanCircuits::index(&n[2]), PlanCircuits::index(&n[3]));
    let want = HashSet::from([(p, p), (p, q), (q, p), (q, q)]);
    assert_eq!(PlanCircuits::positions(&plan), want);
    let mut assembly = Assembly::new(plan);
    assembly.set_discrete(0, &Circuits::real_bytes(2.0));
    for (bias, zero) in [(0.0, true), (0.5, false), (0.0, true)] {
        let stamps = assembly.assemble_dc(&[0.0, 0.0, bias, 0.0], AssemblySolves::at_rest()).expect("assemble");
        assert_eq!(AssemblySolves::matrix_positions(&stamps), want, "at bias {bias}");
        let (a, _) = AssemblySolves::dense(&stamps, 4);
        assert_eq!(a[p][p] == 0.0, zero, "the partial at bias {bias} is {}", a[p][p]);
    }
}

#[test]
fn a_discrete_function_is_not_taken() {
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(2, &[]);
    let ff = Circuits::instance("ff", m.flip_flop, vec![], vec![Discrete(0), Discrete(1), Discrete(2)]);
    let cmp = Circuits::instance("cmp", m.comparator, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(2)]);
    let diode = Circuits::instance("d1", m.diode, vec![Circuits::at(&n[0]), Ground], vec![Discrete(3), Discrete(4), Discrete(5), Discrete(6)]);
    let plan = AnalogPlan::bind(vec![ff, cmp, diode], &mut net).expect("bind");
    assert_eq!(plan.instances(), 3);
    assert_eq!(plan.path(0), "ff");
    assert!(plan.analog_functions(0).is_empty(), "the flip-flop's edge function writes an event pin");
    assert_eq!(plan.analog_functions(1), vec![0], "the comparator's function writes watches");
    assert_eq!(plan.analog_functions(2), vec![0, 1, 2, 3, 4]);
    assert!(plan.pattern().iter().all(|(r, _)| r.index() == n[0].index()), "only the diode's anode row");
}

#[test]
fn a_term_to_ground_has_one_row() {
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(1, &["dac.f"]);
    let (out, f) = (PlanCircuits::index(&n[0]), PlanCircuits::index(&n[1]));
    let dac = Circuits::instance("dac", m.digital_to_analog, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0), Discrete(1)]);
    let plan = AnalogPlan::bind(vec![dac], &mut net).expect("bind");
    // T0 FLOW {out, GROUND} ← f;  T1 FLOW {f, GROUND} ← out (and ← vref, a param).
    assert_eq!(PlanCircuits::positions(&plan), HashSet::from([(out, f), (f, out)]));

    // A resistor to ground: its rows are the anode's alone.
    let r = Circuits::instance("r1", m.resistor, vec![Circuits::at(&n[0]), Ground], vec![Discrete(0)]);
    let plan = AnalogPlan::bind(vec![r], &mut net).expect("bind");
    assert_eq!(PlanCircuits::positions(&plan), HashSet::from([(out, out)]));
}

#[test]
fn an_analog_bind_error_names_its_entry() {
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(1, &[]);
    // A term target bound to a discrete net.
    let r = Circuits::instance("top.r1", m.resistor, vec![Discrete(1), Circuits::at(&n[0])], vec![Discrete(0)]);
    let err = AnalogPlan::bind(vec![r], &mut net).expect_err("p is continuous").to_string();
    for part in ["top.r1", "term `i`", "ABI §11", "plus is pin `p`", "Discrete(1)"] {
        assert!(err.contains(part), "`{err}` does not name {part}");
    }

    // A limit written with a term and no OWNS_LIMIT_CORRECTION (ABI §10, V9): the caller refuses the device type's default
    // shape before it creates anything, so no instance of it reaches the bind.
    let err = DeviceHandle::create(m.bad_limit, &[]).expect_err("V9").to_string();
    for part in ["BadLimit", "functions `both`", "fixture:bad_limit:fn0", "OWNS_LIMIT_CORRECTION"] {
        assert!(err.contains(part), "`{err}` does not name {part}");
    }
}

#[test]
fn every_fixture_shape_is_valid() {
    let m = FixtureModules::all();
    for (name, module) in PlanCircuits::valid(&m) {
        let h = DeviceHandle::create(module, &[]).unwrap_or_else(|e| panic!("create {name}: {e}"));
        Validator::check(h.shape()).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    assert_eq!(Validator::check(m.bad_limit.default_shape()).expect_err("A3").rule, Rule::LimitCorrection);
}

#[test]
fn every_fixture_function_passes_the_partials_verifier() {
    let m = FixtureModules::all();
    let t = 300.15;
    // (fixture, function, the bytes of each read cell): points where no limit is active.
    let points: Vec<(&str, &'static RawDeviceType, u32, Vec<Vec<u8>>)> = vec![
        ("resistor", m.resistor, 0, vec![PlanCircuits::real_bytes(1.2), PlanCircuits::real_bytes(0.3), PlanCircuits::real_bytes(1e3)]),
        ("diode limit", m.diode, 0, vec![PlanCircuits::real_bytes(0.6), PlanCircuits::real_bytes(0.0), PlanCircuits::real_bytes(1e-14), PlanCircuits::real_bytes(1.0), PlanCircuits::real_bytes(t), PlanCircuits::real_bytes(0.0), vec![0], vec![1]]),
        ("diode current", m.diode, 1, vec![PlanCircuits::real_bytes(0.6), PlanCircuits::real_bytes(1e-14), PlanCircuits::real_bytes(1.0), PlanCircuits::real_bytes(1e-12), PlanCircuits::real_bytes(t), PlanCircuits::real_bytes(0.0), PlanCircuits::real_bytes(0.0)]),
        ("diode shot", m.diode, 2, vec![PlanCircuits::real_bytes(0.6), PlanCircuits::real_bytes(1e-14), PlanCircuits::real_bytes(1.0), PlanCircuits::real_bytes(t)]),
        ("diode flicker", m.diode, 3, vec![PlanCircuits::real_bytes(0.6), PlanCircuits::real_bytes(1e-14), PlanCircuits::real_bytes(1.0), PlanCircuits::real_bytes(t), PlanCircuits::real_bytes(1e3)]),
        ("diode op", m.diode, 4, vec![PlanCircuits::real_bytes(0.6), PlanCircuits::real_bytes(1e-14), PlanCircuits::real_bytes(1.0), PlanCircuits::real_bytes(t)]),
        ("capacitor", m.capacitor, 0, vec![PlanCircuits::real_bytes(2.0), PlanCircuits::real_bytes(-0.5), PlanCircuits::real_bytes(1e-9)]),
        ("comparator", m.comparator, 0, vec![PlanCircuits::real_bytes(0.4), PlanCircuits::real_bytes(0.1)]),
        ("dac", m.digital_to_analog, 0, vec![vec![128, 1], PlanCircuits::real_bytes(0.7), PlanCircuits::real_bytes(1e-3), PlanCircuits::real_bytes(2.5)]),
        ("cubic", m.cubic, 0, vec![PlanCircuits::real_bytes(0.7), PlanCircuits::real_bytes(0.2), PlanCircuits::real_bytes(2.0)]),
        ("source", m.source, 0, vec![PlanCircuits::real_bytes(1e-3)]),
        ("counted", m.counted, 0, vec![PlanCircuits::real_bytes(1.2), PlanCircuits::real_bytes(0.3), PlanCircuits::real_bytes(1e3)]),
        ("probe", m.probe, 0, vec![PlanCircuits::real_bytes(0.3), PlanCircuits::real_bytes(1e-6), PlanCircuits::real_bytes(0.0), vec![1], PlanCircuits::real_bytes(1e-12), PlanCircuits::real_bytes(1.0)]),
        ("faulty", m.faulty, 0, vec![PlanCircuits::real_bytes(0.9), PlanCircuits::real_bytes(0.2), PlanCircuits::real_bytes(0.0)]),
        ("plain_diode", m.plain_diode, 0, vec![PlanCircuits::real_bytes(0.6), PlanCircuits::real_bytes(0.0), PlanCircuits::real_bytes(1e-14)]),
        ("vsource", m.voltage_source, 0, vec![PlanCircuits::real_bytes(3.0), PlanCircuits::real_bytes(1.0), PlanCircuits::real_bytes(2e-3), PlanCircuits::real_bytes(5.0), PlanCircuits::real_bytes(0.5)]),
        ("clamp limit", m.clamp, 0, vec![PlanCircuits::real_bytes(0.9), PlanCircuits::real_bytes(0.2), PlanCircuits::real_bytes(0.0)]),
        ("clamp i", m.clamp, 1, vec![PlanCircuits::real_bytes(0.4)]),
        ("owner", m.owner, 0, vec![PlanCircuits::real_bytes(0.9), PlanCircuits::real_bytes(0.2), PlanCircuits::real_bytes(0.0)]),
        ("reader", m.reader, 0, vec![PlanCircuits::real_bytes(0.4)]),
        ("tracker limit", m.tracker, 0, vec![PlanCircuits::real_bytes(0.9), PlanCircuits::real_bytes(0.2), PlanCircuits::real_bytes(0.5), vec![2], vec![0]]),
        ("tracker i", m.tracker, 1, vec![PlanCircuits::real_bytes(0.4)]),
        ("delay_line", m.delay_line, 0, vec![PlanCircuits::real_bytes(0.4), PlanCircuits::real_bytes(1e-9)]),
        ("trio", m.trio, 0, vec![PlanCircuits::real_bytes(0.4), PlanCircuits::real_bytes(0.5), PlanCircuits::real_bytes(0.6), PlanCircuits::real_bytes(2.0), PlanCircuits::real_bytes(3.0), PlanCircuits::real_bytes(4.0), PlanCircuits::real_bytes(1e-9)]),
        ("ac_vsource v", m.ac_voltage_source, 0, vec![PlanCircuits::real_bytes(3.0), PlanCircuits::real_bytes(1.0), PlanCircuits::real_bytes(2e-3), PlanCircuits::real_bytes(5.0), PlanCircuits::real_bytes(0.0)]),
        ("ac_vsource ac", m.ac_voltage_source, 1, vec![PlanCircuits::real_bytes(1.0), PlanCircuits::real_bytes(0.0)]),
        ("noisy", m.noisy, 0, vec![PlanCircuits::real_bytes(0.9), PlanCircuits::real_bytes(0.2), PlanCircuits::real_bytes(1e3), PlanCircuits::real_bytes(0.0)]),
        ("split shared", m.split, 0, vec![PlanCircuits::real_bytes(0.9), PlanCircuits::real_bytes(0.2), PlanCircuits::real_bytes(1e3), PlanCircuits::real_bytes(1.0), PlanCircuits::real_bytes(0.0), PlanCircuits::real_bytes(0.0)]),
        ("split apart", m.split, 0, vec![PlanCircuits::real_bytes(0.9), PlanCircuits::real_bytes(0.2), PlanCircuits::real_bytes(1e3), PlanCircuits::real_bytes(0.0), PlanCircuits::real_bytes(0.0), PlanCircuits::real_bytes(0.0)]),
        ("flicker", m.flicker, 0, vec![PlanCircuits::real_bytes(0.4), PlanCircuits::real_bytes(0.0)]),
        ("tracer", m.tracer, 0, vec![PlanCircuits::real_bytes(0.7)]),
    ];
    for (name, module, k, input) in points {
        let h = DeviceHandle::create(module, &[]).expect("create");
        let verdict = VerifyVerdict::of_partials(&h, k, &input, 1e-6).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(verdict, VerifyVerdict::Exact, "{name}");
    }
}

/// The circuits the plan tests build.
pub struct PlanCircuits;

impl PlanCircuits {
    /// The pattern as a set of `(row, column)` unknown indices.
    fn positions(plan: &AnalogPlan) -> HashSet<(usize, usize)> {
        let p = plan.pattern();
        let set: HashSet<_> = p.iter().map(|(r, c)| (r.index().expect("row"), c.index().expect("column"))).collect();
        assert_eq!(set.len(), p.len(), "the pattern lists each position once");
        set
    }

    /// The idx helper `idx`.
    fn index(r: &AnalogReference) -> usize {
        r.index().expect("an unknown")
    }

    /// The fixtures that must pass every rule (all but `bad_limit`).
    fn valid(m: &FixtureModules) -> [(&'static str, &'static RawDeviceType); 26] {
        [
            ("resistor", m.resistor),
            ("diode", m.diode),
            ("capacitor", m.capacitor),
            ("flip_flop", m.flip_flop),
            ("comparator", m.comparator),
            ("dac", m.digital_to_analog),
            ("cubic", m.cubic),
            ("source", m.source),
            ("counted", m.counted),
            ("probe", m.probe),
            ("faulty", m.faulty),
            ("plain_diode", m.plain_diode),
            ("vsource", m.voltage_source),
            ("clamp", m.clamp),
            ("owner", m.owner),
            ("reader", m.reader),
            ("tracker", m.tracker),
            ("delay_line", m.delay_line),
            ("trio", m.trio),
            ("ac_vsource", m.ac_voltage_source),
            ("noisy", m.noisy),
            ("split", m.split),
            ("flicker", m.flicker),
            ("capper", m.cap_watch_device),
            ("tracer", m.tracer),
            ("sample_hold", m.sample_hold),
        ]
    }

    /// The f helper `f`.
    fn real_bytes(v: f64) -> Vec<u8> {
        v.to_le_bytes().to_vec()
    }
}

/// A device whose two analog functions, `first` and `second`, both write one facet: which one `FACET` says, as the
/// constants of the type name it.
struct DoubleWriter<const FACET: usize>;

/// The facets a `DoubleWriter` writes twice.
struct Facet;

impl Facet {
    /// A limit's value.
    const LIMIT_VALUE: usize = 0;
    /// A limit's proposed value.
    const LIMIT_PROPOSED: usize = 1;
    /// A term's delay.
    const TERM_DELAY: usize = 2;
    /// A crossing's value.
    const CROSSING_VALUE: usize = 3;
    /// An operating-point variable.
    const VARIABLE: usize = 4;
    /// The strength of a small-signal source.
    const STRENGTH: usize = 5;
    /// How many facets there are.
    const COUNT: usize = 6;
}

impl<const FACET: usize> DoubleWriter<FACET> {
    /// A pin, the entry that holds the facet, and the functions `first` and `second`, each writing it.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let pin = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let (written, bytes) = Self::entry(&mut builder, pin);
        for name in ["first", "second"] {
            let mut function = FunctionSpecification::new(name);
            function.write_bytes(written, bytes);
            builder.function(function);
        }
        builder.freeze().expect("the double writer's shape is valid")
    }

    /// Adds the entry that holds the facet; the write of the facet and its length.
    fn entry(builder: &mut ShapeBuilder, pin: ContinuousPinIndex) -> (Write, u32) {
        match FACET {
            Facet::LIMIT_VALUE => (Write::limit_value(builder.limit(LimitSpecification::new("junction"))), 8),
            Facet::LIMIT_PROPOSED => (Write::limit_proposed(builder.limit(LimitSpecification::new("junction"))), 8),
            Facet::TERM_DELAY => {
                let line = builder.term(TermSpecification::new("line", TermOperator::Delay, TermEnd::Pin(pin), TermEnd::Ground));
                (Write::term_delay(line), 8)
            }
            Facet::CROSSING_VALUE => {
                let fired = builder.event_pin(EventPinSpecification::new("fired", Linkage::private()));
                (Write::crossing_value(builder.crossing(CrossingSpecification::new("edge", fired))), 8)
            }
            Facet::VARIABLE => {
                let held = builder.operating_point_variable(OperatingPointVariableSpecification::new("gm", &piperine_abi::layout::F64));
                (Write::operating_point_variable_value(held), 8)
            }
            _ => (Write::small_signal_source_strength(builder.small_signal_source(SmallSignalSourceSpecification::new("drive", SmallSignalSourceKind::Stimulus))), 16),
        }
    }

    /// Binds one instance of the device: the plan refuses it, naming `entry`, the `facet` and both functions.
    fn refused(entry: &str, facet: &str) {
        static MODULES: [OnceLock<RawDeviceType>; Facet::COUNT] = [const { OnceLock::new() }; Facet::COUNT];
        let module = ShapeParts::module_of::<Self>(&MODULES[FACET], "double_writer");
        let (mut net, n) = Circuits::netlist(1, &[]);
        let instance = Circuits::instance("top.double", module, vec![Circuits::at(&n[0])], vec![]);
        let err = AnalogPlan::bind(vec![instance], &mut net).expect_err("one writer per written facet").to_string();
        let said = format!("its {facet} is written by two functions, `first` and `second`");
        for part in ["top.double", entry, said.as_str()] {
            assert!(err.contains(part), "`{err}` does not name {part}");
        }
    }
}

impl<const FACET: usize> DeviceImplementation for DoubleWriter<FACET> {
    fn default_shape() -> &'static SharedShape {
        static SHAPES: [OnceLock<SharedShape>; Facet::COUNT] = [const { OnceLock::new() }; Facet::COUNT];
        ShapeParts::shape_of(&SHAPES[FACET], Self::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((DoubleWriter, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }
}

#[test]
fn a_limit_value_written_by_two_functions_is_refused_naming_both() {
    DoubleWriter::<{ Facet::LIMIT_VALUE }>::refused("limit `junction`", "value");
}

#[test]
fn a_limit_proposal_written_by_two_functions_is_refused_naming_both() {
    DoubleWriter::<{ Facet::LIMIT_PROPOSED }>::refused("limit `junction`", "proposed value");
}

#[test]
fn a_term_delay_written_by_two_functions_is_refused_naming_both() {
    DoubleWriter::<{ Facet::TERM_DELAY }>::refused("term `line`", "delay");
}

#[test]
fn a_crossing_value_written_by_two_functions_is_refused_naming_both() {
    DoubleWriter::<{ Facet::CROSSING_VALUE }>::refused("crossing `edge`", "value");
}

#[test]
fn an_operating_point_variable_written_by_two_functions_is_refused_naming_both() {
    DoubleWriter::<{ Facet::VARIABLE }>::refused("operating-point variable `gm`", "value");
}

#[test]
fn a_strength_written_by_two_functions_is_refused_naming_both() {
    DoubleWriter::<{ Facet::STRENGTH }>::refused("small-signal source `drive`", "strength");
}

#[test]
fn a_step_bound_that_is_not_finite_and_positive_fails_naming_its_function() {
    // ABI §13: E0509 names the instance, the function that wrote the bound and its origin.
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(1, &[]);
    let c = Circuits::instance("top.cap", m.cap_watch_device, vec![Circuits::at(&n[0])], vec![Discrete(0), Discrete(1)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![c], &mut net).expect("bind"));
    assembly.set_discrete(0, &Circuits::real_bytes(2e-6));
    assembly.set_discrete(1, &Circuits::real_bytes(-1e-9));
    let err = assembly.accept(&[0.5], AssemblySolves::at_rest()).expect_err("a negative cap").to_string();
    for part in ["E0509", "top.cap", "function `caps`", "fixture:"] {
        assert!(err.contains(part), "`{err}` does not name {part}");
    }
}
