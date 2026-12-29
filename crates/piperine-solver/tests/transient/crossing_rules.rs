//! Crossings across operating points and the run errors of crossings and step caps (docs/spec Part IV §13 rule 5, Part V §16.1 rule 2, §17.2 rule 5, §17.3): a `CROSS` watch compares successive solutions, so it fires in
//! the round of an operating point that moves it above zero, and at a later operating point of
//! the same circuit; an invalid `ttol` or `etol` is `E0510`, an invalid step cap `E0509`.

use piperine_device_fixtures::circuit;
use piperine_device_fixtures::solver_devices::crossing_rules::{LogWatch, Riser, ToleranceWatch};
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::mixed_design;
use std::cell::RefCell;
use std::rc::Rc;

use piperine_abi::layout::{HIGH, LOW};
use piperine_abi::raw::RawDeviceType;
use piperine_solver::prelude::NetKey;
use piperine_solver::device_authoring::{ParamValue, BindPort};
use piperine_solver::prelude::{CircuitBuilder, AnalysisContext, Solver, TransientAnalysisOptions};
use piperine_solver::protocol::{SideAnalysisKind, SideObservation, ObservationKind, Sink};

struct Collect(Rc<RefCell<Vec<SideObservation>>>);

impl Sink for Collect {
    fn observe(&mut self, o: &SideObservation) {
        self.0.borrow_mut().push(o.clone());
    }
}

// ─── SCX-02 ─────────────────────────────────────────────────────────────────

#[test]
fn a_crossing_between_operating_point_rounds_fires_in_the_later_round() {
    // SCX-02 AC 6 (§13 rule 5: two rounds of an operating point, "fires in the round that
    // follows"): round 1 solves the riser at 0 V, below the comparator's 0.5 V; the START
    // reaction raises it; round 2 solves 1 V. The comparator fires once, in the operating
    // point, and `out` is HIGH after it.
    let mut b = CircuitBuilder::new("rounds");
    let gnd = b.ground();
    let a = b.node("a");
    let r = b.node("r");
    b.device(RiserCircuit::riser(), "src", &[], &[BindPort::Node(a.clone())]);
    CircuitBuilding::add_voltage_source(&mut b, "vr", 0.5, &r, &gnd);
    b.device(mixed_design::Comparator::module(), "cmp", &[], &[BindPort::Node(a), BindPort::Node(r), RiserCircuit::net("out")]);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut solver = Solver::new(b.build().expect("build")).with_sink(Box::new(Collect(Rc::clone(&seen)))).build();
    solver.dc().expect("dc").solve().expect("the operating point");
    let fired: Vec<SideObservation> =
        seen.borrow().iter().filter(|o| o.kind == ObservationKind::Crossing && o.path == "cmp.up").cloned().collect();
    assert_eq!(fired.len(), 1, "{fired:?}");
    assert_eq!(fired[0].analysis, SideAnalysisKind::OperatingPoint);
    assert_eq!(mixed_design::ReactionCounts::of("comparator"), 1);
    let bound = solver.circuit().bound();
    assert_eq!(bound.digital.read(bound.names.nets[&NetKey::Wire("out".into())]), HIGH);
}

#[test]
fn a_crossing_between_two_operating_points_fires_at_the_later() {
    // SCX-02 AC 7 (§16.1 rule 2: "cross compares the last solution of one point with the first
    // of the next"): a source at 0.3 V against 0.5 V, then set to 0.7 V for the next operating
    // point of the same circuit. Nothing fires at the first, the comparator fires at the second.
    let mut b = CircuitBuilder::new("points");
    let gnd = b.ground();
    let a = b.node("a");
    let r = b.node("r");
    CircuitBuilding::add_voltage_source(&mut b, "va", 0.3, &a, &gnd);
    CircuitBuilding::add_voltage_source(&mut b, "vr", 0.5, &r, &gnd);
    b.device(mixed_design::Comparator::module(), "cmp", &[], &[BindPort::Node(a), BindPort::Node(r), RiserCircuit::net("out")]);
    let mut circuit = b.build().expect("build");
    circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("point 1");
    let out = |c: &piperine_solver::prelude::CircuitInstance| {
        let bound = c.bound();
        bound.digital.read(bound.names.nets[&NetKey::Wire("out".into())]).to_vec()
    };
    assert_eq!(mixed_design::ReactionCounts::of("comparator"), 0, "0.3 V: nothing fires");
    assert_eq!(out(&circuit), LOW);
    circuit.set("va", "dc", ParamValue::Real(0.7)).expect("set");
    circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("point 2");
    assert_eq!(mixed_design::ReactionCounts::of("comparator"), 1, "0.3 V then 0.7 V: it fires at the later point");
    assert_eq!(out(&circuit), HIGH);
}

