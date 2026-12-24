//! Stamp-perturbation fallback for `∂F/∂p`:
//! devices whose function declares no partial against a param get their
//! parameter derivative by differencing two evaluations at the **same**
//! operating point (no re-solve), coexisting with devices that declare it in
//! one circuit, and the collector names every instance that needed the
//! fallback.

use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::solver_devices::sensitivity_fallback::{AnalyticConductance, FallbackConductance, ForwardedConductance, ScaledLimit, SilentGain, SilentLimit};

use piperine_abi::raw::RawDeviceType;
use piperine_solver::device_authoring::{AnalogReference, ParamValue, BindPort, Stamp};
use piperine_solver::prelude::{CircuitBuilder, CircuitInstance, AnalysisContext};
use piperine_solver::prelude::{ParamRequest, ParamStampCollector, SensitivityEngine};

// ── analytic and fallback coexist; both contribute; fallback named ───────────

#[test]
fn analytic_and_fallback_paths_coexist_and_the_fallback_is_named() {
    let (mut circuit, n1, _n2) = FallbackCircuit::circuit();
    let dc = circuit.dc(AnalysisContext::default()).unwrap().solve().expect("dc solve");
    let op = FallbackCircuit::op_vector(&circuit, &dc);

    let mut collector = ParamStampCollector::new(&mut circuit, AnalysisContext::default());

    let an = collector.collect(&ParamRequest { label: "gan".into(), param: "g".into() }, &[], &op).unwrap();
    let fb = collector.collect(&ParamRequest { label: "gfb".into(), param: "g".into() }, &[], &op).unwrap();

    // Engine attribution (DVG-07).
    assert_eq!(an.engine, SensitivityEngine::Analytic, "gan declares its param partial");
    assert_eq!(fb.engine, SensitivityEngine::StampPerturbation, "gfb declares none → fallback");

    // Both paths deliver ∂F/∂g = V(n1,n2) = 1.0 at node n1 (the gnd terminal is
    // ground for the fallback, so it lands only on n1 — the value is the check).
    let an_v = FallbackCircuit::right_hand_side_at(&an.stamps, &n1);
    let fb_v = FallbackCircuit::right_hand_side_at(&fb.stamps, &n1);
    assert!((an_v - 1.0).abs() < 1e-6, "analytic ∂F(n1)/∂g = V = 1.0, got {an_v}");
    assert!((fb_v - 1.0).abs() < 1e-3, "fallback ∂F(n1)/∂g = V = 1.0 (FD), got {fb_v}");

    // The collector names the fallback instance (DVG-07) — never a silent swap.
    assert!(collector.fallback_users.contains("gfb"), "fallback user reported by label");
    assert!(!collector.fallback_users.contains("gan"), "the analytic instance is not a fallback user");
}

// ── no re-solve: the operating point is untouched after collecting ───────────

#[test]
fn the_fallback_does_not_solve_the_operating_point_again() {
    let (mut circuit, n1, _n2) = FallbackCircuit::circuit();
    let dc_before = circuit.dc(AnalysisContext::default()).unwrap().solve().expect("dc solve");
    let op = FallbackCircuit::op_vector(&circuit, &dc_before);
    let v_before = dc_before.get_node(&CircuitBuilding::node_id(&n1)).unwrap();

    let mut collector = ParamStampCollector::new(&mut circuit, AnalysisContext::default());
    let _ = collector.collect(&ParamRequest { label: "gfb".into(), param: "g".into() }, &[], &op).unwrap();

    // Re-solving yields the same operating point: nothing the collector did
    // perturbed the converged solution (a re-solve would have been visible as
    // a changed voltage if state had been corrupted).
    let dc_after = circuit.dc(AnalysisContext::default()).unwrap().solve().expect("dc re-solve");
    let v_after = dc_after.get_node(&CircuitBuilding::node_id(&n1)).unwrap();

    // The parameter was restored (no residue) — the adjoint economy survives
    // because the fallback re-stamps only, never re-solves. The `g` the
    // re-solve's accepted solution read is the device's `VAR` watch.
    let bytes = circuit.bound().analog.var("gfb", "g").expect("VAR g").to_vec();
    let g_after = f64::from_le_bytes(bytes[..8].try_into().expect("an F64"));
    assert!((g_after - 1e-3).abs() < 1e-15, "param restored after perturbation: {g_after}");

    assert!((v_after - v_before).abs() < 1e-9, "operating point unchanged: {v_before} vs {v_after}");
}

