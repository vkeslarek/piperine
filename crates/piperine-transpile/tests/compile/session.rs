//! A session never calls the compiler (checks C22, C23): the compiled RC and diode circuits run `Dc`, `Ac` and a transient, and a
//! `set` of a non-structural param between analyses is applied and read in the next result,
//! while the log of a counting compiler wrapper, which saw the build, does not grow by a line.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use piperine_ir::Ir;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_solver::prelude::{
    AcSweepAnalysisOptions, CircuitInstance, AnalysisContext, NodeIdentifier, ParamValue, Tolerances, TransientAnalysisOptions,
};
use piperine_transpile::{Compiled, Settings, Transpiler};

use piperine_ir_fixtures::circuits;

use circuits::HandCircuits;

/// Writing an executable and exec'ing it races with another thread's `fork` holding the write
/// descriptor (ETXTBSY); the tests here take turns.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// A compiler wrapper in a directory of its own: logs each call's arguments to `rustc.log`, then
/// runs the real `rustc`.
struct Counting {
    _directory: tempfile::TempDir,
    program: PathBuf,
    log: PathBuf,
    cache: PathBuf,
}

impl Counting {
    fn new() -> Counting {
        let dir = tempfile::tempdir().expect("a temp dir");
        let program = dir.path().join("rustc");
        let log = dir.path().join("rustc.log");
        let text = format!("#!/bin/sh\nREAL=$(command -v rustc)\necho \"$@\" >> {}\nexec \"$REAL\" \"$@\"\n", log.display());
        std::fs::write(&program, text).expect("write the wrapper");
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        let cache = dir.path().join("cache");
        Counting { _directory: dir, program, log, cache }
    }

    fn compile(&self, ir: &Ir) -> Compiled {
        let settings = Settings::new(Some(self.program.clone()), self.cache.clone());
        Transpiler::new(Arc::new(ir.clone())).unwrap_or_else(|e| panic!("{e}")).compile(&settings).unwrap_or_else(|e| panic!("{e}"))
    }

    /// The compiler calls so far, `-vV` probes included.
    fn calls(&self) -> usize {
        std::fs::read_to_string(&self.log).unwrap_or_default().lines().count()
    }
}

/// The solver node of a design path.
struct SessionNode;

impl SessionNode {
    /// The solver node of the design node at `path`.
    fn node(ir: &Ir, path: &str) -> NodeIdentifier {
        NodeIdentifier::Anonymous(ir.node_at(path).unwrap_or_else(|| panic!("no node {path}")).id().index())
    }
}

/// A circuit read at a node: its DC value, its AC magnitude, its transient.
struct CircuitReading;

impl CircuitReading {
    fn dc(circuit: &mut CircuitInstance, id: &NodeIdentifier) -> f64 {
        let result = circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("solve");
        result.get_node(id).expect("the node is solved")
    }

    fn ac_magnitude(circuit: &mut CircuitInstance, id: &NodeIdentifier, hz: f64) -> f64 {
        let opts = AcSweepAnalysisOptions { start_frequency: hz, stop_frequency: hz, steps: 1, logarithmic: false };
        let mut ac = circuit.ac(AnalysisContext::default()).expect("ac");
        ac.solve_sweep(opts).expect("sweep").get(0).expect("one point").get_node(id).expect("the node").norm()
    }

    fn follow(circuit: &mut CircuitInstance, id: &NodeIdentifier, stop: f64) -> Vec<(f64, f64)> {
        let opts = TransientAnalysisOptions::new(stop, stop / 400.0);
        let result = circuit.transient(opts, AnalysisContext::default()).expect("transient").solve().expect("solve");
        result.iter().map(|s| (s.time(), s.get_node(id).expect("the node"))).collect()
    }
}

// RS-04 AC 6: `Dc` on the diode circuit and the RC, `Ac` on the RC and a transient of the held
// RC invoke the compiler 0 times; the build before them did call it.
#[test]
fn no_analysis_runs_the_compiler() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let compiler = Counting::new();
    let (diode_ir, rc_ir, held_ir) = (HandCircuits::diode(), HandCircuits::rc_lowpass(), HandCircuits::rc_held());
    let diode = compiler.compile(&diode_ir);
    let rc = compiler.compile(&rc_ir);
    let held = compiler.compile(&held_ir);
    let built = compiler.calls();
    assert!(built >= 3, "the builds called the compiler ({built} calls)");

    let mut circuit = diode.circuit().unwrap_or_else(|e| panic!("circuit: {e}"));
    let a = SessionNode::node(&diode_ir, "DiodeCircuit.a");
    let vd = circuit.dc(AnalysisContext { tolerances: Tolerances { reltol: 1e-12, vntol: 1e-14, abstol: 1e-16, ..Tolerances::default() }, ..AnalysisContext::default() })
        .expect("dc").solve().expect("solve").get_node(&a).expect("v(a)");
    assert!(vd > 0.3 && vd < 0.8, "a forward-biased junction: v(a) = {vd}");

    let mut circuit = rc.circuit().unwrap_or_else(|e| panic!("circuit: {e}"));
    let out = SessionNode::node(&rc_ir, "RcLowpass.out");
    let m = CircuitReading::ac_magnitude(&mut circuit, &out, 100e3);
    assert!((m - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9, "-3 dB at the corner: |v(out)| = {m}");

    let mut circuit = held.circuit().unwrap_or_else(|e| panic!("circuit: {e}"));
    let out = SessionNode::node(&held_ir, "RcHeld.out");
    let rc_time = 1000.0 * HandCircuits::FARADS;
    let steps = CircuitReading::follow(&mut circuit, &out, rc_time);
    let (_, v) = *steps.last().expect("steps");
    assert!((v - (1.0 - (-1.0_f64).exp())).abs() < 1e-3, "out at RC: {v}");

    assert_eq!(compiler.calls(), built, "no analysis ran the compiler");
}

