//! The flow of a term of an instance, read where every other quantity of an analysis is read: its phasor at each
//! frequency of an `ac` sweep and its sensitivity at the operating point. Every expected value is a closed form written beside its assertion.

use num_complex::Complex64;

use piperine_device_fixtures::analog::FixtureModules;
use piperine_device_fixtures::circuit;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext, CircuitBuilder, CircuitInstance, FlowTerm, NodeIdentifier, SensitivityAnalysisOptions, SensitivityResult};

/// The resistance of every `r1` of this file, ohms.
const RESISTANCE: f64 = 1.0e3;
/// The capacitance that gives `RESISTANCE` a pole at 100 kHz, farads.
const CAPACITANCE: f64 = 1.5915494309189535e-9;

/// The circuits of this file and the terms read from them.
struct FlowCircuits;

impl FlowCircuits {
    /// The term `term` of the instance `instance`.
    fn term(instance: &str, term: &str) -> FlowTerm {
        FlowTerm { instance: instance.into(), term: term.into() }
    }

    /// An AC source of 1 V at `vin`, `r1` from `vin` to `vout` and `c1` from `vout` to ground, with the
    /// identifiers of `vin` and `vout`.
    fn low_pass() -> (CircuitInstance, NodeIdentifier, NodeIdentifier) {
        let mut builder = CircuitBuilder::new("low_pass");
        let gnd = builder.ground();
        let (vin, vout) = (builder.node("vin"), builder.node("vout"));
        let strength = [("dc", ParamValue::Real(0.0)), ("re", ParamValue::Real(1.0)), ("im", ParamValue::Real(0.0))];
        builder.device(FixtureModules::all().ac_voltage_source, "v1", &strength, &[BindPort::Node(vin.clone()), BindPort::Node(gnd.clone())]);
        CircuitBuilding::add_resistor(&mut builder, "r1", RESISTANCE, &vin, &vout);
        CircuitBuilding::add_capacitor(&mut builder, "c1", CAPACITANCE, &vout, &gnd);
        let circuit = builder.build().expect("build");
        (circuit, CircuitBuilding::node_id(&vin), CircuitBuilding::node_id(&vout))
    }

    /// A 10 V source `v1` over `r1` of 1 kohm and `r2` of 3 kohm to ground, `c1` across `r2`.
    fn divider() -> CircuitInstance {
        let mut builder = CircuitBuilder::new("divider");
        let gnd = builder.ground();
        let (top, mid) = (builder.node("top"), builder.node("mid"));
        CircuitBuilding::add_voltage_source(&mut builder, "v1", 10.0, &top, &gnd);
        CircuitBuilding::add_resistor(&mut builder, "r1", RESISTANCE, &top, &mid);
        CircuitBuilding::add_resistor(&mut builder, "r2", 3.0 * RESISTANCE, &mid, &gnd);
        CircuitBuilding::add_capacitor(&mut builder, "c1", CAPACITANCE, &mid, &gnd);
        builder.build().expect("build")
    }

    /// The params of [`divider`](Self::divider) a sensitivity is taken against.
    fn divider_params() -> Vec<(String, String)> {
        [("r1", "r"), ("r2", "r"), ("v1", "dc")].map(|(instance, param)| (instance.into(), param.into())).to_vec()
    }

    /// The error or the result of the divider's sensitivities of the term `term` of `instance`.
    fn divider_sensitivity(instance: &str, term: &str) -> piperine_solver::prelude::Result<SensitivityResult> {
        let mut circuit = Self::divider();
        let options = SensitivityAnalysisOptions::new(Vec::new(), Self::divider_params()).with_terms(vec![Self::term(instance, term)]);
        circuit.sensitivity(options, AnalysisContext::default())?.solve()
    }

    /// A sweep of three points a hundredfold apart, from 1 kHz to 10 MHz.
    fn sweep() -> AcSweepAnalysisOptions {
        AcSweepAnalysisOptions { start_frequency: 1.0e3, stop_frequency: 1.0e7, steps: 3, logarithmic: true }
    }
}

