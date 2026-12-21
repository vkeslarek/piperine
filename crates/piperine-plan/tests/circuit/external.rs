//! An external body in the circuit (Part III §8.5.11): its instance is never placed in a fused unit, whatever its
//! neighbours do, and whether or not the transpiler gives its body a plan.

use piperine_ir::{Body, Ir};
use piperine_plan::{BodyPlan, FusionExclusion, FusionPlan, NetUsage};

use crate::fusion_source::FusionSource;

/// A firmware core over two 32-bit ports, linked at an absolute path (the source has no directory), and the combinational
/// step its neighbours run.
const CORE: &str = "\
#[link(\"/opt/firmware/libcore.so\")]
extern \"cosim\" module Core(out a: Bit<u32> = 0, in y: Bit<u32>) { period: f64 = 0.5; ticks: u32 = 3; }
module Mix(in a: Bit<u32>, out y: Bit<u32>) {
    y = (a ^ (a >> 3)) + 7;
}
";

/// The designs of this module, each external body planned as its interface and every other body as the transpiler plans it.
struct ExternalDesign;

impl ExternalDesign {
    /// `top` of `CORE` followed by `module Top() { body }`, elaborated and planned.
    fn of(body: &str) -> FusionSource {
        let ir = piperine_language_fixtures::elaboration::SourceElaboration::ir(&format!("{CORE}module Top() {{ {body} }}\n"), "Top");
        let plans: Vec<Option<BodyPlan>> = ir.bodies().map(ExternalDesign::plan).collect();
        let usage = NetUsage::of(&ir, &plans);
        FusionSource { ir, plans, usage }
    }

    /// The plan of `body`: the interface of an external body, the full plan of one with carriers, none for the top.
    fn plan(body: Body<'_>) -> Option<BodyPlan> {
        let planned = match body.external() {
            Some(_) => BodyPlan::interface(body),
            None if body.carriers().is_empty() => return None,
            None => BodyPlan::build(body),
        };
        Some(planned.unwrap_or_else(|e| panic!("body {}: {e}", body.name())))
    }

    /// The instance paths of `ir` in instance order.
    fn paths(ir: &Ir) -> Vec<String> {
        ir.instances().map(|instance| instance.path().to_string()).collect()
    }
}

#[test]
fn cosim_instance_is_never_fused() {
    // the two steps meet the core on both sides: each fuses, the core never does
    let design = ExternalDesign::of("signal a: Bit<u32>; signal b: Bit<u32>; signal y: Bit<u32>; let core = Core(a, y); let first = Mix(a, b); let second = Mix(b, y);");
    let plan = FusionPlan::of(&design.ir, &design.plans);
    let report = plan.report(&design.ir);
    let left: Vec<(&str, &FusionExclusion)> = report.left.iter().map(|(path, exclusion)| (path.as_str(), exclusion)).collect();
    assert_eq!(left, [("Top.core", &FusionExclusion::External)], "the core is left out as an external device, in {:?}", ExternalDesign::paths(&design.ir));
    assert_eq!(report.domains.iter().map(|d| d.members.clone()).collect::<Vec<_>>(), [vec!["Top.first".to_string(), "Top.second".to_string()]], "its neighbours fuse");
    assert!(report.text().contains("left out: Top.core: an external device"), "{}", report.text());
    // a plan the transpiler gives no external body leaves it out all the same
    let mut unplanned = design.plans;
    let core = design.ir.instance_at("Top.core").expect("the core").body().id();
    unplanned[core.index()] = None;
    let plan = FusionPlan::of(&design.ir, &unplanned);
    let left: Vec<(String, FusionExclusion)> = plan.report(&design.ir).left;
    assert_eq!(left, [("Top.core".to_string(), FusionExclusion::External)], "an external body with no plan is left out too");
}

