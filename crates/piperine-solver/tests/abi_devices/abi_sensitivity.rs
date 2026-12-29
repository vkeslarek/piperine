//! Sensitivities through declared partials: the sensitivity of an operating point takes `∂F/∂param` from the partials a device
//! declares against its `PARAM` pin (chained through discrete functions), and fails loud on a `STRUCTURAL` param.

use piperine_device_fixtures::circuit;
use piperine_device_fixtures::solver_devices::abi_sensitivity::{DiscreteConductance};
use piperine_device_fixtures::circuits::CircuitBuilding;

use piperine_abi::raw::RawDeviceType;
use piperine_solver::device_authoring::{AnalogReference, ParamValue, BindPort};
use piperine_solver::prelude::{CircuitBuilder, CircuitInstance, AnalysisContext, CircuitNet, SensitivityAnalysisOptions};

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn sensitivity_uses_declared_partials() {
    let (mut circuit, mid) = SensitivityDivider::divider();
    let output = SensitivityDivider::net_of(&circuit, &mid);
    let out = output.label().to_string();
    let options = SensitivityAnalysisOptions::new(vec![output], SensitivityDivider::params(&[("r1", "r"), ("r2", "r"), ("v1", "dc")]));
    let found = circuit.sensitivity(options, AnalysisContext::default()).expect("sens").solve().expect("solve");
    // v(mid) = 10 r2 / (r1 + r2): -2.5e-3 and +2.5e-3 per ohm, 0.5 per volt.
    for (label, param, want) in [("r1", "r", -2.5e-3), ("r2", "r", 2.5e-3), ("v1", "dc", 0.5)] {
        let given = found.get(&out, label, param).expect("asked");
        assert!((given - want).abs() <= 1.0e-9 * want.abs(), "d/d{label}.{param} = {given:e} vs {want:e}");
    }
}

#[test]
fn a_structural_param_sensitivity_fails_loud() {
    let mut b = CircuitBuilder::new("opt");
    let gnd = b.ground();
    let top = b.node("top");
    let mid = b.node("mid");
    CircuitBuilding::add_voltage_source(&mut b, "v1", 10.0, &top, &gnd);
    b.device(
        circuit::OptionalResistor::module(),
        "r1",
        &[("w", ParamValue::Real(2.0e-3))],
        &[BindPort::Node(top), BindPort::Node(mid.clone())],
    );
    CircuitBuilding::add_resistor(&mut b, "r2", 1.0e3, &mid, &gnd);
    let mut circuit = b.build().expect("build");
    let options = SensitivityAnalysisOptions::new(vec![SensitivityDivider::net_of(&circuit, &mid)], SensitivityDivider::params(&[("r1", "w")]));
    let err = circuit.sensitivity(options, AnalysisContext::default()).expect("sens").solve().err().expect("refused");
    assert!(err.to_string().contains("STRUCTURAL"), "{err}");
}

#[test]
fn a_derivative_chains_through_a_discrete_function() {
    let mut b = CircuitBuilder::new("chain");
    let gnd = b.ground();
    let top = b.node("top");
    let mid = b.node("mid");
    CircuitBuilding::add_voltage_source(&mut b, "v1", 10.0, &top, &gnd);
    b.device(SensitivityDivider::discrete_conductance(), "x1", &[("r", ParamValue::Real(1.0e3))], &[BindPort::Node(top), BindPort::Node(mid.clone())]);
    CircuitBuilding::add_resistor(&mut b, "r2", 1.0e3, &mid, &gnd);
    let mut circuit = b.build().expect("build");

    let output = SensitivityDivider::net_of(&circuit, &mid);
    let out = output.label().to_string();
    let options = SensitivityAnalysisOptions::new(vec![output], SensitivityDivider::params(&[("x1", "r")]));
    let result = circuit.sensitivity(options, AnalysisContext::default()).expect("sens").solve().expect("solve");

    // v(mid) = 10 r2 / (r + r2), so dv/dr = -10 r2 / (r + r2)^2 = -2.5e-3.
    let d = result.get(&out, "x1", "r").expect("derivative");
    assert!((d + 2.5e-3).abs() <= 1.0e-9 * 2.5e-3, "dv/dr = {d:e}");
}

/// The divider the ABI sensitivity tests differentiate, its nets and params.
struct SensitivityDivider;

impl SensitivityDivider {

    /// The gd helper `gd`.
    fn discrete_conductance() -> &'static RawDeviceType {
        DiscreteConductance::module()
    }

    // ---------------------------------------------------------------------------
    // Helpers
    // ---------------------------------------------------------------------------

    /// The net of helper `net_of`.
    fn net_of(circuit: &CircuitInstance, node: &AnalogReference) -> CircuitNet {
        let var = node.variable().clone();
        circuit
            .nets()
            .into_iter()
            .find(|n| n.analog_variable().map(|v| **v == *var).unwrap_or(false))
            .expect("net is solved")
    }

    /// The divider `Top` of the sensitivity targets: 10 V over two 1 kΩ resistors.
    fn divider() -> (CircuitInstance, AnalogReference) {
        let mut b = CircuitBuilder::new("Top");
        let gnd = b.ground();
        let top = b.node("top");
        let mid = b.node("mid");
        CircuitBuilding::add_voltage_source(&mut b, "v1", 10.0, &top, &gnd);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &top, &mid);
        CircuitBuilding::add_resistor(&mut b, "r2", 1.0e3, &mid, &gnd);
        (b.build().expect("build"), mid)
    }

    /// The params helper `params`.
    fn params(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(label, param)| (label.to_string(), param.to_string())).collect()
    }
}
