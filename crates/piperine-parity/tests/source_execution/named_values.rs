//! Scope: module-body `let`s an `analog` block reads twice (§8.2, Appendix C.1.1), compiled and run against their
//! inlined twins: a `let` that cannot fault is computed once and the design runs bit for bit as the twin that writes its
//! expression at each read; a `let` over params alone, computed once per change of them by a function of its own, runs as the twin too; a `let`
//! that can fault, read under conditions, faults where and as the twin does.

use std::path::PathBuf;

use piperine_parity::project::{ParityProject, ProjectRejection, Running};
use piperine_plan::BodyPlan;
use piperine_transpile::print::BlockChunks;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext, NodeIdentifier, ParamValue, TransientAnalysisOptions};

/// The devices the benches of the tests place: a resistor, a level with a unit AC stimulus, an operator that
/// passes its operand on.
const DEVICES: &str = "
module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module AcLevel(p: Electrical) { volts: f64 = 0.0; }
analog for AcLevel { v(p, gnd) +> volts + ac_stim(1.0); }
module Pass(x: f64) -> f64 { x }
";

/// A design written to a file of its own, with the `let`s bound or inlined.
pub(super) struct TwinDesign {
    /// The directory that holds the source.
    directory: tempfile::TempDir,
}

impl TwinDesign {
    /// The design of `text` after the shared devices.
    pub(super) fn new(text: &str) -> TwinDesign {
        let directory = tempfile::tempdir().expect("a directory for the design");
        std::fs::write(directory.path().join("twin.msl"), format!("{DEVICES}\n{text}")).expect("the design is written");
        TwinDesign { directory }
    }

    /// The bench `Bench` of the design, compiled and bound.
    fn running(&self) -> Running {
        self.running_at(BlockChunks::BOUND).unwrap_or_else(|rejection| panic!("{rejection}"))
    }

    /// The bench `Bench` of the design, compiled with its `terms` blocks printed in runs of `bound`, and bound; or the
    /// stage that refused it.
    pub(super) fn running_at(&self, bound: usize) -> Result<Running, ProjectRejection> {
        let path: PathBuf = self.directory.path().join("twin.msl");
        ParityProject::new(&path).compile_with_block_bound("Bench", bound)
    }
}

/// The bench whose device reads two body `let`s, `k` over params and `w` over `k`, each twice: in the `analog` block,
/// under an `if`, in a `ddt` and in the drive of a carrier the bench reads back as a potential.
struct ReadTwice;

impl ReadTwice {
    /// The expression of `k`.
    const K: &'static str = "g * 2.0 + r / 1000.0";

    /// The design, with the `let`s (`bound`) or with each read written as its expression.
    fn text(bound: bool) -> String {
        let k = if bound { "k".to_string() } else { format!("({})", Self::K) };
        let w = if bound { "w".to_string() } else { format!("({k} * {k} + {k})") };
        let lets = if bound { format!("let k = {}; let w = k * k + k;", Self::K) } else { String::new() };
        format!(
            "module Device(a: Electrical, out level: Bit<f64>) {{
    signal q: Charge;
                g: f64 = 2.0;
                r: f64 = 1000.0;
                {lets}
                level = {w} * 0.01 + {k};
            }}
            analog for Device {{
                i(a, gnd) +> v(a) / ({w} * r);
                if v(a) > 0.5 {{ i(a, gnd) +> v(a) * {k} * 1.0e-5; }} else {{ i(a, gnd) +> v(a) * {w} * 1.0e-6; }}
                charge(q) +> v(a) * {k} * 1.0e-12;
                i(a, gnd) +> ddt(q);
            }}
            module Bench() {{
                signal s: Electrical;
                signal o: Electrical;
                signal q: Electrical;
                signal level: Bit<f64>;
                let source = AcLevel {{ volts: 1.0 }}(s);
                let series = Resistor {{ r: 1000.0 }}(s, o);
                let device = Device(o, level);
            }}
            analog for Bench {{ v(q) +> Pass(level); }}"
        )
    }
}

/// The values of the nodes `o` and `q` of a bench at every analysis, as bits.
pub(super) struct TwinRun;

impl TwinRun {
    /// The node `Bench.<name>`.
    pub(super) fn node(running: &Running, name: &str) -> NodeIdentifier {
        NodeIdentifier::Anonymous(running.ir.node_at(&format!("Bench.{name}")).unwrap_or_else(|| panic!("a node {name}")).id().index())
    }

