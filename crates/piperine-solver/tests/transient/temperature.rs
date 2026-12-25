//! Temperature protocol contract tests on the `Device` trait: the
//! `TEMPERATURE` global holds the run's temperature before the first
//! evaluation, a host running a temperature sweep re-seeds it through
//! `CircuitInstance::set_temperature`, and a device with no `TEMPERATURE` pin
//! is untouched by either. A pin a function writes from the temperature or a param is
//! written before any device reads it.

use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::solver_devices::temperature::{PreparedConductance, Thermal};

use piperine_solver::device_authoring::{AnalogReference, BindPort, ParamValue};
use piperine_solver::prelude::{CircuitBuilder, CircuitInstance, AnalysisContext, Solver, Tolerances, TransientAnalysisOptions};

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

#[test]
fn a_pin_a_function_writes_is_written_before_a_device_reads_it() {
    // k7 of the Book: `i(a, k) +> 1e-3 * v(a, k) / kelvin`, `kelvin` a pin of its own made from the temperature. 0.7 V through a
    // kilohm: v = 0.7 / (1 + 1 / T), and 0 / 0 in a device called before `kelvin` is written
    let (mut circuit, load) = PreparedCircuit::circuit(0.0);
    PreparedCircuit::assert_load(&mut circuit, &load, 0.7, Tolerances::default().temperature);
    // a run that gives its temperature, in a circuit of its own
    let (mut circuit, load) = PreparedCircuit::circuit(0.0);
    let result = circuit.dc(PreparedCircuit::context(323.15)).expect("dc").solve().expect("solve");
    let voltage = result.get_node(&CircuitBuilding::node_id(&load)).expect("load");
    assert!((voltage - PreparedCircuit::expected(0.7, 323.15)).abs() < 1e-9, "v(load) = {voltage}");
}

#[test]
fn a_swept_temperature_reaches_a_pin_a_function_writes() {
    // the points of one sweep, each after the one before, then as runs of their own
    for sweeps in [true, false] {
        let (mut circuit, load) = PreparedCircuit::circuit(0.0);
        // the first analysis takes the temperature of its context
        PreparedCircuit::assert_load(&mut circuit, &load, 0.7, Tolerances::default().temperature);
        for (index, kelvin) in [2.0, 100.0, 1.0, 400.0].into_iter().enumerate() {
            circuit.set_temperature(kelvin);
            let solver = circuit.dc(AnalysisContext::default()).expect("dc");
            let mut solver = if sweeps { solver.as_a_sweep_point().followed_by_another_point(true).after_another_point(index > 0) } else { solver };
            let voltage = solver.solve().expect("solve").get_node(&CircuitBuilding::node_id(&load)).expect("load");
            assert!((voltage - PreparedCircuit::expected(0.7, kelvin)).abs() < 1e-9, "{kelvin} K, sweeps {sweeps}: {voltage}");
        }
    }
}

#[test]
fn a_temperature_set_before_the_first_analysis_is_the_one_it_runs_at() {
    // the default of the context is no temperature a run gives; one the context gives is
    let (mut circuit, load) = PreparedCircuit::circuit(0.0);
    circuit.set_temperature(400.0);
    PreparedCircuit::assert_load(&mut circuit, &load, 0.7, 400.0);
    let (mut circuit, load) = PreparedCircuit::circuit(0.0);
    circuit.set_temperature(400.0);
    let mut context = AnalysisContext::default();
    context.tolerances.set_temperature(323.15);
    let given = circuit.dc(context).expect("dc").solve().expect("solve");
    let voltage = given.get_node(&CircuitBuilding::node_id(&load)).expect("load");
    assert!((voltage - PreparedCircuit::expected(0.7, 323.15)).abs() < 1e-9, "v(load) = {voltage}");
}

