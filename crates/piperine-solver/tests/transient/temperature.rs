//! Temperature protocol contract tests on the `Device` trait: the
//! `TEMPERATURE` global holds the run's temperature before the first
//! evaluation, a host running a temperature sweep re-seeds it through
//! `CircuitInstance::set_temperature`, and a device with no `TEMPERATURE` pin
//! is untouched by either.

use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::solver_devices::temperature::{Thermal};

use piperine_solver::device_authoring::{AnalogReference, BindPort};
use piperine_solver::prelude::{CircuitBuilder, CircuitInstance, AnalysisContext, Solver, Tolerances};

/// When the solver enters an analysis, the `TEMPERATURE` global
/// holds the run's temperature before the first evaluation: the very first
/// operating point already reads it.
#[test]
fn set_temperature_called_before_first_load() {
    let (circuit, out) = TemperatureCircuit::circuit();
    let run_temperature = 325.0;
    let ctx = AnalysisContext {
        tolerances: Tolerances { temperature: run_temperature, ..Tolerances::default() },
        ..AnalysisContext::default()
    };
    let mut solver = Solver::new(circuit).with_context(ctx).build();
    let result = solver.dc().unwrap().solve().unwrap();
    let v = result.get_node(&CircuitBuilding::node_id(&out)).unwrap();
    assert!(
        (v - run_temperature * 1.0e-3).abs() < 1e-9,
        "the first solve read the run temperature {run_temperature}: v(out) = {v}"
    );
}

/// A temperature sweep point change re-seeds the global; the next
/// solve uses the new temperature.
#[test]
fn temperature_sweep_reseeds_every_element() {
    let (mut circuit, out) = TemperatureCircuit::circuit();
    let nominal = Tolerances::default().temperature;
    assert!((TemperatureCircuit::output_voltage(&mut circuit, &out) - nominal * 1.0e-3).abs() < 1e-9);

    let sweep_t = 380.0;
    circuit.set_temperature(sweep_t);
    let v = TemperatureCircuit::output_voltage(&mut circuit, &out);
    assert!((v - sweep_t * 1.0e-3).abs() < 1e-9, "sweep temperature {sweep_t} reached the device: v(out) = {v}");

    // Back to the seeded temperature: nothing stays written.
    circuit.set_temperature(nominal);
    assert!((TemperatureCircuit::output_voltage(&mut circuit, &out) - nominal * 1.0e-3).abs() < 1e-9);
}

/// A temperature the host set before the first analysis is the one it runs at: the default of the context is none a run gives,
/// and one the context gives wins.
#[test]
fn a_temperature_set_before_the_first_analysis_is_the_one_it_runs_at() {
    let (mut circuit, out) = TemperatureCircuit::circuit();
    circuit.set_temperature(400.0);
    let v = TemperatureCircuit::output_voltage(&mut circuit, &out);
    assert!((v - 0.4).abs() < 1e-9, "v(out) = {v}");

    let (mut circuit, out) = TemperatureCircuit::circuit();
    circuit.set_temperature(400.0);
    let mut context = AnalysisContext::default();
    context.tolerances.set_temperature(325.0);
    let given = circuit.dc(context).unwrap().solve().unwrap().get_node(&CircuitBuilding::node_id(&out)).unwrap();
    assert!((given - 0.325).abs() < 1e-9, "v(out) = {given}");
}

/// Edge case: a device with no `TEMPERATURE` pin is unaffected.
#[test]
fn default_set_temperature_is_noop() {
    let mut b = CircuitBuilder::new("default-noop");
    let gnd = b.ground();
    let src = b.node("src");
    let mid = b.node("mid");
    CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &src, &gnd);
    CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &src, &mid);
    CircuitBuilding::add_resistor(&mut b, "r2", 1.0e3, &mid, &gnd);
    let mut circuit = b.build().expect("build");
    let before = TemperatureCircuit::output_voltage(&mut circuit, &mid);
    circuit.set_temperature(350.0);
    assert_eq!(TemperatureCircuit::output_voltage(&mut circuit, &mid), before);
    assert!((before - 0.5).abs() < 1e-12);
}

/// The circuit whose output is read at a temperature.
struct TemperatureCircuit;

impl TemperatureCircuit {

    /// 1 kΩ from `out` to ground, a `Thermal` pulling `T` µA out of `out`:
    /// `v(out) = T` millivolts. Also a source and a resistor the device does not touch.
    fn circuit() -> (CircuitInstance, AnalogReference) {
        let mut b = CircuitBuilder::new("temp");
        let gnd = b.ground();
        let out = b.node("out");
        let src = b.node("src");
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &out, &gnd);
        b.device(Thermal::module(), "t1", &[], &[BindPort::Node(out.clone()), BindPort::Node(gnd.clone())]);
        CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &src, &gnd);
        CircuitBuilding::add_resistor(&mut b, "r2", 1.0e3, &src, &gnd);
        (b.build().expect("build"), out)
    }

    /// The v out helper `output_voltage`.
    fn output_voltage(circuit: &mut CircuitInstance, out: &AnalogReference) -> f64 {
        circuit.dc(AnalysisContext::default()).unwrap().solve().unwrap().get_node(&CircuitBuilding::node_id(out)).unwrap()
    }
}