    /// The bits of `v(o)` and `v(q)` at the operating point, at each point of a DC sweep of the source, at each frequency
    /// of an AC sweep (real and imaginary parts) and at each step of a transient, with each step's time.
    pub(super) fn bits(mut running: Running) -> Vec<(String, u64)> {
        let (o, q) = (Self::node(&running, "o"), Self::node(&running, "q"));
        let mut out = Vec::new();
        let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
        for (name, node) in [("o", &o), ("q", &q)] {
            out.push((format!("op v({name})"), solved.get_node(node).expect("a node voltage").to_bits()));
        }
        for step in 0..=6 {
            let volts = step as f64 * 0.25;
            running.circuit.set("Bench.source", "volts", ParamValue::Real(volts)).unwrap_or_else(|error| panic!("set the source: {error}"));
            let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().unwrap_or_else(|error| panic!("the point {volts} V solves: {error}"));
            out.push((format!("dc {volts} v(o)"), solved.get_node(&o).expect("v(o)").to_bits()));
        }
        running.circuit.set("Bench.source", "volts", ParamValue::Real(1.0)).unwrap_or_else(|error| panic!("set the source back: {error}"));
        let mut ac = running.circuit.ac(AnalysisContext::default()).expect("ac");
        let sweep = ac.solve_sweep(AcSweepAnalysisOptions { start_frequency: 1e3, stop_frequency: 1e9, steps: 7, logarithmic: true }).unwrap_or_else(|error| panic!("the sweep solves: {error}"));
        for point in sweep.iter() {
            let value = point.get_node(&o).expect("v(o)");
            out.push((format!("ac {} v(o)", point.frequency), value.re.to_bits()));
            out.push((format!("ac {} v(o) imaginary", point.frequency), value.im.to_bits()));
        }
        drop(ac);
        let mut options = TransientAnalysisOptions::new(2e-9, 1e-10);
        options.max_time_step = 1e-10;
        let result = running.circuit.transient(options, AnalysisContext::default()).expect("transient").solve().unwrap_or_else(|error| panic!("the transient solves: {error}"));
        for step in result.iter() {
            out.push(("tran time".to_string(), step.time().to_bits()));
            for (name, node) in [("o", &o), ("q", &q)] {
                out.push((format!("tran {} v({name})", step.time()), step.get_node(node).expect("a node voltage").to_bits()));
            }
        }
        out
    }
}

/// The bench whose device reads a `let` that divides by an integer param, under two conditions of the block: the
/// division faults when the param is zero and a condition holds.
struct FaultingRead;

impl FaultingRead {
    /// The design, with the `let` (`bound`) or with each read written as its expression; the source holds `volts`.
    fn text(bound: bool, volts: f64) -> String {
        let d = if bound { "d".to_string() } else { "(10 / n)".to_string() };
        let lets = if bound { "let d = 10 / n;" } else { "" };
        format!(
            "module Device(a: Electrical) {{
                n: i32 = 0;
                {lets}
            }}
            analog for Device {{
                i(a, gnd) +> v(a) * 1.0e-3;
                if v(a) > 2.0 {{ i(a, gnd) +> ({d} as f64) * 1.0e-6; }}
                if v(a) > 3.0 {{ i(a, gnd) +> ({d} as f64) * 1.0e-9; }}
            }}
            module Bench() {{
                signal s: Electrical;
                signal o: Electrical;
                let source = AcLevel {{ volts: {volts:?} }}(s);
                let series = Resistor {{ r: 1000.0 }}(s, o);
                let device = Device(o);
            }}"
        )
    }

    /// The operating point of the design: the bits of `v(o)`, or the text of the fault.
    fn operating_point(text: &str) -> Result<u64, String> {
        let design = TwinDesign::new(text);
        let mut running = design.running();
        let o = TwinRun::node(&running, "o");
        let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().map_err(|error| error.to_string())?;
        Ok(solved.get_node(&o).expect("v(o)").to_bits())
    }
}

/// The bench whose device reads a chain of `let`s over its params alone, through the functions a model computes its
/// constants with (`sqrt`, `exp`, `ln`, `powf`, a division), each link read twice.
pub(super) struct ParamOnlyChain;

