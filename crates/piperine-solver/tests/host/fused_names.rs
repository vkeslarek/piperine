//! A member net of a fused unit keeps its name (design.md §8.5): placed through
//! `CircuitBuilder::fused_device`, the two-slot unit holds `ff.q` in `registers` and `inv.nq` in `derived`; a host read
//! and a probe read each by its own name, a host write of the register slot lands on its bytes, and a write of the
//! derived slot is refused by name.

use piperine_device_fixtures::scheduled::ScheduledRun;
use piperine_device_fixtures::fused::TwoSlotUnit;
use piperine_digital_solver::net::DigitalNetId;
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{AnalysisContext, CircuitBuilder, CircuitInstance, TransientAnalysisOptions};

/// The two-slot unit placed at `u` on the nets `clk` and `d`, and what the tests read of it.
struct UnitCircuit;

impl UnitCircuit {
    /// The circuit of the unit alone.
    fn build() -> CircuitInstance {
        let mut builder = CircuitBuilder::new("unit");
        let ports = [BindPort::Net("clk".to_string()), BindPort::Net("d".to_string())];
        builder.fused_device(TwoSlotUnit::module(), "u", &[], &ports, TwoSlotUnit::device());
        builder.build().expect("build")
    }

    /// The bytes of the net `name` of the plan, found by its position among the plan's nets, as a probe finds it.
    fn read(circuit: &CircuitInstance, name: &str) -> Vec<u8> {
        let bound = circuit.bound();
        let at = bound.digital.plan().nets.iter().position(|n| n.name == name).expect("the net is in the plan");
        bound.digital.read(DigitalNetId(at as u32)).to_vec()
    }
}

#[test]
fn a_slice_is_read_by_its_members_name() {
    // DP-26: at the operating point `ff.q` holds its initial low and `inv.nq` its inverse; after a rising `clk` with
    // `d` high, `ff.q` is high and `inv.nq` low: each read by its own name, through its slot of the unit's state
    let mut circuit = UnitCircuit::build();
    circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("op");
    assert_eq!((UnitCircuit::read(&circuit, "ff.q"), UnitCircuit::read(&circuit, "inv.nq")), (vec![0], vec![1]));
    circuit.write_net("d", ParamValue::Bool(true)).expect("d high");
    circuit.write_net("clk", ParamValue::Bool(false)).expect("clk low");
    let writes = vec![(1.0e-6, ScheduledRun::write("clk", ParamValue::Bool(true)))];
    let (result, circuit) = ScheduledRun::run(circuit, TransientAnalysisOptions::new(2.0e-6, 1.0e-7), writes);
    result.expect("solve");
    assert_eq!((UnitCircuit::read(&circuit, "ff.q"), UnitCircuit::read(&circuit, "inv.nq")), (vec![1], vec![0]));
    assert_eq!(UnitCircuit::read(&circuit, "u.registers"), [1, 1], "the slot's bytes and its mask bit, set by the commit");
}

#[test]
fn a_host_write_of_a_register_slot_lands_on_its_bytes() {
    // DP-27: a write of `ff.q` is a host commit to `registers` at the slot's offset: before the run it is the
    // operating point's value, the definition that reads it follows, and the mask byte is left as it was
    let mut circuit = UnitCircuit::build();
    circuit.write_net("ff.q", ParamValue::Bool(true)).expect("a register slot takes a host write");
    circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("op");
    assert_eq!(UnitCircuit::read(&circuit, "ff.q"), [1]);
    assert_eq!(UnitCircuit::read(&circuit, "inv.nq"), [0], "the unit's definition reads the written slot");
    assert_eq!(UnitCircuit::read(&circuit, "u.registers"), [1, 0], "only the slot's byte moved");
    // a write scheduled inside a transient lands at its time
    let writes = vec![(1.0e-6, ScheduledRun::write("ff.q", ParamValue::Bool(false)))];
    let (result, circuit) = ScheduledRun::run(circuit, TransientAnalysisOptions::new(2.0e-6, 1.0e-7), writes);
    result.expect("solve");
    assert_eq!((UnitCircuit::read(&circuit, "ff.q"), UnitCircuit::read(&circuit, "inv.nq")), (vec![0], vec![1]));
}

#[test]
fn a_host_write_of_a_derived_slot_is_refused_as_before() {
    // DP-27: a function of the unit writes `inv.nq`, so a host write of it is refused naming the net, before the run
    // and inside one, and nothing changes
    let mut circuit = UnitCircuit::build();
    let refused = circuit.write_net("inv.nq", ParamValue::Bool(false)).expect_err("a derived slot takes no host write");
    let text = format!("{refused}");
    assert!(text.contains("`inv.nq`") && text.contains("a function of its fused unit writes it"), "{text}");
    assert!(text.contains("run the design unfused") && text.contains("RequestOptions::fusion"), "the refusal names the way out: {text}");
    circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("op");
    assert_eq!(UnitCircuit::read(&circuit, "inv.nq"), [1], "the refused write changed nothing");
    let writes = vec![(1.0e-6, ScheduledRun::write("inv.nq", ParamValue::Bool(false)))];
    let (result, _) = ScheduledRun::run(circuit, TransientAnalysisOptions::new(2.0e-6, 1.0e-7), writes);
    let failed = result.map(|_| ()).expect_err("the scheduled write is refused");
    assert!(format!("{failed}").contains("inv.nq"), "{failed}");
}