// ── a host-written param is differenced around, and restored to, its written value ──

#[test]
fn the_fallback_restores_a_host_written_param() {
    let (mut circuit, n1, _n2) = FallbackCircuit::circuit();
    circuit.set("gfb", "g", ParamValue::Real(2e-3)).expect("host write");
    let dc = circuit.dc(AnalysisContext::default()).unwrap().solve().expect("dc solve");
    let op = FallbackCircuit::op_vector(&circuit, &dc);

    let mut collector = ParamStampCollector::new(&mut circuit, AnalysisContext::default());
    let fb = collector.collect(&ParamRequest { label: "gfb".into(), param: "g".into() }, &[], &op).unwrap();
    let fb_v = FallbackCircuit::right_hand_side_at(&fb.stamps, &n1);
    assert!((fb_v - 1.0).abs() < 1e-3, "fallback ∂F(n1)/∂g = V = 1.0 (FD), got {fb_v}");

    circuit.dc(AnalysisContext::default()).unwrap().solve().expect("dc re-solve");
    let bytes = circuit.bound().analog.var("gfb", "g").expect("VAR g").to_vec();
    let g_after = f64::from_le_bytes(bytes[..8].try_into().expect("an F64"));
    assert!((g_after - 2e-3).abs() < 1e-15, "the written value is restored, not the default: {g_after}");
}

// ── a part of the derivative the declared partials do not say is never left out ──

#[test]
fn a_limit_whose_input_is_silent_about_the_param_is_differenced() {
    // i = k * x with x = k * v: di/dk = 2 * k * v = 2e-3 at k = 1e-3 and v = 1; the declared partial says x = 1e-3 of it.
    let (engine, derivative) = FallbackCircuit::derivative(SilentLimit::module(), "k", &[], None);
    assert_eq!(engine, SensitivityEngine::StampPerturbation);
    assert!((derivative - 2.0e-3).abs() <= 1e-9, "di/dk = 2 k v = 2e-3, got {derivative:e}");
}

#[test]
fn a_declared_partial_after_a_difference_is_read_at_the_solution() {
    // i = g * x with x = scale * v: di/dg = x = 1e-3 at scale = 1e-3 and v = 1. The difference by `scale` leaves the limit at
    // the moved `scale`, 1e-6 of its value away.
    let mut b = CircuitBuilder::new("declared after differenced");
    let ground = b.ground();
    let node = b.node("n1");
    CircuitBuilding::add_voltage_source(&mut b, "v", 1.0, &node, &ground);
    b.device(ScaledLimit::module(), "x", &[("scale", ParamValue::Real(1e-3)), ("g", ParamValue::Real(1e-3))], &[BindPort::Node(node.clone())]);
    let mut circuit = b.build().expect("build");
    let dc = circuit.dc(AnalysisContext::default()).unwrap().solve().expect("dc solve");
    let op = FallbackCircuit::op_vector(&circuit, &dc);
    let mut collector = ParamStampCollector::new(&mut circuit, AnalysisContext::default());
    let mut collected = |param: &str| collector.collect(&ParamRequest { label: "x".into(), param: param.into() }, &[], &op).expect("the derivative");
    assert_eq!(collected("scale").engine, SensitivityEngine::StampPerturbation);
    let by_gain = collected("g");
    assert_eq!(by_gain.engine, SensitivityEngine::Analytic);
    let derivative = FallbackCircuit::right_hand_side_at(&by_gain.stamps, &node);
    assert!((derivative - 1e-3).abs() <= 1e-15, "di/dg = scale v = 1e-3, got {derivative:e}");
}

#[test]
fn a_steady_gain_that_a_silent_function_computes_is_differenced() {
    // i = g * v + (2 * g) * v: di/dg = 3 * v = 3; the declared partial says 1 of it.
    let (engine, derivative) = FallbackCircuit::derivative(SilentGain::module(), "g", &[], None);
    assert_eq!(engine, SensitivityEngine::StampPerturbation);
    assert!((derivative - 3.0).abs() <= 1e-6, "di/dg = 3 v = 3, got {derivative:e}");
}