#[test]
fn an_invalid_ttol_or_etol_fails_the_analysis_with_e0510() {
    // SCX-03 AC 8 (§17.3 resolution): a ttol or etol that is not finite and positive
    for which in ["ttol", "etol"] {
        for bad in [0.0, -1.0e-12, f64::NAN, f64::INFINITY] {
            let err = RiserCircuit::failing(|b, top| {
                let gnd = b.ground();
                let r = b.node("r");
                CircuitBuilding::add_voltage_source(b, "vr", 0.5, &r, &gnd);
                b.device(ToleranceComparison::tolerance_comparator(), "cmp", &[(which, ParamValue::Real(bad))], &[BindPort::Node(top), BindPort::Node(r)]);
            });
            assert!(
                err.contains("E0510") && err.contains("`cmp`") && err.contains("`rise`") && err.contains(which),
                "{which} = {bad}: {err:?}"
            );
        }
    }
    let ok = RiserCircuit::failing(|b, top| {
        let gnd = b.ground();
        let r = b.node("r");
        CircuitBuilding::add_voltage_source(b, "vr", 0.5, &r, &gnd);
        b.device(ToleranceComparison::tolerance_comparator(), "cmp", &[], &[BindPort::Node(top), BindPort::Node(r)]);
    });
    assert_eq!(ok, "", "1 ps and 1 ps are valid");
}

#[test]
fn an_invalid_step_cap_fails_the_analysis_with_e0509() {
    // SCX-03 AC 9 (§17.2 rule 5 and its resolution): a step cap the watch holds that is not
    // finite and positive. At the solver `+∞` is the internal encoding of a `bound_step` not
    // executed at this solution and caps nothing (ABI §6.6, the step bound); an executed
    // `bound_step(inf)` never reaches the watch, the generated code faults it as E0509 first
    // (`source_environment::a_non_positive_bound_step_is_e0509`).
    for bad in [0.0, -1.0e-9, f64::NAN, f64::NEG_INFINITY] {
        let err = RiserCircuit::failing(|b, top| {
            b.device(mixed_design::Capped::module(), "cc", &[("cap", ParamValue::Real(bad))], &[BindPort::Node(top)]);
        });
        assert!(err.contains("E0509") && err.contains("`cc`") && err.contains("watch `step_bound:cap:0`"), "cap {bad}: {err:?}");
    }
    let ok = RiserCircuit::failing(|b, top| {
        b.device(mixed_design::Capped::module(), "cc", &[("cap", ParamValue::Real(1.0e-6))], &[BindPort::Node(top)]);
    });
    assert_eq!(ok, "", "1 µs is valid");
    let infinite = RiserCircuit::failing(|b, top| {
        b.device(mixed_design::Capped::module(), "cc", &[("cap", ParamValue::Real(f64::INFINITY))], &[BindPort::Node(top)]);
    });
    assert_eq!(infinite, "", "the watch encodes `not executed` as +∞: it caps nothing");
}

#[test]
fn core05_ac1_cross_e_has_no_etol_default_abstol() {
    // CORE-05 AC 1 (§17.3 rule 2): a `cross` with no `etol` of a nature whose `ABSTOL` is 0.2 V is printed with that tolerance
    // on its crossing (`a_cross_with_no_etol_takes_the_abstol_of_the_nature_it_crosses`): the landing is accepted at the first
    // solution under it, above the session's 1 uV, which a crossing with no tolerance of its own is located to.
    let excess = |etol: f64| {
        let mut b = CircuitBuilder::new("abstol");
        let gnd = b.ground();
        let (top, r) = (b.node("top"), b.node("r"));
        b.device(circuit::SineSource::module(), "v1", &[("amp", ParamValue::Real(1.0)), ("freq", ParamValue::Real(1.0e3))], &[BindPort::Node(top.clone()), BindPort::Node(gnd.clone())]);
        CircuitBuilding::add_voltage_source(&mut b, "vr", 0.5, &r, &gnd);
        b.device(ToleranceComparison::tolerance_comparator(), "cmp", &[("etol", ParamValue::Real(etol))], &[BindPort::Node(top), BindPort::Node(r)]);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let mut options = TransientAnalysisOptions::new(2.0e-4, 1.0e-5);
        options.max_time_step = 1.0e-5;
        let mut solver = Solver::new(b.build().expect("build")).with_sink(Box::new(Collect(Rc::clone(&seen)))).with_tran_opts(options).build();
        solver.tran().expect("tran").solve().expect("runs");
        let fired: Vec<f64> = seen.borrow().iter().filter(|o| o.kind == ObservationKind::Crossing && o.path == "cmp.up").map(|o| o.time).collect();
        assert_eq!(fired.len(), 1, "{fired:?}");
        (2.0e3 * std::f64::consts::PI * fired[0]).sin() - 0.5
    };
    // steps of at most 10 us move the 1 kHz sine by at most 0.063 V, so the first solution past the crossing is under 0.2 V
    let coarse = excess(0.2);
    assert!(coarse > 1.0e-6 && coarse < 0.2, "accepted under the nature's tolerance: {coarse:e}");
    let fine = excess(1.0e-6);
    assert!(fine < 1.1e-6, "located under 1 uV: {fine:e}");
}

