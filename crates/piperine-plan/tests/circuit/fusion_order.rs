//! The static order and the sites of a fused domain (design.md §8.3, §8.5): the definitions in the engine's own
//! topological order, the schedule as runs of one kernel over consecutive members, and a site per `emit` naming its
//! member.

use piperine_abi::device::{DeviceFactory, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::shape::index::{FunctionIndex, ReactionIndex};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::SharedShape;
use piperine_ir::BodyId;
use piperine_plan::{FusedOrder, FusedSchedule, FusedSites, Modules, PlanNetlist};

use crate::fusion_source::{CLOCK, FusionSource, MIX, SOURCE, TOGGLE};

/// A device that serves a body plan's shape and runs nothing: what binding a design needs to build the engine's order,
/// with no compiled library.
pub(crate) struct ShapeOnly {
    pub(crate) shape: SharedShape,
}

impl ShapeOnly {
    /// The fault of a run the test never asks for.
    const UNRUN: u32 = 1;
}

impl DeviceFactory for ShapeOnly {
    type Instance = ();

    fn default_shape(&self) -> &SharedShape {
        &self.shape
    }

    fn create(&self, _: &ParameterValues<'_>) -> Result<((), SharedShape), Fault> {
        Ok(((), self.shape.clone()))
    }

    fn evaluate(_: &(), function: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Err(Fault::new(ShapeOnly::UNRUN, format!("function {} runs nowhere: the device only has a shape", function.position())))
    }

    fn react(_: &(), reaction: ReactionIndex, _: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Err(Fault::new(ShapeOnly::UNRUN, format!("reaction {} runs nowhere: the device only has a shape", reaction.position())))
    }
}

/// The shape-only module of each body that runs, by body index.
struct ShapeOnlyModules {
    modules: Vec<Option<&'static RawDeviceType>>,
}

impl ShapeOnlyModules {
    /// A module per planned body of `design`; each lives as long as the test process.
    fn of(design: &FusionSource) -> ShapeOnlyModules {
        let modules = design
            .plans
            .iter()
            .enumerate()
            .map(|(index, plan)| {
                plan.as_ref().map(|plan| {
                    let factory: &'static ShapeOnly = Box::leak(Box::new(ShapeOnly { shape: plan.shared_shape().clone() }));
                    let name: &'static str = Box::leak(design.ir.body(BodyId(index as u32)).name().to_string().into_boxed_str());
                    &*Box::leak(Box::new(RawDeviceType::made_by(name, factory)))
                })
            })
            .collect();
        ShapeOnlyModules { modules }
    }
}

impl Modules for ShapeOnlyModules {
    fn module(&self, body: BodyId) -> Option<&'static RawDeviceType> {
        self.modules.get(body.index()).copied().flatten()
    }
}

/// The designs of this module.
struct OrderDesigns;

impl OrderDesigns {
    /// A chain of three definitions placed in reverse, so instance order is not the order of evaluation, and a
    /// registered stage whose definition reads the end of the chain.
    fn reversed_chain() -> String {
        format!(
            "{CLOCK}{SOURCE}{MIX}module Stage(in clk: Bit, in d: Bit<u32>, out q: Bit<u32> = 0) {{\n    signal x: Bit<u32>;\n    x = d + 1;\n}}\n\
             digital for Stage {{\n    on clk.rise() {{\n        q <- x;\n    }}\n}}\n\
             module Top() {{\n    signal clk: Bit;\n    signal c0: Bit<u32>;\n    signal c1: Bit<u32>;\n    signal c2: Bit<u32>;\n    signal c3: Bit<u32>;\n    signal s: Bit<u32>;\n\
             \x20   let osc = Osc(clk);\n    let st = Stage(clk, c3, s);\n    let m3 = Mix(c2, c3);\n    let m2 = Mix(c1, c2);\n    let m1 = Mix(c0, c1);\n    let src = Src(clk, c0);\n}}\n"
        )
    }

