//! A module with a result bound to the `value` of a behavioural source, run from MSL source: the fixture
//! `tests/operators/behavioral_integral.msl` gives `BehavioralVoltageSource` the law `integral`, which holds an `idt`, and
//! writes the same `idt` by hand in `HandIntegral`; the two outputs are the same at every accepted time.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::project::ParityProject;
use piperine_solver::prelude::NodeIdentifier;

/// The bench of `operators/behavioral_integral.msl`.
struct BehavioralIntegralBench;

impl BehavioralIntegralBench {
    /// The design of the fixture, built.
    fn built() -> BuiltDesign {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/operators/behavioral_integral.msl");
        BuiltDesign::of(&ParityProject::new(&path), "BehavioralIntegralBench")
    }

    /// `v(y)` and `v(z)` at each accepted time of the transient of `built` to 2 µs with a step cap of 10 ns.
    fn outputs(built: &BuiltDesign) -> Vec<(f64, f64)> {
        let node = |name: &str| NodeIdentifier::Anonymous(built.ir.node_at(&format!("BehavioralIntegralBench.{name}")).expect("a node of the bench").id().index());
        let (placed, by_hand) = (node("y"), node("z"));
        let (_, result) = built.run_with(2e-6, 10e-9);
        result.iter().map(|point| (point.get_node(&placed).expect("v(y)"), point.get_node(&by_hand).expect("v(z)"))).collect()
    }
}

#[test]
fn elab13_ac3_module_result_bound_fn_param_placed_idt() {
    // ELAB-13 AC 3: the source's call `value(controls, environment)` of the module `integral` is a placement inside the
    // source, and the `idt` of `integral` integrates as the one `HandIntegral` writes in its own `analog` block
    let built = BehavioralIntegralBench::built();
    let body = built.ir.instance_at("BehavioralIntegralBench.b1").map(|instance| instance.body().name().to_string()).expect("the source b1");
    assert!(body.contains("module `integral`"), "the source is instantiated over its law: {body}");
    let outputs = BehavioralIntegralBench::outputs(&built);
    assert!(outputs.len() > 100, "the transient accepted {} points", outputs.len());
    let peak = outputs.iter().map(|(placed, _)| placed.abs()).fold(0.0, f64::max);
    assert!(peak > 1e-7, "the integral of a 1 V sine at 1 MHz reaches 1/(pi MHz): {peak}");
    for (index, (placed, by_hand)) in outputs.iter().enumerate() {
        assert_eq!(placed, by_hand, "v(y) and v(z) at accepted point {index}");
    }
}