#[test]
fn each_analysis_of_a_circuit_runs_at_the_temperature_of_its_own_context() {
    // one circuit, three contexts that give a temperature and one that gives none; then the host's, which a context that gives
    // one goes before for that analysis alone
    let (mut circuit, load) = PreparedCircuit::circuit(0.0);
    for kelvin in [273.15, 348.15, 273.15] {
        PreparedCircuit::assert_given(&mut circuit, &load, kelvin);
    }
    PreparedCircuit::assert_load(&mut circuit, &load, 0.7, Tolerances::default().temperature);
    circuit.set_temperature(400.0);
    PreparedCircuit::assert_given(&mut circuit, &load, 348.15);
    PreparedCircuit::assert_load(&mut circuit, &load, 0.7, 400.0);
}

#[test]
fn a_written_param_reaches_a_pin_a_function_writes() {
    // the device draws k mA more: v = (0.7 - k) / (1 + 1 / T). At k = 0 the pin that holds it is zero in every byte, as a pin
    // nothing wrote is
    let nominal = Tolerances::default().temperature;
    let (mut circuit, load) = PreparedCircuit::circuit(1.0);
    PreparedCircuit::assert_load(&mut circuit, &load, -0.3, nominal);
    for k in [0.0, 0.5, 0.0] {
        circuit.set("d1", "k", ParamValue::Real(k)).expect("set");
        PreparedCircuit::assert_load(&mut circuit, &load, 0.7 - k, nominal);
    }
}

#[test]
fn a_transient_calls_no_device_before_its_pins_are_written() {
    let (mut circuit, load) = PreparedCircuit::circuit(0.0);
    let result = circuit.transient(TransientAnalysisOptions::new(1.0e-6, 1.0e-7), PreparedCircuit::context(350.0)).expect("tran").solve().expect("solve");
    let voltage = result.last().expect("steps").get_node(&CircuitBuilding::node_id(&load)).expect("load");
    assert!((voltage - PreparedCircuit::expected(0.7, 350.0)).abs() < 1e-9, "v(load) = {voltage}");
}

/// 0.7 V through a kilohm into a `PreparedConductance`.
struct PreparedCircuit;

impl PreparedCircuit {
    /// The circuit whose device draws `drawn` mA besides its conductance, and the node the device loads.
    fn circuit(drawn: f64) -> (CircuitInstance, AnalogReference) {
        let mut builder = CircuitBuilder::new("prepared");
        let (ground, vin, load) = (builder.ground(), builder.node("vin"), builder.node("load"));
        CircuitBuilding::add_voltage_source(&mut builder, "v1", 0.7, &vin, &ground);
        CircuitBuilding::add_resistor(&mut builder, "r1", 1.0e3, &vin, &load);
        let ends = [BindPort::Node(load.clone()), BindPort::Node(ground.clone())];
        builder.device(PreparedConductance::module(), "d1", &[("k", ParamValue::Real(drawn))], &ends);
        (builder.build().expect("build"), load)
    }

    /// The context of a run at `kelvin`.
    fn context(kelvin: f64) -> AnalysisContext {
        AnalysisContext { tolerances: Tolerances { temperature: kelvin, ..Tolerances::default() }, ..AnalysisContext::default() }
    }

    /// The voltage of the load where `source` volts drive a kilohm and `1 mS / kelvin`.
    fn expected(source: f64, kelvin: f64) -> f64 {
        source / (1.0 + 1.0 / kelvin)
    }

    /// Holds the operating point of `circuit` under a context that gives `kelvin` to that voltage.
    fn assert_given(circuit: &mut CircuitInstance, load: &AnalogReference, kelvin: f64) {
        let mut context = AnalysisContext::default();
        context.tolerances.set_temperature(kelvin);
        let voltage = circuit.dc(context).expect("dc").solve().expect("solve").get_node(&CircuitBuilding::node_id(load)).expect("load");
        assert!((voltage - Self::expected(0.7, kelvin)).abs() < 1e-9, "given {kelvin} K: {voltage}");
    }

    /// Holds the operating point of `circuit` to that voltage.
    fn assert_load(circuit: &mut CircuitInstance, load: &AnalogReference, source: f64, kelvin: f64) {
        let voltage = TemperatureCircuit::output_voltage(circuit, load);
        let expected = Self::expected(source, kelvin);
        assert!((voltage - expected).abs() < 1e-9, "{source} V, {kelvin} K: {voltage}, not {expected}");
    }
}