    /// `(instance path, function name)` of each `(member, function)`.
    fn names(design: &FusionSource, definitions: &[(piperine_ir::InstanceId, u32)]) -> Vec<String> {
        definitions
            .iter()
            .map(|(member, function)| {
                let plan = design.plans[design.ir.instance(*member).body().id().index()].as_ref().expect("a member has a plan");
                format!("{}.{}", design.path(*member), plan.shape().functions.iter().nth(*function as usize).expect("the function").name.as_str())
            })
            .collect()
    }
}

#[test]
fn the_static_order_of_a_domain_is_stored_in_its_plan() {
    let design = FusionSource::of(&OrderDesigns::reversed_chain(), "Top");
    let (domain, _, _) = design.only_domain();
    let order = FusedOrder::of(&design.usage, &domain);
    assert_eq!(OrderDesigns::names(&design, &order.definitions), ["Top.m1.drive:y", "Top.m2.drive:y", "Top.m3.drive:y", "Top.st.drive:x"]);
    // computed again, the same
    assert_eq!(FusedOrder::of(&design.usage, &domain), order);
}

#[test]
fn the_static_order_is_the_order_the_engine_walks() {
    let design = FusionSource::of(&OrderDesigns::reversed_chain(), "Top");
    let (domain, _, _) = design.only_domain();
    let fused = OrderDesigns::names(&design, &FusedOrder::of(&design.usage, &domain).definitions);
    // the same design bound unfused: the engine's order of its discrete functions, kept to the domain's definitions
    let circuit = PlanNetlist::new(&design.ir).circuit(&ShapeOnlyModules::of(&design)).unwrap_or_else(|e| panic!("circuit: {e}"));
    let dag = circuit.bound().digital.plan().dag();
    let walked: Vec<String> = dag
        .order()
        .iter()
        .flat_map(|step| match step {
            piperine_digital_solver::dag::DagStep::Run(f) => vec![*f],
            piperine_digital_solver::dag::DagStep::Relax { functions, .. } => functions.clone(),
        })
        .map(|f| dag.function(f).name.clone())
        .filter(|name| fused.contains(name))
        .collect();
    assert_eq!(walked, fused);
}

#[test]
fn consecutive_members_of_one_body_are_one_run() {
    let mut source = format!("{CLOCK}{TOGGLE}{SOURCE}{MIX}module Top() {{\n    signal clk: Bit;\n    signal n: Bit<u32>;\n    signal c1: Bit<u32>;\n    signal c2: Bit<u32>;\n    let osc = Osc(clk);\n    let src = Src(clk, n);\n");
    for index in 0..5 {
        source.push_str(&format!("    signal q{index}: Bit;\n    let t{index} = T(clk, q{index});\n"));
    }
    source.push_str("    let m1 = Mix(n, c1);\n    let m2 = Mix(c1, c2);\n}\n");
    let design = FusionSource::of(&source, "Top");
    let (domain, _, _) = design.only_domain();
    let schedule = FusedSchedule::of(&design.inputs(), &domain, &FusedOrder::of(&design.usage, &domain));
    let shape = |runs: &[piperine_plan::ScheduleRun]| runs.iter().map(|run| (design.ir.body(run.body).name().to_string(), run.rows.iter().map(|r| design.path(*r)).collect::<Vec<_>>())).collect::<Vec<_>>();
    let flops: Vec<String> = (0..5).map(|i| format!("Top.t{i}")).collect();
    assert_eq!(shape(&schedule.reactions), [("Src".to_string(), vec!["Top.src".to_string()]), ("T".to_string(), flops.clone())]);
    assert_eq!(shape(&schedule.events), [("Src".to_string(), vec!["Top.src".to_string()]), ("T".to_string(), flops)]);
    assert_eq!(shape(&schedule.definitions), [("Mix".to_string(), vec!["Top.m1".to_string(), "Top.m2".to_string()])]);
}

