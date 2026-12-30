//! An external body in the circuit (Part III §8.5.11): its instance is never placed in a fused unit, whatever its
//! neighbours do, and whether or not the transpiler gives its body a plan; every param its body lists reaches the
//! instance, a default included, so the MSL default stands in place of the device's own.

use piperine_abi::raw::RawDeviceType;
use piperine_ir::{Body, BodyId, Ir};
use piperine_plan::{BodyPlan, DesignNets, FusionExclusion, FusionPlan, Modules, NetUsage, PlanNetlist};
use piperine_solver::prelude::ParamValue;

use crate::fusion_order::ShapeOnly;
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
        let nets = DesignNets::of(&ir, &plans, &usage);
        FusionSource { ir, plans, usage, nets }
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


/// The modules of a design that serve each plan's shape and run nothing.
struct ShapeOnlyModules {
    modules: Vec<Option<&'static RawDeviceType>>,
}

impl ShapeOnlyModules {
    /// A shape-only module per planned body of `design`; each lives as long as the test process.
    fn of(design: &FusionSource) -> ShapeOnlyModules {
        let module = |plan: &BodyPlan| -> &'static RawDeviceType {
            let factory: &'static ShapeOnly = Box::leak(Box::new(ShapeOnly { shape: plan.shared_shape().clone() }));
            Box::leak(Box::new(RawDeviceType::made_by("shape", factory)))
        };
        ShapeOnlyModules { modules: design.plans.iter().map(|plan| plan.as_ref().map(module)).collect() }
    }
}

impl Modules for ShapeOnlyModules {
    fn module(&self, body: BodyId) -> Option<&'static RawDeviceType> {
        self.modules.get(body.index()).copied().flatten()
    }
}

#[test]
fn every_listed_param_reaches_the_instance() {
    // `period` bound to a value, `ticks` left at its default; `Mix`, a generated body, is given no default it holds
    let design = ExternalDesign::of("signal a: Bit<u32>; signal y: Bit<u32>; let core = Core(a, y) { period: 2.0 }; let step = Mix(a, y);");
    let circuit = PlanNetlist::new(&design.ir).circuit(&ShapeOnlyModules::of(&design)).unwrap_or_else(|e| panic!("circuit: {e}"));
    let given = circuit.given("Top.core").expect("the core is placed");
    assert_eq!(given, [("period".to_string(), ParamValue::Real(2.0)), ("ticks".to_string(), ParamValue::Integer(3))], "the bound value and the default, each by name");
    // the same param at its default is passed all the same
    let design = ExternalDesign::of("signal a: Bit<u32>; signal y: Bit<u32>; let core = Core(a, y) { period: 0.5 }; let step = Mix(a, y);");
    let circuit = PlanNetlist::new(&design.ir).circuit(&ShapeOnlyModules::of(&design)).unwrap_or_else(|e| panic!("circuit: {e}"));
    assert_eq!(circuit.given("Top.core").expect("the core is placed"), [("period".to_string(), ParamValue::Real(0.5)), ("ticks".to_string(), ParamValue::Integer(3))], "a default is passed");
    assert_eq!(circuit.given("Top.step").expect("the step is placed"), [], "a generated body keeps its defaults in its pins");
}