#[test]
fn a_param_that_passes_through_an_element_of_an_array_net_keeps_its_whole_derivative() {
    // i = (g + from) * v with from = to = 2 * g: di/dg = 3 * v = 3. Over a net of its own the partials chain; over an element of an
    // array net they do not, and the derivative is differenced.
    let own = [BindPort::Net("line".into()), BindPort::Net("line".into())];
    let (engine, derivative) = FallbackCircuit::derivative(ForwardedConductance::module(), "g", &own, None);
    assert_eq!(engine, SensitivityEngine::Analytic);
    assert!((derivative - 3.0).abs() <= 1e-9, "over a net of its own: di/dg = 3, got {derivative:e}");
    let element = || BindPort::Window { net: "lines".into(), first: 1, length: 1 };
    let (engine, derivative) = FallbackCircuit::derivative(ForwardedConductance::module(), "g", &[element(), element()], Some("lines"));
    assert_eq!(engine, SensitivityEngine::StampPerturbation);
    assert!((derivative - 3.0).abs() <= 1e-6, "over an element of an array net: di/dg = 3, got {derivative:e}");
}

/// The circuit whose sensitivity falls back, its operating-point vector and right-hand side.
struct FallbackCircuit;

impl FallbackCircuit {

    /// The derivative by `param` of what `module`, on a node held at 1 V and on the discrete ports `ports`, adds to that node, and
    /// how it was computed; `array` names an array net of four reals to declare first.
    fn derivative(module: &'static RawDeviceType, param: &str, ports: &[BindPort], array: Option<&str>) -> (SensitivityEngine, f64) {
        let mut b = CircuitBuilder::new("whole derivative");
        let ground = b.ground();
        let node = b.node("n1");
        CircuitBuilding::add_voltage_source(&mut b, "v", 1.0, &node, &ground);
        if let Some(name) = array {
            b.array_net(name, 4, &[0; 8]);
        }
        let ports: Vec<BindPort> = std::iter::once(BindPort::Node(node.clone())).chain(ports.iter().cloned()).collect();
        b.device(module, "x", &[(param, ParamValue::Real(1e-3))], &ports);
        let mut circuit = b.build().expect("build");
        let dc = circuit.dc(AnalysisContext::default()).unwrap().solve().expect("dc solve");
        let op = Self::op_vector(&circuit, &dc);
        let mut collector = ParamStampCollector::new(&mut circuit, AnalysisContext::default());
        let collected = collector.collect(&ParamRequest { label: "x".into(), param: param.into() }, &[], &op).expect("the derivative");
        (collected.engine, Self::right_hand_side_at(&collected.stamps, &node))
    }

    /// 1 V across two parallel conductors: one declaring its param partial, one
    /// not. Each sees V(n1, gnd) = 1.0 → ∂(g·V)/∂g = 1.0.
    fn circuit() -> (CircuitInstance, AnalogReference, AnalogReference) {
        let mut b = CircuitBuilder::new("t6");
        let n2 = b.ground();
        let n1 = b.node("n1");
        CircuitBuilding::add_voltage_source(&mut b, "v", 1.0, &n1, &n2);
        let ports = [BindPort::Node(n1.clone()), BindPort::Node(n2.clone())];
        b.device(AnalyticConductance::module(), "gan", &[("g", ParamValue::Real(1e-3))], &ports);
        b.device(FallbackConductance::module(), "gfb", &[("g", ParamValue::Real(1e-3))], &ports);
        (b.build().expect("build"), n1, n2)
    }

    /// The op vector helper `op_vector`.
    fn op_vector(circuit: &CircuitInstance, dc: &piperine_solver::prelude::DcAnalysisResult) -> Vec<f64> {
        let pairs: Vec<(usize, f64)> = circuit
            .netlist()
            .all_references()
            .iter()
            .filter_map(|r| Some((r.index()?, dc.get(r.variable().clone())?)))
            .collect();
        let n = pairs.iter().map(|(i, _)| i + 1).max().unwrap_or(0);
        let mut op = vec![0.0; n];
        for (i, v) in pairs {
            op[i] = v;
        }
        op
    }

    /// Sum the `Stamp::RightHandSide` values whose reference matches `node` (the ∂F_node/∂g).
    fn right_hand_side_at(stamps: &[Stamp<AnalogReference, f64>], node: &AnalogReference) -> f64 {
        stamps
            .iter()
            .filter_map(|s| match s { Stamp::RightHandSide(r, v) if r.index() == node.index() => Some(*v), _ => None })
            .sum()
    }
}
