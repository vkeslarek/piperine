//! The operating point of a circuit of devices through the protocol (ABI §10): a comparator, a flip-flop and a DAC closed in a loop
//! settle at the consistent point with `SETTLE` fired once; the same loop
//! wired as an oscillator fails with `E0506` naming its nets; the session
//! globals hold the session's values inside a device.

use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::mixed_design;
use piperine_device_fixtures::solver_devices::parity_baseline::ThresholdComparator;
use piperine_device_fixtures::solver_devices::session_values::GivenBySession;
use piperine_device_fixtures::digital;
use piperine_abi::layout::{HIGH, LOW};
use piperine_solver::prelude::NetKey;
use piperine_solver::device_authoring::{AnalogReference, BindBound, ParamValue, BindPort};
use piperine_solver::prelude::{CircuitBuilder, CircuitInstance, AnalysisContext, Tolerances};

#[test]
fn a_mixed_loop_settles_at_its_operating_point() {
    // `code = not q` settles to HIGH before the first solve (§16 step 2), so round 1 solves `a` = 1 V.
    // No `cross` fires there (§16 O1): the comparator takes its level from its `START` reaction
    // (`cross(e) || (init() && e > 0.0)`), goes HIGH, its edge clocks code (HIGH) into q, and the
    // inverter makes code LOW. Round 2: `a` = 0 V crosses back, the comparator goes LOW (a falling
    // edge: q holds). Nothing an analog function reads changes: settled.
    let (b, a, r) = LoopOperatingPoint::mixed_loop("q");
    let mut circuit = b.build().expect("build");
    let op = circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the loop settles");

    assert!(op.get_node(&CircuitBuilding::node_id(&a)).unwrap().abs() < 1e-12, "v(a) = {:?}", op.get_node(&CircuitBuilding::node_id(&a)));
    assert!((op.get_node(&CircuitBuilding::node_id(&r)).unwrap() - 0.5).abs() < 1e-12);
    let bound = circuit.bound();
    assert_eq!(LoopOperatingPoint::bytes_of(bound, "q"), HIGH.to_vec(), "q");
    assert_eq!(LoopOperatingPoint::bytes_of(bound, "code"), LOW.to_vec(), "code = not q");
    assert_eq!(LoopOperatingPoint::bytes_of(bound, "cmp"), LOW.to_vec(), "v(a) < v(r)");
    assert_eq!(mixed_design::ReactionCounts::of("comparator"), 2, "up at START, down in round 2");
    assert_eq!(mixed_design::ReactionCounts::of("dff"), 1, "one rising edge");
    assert_eq!(mixed_design::ReactionCounts::of("settle"), 1, "SETTLE fires once");
}

#[test]
fn operating_point_rounds_beyond_the_bound_are_e0506() {
    // The inverter reads the comparator instead of the flip-flop: every round
    // flips the code and `a` crosses the reference again.
    let (b, _, _) = LoopOperatingPoint::mixed_loop("cmp");
    let mut circuit = b.build().expect("build");
    let err = circuit.dc(AnalysisContext::default()).expect("dc").solve().expect_err("an oscillator does not settle");
    let text = format!("{err}");
    assert!(text.contains("E0506"), "{text}");
    assert!(text.contains("20 rounds"), "{text}");
    assert!(text.contains("code"), "the net still changing is named: {text}");
    assert_eq!(mixed_design::ReactionCounts::of("settle"), 0, "no SETTLE without an operating point");
}

#[test]
fn globals_hold_the_session_values() {
    let mut b = CircuitBuilder::new("globals");
    let gnd = b.ground();
    let n = b.node("n");
    CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &n, &gnd);
    CircuitBuilding::add_resistor(&mut b, "r1", 1e3, &n, &gnd);
    b.resolution(1e-12);
    b.session_param("vdd", ParamValue::Real(1.8));
    b.device(mixed_design::Globals::module(), "probe", &[], &[]);
    let mut circuit = b.build().expect("build");
    circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("dc");

    let bound = circuit.bound();
    let read = |name: &str| -> f64 {
        let bytes = bound.analog.var("probe", name).unwrap_or_else(|| panic!("VAR {name}"));
        f64::from_le_bytes(bytes[..8].try_into().unwrap())
    };
    let temperature = piperine_solver::device_authoring::Tolerances::default().temperature;
    assert_eq!(read("temp"), temperature, "TEMPERATURE");
    assert_eq!(read("res"), 1e-12, "RESOLUTION");
    assert_eq!(read("dc"), 1.0, "DC holds HIGH in an operating point");
    assert_eq!(read("vdd"), 1.8, "the NAMED global holds the session parameter");
}

