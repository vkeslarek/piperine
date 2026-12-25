//! `.sens` DC sensitivity: analytic divider references,
//! agreement with the difference of two solves on a nonlinear (diode) circuit, and the
//! loud-error paths (unknown element/param, non-analog output).

use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::circuits::NodeMap;
use piperine_solver::prelude::{CircuitInstance, AnalysisContext, CircuitNet, DcSolver, ParamValue, SensitivityAnalysisOptions};

/// Divider analytics: `v(mid) = V·r2/(r1+r2)` →
/// `∂v(mid)/∂r2 = V·r1/(r1+r2)² = 2.5e-3 V/Ω` and `∂v(mid)/∂v1.dc = 0.5`.
#[test]
fn divider_sensitivities_match_analytic_values() {
    let (mut circuit, info) = SensitivityCircuit::build("Top");
    let mid = CircuitBuilding::net_for(&circuit, &info, "mid");
    let opts = SensitivityAnalysisOptions::new(
        vec![mid.clone()],
        vec![("r2".into(), "r".into()), ("v1".into(), "dc".into())],
    );
    let result = circuit.sensitivity(opts, AnalysisContext::default()).expect("sens").solve().expect("solve");

    let d_r2 = result.get(mid.label(), "r2", "r").expect("d(mid)/d(r2.r)");
    let analytic = 10.0 * 1.0e3 / (2.0e3_f64).powi(2); // 2.5e-3
    assert!(
        ((d_r2 - analytic) / analytic).abs() < 1.0e-6,
        "d v(mid)/d r2.r = {d_r2} vs analytic {analytic}"
    );

    let d_v = result.get(mid.label(), "v1", "dc").expect("d(mid)/d(v1.dc)");
    assert!(((d_v - 0.5) / 0.5).abs() < 1.0e-6, "d v(mid)/d v1.dc = {d_v} vs 0.5");
}

/// Nonlinear (diode) circuit: each sensitivity is that of two operating points the param apart by 1e-3 of its value, solved to 1e-9,
/// within 1e-5 relative, and that by `r1` has the physical sign (raising it drops the diode voltage).
#[test]
fn diode_sensitivity_is_that_of_two_solves_and_signed() {
    let (mut circuit, info) = SensitivityCircuit::build("DiodeTop");
    let mid = CircuitBuilding::net_for(&circuit, &info, "mid");
    let params = [("r1", "r"), ("d1", "is_sat"), ("v1", "dc")];
    let opts = SensitivityAnalysisOptions::new(vec![mid.clone()], params.map(|(label, param)| (label.into(), param.into())).to_vec());
    let result = circuit.sensitivity(opts, AnalysisContext::default()).expect("sens").solve().expect("solve");
    let by_resistance = result.get(mid.label(), "r1", "r").expect("d(mid)/d(r1.r)");
    assert!(by_resistance < 0.0, "raising r1 must lower the diode node: {by_resistance}");

    let mut context = AnalysisContext::default();
    context.tolerances.reltol = 1.0e-9;
    context.tolerances.vntol = 1.0e-12;
    context.tolerances.abstol = 1.0e-15;
    for (label, param) in params {
        let found = result.get(mid.label(), label, param).expect("asked");
        let held = SensitivityCircuit::real(&circuit, label, param);
        let mut solved = |value: f64| {
            circuit.set(label, param, ParamValue::Real(value)).expect("set");
            DcSolver::new(&mut circuit, context.clone()).expect("dc").solve().expect("solves").get_net(&mid).expect("mid")
        };
        let step = 1.0e-3 * held;
        let differenced = (solved(held + step) - solved(held - step)) / (2.0 * step);
        solved(held);
        assert!(((found - differenced) / differenced).abs() < 1.0e-5, "{label}.{param}: {found} against {differenced}");
    }
}

