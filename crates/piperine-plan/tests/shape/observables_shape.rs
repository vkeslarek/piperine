//! The operating-point variables of a body elaborated from source (§21 rule 5, ABI §6.5 and Annex D): one function of
//! their own, `operating_point`, writes them, so `terms`, which every Newton iteration calls, reads and writes nothing
//! for them, and the shape passes the validator. A `let` no host asked for (`Ir::with_observed`) is no variable, so the plan
//! of a body with one is the plan of the body without it.

use piperine_abi::validate::Validator;
use piperine_ir::Ir;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_plan::{BodyPlan, PlanMode, PlanSource, PlanTarget};

/// The design the tests plan: `G` binds `t`, which alone reads the temperature, beside its one contribution.
struct ObservedSource;

impl ObservedSource {
    /// `Top` holding one `G`.
    const SOURCE: &'static str = "pub module G(d: Electrical, s: Electrical) { k: f64 = 2e-3; }
analog for G {
    let t = temperature().unwrap_or(300.0) * 2.0;
    i(d, s) +> k * v(d, s);
}
module Top() {
    signal a: Electrical;
    let g = G(a, gnd);
}
";

    /// The elaborated design, with `t` observed when `observed`.
    fn ir(observed: bool) -> Ir {
        let ir = SourceElaboration::ir(Self::SOURCE, "Top");
        let g = ir.bodies().find(|body| body.name() == "G").expect("the body G").id();
        if observed { ir.with_observed(&[(g, 0)]) } else { ir }
    }

    /// The plan of the body `G`.
    fn plan(ir: &Ir) -> BodyPlan {
        let body = ir.bodies().find(|body| body.name() == "G").expect("the body G");
        BodyPlan::build(body).expect("G plans")
    }
}

#[test]
fn an_operating_point_variable_is_written_by_a_function_of_its_own_and_terms_reads_nothing_for_it() {
    let ir = ObservedSource::ir(true);
    let plan = ObservedSource::plan(&ir);
    let terms = plan.functions().iter().find(|f| f.mode == PlanMode::Terms).expect("a terms function");
    assert!(!terms.writes.iter().any(|w| matches!(w, PlanTarget::OperatingPointVariable(_))), "terms writes no variable: {:?}", terms.writes);
    assert!(!terms.reads.iter().any(|r| matches!(r, PlanSource::Temperature | PlanSource::TemperatureGiven)), "terms reads nothing only `t` reads: {:?}", terms.reads);
    let observed: Vec<_> = plan.functions().iter().filter(|f| f.mode == PlanMode::OperatingPoint).collect();
    assert_eq!(observed.len(), 1, "one operating-point function");
    assert_eq!(observed[0].writes, [PlanTarget::OperatingPointVariable(0)]);
    assert!(observed[0].reads.contains(&PlanSource::Temperature), "{:?}", observed[0].reads);
    assert!(observed[0].partials.is_empty(), "nothing differentiates an operating-point variable");
    let shape = plan.shape();
    assert!(shape.functions.iter().any(|f| f.name.as_str() == "operating_point"), "the shape names the function");
    assert_eq!(shape.operating_point_variables.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["t"]);
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_let_no_host_reads_costs_its_body_nothing() {
    let unread = ObservedSource::ir(false);
    let plan = ObservedSource::plan(&unread);
    assert!(plan.functions().iter().all(|f| f.mode != PlanMode::OperatingPoint), "no operating-point function");
    assert!(plan.shape().operating_point_variables.is_empty(), "no operating-point variable");
    let read = ObservedSource::plan(&ObservedSource::ir(true));
    let modes = |plan: &BodyPlan| plan.functions().iter().map(|f| f.mode).filter(|mode| *mode != PlanMode::OperatingPoint).collect::<Vec<_>>();
    assert_eq!(modes(&plan), modes(&read), "every other function is the same");
}