#[test]
fn diag03_ac4_expression_cross_not_finite_raise_w0501_crossing() {
    // DIAG-03 AC 4 (§14.9.3, §17.3): `ln(v(top))` of a 2 V 1 kHz sine is not finite where `top` is not positive (the
    // operating point, and the second half period): the crossing does not fire there, `W0501` is raised under the
    // instance and the transient goes on. It crosses zero once, rising, at `v(top) = 1` (about 83 us).
    let mut b = CircuitBuilder::new("warned");
    let gnd = b.ground();
    let top = b.node("top");
    b.device(circuit::SineSource::module(), "v1", &[("amp", ParamValue::Real(2.0)), ("freq", ParamValue::Real(1.0e3))], &[
        BindPort::Node(top.clone()),
        BindPort::Node(gnd.clone()),
    ]);
    b.device(LogWatch::module(), "cmp", &[], &[BindPort::Node(top), BindPort::Node(gnd)]);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut solver = Solver::new(b.build().expect("build"))
        .with_sink(Box::new(Collect(Rc::clone(&seen))))
        .with_tran_opts(TransientAnalysisOptions::new(1.0e-3, 1.0e-6))
        .build();
    solver.tran().expect("tran").solve().expect("a non-finite crossing fails nothing");
    let seen = seen.borrow();
    let warnings: Vec<&SideObservation> = seen.iter().filter(|o| matches!(o.kind, ObservationKind::Warning { .. })).collect();
    assert!(warnings.iter().all(|o| o.path == "cmp" && matches!(o.kind, ObservationKind::Warning { code: "W0501", .. })), "{warnings:?}");
    assert!(warnings.iter().all(|o| o.time == 0.0 || o.time > 0.5e-3 - 1.0e-9), "only where top is not positive: {warnings:?}");
    assert!(warnings.iter().any(|o| o.time > 0.5e-3), "the second half period warns");
    let fired: Vec<&SideObservation> = seen.iter().filter(|o| o.kind == ObservationKind::Crossing && o.path == "cmp.up").collect();
    assert_eq!(fired.len(), 1, "{fired:?}");
    assert!((fired[0].time - 1.0e-3 / 12.0).abs() < 1.0e-8, "sin(2π·1000·t) = 1/2 at t = 1/12 ms: {}", fired[0].time);
}

/// The rising and failing circuits the crossing rules run.
struct RiserCircuit;

impl RiserCircuit {
    /// The net helper `net`.
    fn net(name: &str) -> BindPort {
        BindPort::Net(name.to_string())
    }

    /// The riser helper `riser`.
    fn riser() -> &'static RawDeviceType {
        Riser::module()
    }

    /// A transient of the 1 V 1 kHz sine with `add` placed on it; the error text.
    fn failing(add: impl FnOnce(&mut CircuitBuilder, piperine_solver::device_authoring::AnalogReference)) -> String {
        let mut b = CircuitBuilder::new("failing");
        let gnd = b.ground();
        let top = b.node("top");
        b.device(circuit::SineSource::module(), "v1", &[("amp", ParamValue::Real(1.0)), ("freq", ParamValue::Real(1.0e3))], &[
            BindPort::Node(top.clone()),
            BindPort::Node(gnd),
        ]);
        add(&mut b, top);
        let mut solver =
            Solver::new(b.build().expect("build")).with_tran_opts(TransientAnalysisOptions::new(1.0e-4, 1.0e-6)).build();
        match solver.tran().expect("tran").solve() {
            Ok(_) => String::new(),
            Err(e) => e.to_string(),
        }
    }
}

/// The tolerance two crossing times are compared with.
struct ToleranceComparison;

impl ToleranceComparison {
    /// The tol comparator helper `tolerance_comparator`.
    fn tolerance_comparator() -> &'static RawDeviceType {
        ToleranceWatch::module()
    }

    // ─── SCX-03 ─────────────────────────────────────────────────────────────────
}