/// The capacitor of the RC fixture is open at the operating point: the sensitivity by its capacitance is 0, and not missing.
#[test]
fn a_param_no_equilibrium_reads_has_the_sensitivity_zero() {
    let (mut circuit, info) = SensitivityCircuit::build("RcTop");
    let mid = CircuitBuilding::net_for(&circuit, &info, "mid");
    let opts = SensitivityAnalysisOptions::new(vec![mid.clone()], vec![("c1".into(), "c".into())]);
    let result = circuit.sensitivity(opts, AnalysisContext::default()).expect("sens").solve().expect("solve");
    assert_eq!(result.get(mid.label(), "c1", "c"), Some(0.0));
}

/// Loud errors: unknown element, unknown parameter (naming the available
/// ones), a Rebuild-class (presence-flipping) parameter, and a
/// digital/pseudo output net.
#[test]
fn sensitivity_error_paths_are_loud() {
    let (mut circuit, info) = SensitivityCircuit::build("Top");
    let mid = CircuitBuilding::net_for(&circuit, &info, "mid");

    let err = circuit
        .sensitivity(
            SensitivityAnalysisOptions::new(vec![mid.clone()], vec![("nope".into(), "r".into())]),
            AnalysisContext::default(),
        )
        .expect("sens")
        .solve()
        .expect_err("unknown element");
    assert!(err.to_string().contains("nope"), "names the element: {err}");

    let err = circuit
        .sensitivity(
            SensitivityAnalysisOptions::new(vec![mid], vec![("r2".into(), "bogus".into())]),
            AnalysisContext::default(),
        )
        .expect("sens")
        .solve()
        .expect_err("unknown param");
    assert!(err.to_string().contains("bogus"), "names the param: {err}");

    // Non-addressable output: a digital net is not a solved analog net — loud.
    let digital = CircuitNet::digital(0, "d0");
    let err = circuit
        .sensitivity(
            SensitivityAnalysisOptions::new(vec![digital], vec![("r2".into(), "r".into())]),
            AnalysisContext::default(),
        )
        .expect("sens")
        .solve()
        .expect_err("digital output");
    assert!(
        err.to_string().contains("not a solved analog net"),
        "names the output class: {err}"
    );
}

/// A presence-queried optional param that was never given is
/// Rebuild-class (the given-mask is baked at build): there is no derivative
/// across a rebuild boundary, so the analysis fails
/// loud naming the param.
#[test]
fn sensitivity_rebuild_class_param_fails_loud() {
    let (mut circuit, info) = SensitivityCircuit::build("OptTop");
    let mid = CircuitBuilding::net_for(&circuit, &info, "mid");

    let err = circuit
        .sensitivity(
            SensitivityAnalysisOptions::new(vec![mid], vec![("r1".into(), "w".into())]),
            AnalysisContext::default(),
        )
        .expect("sens")
        .solve()
        .expect_err("Rebuild-class param");
    let msg = err.to_string();
    assert!(msg.contains("w"), "names the param: {msg}");
    assert!(msg.contains("Rebuild"), "names the invalidation class: {msg}");

    // The given-at-build scalar param stays Restamp-class and solves fine.
    let opts = SensitivityAnalysisOptions::new(
        vec![CircuitBuilding::net_for(&circuit, &info, "mid")],
        vec![("r2".into(), "r".into())],
    );
    circuit.sensitivity(opts, AnalysisContext::default()).expect("sens").solve().expect("restampable param solves");
}

/// The circuit the sensitivity tests differentiate.
struct SensitivityCircuit;

impl SensitivityCircuit {
    /// The build helper `build`.
    fn build(top: &str) -> (CircuitInstance, NodeMap) {
        CircuitBuilding::divider_fixture(top)
    }

    /// The real the param `param` of `label` starts from.
    fn real(circuit: &CircuitInstance, label: &str, param: &str) -> f64 {
        let bound = circuit.bound();
        let net = bound.names.params[&(label.to_string(), param.to_string())];
        let bytes = &bound.digital.plan().nets[net.0 as usize].initial_value;
        f64::from_le_bytes(bytes[..8].try_into().expect("8 bytes"))
    }
}