impl ParamOnlyChain {
    /// The expressions of the links, each over the params and the link before it (`{}`).
    const LINKS: [&'static str; 4] = ["g.sqrt() + r / 1000.0", "{} * {} + ({}).exp() * 0.25", "({} + 1.0).ln() * {} - g.powf(1.5)", "{} / ({} * 3.0 + 1.0) + {}"];

    /// The design with each read written as its expression over `g + 0.0 * v(a)`, the value of `g` to the bit: it reads the
    /// potential, so the function Newton evaluates computes it in place, over the dual.
    fn in_place() -> String {
        Self::device("", &Self::LINKS.iter().fold(String::new(), |previous, link| format!("({})", link.replace("g.", "(g + 0.0 * v(a)).").replace("{}", &previous))))
    }

    /// The design, with the `let`s (`bound`) or with each read written as its expression.
    pub(super) fn text(bound: bool) -> String {
        let mut lets = Vec::new();
        let mut previous = String::new();
        for (index, link) in Self::LINKS.iter().enumerate() {
            let value = link.replace("{}", &previous);
            let name = format!("l{index}");
            if bound {
                lets.push(format!("let {name} = {value};"));
                previous = name;
            } else {
                previous = format!("({value})");
            }
        }
        Self::device(&lets.join(" "), &previous)
    }

    /// The design whose device has the module-body `lets` and reads `value` twice.
    fn device(lets: &str, value: &str) -> String {
        format!(
            "module Device(a: Electrical) {{
    signal q: Charge;
                g: f64 = 2.0;
                r: f64 = 1500.0;
                {lets}
            }}
            analog for Device {{
                i(a, gnd) +> v(a) / ({value} * 1000.0);
                charge(q) +> v(a) * {value} * 1.0e-12;
                i(a, gnd) +> ddt(q);
            }}
            module Bench() {{
                signal s: Electrical;
                signal o: Electrical;
                signal q: Electrical;
                let source = AcLevel {{ volts: 1.0 }}(s);
                let series = Resistor {{ r: 1000.0 }}(s, o);
                let device = Device(o);
                let load = Resistor {{ r: 1000.0 }}(q, gnd);
            }}"
        )
    }

    /// Whether the body `Device` of `running` prepares a value.
    fn prepares(running: &Running) -> bool {
        let body = running.ir.bodies().find(|body| body.name() == "Device").expect("the body Device");
        !BodyPlan::build(body).expect("Device plans").prepared().is_empty()
    }
}

#[test]
fn a_body_let_read_twice_runs_bit_for_bit_as_its_inlined_twin() {
    // FS-25 (spec A14): `k` and `w` are each read twice by the block, under an `if`, in a `ddt` and in a drive; the
    // design runs an operating point, a DC sweep, an AC sweep and a transient to the bit of its twin
    let bound = TwinDesign::new(&ReadTwice::text(true));
    let inlined = TwinDesign::new(&ReadTwice::text(false));
    let (bound, inlined) = (TwinRun::bits(bound.running()), TwinRun::bits(inlined.running()));
    assert_eq!(bound.len(), inlined.len(), "the same points");
    for ((name, bits), (twin_name, twin_bits)) in bound.iter().zip(&inlined) {
        assert_eq!(name, twin_name, "the same point");
        assert_eq!(bits, twin_bits, "{name}: {} against the twin's {}", f64::from_bits(*bits), f64::from_bits(*twin_bits));
    }
}

#[test]
fn a_faulting_body_let_under_a_condition_faults_as_its_inlined_twin() {
    // FS-P7 AC 10: `d = 10 / n` with `n` zero is read under two conditions; at 1 V neither holds and both designs solve
    // to the same bits, at 5 V both hold and both fault with the same text
    for volts in [1.0, 5.0] {
        let bound = FaultingRead::operating_point(&FaultingRead::text(true, volts));
        let inlined = FaultingRead::operating_point(&FaultingRead::text(false, volts));
        assert_eq!(bound, inlined, "at {volts} V the design and its twin end alike");
        assert_eq!(bound.is_err(), volts > 3.0, "at {volts} V: {bound:?}");
    }
}

#[test]
fn a_param_only_body_let_runs_bit_for_bit_as_its_inlined_twin() {
    // FS-26: a chain of `let`s over params alone, through `sqrt`, `exp`, `ln`, `powf` and a division, is computed once
    // per change of them in `f64` (`prepared:values`), and so is the expression the twin writes at each read; the design runs an operating point, a DC sweep, an AC sweep and a transient to the
    // bit of its twin, and of the twin whose function computes the chain in place at each evaluation
    let bound = TwinDesign::new(&ParamOnlyChain::text(true)).running();
    assert!(ParamOnlyChain::prepares(&bound), "the chain is prepared");
    let bound = TwinRun::bits(bound);
    for (twin, text, prepares) in [("inlined", ParamOnlyChain::text(false), true), ("in place", ParamOnlyChain::in_place(), false)] {
        let running = TwinDesign::new(&text).running();
        assert_eq!(ParamOnlyChain::prepares(&running), prepares, "{twin}: whether the chain is prepared");
        let twin_bits = TwinRun::bits(running);
        assert_eq!(bound.len(), twin_bits.len(), "{twin}: the same points");
        for ((name, bits), (twin_name, twin_bits)) in bound.iter().zip(&twin_bits) {
            assert_eq!(name, twin_name, "{twin}: the same point");
            assert_eq!(bits, twin_bits, "{twin}, {name}: {} against the twin's {}", f64::from_bits(*bits), f64::from_bits(*twin_bits));
        }
    }
}