#[test]
fn the_phasor_of_a_resistor_current_is_its_voltage_over_its_resistance() {
    let (mut circuit, vin, vout) = FlowCircuits::low_pass();
    let (r1, c1) = (FlowCircuits::term("r1", "i"), FlowCircuits::term("c1", "q"));
    let solver = circuit.ac(AnalysisContext::default()).expect("ac");
    let result = solver.with_terms(vec![r1.clone(), c1.clone()]).solve_sweep(FlowCircuits::sweep()).expect("sweep");
    assert_eq!(result.len(), 3);
    for step in result.iter() {
        let current = step.term_phasor(&r1).expect("the term was asked for");
        let drop = step.get_node(&vin).expect("vin") - step.get_node(&vout).expect("vout");
        let bound = 1.0e-12 * current.norm();
        assert!((current - drop / RESISTANCE).norm() <= bound, "{current} at {} Hz", step.frequency);
        // The one path from `vout` to ground is the capacitor: the flow of its charge term is the same current. The
        // solve balances the node to the rounding of its admittances times the node's potential.
        let charging = step.term_phasor(&c1).expect("the term was asked for");
        assert!((charging - current).norm() <= 1.0e-9 * current.norm(), "{charging} against {current} at {} Hz", step.frequency);
    }
    // At the pole: 1 V over R + 1/(jωC) = R·(1 − j), so 1/(R·√2) at 45 degrees.
    let pole = result.get(1).expect("the second point");
    let current = pole.term_phasor(&r1).expect("the term was asked for");
    assert!((current.norm() - 7.071_067_811_865_475e-4).abs() <= 1.0e-9 * current.norm(), "{}", current.norm());
    assert!((current.arg().to_degrees() - 45.0).abs() <= 1.0e-9, "{}", current.arg().to_degrees());
}

#[test]
fn the_phasor_of_a_source_term_holds_its_own_stimulus() {
    // The source's term reads no unknown: its flow out of `out` is the 1 A it injects, −1 from `out` to ground, and
    // `r1` carries it back.
    let mut builder = CircuitBuilder::new("driven");
    let gnd = builder.ground();
    let out = builder.node("out");
    builder.device(circuit::AcCurrentSource::module(), "iin", &[("i", ParamValue::Real(1.0))], &[BindPort::Node(out.clone())]);
    CircuitBuilding::add_resistor(&mut builder, "r1", RESISTANCE, &out, &gnd);
    let mut circuit = builder.build().expect("build");
    let (iin, r1) = (FlowCircuits::term("iin", "i"), FlowCircuits::term("r1", "i"));
    let solver = circuit.ac(AnalysisContext::default()).expect("ac");
    let result = solver.with_terms(vec![iin.clone(), r1.clone()]).solve_sweep(FlowCircuits::sweep()).expect("sweep");
    for step in result.iter() {
        assert_eq!(step.term_phasor(&iin), Some(Complex64::new(-1.0, 0.0)));
        let returned = step.term_phasor(&r1).expect("the term was asked for");
        assert!((returned - Complex64::new(1.0, 0.0)).norm() <= 1.0e-12, "{returned}");
    }
}

#[test]
fn a_term_the_circuit_does_not_have_fails_the_sweep_by_name() {
    let (mut circuit, ..) = FlowCircuits::low_pass();
    for (asked, named) in [(FlowCircuits::term("r1", "nothing"), "`nothing`"), (FlowCircuits::term("r9", "i"), "`r9`")] {
        let solver = circuit.ac(AnalysisContext::default()).expect("ac");
        let error = solver.with_terms(vec![asked]).solve_sweep(FlowCircuits::sweep()).err().expect("no such term");
        assert!(error.to_string().contains(named), "{error}");
    }
}

#[test]
fn a_sweep_asked_for_no_term_gives_none() {
    let (mut circuit, ..) = FlowCircuits::low_pass();
    let result = circuit.ac(AnalysisContext::default()).expect("ac").solve_sweep(FlowCircuits::sweep()).expect("sweep");
    assert!(result.iter().all(|step| step.term_phasor(&FlowCircuits::term("r1", "i")).is_none()));
}

#[test]
fn the_divider_current_sensitivities_match_their_closed_form() {
    // i = V/(R1 + R2): di/dR1 = di/dR2 = -V/(R1 + R2)^2 = -6.25e-7 A/ohm and di/dV = 1/(R1 + R2) = 2.5e-4 A/V.
    let result = FlowCircuits::divider_sensitivity("r2", "i").expect("solve");
    for (instance, param, expected) in [("r1", "r", -6.25e-7), ("r2", "r", -6.25e-7), ("v1", "dc", 2.5e-4)] {
        let found = result.get("i(r2)", instance, param).expect("the term was asked for");
        assert!(((found - expected) / expected).abs() <= 1.0e-5, "d i(r2)/d {instance}.{param} = {found}, expected {expected}");
    }
}

#[test]
fn a_capacitor_carries_no_current_at_an_operating_point() {
    // The value of the capacitor's term is its charge, which moves with every param here; its flow does not.
    let result = FlowCircuits::divider_sensitivity("c1", "q").expect("solve");
    for (instance, param) in FlowCircuits::divider_params() {
        assert_eq!(result.get("i(c1)", &instance, &param), Some(0.0), "{instance}.{param}");
    }
}

#[test]
fn a_term_the_circuit_does_not_have_fails_the_sensitivity_by_name() {
    let error = FlowCircuits::divider_sensitivity("r2", "nothing").expect_err("no such term");
    assert!(error.to_string().contains("`nothing`"), "{error}");
}
