//! Host writes to device params (ABI Annex D, §5.2, §9.3, §9.4):
//! a false `check` refuses a `set`; a `RESHAPE` is refused inside a transient
//! and re-creates and re-binds the instance between analyses; a scheduled
//! write is a landing followed by a step of 1e-3 of the last; a `STRUCTURAL`
//! param cannot change during a run. A circuit bound again keeps what the host
//! said before: the run's temperature, the nets it wrote, a held node.

use piperine_device_fixtures::circuit;
use piperine_device_fixtures::solver_devices::host_set::{CheckedResistor, Collapsible, GatedInverter};
use piperine_device_fixtures::solver_devices::temperature::Thermal;
use piperine_device_fixtures::digital::Inverter;
use piperine_device_fixtures::circuits::CircuitBuilding;

use piperine_abi::raw::RawDeviceType;
use piperine_digital_solver::net::DigitalNetId;
use piperine_solver::device_authoring::{AnalogReference, ParamValue, BindPort, IntrospectValue};
use piperine_solver::prelude::{CircuitBuilder, CircuitInstance, AnalysisContext, Tolerances, TransientAnalysisOptions};

#[test]
fn a_false_check_refuses_a_set() {
    let (mut circuit, mid) = DividerSession::divider(CheckedResistor::module());
    assert!((DividerSession::middle_voltage(&mut circuit, &mid) - 0.5).abs() < 1e-12);

    let err = circuit.set("x", "r", ParamValue::Real(-5.0)).expect_err("r > 0 is false").to_string();
    assert!(err.contains("x.ok"), "the check is named: {err}");
    assert!((DividerSession::middle_voltage(&mut circuit, &mid) - 0.5).abs() < 1e-12, "the next solve uses the old value");

    circuit.set("x", "r", ParamValue::Real(3.0e3)).expect("r > 0 holds");
    assert!((DividerSession::middle_voltage(&mut circuit, &mid) - 0.75).abs() < 1e-12, "an accepted write is read");
}

#[test]
fn a_refused_host_write_names_the_instance_and_the_where_condition() {
    let (mut circuit, _mid) = DividerSession::divider(CheckedResistor::module());
    let err = circuit.set("x", "r", ParamValue::Real(-5.0)).expect_err("r > 0 is false").to_string();
    assert!(err.contains("`x.r`"), "the instance and the parameter are named: {err}");
    assert!(err.contains("where condition x.ok"), "the where condition is named as one: {err}");
}

#[test]
fn reshape_is_refused_in_a_transient_and_rebinds_between_analyses() {
    let (mut circuit, mid) = DividerSession::divider(Collapsible::module());
    circuit.set("r1", "r", ParamValue::Real(3.0e3)).expect("a plain write");
    let unknowns = circuit.netlist().all_references().len();
    assert!((DividerSession::middle_voltage(&mut circuit, &mid) - 0.25).abs() < 1e-12);

    // Inside a transient the write is refused, and nothing changed.
    {
        let mut solver =
            circuit.transient(TransientAnalysisOptions::new(1.0e-3, 1.0e-5), AnalysisContext::default()).expect("tran");
        solver.schedule_set(5.0e-4, "x", "r", IntrospectValue::Real(50.0));
        let err = solver.solve().expect_err("RESHAPE inside a transient").to_string();
        assert!(err.contains("another shape"), "{err}");
    }
    assert_eq!(circuit.netlist().all_references().len(), unknowns);
    assert!((DividerSession::middle_voltage(&mut circuit, &mid) - 0.25).abs() < 1e-12);

    // Between analyses the instance is created and bound again: its private
    // node is gone, and every param net keeps its value (r1 stays 3 kΩ).
    circuit.set("x", "r", ParamValue::Real(50.0)).expect("re-created and re-bound");
    assert_eq!(circuit.netlist().all_references().len(), unknowns - 1, "the internal node collapsed");
    let expected = 50.0 / (3.0e3 + 50.0);
    assert!((DividerSession::middle_voltage(&mut circuit, &mid) - expected).abs() < 1e-12, "v(mid) = {}", DividerSession::middle_voltage(&mut circuit, &mid));
}

#[test]
fn a_scheduled_host_write_lands_and_restarts_small() {
    let at = 5.0e-4;
    let mut b = CircuitBuilder::new("rc");
    let gnd = b.ground();
    let top = b.node("top");
    let out = b.node("out");
    CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &top, &gnd);
    CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &top, &out);
    CircuitBuilding::add_capacitor(&mut b, "c1", 1.0e-6, &out, &gnd);
    let mut circuit = b.build().expect("build");
    let options = TransientAnalysisOptions::new(1.0e-3, 1.0e-5);
    let dt_min = options.min_time_step;
    let mut solver = circuit.transient(options, AnalysisContext::default()).expect("tran");
    solver.schedule_set(at, "v1", "dc", IntrospectValue::Real(2.0));
    let result = solver.solve().expect("solve");

    let k = result.iter().rposition(|s| (s.time() - at).abs() < 1.0e-15).expect("the write's time is an accepted time");
    let t = |i: usize| result.get(i).unwrap().time();
    let v = |i: usize| result.get(i).unwrap().get_node(&CircuitBuilding::node_id(&top)).unwrap();
    assert_eq!(v(k), 1.0, "the landing is solved before the write");
    assert_eq!(v(k + 1), 2.0, "the next step reads it");
    let (last, next) = (t(k) - t(k - 1), t(k + 1) - t(k));
    let small = (0.1 * last).max(dt_min);
    assert!((next - small).abs() <= 1e-9 * small, "the next step is 0.1 of the last: {next:e} vs {small:e}");
}

