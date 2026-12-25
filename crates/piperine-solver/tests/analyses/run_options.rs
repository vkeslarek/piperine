//! The options of a run reach every analysis about an operating point: `gshunt` in the system a small-signal analysis solves and
//! not in its operating point alone, and the convergence policy in the operating point inside each, `sens` among them.

use piperine_device_fixtures::circuit::{AcCurrentSource, NoisyResistor, K_B};
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{
    AcSweepAnalysisOptions, AnalogError, AnalogVariable, AnalysisContext, CircuitBuilder, CircuitInstance, NodeIdentifier, NoiseAnalysisOptions, PoleZeroOptions, Policy,
    SensitivityAnalysisOptions, SpOptions, SpPort, Tolerances, TransferFunctionAnalysisOptions, TransferInput,
};

/// One node a kilohm, a microfarad and an ac source of 1 A hang from.
struct OneNode {
    /// The circuit.
    circuit: CircuitInstance,
    /// The node.
    node: NodeIdentifier,
}

impl OneNode {
    /// The conductance of the resistor, and that of the `gshunt` of the runs, in siemens.
    const CONDUCTANCE: f64 = 1e-3;
    /// The capacitance, in farads.
    const CAPACITANCE: f64 = 1e-6;

    /// The node, with what `load` hangs from it as well.
    fn with(load: impl FnOnce(&mut CircuitBuilder, &BindPort)) -> OneNode {
        let mut builder = CircuitBuilder::new("one");
        let (ground, top) = (builder.ground(), builder.node("top"));
        let ends = [BindPort::Node(top.clone()), BindPort::Node(ground.clone())];
        builder.device(NoisyResistor::module(), "r1", &[("r", ParamValue::Real(1.0 / OneNode::CONDUCTANCE))], &ends);
        builder.device(AcCurrentSource::module(), "i1", &[("i", ParamValue::Real(1.0))], &ends[..1]);
        CircuitBuilding::add_capacitor(&mut builder, "c1", OneNode::CAPACITANCE, &top, &ground);
        load(&mut builder, &ends[0]);
        OneNode { circuit: builder.build().expect("build"), node: CircuitBuilding::node_id(&top) }
    }

    /// One point at 1 uHz, where the capacitor conducts nothing.
    fn slow() -> AcSweepAnalysisOptions {
        AcSweepAnalysisOptions { start_frequency: 1e-6, stop_frequency: 1e-6, steps: 1, logarithmic: false }
    }

    /// 1 A into the node.
    fn input(&self) -> TransferInput {
        TransferInput::Current { plus: NodeIdentifier::Gnd, minus: self.node.clone() }
    }

    /// The magnitude of the node's phasor.
    fn ac(&mut self, context: AnalysisContext) -> Result<f64, AnalogError> {
        let node = self.node.clone();
        Ok(self.circuit.ac(context)?.solve_sweep(OneNode::slow())?.get(0).expect("a point").get_node(&node).expect("the node").norm())
    }

    /// The density of the node's noise, V²/Hz.
    fn noise(&mut self, context: AnalysisContext) -> Result<f64, AnalogError> {
        let options = NoiseAnalysisOptions { sweep_options: OneNode::slow(), output_node: self.node.clone(), reference_node: NodeIdentifier::Gnd, input_source_name: None, output_flow: None };
        Ok(self.circuit.noise(options, context)?.solve()?.out_noise_squared[0])
    }

    /// The transresistance at the node.
    fn tf(&mut self, context: AnalysisContext) -> Result<f64, AnalogError> {
        let options = TransferFunctionAnalysisOptions { output: AnalogVariable::Node(self.node.clone()), output_ref: None, input: self.input() };
        Ok(self.circuit.transfer_function(options, context)?.solve()?.gain)
    }

    /// The pole.
    fn pz(&mut self, context: AnalysisContext) -> Result<f64, AnalogError> {
        let options = PoleZeroOptions { output: AnalogVariable::Node(self.node.clone()), output_ref: None, input: self.input() };
        Ok(self.circuit.pz(options, context)?.poles()?[0].re)
    }

