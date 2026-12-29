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
    // `t` reads params alone, so the function that prepares it is of the `let` too
    assert!(plan.functions().iter().all(|f| f.mode != PlanMode::Prepared), "nothing is prepared for it");
    let modes = |plan: &BodyPlan| plan.functions().iter().map(|f| f.mode).filter(|mode| !matches!(mode, PlanMode::OperatingPoint | PlanMode::Prepared)).collect::<Vec<_>>();
    assert_eq!(modes(&plan), modes(&read), "every other function is the same");
}

#[test]
fn an_observed_let_reads_an_element_of_an_array_of_carriers_through_its_mirror() {
    // ABI §7.3 condition 3: `operating_point` reads the single carrier defined as the element, never the array pin; the
    // mirror is made for the element read, and only once a host asks for the `let`
    let source = "module Top() { signal mem: [Bit<u8>; 3] = [3, 5, 7]; let second = mem[1]; }\n";
    let ir = SourceElaboration::ir(source, "Top");
    let names = |ir: &Ir| ir.top().body().carriers().iter().map(|carrier| carrier.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&ir), ["mem"], "a `let` no host reads makes no mirror");
    let observed = ir.with_observed(&[(ir.top().body().id(), 0)]);
    assert_eq!(names(&observed), ["mem", "mem$analog[1]"]);
    assert_eq!(observed.top().net(1).map(|net| net.path().to_string()), Some("Top.mem$analog[1]".to_string()), "each instance has the mirror's net");
    let plan = BodyPlan::build(observed.top().body()).expect("Top plans");
    let written = plan.functions().iter().find(|f| f.mode == PlanMode::OperatingPoint).expect("the operating-point function");
    assert_eq!(written.reads, [PlanSource::Carrier(1)], "the mirror alone is read");
    assert_eq!(Validator::check(plan.shape()), Ok(()));
}

#[test]
fn a_let_that_can_panic_apart_from_the_others_is_written_by_a_function_of_its_own() {
    // §21 rule 6: `bad` and `twice`, which reads it, panic together; `other` panics alone, and `good` never
    let source = "module Top() { n: usize = 0; signal q: Bit<f64> = 0.0; let good = q + 1.0; let bad = [1.0, 2.0][n]; let twice = bad * q; let other = [3.0, 4.0][n + 1]; let fine = q * 2.0; }\n";
    let ir = SourceElaboration::ir(source, "Top");
    let body = ir.top().body();
    let names: Vec<String> = body.observables().iter().map(|observable| observable.host_name()).collect();
    let all: Vec<_> = (0..names.len()).map(|k| (body.id(), k)).collect();
    let observed = ir.with_observed(&all);
    let plan = BodyPlan::build(observed.top().body()).expect("Top plans");
    let written: Vec<Vec<&str>> = plan
        .functions()
        .iter()
        .filter(|f| f.mode == PlanMode::OperatingPoint)
        .map(|f| f.writes.iter().map(|w| if let PlanTarget::OperatingPointVariable(k) = w { names[*k as usize].as_str() } else { panic!("{w:?}") }).collect())
        .collect();
    assert_eq!(written, [vec!["good", "fine"], vec!["bad", "twice"], vec!["other"]]);
    let shape = plan.shape();
    let functions: Vec<&str> = shape.functions.iter().map(|f| f.name.as_str()).filter(|name| name.starts_with("operating_point")).collect();
    assert_eq!(functions, ["operating_point", "operating_point1", "operating_point2"]);
    assert_eq!(Validator::check(shape), Ok(()));
}