#[test]
fn a_structural_set_during_a_run_is_refused() {
    let mut b = CircuitBuilder::new("structural");
    let gnd = b.ground();
    let top = b.node("top");
    CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &top, &gnd);
    b.device(circuit::OptionalResistor::module(), "x", &[], &[BindPort::Node(top), BindPort::Node(gnd)]);
    let mut circuit = b.build().expect("build");
    let w_net = circuit.bound().names.params[&("x".to_string(), "w".to_string())];
    {
        let mut solver =
            circuit.transient(TransientAnalysisOptions::new(1.0e-3, 1.0e-5), AnalysisContext::default()).expect("tran");
        solver.schedule_set(5.0e-4, "x", "w", IntrospectValue::Real(2.0e-3));
        let err = solver.solve().expect_err("a STRUCTURAL pin cannot change during a run").to_string();
        assert!(err.contains("STRUCTURAL"), "{err}");
    }
    let bound = circuit.bound();
    assert_eq!(bound.digital.read(w_net), 1.0e-3f64.to_le_bytes(), "nothing changed: `w` still holds its default");
    assert!(bound.host_writes.is_empty());
}

/// A structural `set` binds the circuit again at the run's temperature: the one the first analysis gave, then the one a
/// host gave between two analyses. `v(out)` is `T` millivolts.
#[test]
fn a_structural_set_keeps_the_run_temperature() {
    let (mut circuit, out) = BoundAgain::circuit();
    let run = AnalysisContext { tolerances: Tolerances { temperature: 325.0, ..Tolerances::default() }, ..AnalysisContext::default() };
    let potential = |circuit: &mut CircuitInstance| circuit.dc(run.clone()).expect("dc").solve().expect("op").get_node(&CircuitBuilding::node_id(&out)).expect("a node");
    assert!((potential(&mut circuit) - 0.325).abs() < 1e-9);

    circuit.set("gate", "gated", ParamValue::Real(2.0)).expect("bound again");
    assert!((potential(&mut circuit) - 0.325).abs() < 1e-9, "the temperature of the run stays: {}", potential(&mut circuit));

    circuit.set_temperature(380.0);
    circuit.set("gate", "gated", ParamValue::Real(3.0)).expect("bound again");
    assert!((potential(&mut circuit) - 0.380).abs() < 1e-9, "the temperature the host set stays: {}", potential(&mut circuit));
}

/// A net the host wrote holds the value after a structural `set`, found by its name: the pins the change removes were
/// bound before it, so its id is another.
#[test]
fn a_structural_set_keeps_a_written_net() {
    let (mut circuit, _) = BoundAgain::circuit();
    circuit.write_net("a", ParamValue::Bool(true)).expect("write");
    let before = BoundAgain::net(&circuit, "a");

    circuit.set("gate", "gated", ParamValue::Real(0.0)).expect("bound again");
    assert_ne!(BoundAgain::net(&circuit, "a"), before, "the net has another id");
    assert!(circuit.net_written("a"));
    circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("op");
    assert_eq!((BoundAgain::read(&circuit, "a"), BoundAgain::read(&circuit, "y")), (vec![1], vec![0]), "the written input and its inverse");
}

/// A structural `set` that would remove a net the host wrote is refused, naming the net, and nothing changes: not the
/// param, not the net, not what the next structural `set` starts from.
#[test]
fn a_structural_set_that_removes_a_written_net_is_refused() {
    let (mut circuit, _) = BoundAgain::circuit();
    circuit.write_net("gate.enable", ParamValue::Bool(true)).expect("write");
    let refusal = circuit.set("gate", "gated", ParamValue::Real(0.0)).expect_err("the net would be gone").to_string();
    assert!(refusal.contains("`gate.enable`"), "the net is named: {refusal}");

    let given = |circuit: &CircuitInstance| circuit.given("gate").expect("an instance").to_vec();
    assert!(given(&circuit).is_empty(), "the refused value is not kept: {:?}", given(&circuit));
    assert!(circuit.net_written("gate.enable"));
    circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("op");
    assert_eq!((BoundAgain::read(&circuit, "gate.enable"), BoundAgain::read(&circuit, "gate.closed")), (vec![1], vec![0]));
    circuit.set("gate", "gated", ParamValue::Real(2.0)).expect("a value that keeps the port");
    assert!(circuit.net_written("gate.enable"));
}