    /// The reflection of a port of 50 ohms at the node.
    fn sp(&mut self, context: AnalysisContext) -> Result<f64, AnalogError> {
        let options = SpOptions { ports: vec![SpPort { number: 1, node: self.node.clone(), reference_impedance: 50.0 }], sweep: OneNode::slow() };
        Ok(self.circuit.sp(options, context)?.solve_sweep()?.scattering[0][[0, 0]].re)
    }

    /// The derivative of the node's potential by the resistance.
    fn sens(&mut self, context: AnalysisContext) -> Result<f64, AnalogError> {
        let node = AnalogVariable::Node(self.node.clone());
        let output = self.circuit.nets().into_iter().find(|net| net.analog_variable().is_some_and(|variable| **variable == node)).expect("the net of the node").clone();
        let options = SensitivityAnalysisOptions::new(vec![output.clone()], vec![("r1".into(), "r".into())]);
        Ok(self.circuit.sensitivity(options, context)?.solve()?.get(output.label(), "r1", "r").expect("the derivative by the resistance"))
    }
}

#[test]
fn gshunt_is_in_the_system_of_every_small_signal_analysis() {
    // `gshunt` is a second kilohm from the node to ground: 500 ohms in all, and what follows from them
    let context = || AnalysisContext { tolerances: Tolerances { gshunt: OneNode::CONDUCTANCE, ..Tolerances::default() }, ..AnalysisContext::default() };
    let conductance = 2.0 * OneNode::CONDUCTANCE;
    let density = 4.0 * K_B * Tolerances::default().temperature * OneNode::CONDUCTANCE / (conductance * conductance);
    let run = |analysis: fn(&mut OneNode, AnalysisContext) -> Result<f64, AnalogError>| analysis(&mut OneNode::with(|_, _| {}), context()).expect("the analysis runs");
    let found = [
        ("ac", run(OneNode::ac), 1.0 / conductance),
        ("noise", run(OneNode::noise), density),
        ("tf", run(OneNode::tf), 1.0 / conductance),
        ("pz", run(OneNode::pz), -conductance / OneNode::CAPACITANCE),
        ("sp", run(OneNode::sp), (500.0 - 50.0) / (500.0 + 50.0)),
    ];
    for (analysis, found, expected) in found {
        assert!((found / expected - 1.0).abs() < 1e-9, "{analysis}: {found}, expected {expected}");
    }
}

#[test]
fn the_policy_of_the_run_is_that_of_the_operating_point_inside_an_analysis() {
    // one Newton iteration solves no diode, so an operating point that is given one does not converge
    let starved = || AnalysisContext { policy: Policy { max_iter: 1, ..Policy::default() }, ..AnalysisContext::default() };
    let diode = || {
        OneNode::with(|builder, node| {
            let (ground, source) = (builder.ground(), builder.node("source"));
            CircuitBuilding::add_voltage_source(builder, "v1", 5.0, &source, &ground);
            let BindPort::Node(top) = node else { unreachable!("the node is a node") };
            CircuitBuilding::add_resistor(builder, "r2", 1.0e3, &source, top);
            CircuitBuilding::add_diode(builder, "d1", 1.0e-14, top, &ground);
        })
    };
    let analyses: [(&str, fn(&mut OneNode, AnalysisContext) -> Result<f64, AnalogError>); 6] =
        [("ac", OneNode::ac), ("noise", OneNode::noise), ("tf", OneNode::tf), ("pz", OneNode::pz), ("sp", OneNode::sp), ("sens", OneNode::sens)];
    for (name, analysis) in analyses {
        analysis(&mut diode(), AnalysisContext::default()).unwrap_or_else(|error| panic!("{name} with the default policy: {error}"));
        let refusal = analysis(&mut diode(), starved()).expect_err(name).to_string();
        assert!(refusal.contains("E0505"), "{name}: {refusal}");
    }
}