/// The mixed loop whose operating point is read.
struct LoopOperatingPoint;

impl LoopOperatingPoint {
    /// The net helper `net`.
    fn net(name: &str) -> BindPort {
        BindPort::Net(name.to_string())
    }

    /// The bytes of helper `bytes_of`.
    fn bytes_of(bound: &BindBound, name: &str) -> Vec<u8> {
        let id = bound.names.nets[&NetKey::Wire(name.to_string())];
        bound.digital.read(id).to_vec()
    }

    /// The DAC drives `a` from `code`, the comparator compares `a` with 0.5 V,
    /// the potential of the reference node `r`, and drives `cmp`; `code` comes from `code_from` through the
    /// inverter. The flip-flop is clocked by `cmp` and samples `code` into `q`.
    fn mixed_loop(code_from: &str) -> (CircuitBuilder, AnalogReference, AnalogReference) {
        let mut b = CircuitBuilder::new("mixed loop");
        let gnd = b.ground();
        let a = b.node("a");
        let r = b.node("r");
        CircuitBuilding::add_voltage_source(&mut b, "vr", 0.5, &r, &gnd);
        b.device(mixed_design::BitDigitalToAnalog::module(), "dac", &[("vref", ParamValue::Real(1.0))], &[LoopOperatingPoint::net("code"), BindPort::Node(a.clone())]);
        b.device(ThresholdComparator::module(), "cmp", &[("threshold", ParamValue::Real(0.5))], &[BindPort::Node(a.clone()), LoopOperatingPoint::net("cmp")]);
        b.device(digital::DataFlipFlop::module(), "ff", &[], &[LoopOperatingPoint::net("cmp"), LoopOperatingPoint::net("code"), LoopOperatingPoint::net("q")]);
        b.device(digital::Inverter::module(), "inv", &[], &[LoopOperatingPoint::net(code_from), LoopOperatingPoint::net("code")]);
        b.device(mixed_design::SettleCount::module(), "settle", &[], &[]);
        (b, a, r)
    }
}

/// The circuits that ask what the session gave.
struct SessionProbe;

impl SessionProbe {
    /// A circuit of a source over a resistor and the device, the session parameter `set` given as 0.
    fn circuit() -> CircuitInstance {
        let mut b = CircuitBuilder::new("given by the session");
        let gnd = b.ground();
        let n = b.node("n");
        CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &n, &gnd);
        CircuitBuilding::add_resistor(&mut b, "r1", 1e3, &n, &gnd);
        b.session_param("set", ParamValue::Real(0.0));
        b.device(GivenBySession::module(), "probe", &[], &[]);
        b.build().expect("build")
    }

    /// The variables of the device after an operating point under `context`.
    fn after(circuit: &mut CircuitInstance, context: AnalysisContext) -> [f64; 5] {
        circuit.dc(context).expect("dc").solve().expect("dc");
        GivenBySession::VARIABLES.map(|name| {
            let bytes = circuit.bound().analog.var("probe", name).unwrap_or_else(|| panic!("the variable {name}"));
            f64::from_le_bytes(bytes[..8].try_into().expect("eight bytes"))
        })
    }
}

#[test]
fn the_temperature_is_given_only_when_the_run_sets_it() {
    // ABI §5.3: the net says whether the run set the temperature, not which one: the run that gives the default temperature gave it
    let default = Tolerances::default().temperature;
    let mut circuit = SessionProbe::circuit();
    assert_eq!(SessionProbe::after(&mut circuit, AnalysisContext::default())[0], 0.0, "no one set the temperature");
    circuit.set_temperature(default);
    assert_eq!(SessionProbe::after(&mut circuit, AnalysisContext::default())[0], 1.0, "the host set it between two analyses");

    let mut circuit = SessionProbe::circuit();
    let mut context = AnalysisContext::default();
    context.tolerances.set_temperature(default);
    assert_eq!(SessionProbe::after(&mut circuit, context)[0], 1.0, "the run set it");
}

#[test]
fn a_session_parameter_says_whether_the_session_gave_it() {
    // ABI §5.3, §5.4: both read 0; `known` tells the 0 the session gave from the zero bytes of an absent optional parameter
    let [_, set, set_known, unset, unset_known] = SessionProbe::after(&mut SessionProbe::circuit(), AnalysisContext::default());
    assert_eq!((set, set_known), (0.0, 1.0), "the session gave 0");
    assert_eq!((unset, unset_known), (0.0, 0.0), "the session gave nothing");
}
