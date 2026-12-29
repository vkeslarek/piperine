//! Sensitivities where the declared partials do not say the whole derivative: a device whose function declares no partial against a
//! param, or is silent about a part of the way, is differenced at the operating point; one that declares it is not, both in one
//! circuit, and the difference leaves the param and the operating point as they were.

use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::solver_devices::sensitivity_fallback::{AnalyticConductance, FallbackConductance, ForwardedConductance, ScaledLimit, SilentGain, SilentLimit};

use piperine_abi::raw::RawDeviceType;
use piperine_solver::device_authoring::{AnalogReference, BindPort, ParamValue};
use piperine_solver::prelude::{AnalogVariable, AnalysisContext, CircuitBuilder, CircuitInstance, SensitivityAnalysisOptions};

#[test]
fn a_declared_and_a_differenced_partial_coexist_in_one_circuit() {
    // each conductor sees 1 V, so its flow moves by 1 A for each siemens
    let mut circuit = FallbackCircuit::pair();
    let [declared, differenced] = FallbackCircuit::derivatives(&mut circuit, [("gan", "g"), ("gfb", "g")]);
    assert!((declared - 1.0).abs() < 1e-9, "declared: {declared}");
    assert!((differenced - 1.0).abs() < 1e-6, "differenced: {differenced}");
}

#[test]
fn the_difference_leaves_a_host_written_param_as_it_was() {
    let mut circuit = FallbackCircuit::pair();
    circuit.set("gfb", "g", ParamValue::Real(2e-3)).expect("host write");
    let [derivative] = FallbackCircuit::derivatives(&mut circuit, [("gfb", "g")]);
    assert!((derivative - 1.0).abs() < 1e-6, "{derivative}");

    circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("dc re-solve");
    let bytes = circuit.bound().analog.var("gfb", "g").expect("VAR g").to_vec();
    let after = f64::from_le_bytes(bytes[..8].try_into().expect("an F64"));
    assert_eq!(after, 2e-3, "the written value, not the default");
}

#[test]
fn a_limit_whose_input_is_silent_about_the_param_is_differenced() {
    // i = k * x with x = k * v: di/dk = 2 * k * v = 2e-3 at k = 1e-3 and v = 1; the declared partial says x = 1e-3 of it.
    let derivative = FallbackCircuit::derivative(SilentLimit::module(), "k", &[], None);
    assert!((derivative - 2.0e-3).abs() <= 1e-9, "di/dk = 2 k v = 2e-3, got {derivative:e}");
}

#[test]
fn a_declared_partial_after_a_difference_is_read_at_the_solution() {
    // i = g * x with x = scale * v: di/dg = x = 1e-3 at scale = 1e-3 and v = 1. A difference by `scale` that left the limit at
    // the moved `scale` would leave it 1e-6 of its value away.
    let mut b = CircuitBuilder::new("declared after differenced");
    let ground = b.ground();
    let node = b.node("n1");
    CircuitBuilding::add_voltage_source(&mut b, "v", 1.0, &node, &ground);
    b.device(ScaledLimit::module(), "x", &[("scale", ParamValue::Real(1e-3)), ("g", ParamValue::Real(1e-3))], &[BindPort::Node(node)]);
    let mut circuit = b.build().expect("build");
    let [_, by_gain] = FallbackCircuit::derivatives(&mut circuit, [("x", "scale"), ("x", "g")]);
    assert!((by_gain - 1e-3).abs() <= 1e-12, "di/dg = scale v = 1e-3, got {by_gain:e}");
}

#[test]
fn a_steady_gain_that_a_silent_function_computes_is_differenced() {
    // i = g * v + (2 * g) * v: di/dg = 3 * v = 3; the declared partial says 1 of it.
    let derivative = FallbackCircuit::derivative(SilentGain::module(), "g", &[], None);
    assert!((derivative - 3.0).abs() <= 1e-6, "di/dg = 3 v = 3, got {derivative:e}");
}

#[test]
fn a_param_that_passes_through_an_element_of_an_array_net_keeps_its_whole_derivative() {
    // i = (g + from) * v with from = to = 2 * g: di/dg = 3 * v = 3, over a net of its own and over an element of an array net
    let own = [BindPort::Net("line".into()), BindPort::Net("line".into())];
    let element = || BindPort::Window { net: "lines".into(), first: 1, length: 1 };
    for (what, ports, array) in [("a net of its own", own, None), ("an element of an array net", [element(), element()], Some("lines"))] {
        let derivative = FallbackCircuit::derivative(ForwardedConductance::module(), "g", &ports, array);
        assert!((derivative - 3.0).abs() <= 1e-6, "over {what}: di/dg = 3, got {derivative:e}");
    }
}

/// The circuits whose sensitivities the tests take: devices on a node that a source holds at 1 V.
struct FallbackCircuit;

impl FallbackCircuit {
    /// The derivative by `param` of the flow into `module`, on the held node and on the discrete ports `ports`; `array` names an
    /// array net of four reals to declare first.
    fn derivative(module: &'static RawDeviceType, param: &str, ports: &[BindPort], array: Option<&str>) -> f64 {
        let mut b = CircuitBuilder::new("whole derivative");
        let ground = b.ground();
        let node = b.node("n1");
        CircuitBuilding::add_voltage_source(&mut b, "v", 1.0, &node, &ground);
        if let Some(name) = array {
            b.array_net(name, 4, &[0; 8]);
        }
        let ports: Vec<BindPort> = std::iter::once(BindPort::Node(node)).chain(ports.iter().cloned()).collect();
        b.device(module, "x", &[(param, ParamValue::Real(1e-3))], &ports);
        let [derivative] = Self::derivatives(&mut b.build().expect("build"), [("x", param)]);
        derivative
    }

    /// Two parallel conductors on the held node: `gan` declares its param partial, `gfb` does not.
    fn pair() -> CircuitInstance {
        let mut b = CircuitBuilder::new("pair");
        let (ground, node) = (b.ground(), b.node("n1"));
        CircuitBuilding::add_voltage_source(&mut b, "v", 1.0, &node, &ground);
        let ports = [BindPort::Node(node), BindPort::Node(ground)];
        b.device(AnalyticConductance::module(), "gan", &[("g", ParamValue::Real(1e-3))], &ports);
        b.device(FallbackConductance::module(), "gfb", &[("g", ParamValue::Real(1e-3))], &ports);
        b.build().expect("build")
    }

    /// The derivatives by each of `params` of the flow the source gives, which is the flow into the devices.
    fn derivatives<const N: usize>(circuit: &mut CircuitInstance, params: [(&str, &str); N]) -> [f64; N] {
        let is_flow = |variable: &AnalogReference| matches!(**variable.variable(), AnalogVariable::Branch(_));
        let source = circuit.netlist().all_references().into_iter().find(|reference| is_flow(reference)).expect("the flow of the source").variable().clone();
        let output = circuit.nets().into_iter().find(|net| net.analog_variable().is_some_and(|variable| **variable == *source)).expect("the net of the flow");
        let label = output.label().to_string();
        let options = SensitivityAnalysisOptions::new(vec![output], params.map(|(label, param)| (label.to_string(), param.to_string())).to_vec());
        let result = circuit.sensitivity(options, AnalysisContext::default()).expect("sens").solve().expect("the sensitivity solves");
        // the flow of the source leaves the node through it, so it is the opposite of what enters the devices
        params.map(|(instance, param)| 0.0 - result.get(&label, instance, param).expect("a derivative"))
    }
}