/// A node held before the run is held after a structural `set`: the write of its net is kept as any other.
#[test]
fn a_structural_set_keeps_a_held_node() {
    let (mut circuit, out) = BoundAgain::circuit();
    circuit.forceable("out").expect("a node of the circuit");
    let mut bytes = vec![0; 16];
    bytes[..8].copy_from_slice(&2.5_f64.to_le_bytes());
    bytes[8] = 1;
    let bound = circuit.bound_mut();
    let net = bound.names.forces[0].net;
    bound.host_writes.push((net, bytes));

    circuit.set("gate", "gated", ParamValue::Real(0.0)).expect("bound again");
    let result = circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("op");
    let potential = result.get_node(&CircuitBuilding::node_id(&out)).expect("a node");
    assert!((potential - 2.5).abs() < 1e-12, "the node is held: {potential}");
}

/// A param net two instances share keeps the value a `set` through one of them, or a `write_net`, gave it: both read it
/// after the circuit is bound again.
#[test]
fn a_structural_set_keeps_a_shared_param() {
    let mut b = CircuitBuilder::new("shared");
    let (gnd, top, mid) = (b.ground(), b.node("top"), b.node("mid"));
    CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &top, &gnd);
    b.param_net("card", ParamValue::Real(1.0e3));
    b.device(circuit::Resistor::module(), "x1", &[("r", ParamValue::Shared("card".into()))], &[BindPort::Node(top), BindPort::Node(mid.clone())]);
    b.device(circuit::Resistor::module(), "x2", &[("r", ParamValue::Shared("card".into()))], &[BindPort::Node(mid.clone()), BindPort::Node(gnd.clone())]);
    CircuitBuilding::add_resistor(&mut b, "load", 1.0e3, &mid, &gnd);
    b.device(GatedInverter::module(), "gate", &[], &[]);
    let mut circuit = b.build().expect("build");

    // x1 over x2 in parallel with 1 kohm, both of r: v(mid) = 1k / (1k + r + 1k)
    circuit.set("x1", "r", ParamValue::Real(3.0e3)).expect("set");
    circuit.set("gate", "gated", ParamValue::Real(0.0)).expect("bound again");
    assert!((DividerSession::middle_voltage(&mut circuit, &mid) - 0.2).abs() < 1e-12, "both read 3 kohm");
    circuit.write_net("card", ParamValue::Real(2.0e3)).expect("write");
    circuit.set("gate", "gated", ParamValue::Real(1.0)).expect("bound again");
    assert!((DividerSession::middle_voltage(&mut circuit, &mid) - 0.25).abs() < 1e-12, "both read 2 kohm");
}

/// The circuit the tests of a structural `set` bind again.
struct BoundAgain;

impl BoundAgain {
    /// A `GatedInverter` with its port open, then an inverter from `a` to `y`, and a `Thermal` over 1 kohm at `out`, whose
    /// voltage is the temperature in millivolts.
    fn circuit() -> (CircuitInstance, AnalogReference) {
        let mut b = CircuitBuilder::new("bound again");
        let (gnd, out) = (b.ground(), b.node("out"));
        b.device(GatedInverter::module(), "gate", &[], &[]);
        b.device(Inverter::module(), "inv", &[], &[BindPort::Net("a".to_string()), BindPort::Net("y".to_string())]);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &out, &gnd);
        b.device(Thermal::module(), "t1", &[], &[BindPort::Node(out.clone()), BindPort::Node(gnd)]);
        (b.build().expect("build"), out)
    }

    /// The id of the discrete net `name`.
    fn net(circuit: &CircuitInstance, name: &str) -> DigitalNetId {
        circuit.bound().digital.plan().net_by_name(name).expect("a net of the circuit")
    }

    /// The bytes the discrete net `name` holds.
    fn read(circuit: &CircuitInstance, name: &str) -> Vec<u8> {
        circuit.bound().digital.read(BoundAgain::net(circuit, name)).to_vec()
    }
}

/// The divider the host set tests drive, and the voltage at its middle.
struct DividerSession;

impl DividerSession {

    /// A 1 V source over `r1` (1 kΩ) into `x`, a device of `module`, to ground.
    fn divider(module: &'static RawDeviceType) -> (CircuitInstance, AnalogReference) {
        let mut b = CircuitBuilder::new("divider");
        let gnd = b.ground();
        let top = b.node("top");
        let mid = b.node("mid");
        CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &top, &gnd);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &top, &mid);
        b.device(module, "x", &[], &[BindPort::Node(mid.clone()), BindPort::Node(gnd)]);
        (b.build().expect("build"), mid)
    }

    /// The v mid helper `middle_voltage`.
    fn middle_voltage(circuit: &mut CircuitInstance, mid: &AnalogReference) -> f64 {
        circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("dc").get_node(&CircuitBuilding::node_id(mid)).expect("v(mid)")
    }
}
