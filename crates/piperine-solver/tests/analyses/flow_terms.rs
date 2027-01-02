//! The flow of a term of an instance, read where every other quantity of an analysis is read: its phasor at each
//! frequency of an `ac` sweep, its sensitivity at the operating point, and its value at each accepted step of a
//! transient and of a periodic orbit. Every expected value is a closed form written beside its assertion.

use std::cell::RefCell;
use std::rc::Rc;

use num_complex::Complex64;

use piperine_device_fixtures::analog::FixtureModules;
use piperine_device_fixtures::circuit;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::solver_devices::truncation::StepSource;
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{
    AcSweepAnalysisOptions, AnalysisContext, CircuitBuilder, CircuitInstance, FlowTerm, Keep, NodeIdentifier, PssAnalysisOptions, SensitivityAnalysisOptions,
    SensitivityResult, Solver, StepObserver, StepView, TransientAnalysisOptions, TransientStep,
};

/// The resistance of every `r1` of this file, ohms.
const RESISTANCE: f64 = 1.0e3;
/// The capacitance that gives `RESISTANCE` a pole at 100 kHz, farads.
const CAPACITANCE: f64 = 1.5915494309189535e-9;

/// A driven low pass, and where its two nodes are read.
struct DrivenLowPass {
    /// The circuit.
    circuit: CircuitInstance,
    /// `vin` and `vout`, as a kept step names them.
    nodes: [NodeIdentifier; 2],
    /// `vin` and `vout`, as a step view indexes them.
    unknowns: [usize; 2],
}

/// What an observer of the low pass read at one step.
struct FlowRow {
    /// The voltage across `r1`.
    across: f64,
    /// The flow of `r1`'s term.
    resistor: Option<f64>,
    /// The flow of `c1`'s term.
    capacitor: Option<f64>,
    /// The flow of a term `r1` does not have.
    missing: Option<f64>,
}

/// Reads the terms of the low pass at each step.
struct FlowReader {
    /// The indices of `vin` and `vout`.
    unknowns: [usize; 2],
    /// The rows read, shared with the test.
    rows: Rc<RefCell<Vec<FlowRow>>>,
}