#[test]
fn each_emit_has_a_site_naming_its_member() {
    let source = format!(
        "{CLOCK}module Bad(in clk: Bit, out bad: Bit = false) {{\n    signal n: Bit<u8> = 0;\n}}\n\
         digital for Bad {{\n    on clk.rise() {{\n        let s = n;\n        n <- s + 1;\n        if s == 2 {{ bad <- true; }}\n    }}\n}}\n\
         module Talk(in clk: Bit) {{}}\ndigital for Talk {{\n    on clk.rise() {{\n        log(Severity::Warning, \"x\");\n        log(Severity::Error, \"y\");\n    }}\n}}\n\
         module Top() {{\n    signal clk: Bit;\n    signal bad: Bit;\n    let osc = Osc(clk);\n    let drive = Bad(clk, bad);\n    let never = Never(clk, bad);\n    let talk = Talk(clk);\n}}\n"
    );
    let design = FusionSource::of(&source, "Top");
    let (domain, boundary, _) = design.only_domain();
    let sites = FusedSites::of(&design.inputs(), &domain, &boundary);
    assert_eq!(boundary.outputs.len(), 0, "every net is internal");
    let seen: Vec<(u32, &str, u32, u32)> = sites.sites.iter().map(|s| (s.statement, s.path.as_str(), s.reaction, s.member_statement)).collect();
    assert_eq!(seen, [(2, "Top.never", 0, 0), (3, "Top.talk", 0, 0), (4, "Top.talk", 0, 1)]);
    for site in &sites.sites {
        let body = design.ir.instance(site.member).body();
        let stream = site.record_pin.strip_prefix(&format!("{}.", site.path)).expect("the pin is under its member");
        assert!(body.streams().iter().any(|s| s.name == stream), "{}: a stream of its member", site.record_pin);
        let record = design.ir.record_at(&site.record_pin, site.reaction, site.member_statement);
        assert!(record.is_some(), "{}: the IR finds the emit at reaction {} statement {}", site.record_pin, site.reaction, site.member_statement);
    }
}

#[test]
fn each_statement_that_commits_an_output_has_a_site_of_its_own() {
    // `b` is committed by three statements of two reactions, `a` by one between them; the reader with a timer is not fused,
    // so both are boundary outputs
    let source = format!(
        "{CLOCK}module Two(in clk: Bit, out a: Bit<u8> = 0, out b: Bit<[u8; 2]> = [0, 0]) {{}}\n\
         digital for Two {{\n    on clk.rise() {{ b <- [1, 2]; a <- 1; b[1] <- 9; }}\n    on clk.fall() {{ b <- [3, 4]; }}\n}}\n\
         module Late(in a: Bit<u8>, in b: Bit<[u8; 2]>) {{}}\ndigital for Late {{ on at(1n) {{ require(\"a\", a == b[0]); }} }}\n\
         module Top() {{\n    signal clk: Bit;\n    signal a: Bit<u8>;\n    signal b: Bit<[u8; 2]>;\n    let osc = Osc(clk);\n    let two = Two(clk, a, b);\n    let late = Late(a, b);\n}}\n"
    );
    let design = FusionSource::of(&source, "Top");
    let (domain, boundary, _) = design.only_domain();
    let sites = FusedSites::of(&design.inputs(), &domain, &boundary);
    let output = |name: &str| boundary.outputs.iter().position(|output| output.name == name).unwrap_or_else(|| panic!("the output {name}"));
    let of = |k: usize| sites.commits.iter().filter(|site| site.output == k).map(|site| (site.reaction, site.member_statement)).collect::<Vec<_>>();
    assert_eq!(of(output("Top.b")), [(0, 0), (0, 2), (1, 0)], "in the order the commits apply");
    assert_eq!(of(output("Top.a")), [(0, 1)]);
    let statements: Vec<u32> = sites.commits.iter().map(|site| site.statement).collect();
    assert_eq!(statements, [2, 3, 4, 5], "one statement of the unit for each, after `registers` and `fault`");
    for name in ["Top.a", "Top.b"] {
        let (first, count) = sites.of_output(output(name));
        let held: Vec<u32> = sites.commits.iter().filter(|site| site.output == output(name)).map(|site| site.statement).collect();
        assert_eq!(held, (first..first + count).collect::<Vec<_>>(), "{name}: its statements are consecutive");
    }
}