// RS-04 AC 7: a `set` of a non-structural param between analyses is applied (the next result
// changes) and invokes the compiler 0 times: the diode's source voltage, then the RC's resistor.
#[test]
fn a_set_between_analyses_runs_no_compiler_and_applies() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let compiler = Counting::new();
    let diode_ir = HandCircuits::diode();
    let rc_ir = HandCircuits::rc_lowpass();
    let diode = compiler.compile(&diode_ir);
    let rc = compiler.compile(&rc_ir);
    let built = compiler.calls();

    let mut circuit = diode.circuit().unwrap_or_else(|e| panic!("circuit: {e}"));
    let a = SessionNode::node(&diode_ir, "DiodeCircuit.a");
    let before = CircuitReading::dc(&mut circuit, &a);
    circuit.set("DiodeCircuit.v1", "dc", ParamValue::Real(0.5)).expect("set the source");
    let after = CircuitReading::dc(&mut circuit, &a);
    assert!(after < before, "a lower source gives a lower junction voltage: {before} then {after}");
    circuit.set("DiodeCircuit.v1", "dc", ParamValue::Real(0.8)).expect("set the source back");
    assert_eq!(CircuitReading::dc(&mut circuit, &a).to_bits(), before.to_bits(), "the same param gives the same result");

    // 1 k and 1.59 nF: -3 dB at 100 kHz; 2 k halves the corner, so at 100 kHz the gain falls.
    let mut circuit = rc.circuit().unwrap_or_else(|e| panic!("circuit: {e}"));
    let out = SessionNode::node(&rc_ir, "RcLowpass.out");
    let corner = CircuitReading::ac_magnitude(&mut circuit, &out, 100e3);
    circuit.set("RcLowpass.r1", "r", ParamValue::Real(2000.0)).expect("set the resistor");
    let doubled = CircuitReading::ac_magnitude(&mut circuit, &out, 100e3);
    let expected = 1.0 / (1.0 + (2.0 * std::f64::consts::PI * 100e3 * 2000.0 * HandCircuits::FARADS).powi(2)).sqrt();
    assert!((doubled - expected).abs() < 1e-9, "|v(out)| with 2 k: {doubled} vs {expected}");
    assert!(doubled < corner, "{doubled} < {corner}");

    assert_eq!(compiler.calls(), built, "a set ran no compiler");
}

/// `Hold` selects the kind of its branch by whether `held_at` is given, and reads the value in the equation alone.
const HELD: &str = "\
pub module Source(p: Electrical) {}
analog for Source { v(p, gnd) +> 1.0; }
pub module Series(p: Electrical, n: Electrical) {}
analog for Series { i(p, n) +> v(p, n) / 1k; }
pub module Hold(a: Electrical) { held_at: Option<f64>; }
analog for Hold { if held_at.is_some() && analysis(Analysis::Transient) && is_static() { v(a, gnd) +> held_at.unwrap_or(0.0); } else { i(a, gnd) +> v(a, gnd) / 1k; } }
module Top() {
    signal s: Electrical;
    signal a: Electrical;
    let source = Source(s);
    let series = Series(s, a);
    let device = Hold(a) { held_at: Some(0.2) };
}
";

#[test]
fn a_write_that_changes_the_variant_a_body_was_built_for_is_refused_by_its_where_condition() {
    // ABI §9.3: the param is no `STRUCTURAL` one, and the device's own where condition refuses the write, with no host
    // that knows the design in between
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|held| held.into_inner());
    let ir = SourceElaboration::ir(HELD, "Top");
    let compiled = Counting::new().compile(&ir);
    let mut circuit = compiled.circuit().unwrap_or_else(|e| panic!("circuit: {e}"));
    let refused = circuit.set("Top.device", "held_at", ParamValue::Integer(0)).expect_err("`None` where `Some` was built").to_string();
    assert!(refused.contains("variant of held_at"), "{refused}");
}