impl StepObserver for FlowReader {
    fn step(&mut self, step: &StepView<'_>) {
        let potential = |at: usize| step.unknown(self.unknowns[at]).expect("an unknown of the circuit");
        self.rows.borrow_mut().push(FlowRow {
            across: potential(0) - potential(1),
            resistor: step.term_value("r1", "i"),
            capacitor: step.term_value("c1", "q"),
            missing: step.term_value("r1", "nothing"),
        });
    }
}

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

    /// `r1` from `vin` to `vout` and `c1` from `vout` to ground, driven by `v1`: a 1 V step at 1 us when `stepped`,
    /// else a 1 V sine of 1 kHz with a capacitor of 1 uF. With the identifiers of `vin` and `vout` and their indices.
    fn driven(stepped: bool) -> DrivenLowPass {
        let mut builder = CircuitBuilder::new("driven_low_pass");
        let gnd = builder.ground();
        let (vin, vout) = (builder.node("vin"), builder.node("vout"));
        let ends = [BindPort::Node(vin.clone()), BindPort::Node(gnd.clone())];
        if stepped {
            builder.device(StepSource::module(), "v1", &[("at", ParamValue::Real(1.0e-6)), ("width", ParamValue::Real(1.0e-8))], &ends);
        } else {
            builder.device(circuit::SineSource::module(), "v1", &[("amp", ParamValue::Real(1.0)), ("freq", ParamValue::Real(1.0e3))], &ends);
        }
        CircuitBuilding::add_resistor(&mut builder, "r1", RESISTANCE, &vin, &vout);
        CircuitBuilding::add_capacitor(&mut builder, "c1", if stepped { CAPACITANCE } else { 1.0e-6 }, &vout, &gnd);
        let circuit = builder.build().expect("build");
        DrivenLowPass {
            circuit,
            nodes: [CircuitBuilding::node_id(&vin), CircuitBuilding::node_id(&vout)],
            unknowns: [vin.index().expect("an unknown"), vout.index().expect("an unknown")],
        }
    }

    /// A transient of the stepped circuit to 10 us that records `terms`.
    fn step_options(terms: Vec<FlowTerm>) -> TransientAnalysisOptions {
        let mut options = TransientAnalysisOptions::new(1.0e-5, 1.0e-8);
        options.record_terms = terms;
        options
    }

    /// The current of `r1` read from the potentials of a kept step.
    fn resistor_current(step: &TransientStep, nodes: &[NodeIdentifier; 2]) -> f64 {
        (step.get_node(&nodes[0]).expect("vin") - step.get_node(&nodes[1]).expect("vout")) / RESISTANCE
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
    // the three points asked for, a hundredfold apart from 1 kHz to 10 MHz: `all` below is not one of no points
    let frequencies: Vec<f64> = result.iter().map(|step| step.frequency).collect();
    assert_eq!(frequencies.len(), 3, "{frequencies:?}");
    for (frequency, expected) in frequencies.iter().zip([1.0e3, 1.0e5, 1.0e7]) {
        assert!((frequency / expected - 1.0).abs() <= 1.0e-12, "{frequencies:?}");
    }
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

#[test]
fn a_step_shows_the_flow_of_a_resistor() {
    let r1 = FlowCircuits::term("r1", "i");
    let DrivenLowPass { circuit, nodes, unknowns } = FlowCircuits::driven(true);
    let rows = Rc::new(RefCell::new(Vec::new()));
    let mut solver = Solver::new(circuit)
        .with_tran_opts(FlowCircuits::step_options(vec![r1.clone()]))
        .with_step_observer(Box::new(FlowReader { unknowns, rows: Rc::clone(&rows) }));
    let result = solver.tran().expect("tran").solve().expect("solve");
    let rows = rows.borrow();
    assert_eq!(rows.len(), result.len(), "one row per kept step, the start included");
    let mut largest = 0.0_f64;
    for (row, step) in rows.iter().zip(result.iter()) {
        let time = step.time();
        let observed = row.resistor.expect("the observer reads the term");
        assert!((observed - row.across / RESISTANCE).abs() <= 1.0e-12, "{observed} at {time:e} s");
        let kept = step.term_value(&r1).expect("the term was recorded");
        assert!((kept - FlowCircuits::resistor_current(step, &nodes)).abs() <= 1.0e-12, "{kept} at {time:e} s");
        // One loop: the companion current of the capacitor is the resistor's, never its charge.
        let charging = row.capacitor.expect("the observer reads the term");
        assert!((charging - observed).abs() <= 1.0e-9, "{charging} against {observed} at {time:e} s");
        assert_eq!(row.missing, None);
        largest = largest.max(observed.abs());
    }
    // The step puts nearly its whole 1 V across 1 kohm: the comparison above is not one of zeros.
    assert!(largest > 9.0e-4, "the largest current is {largest}");
}

#[test]
fn a_term_not_recorded_reads_none_and_one_the_circuit_does_not_have_is_refused() {
    let mut low_pass = FlowCircuits::driven(true);
    let options = FlowCircuits::step_options(Vec::new());
    let result = low_pass.circuit.transient(options, AnalysisContext::default()).expect("tran").solve().expect("solve");
    assert!(result.iter().all(|step| step.term_value(&FlowCircuits::term("r1", "i")).is_none()));
    let options = FlowCircuits::step_options(vec![FlowCircuits::term("r1", "nothing")]);
    let error = low_pass.circuit.transient(options, AnalysisContext::default()).err().expect("no such term");
    assert!(error.to_string().contains("`nothing`"), "{error}");
}

#[test]
fn recording_terms_moves_no_step() {
    let run = |terms: Vec<FlowTerm>| -> Vec<(u64, [u64; 2])> {
        let mut low_pass = FlowCircuits::driven(true);
        let result = low_pass.circuit.transient(FlowCircuits::step_options(terms), AnalysisContext::default()).expect("tran").solve().expect("solve");
        let bits = |step: &TransientStep, node: &NodeIdentifier| step.get_node(node).expect("a node").to_bits();
        result.iter().map(|step| (step.time().to_bits(), [bits(step, &low_pass.nodes[0]), bits(step, &low_pass.nodes[1])])).collect()
    };
    assert_eq!(run(vec![FlowCircuits::term("r1", "i"), FlowCircuits::term("c1", "q")]), run(Vec::new()));
}

#[test]
fn the_one_step_kept_carries_the_recorded_terms() {
    let mut low_pass = FlowCircuits::driven(true);
    let r1 = FlowCircuits::term("r1", "i");
    let options = FlowCircuits::step_options(vec![r1.clone()]).with_keep(Keep::Last);
    let result = low_pass.circuit.transient(options, AnalysisContext::default()).expect("tran").solve().expect("solve");
    let last = result.final_step().expect("one step");
    let kept = last.term_value(&r1).expect("the term was recorded");
    assert!((kept - FlowCircuits::resistor_current(last, &low_pass.nodes)).abs() <= 1.0e-12, "{kept}");
}

#[test]
fn every_step_of_an_orbit_carries_the_recorded_terms() {
    let mut low_pass = FlowCircuits::driven(false);
    let (r1, c1) = (FlowCircuits::term("r1", "i"), FlowCircuits::term("c1", "q"));
    let mut options = PssAnalysisOptions::new(1.0e-3);
    options.record_terms = vec![r1.clone(), c1.clone()];
    // The first step's companion current is the last step's, one period later: the orbit closes to the shooting
    // tolerance, in volts across `r1`.
    let closure = 2.0 * options.shoot_tolerance / RESISTANCE;
    let result = low_pass.circuit.pss(options, AnalysisContext::default()).expect("pss").solve().expect("orbit");
    assert!(result.trace.len() > 10, "{} steps", result.trace.len());
    for step in result.trace.iter() {
        let current = step.term_value(&r1).expect("the term was recorded");
        assert!((current - FlowCircuits::resistor_current(step, &low_pass.nodes)).abs() <= 1.0e-12, "{current} at {:e} s", step.time());
        let charging = step.term_value(&c1).expect("the term was recorded");
        assert!((charging - current).abs() <= closure, "{charging} against {current} at {:e} s", step.time());
    }
}

#[test]
fn the_step_at_a_stop_past_2_52_ticks_carries_its_terms_and_the_time_of_the_stop() {
    // past 2^52 ticks (about 4.5 s) the step at the stop is told as the stop and not as a sum a float off it: the kept step
    // and what is added to it once it is accepted are of one time
    let r1 = FlowCircuits::term("r1", "i");
    for stop in [11.8013, 11.9439, 12.0152] {
        let mut low_pass = FlowCircuits::driven(true);
        let mut options = TransientAnalysisOptions::new(stop, stop / 50.0);
        options.record_terms = vec![r1.clone()];
        let result = low_pass.circuit.transient(options, AnalysisContext::default()).expect("tran").solve().expect("solve");
        assert!(result.iter().all(|step| step.term_value(&r1).is_some()), "to {stop}");
        assert_eq!(result.final_step().expect("a last step").time(), stop);
    }
}
