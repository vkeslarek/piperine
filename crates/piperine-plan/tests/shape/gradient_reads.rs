//! The params a design has a gradient against, the reads a request makes a body declare partials for, and those partials:
//! `GradientReach`, `GradientReads` and `BodyPlan::differentiated` on small designs.

use std::collections::BTreeSet;

use piperine_ir::{InstanceId, Ir};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_plan::{BodyGradientReads, BodyPlan, CastPlace, FunctionPlan, GradientObstacle, GradientReach, GradientReads, ImmediateCommit, PlanError, PlanMode, PlanSource, ReadPartial, RoundedCast};

/// A small design and what is asked of its params, by path.
struct GradientDesign {
    /// The elaborated design.
    ir: Ir,
}

impl GradientDesign {
    /// Six modules: a load whose `mode` only chooses, a detector, a timer, a source that follows a real carrier, a sine source and
    /// a top that derives two params of the load and whose own `gate` only chooses whether a record is made.
    const MODULES: &'static str = "
pub module Load(p: Electrical) { r: f64 = 2.0; mode: f64 = 0.0; }
analog for Load { if mode > 0.5 { i(p) +> v(p) / r; } else { i(p) +> 2.0 * v(p) / r; } }
pub module Detect(p: Electrical, out over: Bit = false) { vth: f64 = 1.0; low: f64 = 0.5; unused: f64 = 1.0; signal past: Tracked; }
analog for Detect { potential(past) +> v(p) - vth; }
digital for Detect { on cross(past) { over <- true; } on at(1m) { over <- v(p) > low; } }
pub module Timer(out done: Bit = false) { start: f64 = 1m; hold: f64 = 1m; steps: f64 = 3.0; level: f64 = 1.0; signal count: Bit<u8> = 0; signal held: Bit<f64> = 0.0; }
digital for Timer { on at(start) { count <- steps as u8; held <- level; done <- true after hold; } }
pub module Follower(p: Electrical, in level: Bit<f64>) { gain: f64 = 1.0; }
analog for Follower { v(p) +> level * gain; }
pub module Sine(p: Electrical) { peak: f64 = 1.0; }
analog for Sine { v(p) +> peak * (1000.0 * now()).sin(); }
pub module Top() {
    load: f64 = 1.0; gate: f64 = 0.25; unused: f64 = 1.0;
    signal a: Electrical; signal b: Electrical; signal c: Electrical;
    signal over: Bit; signal done: Bit; signal level: Bit<f64> = 0.5;
    let held = Load(a) { r: 2.0 * load, mode: gate };
    let detect = Detect(a, over);
    let timer = Timer(done);
    let follower = Follower(b, level);
    let sine = Sine(c);
}
digital for Top { on at(1u) { if gate > 0.5 { target(\"gated\", 1.0); } } }
";

    /// The design of the six modules.
    fn new() -> GradientDesign {
        GradientDesign { ir: SourceElaboration::ir(Self::MODULES, "Top") }
    }

    /// The instance and the index of the param named by `path`.
    fn param(&self, path: &str) -> (InstanceId, u32) {
        let (instance, name) = path.rsplit_once('.').expect("a path of an instance and a param");
        let instance = self.ir.instance_at(instance).unwrap_or_else(|| panic!("no instance {instance}"));
        let index = instance.body().params().iter().position(|param| param.name == name).unwrap_or_else(|| panic!("no param {path}"));
        (instance.id(), index as u32)
    }

    /// The paths of the params of the design whose answer is `answer`, in instance and declaration order.
    fn answering(&self, answer: Result<(), GradientObstacle>) -> Vec<String> {
        let reach = GradientReach::of(&self.ir);
        let mut paths = Vec::new();
        for instance in self.ir.instances() {
            for (index, param) in (0u32..).zip(instance.body().params()) {
                if reach.param(instance.id(), index) == answer {
                    paths.push(format!("{}.{}", instance.path(), param.name));
                }
            }
        }
        paths
    }

    /// What a request for the params at `paths` reads of the body named `body`.
    fn reads(&self, paths: &[&str], body: &str) -> BodyGradientReads {
        let request: Vec<(InstanceId, u32)> = paths.iter().map(|path| self.param(path)).collect();
        let body = self.ir.bodies().find(|held| held.name() == body).unwrap_or_else(|| panic!("no body {body}"));
        GradientReads::of(&self.ir, &request).body(body.id())
    }
}

#[test]
fn a_param_that_reaches_a_contribution_a_probe_or_an_event_has_a_gradient() {
    // a contribution: `r`, through it `load`, `gain`, `peak`, and `vth` in what a crossing watches; an expression that reads a
    // probe: `low`; the time of an event: `start`, and `hold`, which an `after` alone reads; a commit of a float: `level`
    let design = GradientDesign::new();
    assert_eq!(
        design.answering(Ok(())),
        ["Top.load", "Top.held.r", "Top.detect.vth", "Top.detect.low", "Top.timer.start", "Top.timer.hold", "Top.timer.level", "Top.follower.gain", "Top.sine.peak"]
    );
}

#[test]
fn a_selecting_param_and_a_discrete_only_param_have_none() {
    let design = GradientDesign::new();
    // `gate` chooses whether `Top` makes a record and, through `mode`, which contribution the load makes
    assert_eq!(design.answering(Err(GradientObstacle::Selects)), ["Top.gate", "Top.held.mode"]);
    // `steps` ends in an integer, and nothing reads the two others
    assert_eq!(design.answering(Err(GradientObstacle::DiscreteOnly)), ["Top.unused", "Top.detect.unused", "Top.timer.steps"]);
}

#[test]
fn a_param_that_is_no_f64_and_one_that_makes_the_design_have_none() {
    let source = "pub module Row(p: Electrical) { count: u32 = 2; scale: f32 = 1.0; }\nanalog for Row { i(p) +> v(p) * (count as f64) * (scale as f64); }\nmodule Top() { signal a: Electrical; let row = Row(a); }\n";
    let design = GradientDesign { ir: SourceElaboration::ir(source, "Top") };
    assert_eq!(design.answering(Err(GradientObstacle::NotFloat)), ["Top.row.count", "Top.row.scale"]);
}

#[test]
fn a_param_an_initial_value_reads_has_none_whatever_else_reads_it() {
    // `start` gives the signal its initial value and scales the contribution, `v0` the node, `begin` derives `start`; `gain`, in the
    // same contribution, has a gradient
    let source = "pub module Cell(p: Electrical) { start: f64 = 2.0; gain: f64 = 1.0; signal level: Bit<f64> = start; }\nanalog for Cell { v(p) +> level * gain + start; }\nmodule Top() { begin: f64 = 1.0; v0: f64 = 1.0; signal a: Electrical; signal b: Electrical = v0; let cell = Cell(a) { start: 2.0 * begin }; }\nanalog for Top { i(b) +> v(b) * v0; }\n";
    let design = GradientDesign { ir: SourceElaboration::ir(source, "Top") };
    assert_eq!(design.answering(Err(GradientObstacle::InitialValue)), ["Top.begin", "Top.v0", "Top.cell.start"]);
    assert_eq!(design.answering(Ok(())), ["Top.cell.gain"]);
}

#[test]
fn a_request_reads_the_derived_params_and_what_an_event_moves_in_every_body() {
    let design = GradientDesign::new();
    let reads = |body: &str| design.reads(&["Top.load"], body);
    let of = |params: &[u32], carriers: &[u32], time: bool| BodyGradientReads { params: params.iter().copied().collect::<BTreeSet<_>>(), carriers: carriers.iter().copied().collect(), time };
    assert_eq!(reads("Top"), of(&[0], &[], false), "`load`");
    assert_eq!(reads("Load"), of(&[0], &[], false), "`r`, which `load` gives; `mode` comes from `gate`");
    assert_eq!(reads("Follower"), of(&[], &[0], false), "no param reaches it, a commit may move `level`");
    assert_eq!(reads("Sine"), of(&[], &[], true), "no param reaches it, an event may move the time");
    assert_eq!(reads("Detect"), BodyGradientReads::default());
    assert_eq!(reads("Timer"), BodyGradientReads::default());
}

#[test]
fn a_request_reads_the_defaults_that_follow_a_param() {
    // §8.1.16: `r` is in no code of `R` and has a gradient through `g` and `g2`, which the request for it differentiates against
    let source = "module R(a: Electrical) { r: f64 = 2.0; g: f64 = 1.0 / r; g2: f64 = 2.0 * g; }\nanalog for R { i(a) +> v(a) * g2; }\nmodule Top() { signal x: Electrical; let u = R(x); }\n";
    let design = GradientDesign { ir: SourceElaboration::ir(source, "Top") };
    assert_eq!(design.answering(Ok(())), ["Top.u.r", "Top.u.g", "Top.u.g2"]);
    assert_eq!(design.reads(&["Top.u.r"], "R").params, BTreeSet::from([0, 1, 2]));
    assert_eq!(design.reads(&["Top.u.g2"], "R").params, BTreeSet::from([2]));
}

#[test]
fn no_request_reads_nothing_of_any_body() {
    let design = GradientDesign::new();
    let reads = GradientReads::of(&design.ir, &[]);
    assert!(reads.is_empty());
    for body in design.ir.bodies() {
        assert!(reads.body(body.id()).is_empty(), "{}", body.name());
    }
    assert_eq!(reads, GradientReads::default());
}

/// One module `M` and its plans with and without a request.
struct ModulePlan {
    /// The elaborated design.
    ir: Ir,
}

impl ModulePlan {
    /// The module `source` declares, placed by a top that joins its port `p` to a node.
    fn of(source: &str) -> ModulePlan {
        ModulePlan { ir: SourceElaboration::ir(&format!("{source}\nmodule Top() {{ signal a: Electrical; let m = M(a); }}\n"), "Top") }
    }

    /// The body of `M`.
    fn body(&self) -> piperine_ir::Body<'_> {
        self.ir.bodies().find(|body| body.name() == "M").expect("the body of M")
    }

    /// The plan of `M` against its param `name`.
    fn against(&self, name: &str) -> Result<BodyPlan, PlanError> {
        let instance = self.ir.instance_at("Top.m").expect("the instance of M");
        let index = self.body().params().iter().position(|param| param.name == name).expect("the param");
        BodyPlan::differentiated(self.body(), &GradientReads::of(&self.ir, &[(instance.id(), index as u32)]).body(self.body().id()))
    }

    /// The function of `plan` that runs `mode`.
    fn function(plan: &BodyPlan, mode: PlanMode) -> &FunctionPlan {
        plan.functions().iter().find(|function| function.mode == mode).expect("the function")
    }
}

#[test]
fn a_requested_param_adds_its_partials_and_changes_nothing_else() {
    let design = ModulePlan::of("pub module M(p: Electrical) { r: f64 = 2.0; }\nanalog for M { i(p) +> v(p) / r; }");
    let today = BodyPlan::build(design.body()).expect("the body plans");
    let asked = design.against("r").expect("the body plans with a gradient");
    let (before, after) = (ModulePlan::function(&today, PlanMode::Terms), ModulePlan::function(&asked, PlanMode::Terms));
    assert_eq!(before.reads, [PlanSource::Node(0), PlanSource::Param(0)]);
    assert_eq!((&after.reads, &after.writes, after.slots, &after.partials, &after.affine), (&before.reads, &before.writes, before.slots, &before.partials, &before.affine));
    // the current follows `p` (read 0) as before, and now `r` (read 1), whose `f64` starts at byte 0
    assert_eq!(before.partials, [(0, 0)]);
    assert!(before.read_partials.is_empty());
    assert_eq!(after.read_partials, [ReadPartial { write: 0, read: 1, byte: 0 }]);
    let terms = asked.shape().functions.iter().find(|function| function.name.as_str() == "terms").expect("the terms");
    let declared: Vec<[u32; 4]> = terms.partials.iter().map(|partial| [partial.write, partial.write_offset, partial.read, partial.read_offset]).collect();
    assert_eq!(declared, [[0, 0, 0, 0], [0, 0, 1, 0]]);
}

#[test]
fn an_empty_request_plans_the_body_as_a_build_without_one() {
    let design = GradientDesign::new();
    for body in design.ir.bodies() {
        let (today, asked) = (BodyPlan::build(body).expect("the body plans"), BodyPlan::differentiated(body, &BodyGradientReads::default()).expect("the body plans"));
        assert_eq!(today.functions(), asked.functions(), "{}", body.name());
        assert_eq!(today.shape().discrete_pins.iter().count(), asked.shape().discrete_pins.iter().count(), "{}", body.name());
        assert!(asked.functions().iter().all(|function| function.read_partials.is_empty()), "{}", body.name());
        assert!(asked.differentiated_carriers().is_empty(), "{}", body.name());
    }
}

#[test]
fn a_body_no_param_reaches_has_partials_against_its_carrier_and_the_time() {
    let source = "pub module M(p: Electrical) { gain: f64 = 1.0; signal level: Bit<f64> = 0.5; }\nanalog for M { v(p) +> level * (1000.0 * now()).sin(); }";
    let design = ModulePlan::of(source);
    let plan = BodyPlan::differentiated(design.body(), &BodyGradientReads { params: BTreeSet::new(), carriers: BTreeSet::from([0]), time: true }).expect("the body plans");
    let terms = ModulePlan::function(&plan, PlanMode::Terms);
    let mut against: Vec<PlanSource> = terms.read_partials.iter().map(|partial| terms.reads[partial.read]).collect();
    against.sort();
    let mut expected = vec![PlanSource::Carrier(0), PlanSource::Time];
    expected.sort();
    assert_eq!(against, expected);
    assert_eq!(plan.differentiated_carriers(), BTreeSet::from([0]));
}

#[test]
fn a_value_that_reads_a_requested_param_is_not_prepared() {
    let design = ModulePlan::of("pub module M(p: Electrical) { r: f64 = 2.0; }\nanalog for M { i(p) +> v(p) * (-r).exp() * r.sqrt(); }");
    let prepared = |plan: &BodyPlan| plan.functions().iter().any(|function| function.mode == PlanMode::Prepared);
    assert!(prepared(&BodyPlan::build(design.body()).expect("the body plans")));
    assert!(!prepared(&design.against("r").expect("the body plans with a gradient")));
}

#[test]
fn a_param_that_passes_through_a_narrower_float_is_refused_by_name() {
    for float in ["f16", "f32", "f128"] {
        let design = ModulePlan::of(&format!("pub module M(p: Electrical) {{ r: f64 = 2.0; }}\nanalog for M {{ i(p) +> v(p) * ((r as {float}) as f64); }}"));
        let refused = design.against("r").expect_err("the derivative is lost").to_string();
        assert!(refused.starts_with("body M: no gradient: param `r` reaches the contributions of branch 0"), "{refused}");
        assert!(BodyPlan::build(design.body()).is_ok(), "without a request the cast is no matter");
    }
}

#[test]
fn a_param_rebuilt_from_its_own_levels_is_refused_and_not_a_silent_zero() {
    // the value is `r` itself, so its derivative is 1: the integer takes the levels one by one, each by a choice
    let design = ModulePlan::of("pub module M(p: Electrical) { r: f64 = 2.0; }\nanalog for M { i(p) +> v(p) * cast::<u64, f64>(cast::<f64, u64>(r).unwrap_or(0_u64)).unwrap_or(0.0); }");
    let refused = design.against("r").expect_err("the derivative is lost").to_string();
    assert!(refused.starts_with("body M: no gradient: param `r` reaches the contributions of branch 0"), "{refused}");
}

/// A module `M` with a param `r`, whose casts a run by `r` is told of.
struct RoundedModule;

impl RoundedModule {
    /// The casts of `M`, whose code after its param is `source`. A request for `r` plans it all the same.
    fn casts(source: &str) -> Vec<RoundedCast> {
        Self::casts_of(&ModulePlan::of(&format!("pub module M(p: Electrical) {{ r: f64 = 2.0; {source}")))
    }

    /// The casts of the module of `design`.
    fn casts_of(design: &ModulePlan) -> Vec<RoundedCast> {
        let plan = design.against("r").expect("a cast that takes no derivative of `r` in `analog` is no refusal");
        RoundedCast::of(design.body(), &plan)
    }
}

#[test]
fn a_cast_on_the_way_of_what_a_run_differences_is_told_by_its_reaction_and_its_read() {
    let load = "analog for M { i(p) +> v(p) / r; }";
    let probe = "a potential, a flow or the output of a site";
    for (float, read, moved) in [("f16", "v(p)", probe), ("f32", "now()", "the time"), ("f128", "r", "param `r`"), ("f32", "held", "carrier `held`"), ("f16", "bank[1]", "an element of `bank`")] {
        let carriers = "signal held: Bit<f64> = 0.0; signal bank: [Bit<f64>; 2] = [0.0; 2];";
        // a carrier of the other float, and a real one the cast is on the way to
        let narrow = format!("{carriers} signal narrow: Bit<{float}> = 0.0; }}\n{load}\ndigital for M {{ on at(1u) {{ narrow <- {read} as {float}; }} }}");
        let wide = format!("{carriers} signal wide: Bit<f64> = 0.0; }}\n{load}\ndigital for M {{ on at(1u) {{ wide <- ({read} as {float}) as f64; }} }}");
        for (source, carrier) in [(narrow, "narrow"), (wide, "wide")] {
            let casts = RoundedModule::casts(&source);
            let [cast] = casts.as_slice() else { panic!("one cast of {source}: {casts:?}") };
            assert!(matches!(cast.place, CastPlace::Reaction { write: 0, delay: false, .. }), "{cast:?}");
            assert_eq!((cast.read.as_str(), &cast.written), (moved, &format!("the commit to `{carrier}`")), "{source}");
        }
    }
}

#[test]
fn a_cast_in_an_analog_block_is_told_by_what_it_reads_and_refuses_no_param_beside_it() {
    // `r` divides beside the cast, so its own derivative stands: the run is told where another read is rounded, and refuses nothing
    let signals = "signal level: Bit<f64> = 0.5; signal bank: [Bit<f64>; 2] = [0.0; 2];";
    for (read, place) in [("v(p)", Some(CastPlace::Probes)), ("now()", Some(CastPlace::Time)), ("level", None), ("bank[1]", None)] {
        let casts = RoundedModule::casts(&format!("{signals} }}\nanalog for M {{ i(p) +> v(p) * ((({read}) as f32) as f64) / r; }}"));
        let [cast] = casts.as_slice() else { panic!("one cast of {read}: {casts:?}") };
        assert!(place.map_or(matches!(cast.place, CastPlace::Pin(_)), |place| cast.place == place), "{read}: {cast:?}");
        assert_eq!(cast.written, "the contributions of branch 0");
    }
    assert!(RoundedModule::casts(&format!("{signals} }}\nanalog for M {{ i(p) +> v(p) * level / r; }}")).is_empty());
}

#[test]
fn a_cast_that_no_read_reaches_as_a_real_is_not_told() {
    // a cast that ends in an integer or a condition, and `prev()` with no cast
    let load = "analog for M { i(p) +> v(p) / r; }";
    let ended = format!("signal code: Bit<u8> = 0; }}\n{load}\ndigital for M {{ on at(1u) {{ code <- if (v(p) as f32) > 1.0 {{ 1 }} else {{ 0 }}; }} }}");
    let previous = format!("signal held: Bit<f64> = 0.0; signal before: Bit<f64> = 0.0; }}\n{load}\ndigital for M {{ on at(1u) {{ before <- held.prev(); }} }}");
    for source in [ended, previous] {
        assert!(RoundedModule::casts(&source).is_empty(), "{source}");
    }
}

#[test]
fn a_param_that_becomes_an_integer_or_a_choice_declares_nothing() {
    let design = ModulePlan::of("pub module M(p: Electrical) { r: f64 = 2.0; }\nanalog for M { let n = (r as u8) as f64; i(p) +> if r > 1.0 { n * v(p) } else { v(p) }; }");
    let plan = design.against("r").expect("a derivative of 0 is no refusal");
    assert!(ModulePlan::function(&plan, PlanMode::Terms).read_partials.is_empty());
}

/// The forms a cast hides in: behind a function value.
struct HiddenCast;

impl HiddenCast {
    /// The items the forms name: a function that casts, one that does not, one that calls what it is given, and a struct with a function
    /// value in it.
    const ITEMS: &'static str = "fn narrow(x: f64) -> f64 { (x as f32) as f64 }
fn whole(x: f64) -> f64 { x * 2.0 }
fn applied(f: fn(f64) -> f64, x: f64) -> f64 { f(x) }
struct Law { scale: fn(f64) -> f64, bias: f64 }
";

    /// Forms whose value follows `x` through a cast to `f32`: the statements before it, and the value.
    fn casts(x: &str) -> [(&'static str, String); 8] {
        [
            ("let f = |x: f64| (x as f32) as f64;", format!("f({x})")),
            ("let f = narrow;", format!("f({x})")),
            ("", format!("applied(narrow, {x})")),
            ("", format!("applied(|x| (x as f32) as f64, {x})")),
            ("let law = Law { scale: narrow, bias: 1.0 }; let f = law.scale;", format!("f({x})")),
            ("let laws = [whole, narrow]; let f = laws[1];", format!("f({x})")),
            ("let inner = |x: f64| (x as f32) as f64; let f = |x: f64| inner(x) + 1.0;", format!("f({x})")),
            ("let f = if now() > 1.0 { whole } else { narrow };", format!("f({x})")),
        ]
    }

    /// Forms that cast to `f32` only what does not move, or cast nothing that `x` reaches.
    fn casts_nothing(x: &str) -> [(&'static str, String); 4] {
        [
            ("let f = |x: f64| x * 2.0;", format!("f({x})")),
            ("let f = narrow; let g = whole;", format!("f(2.0) * g({x})")),
            ("let f = |x: f64| (x as f32) as f64;", format!("f(2.0) * {x}")),
            ("let law = Law { scale: narrow, bias: 1.0 };", format!("law.bias * {x}")),
        ]
    }

    /// The module `M`, its code after its param being `source`, with the items of the forms.
    fn module(source: &str) -> ModulePlan {
        ModulePlan::of(&format!("{}pub module M(p: Electrical) {{ r: f64 = 2.0; {source}", Self::ITEMS))
    }

    /// The casts on the way to a commit of `value`, after `before`.
    fn of_a_commit(before: &str, value: &str) -> Vec<RoundedCast> {
        let source = format!("signal held: Bit<f64> = 0.0; }}\nanalog for M {{ i(p) +> v(p) / r; }}\ndigital for M {{ on at(1u) {{ {before} held <- {value}; }} }}");
        RoundedModule::casts_of(&Self::module(&source))
    }
}

#[test]
fn a_cast_behind_a_function_value_is_refused_in_a_contribution_and_told_in_a_commit() {
    for (before, value) in HiddenCast::casts("r") {
        let design = HiddenCast::module(&format!("}}\nanalog for M {{ {before} i(p) +> v(p) * {value}; }}"));
        let refused = design.against("r").expect_err(&value).to_string();
        assert!(refused.starts_with("body M: no gradient: param `r` reaches the contributions of branch 0"), "{before} {value}: {refused}");
        let casts = HiddenCast::of_a_commit(before, &value);
        assert!(casts.iter().any(|cast| cast.read == "param `r`" && cast.written == "the commit to `held`"), "{before} {value}: {casts:?}");
    }
}

#[test]
fn a_function_value_that_casts_nothing_of_a_param_keeps_its_partial() {
    for (before, value) in HiddenCast::casts_nothing("r") {
        let design = HiddenCast::module(&format!("}}\nanalog for M {{ {before} i(p) +> v(p) * {value}; }}"));
        let plan = design.against("r").unwrap_or_else(|refused| panic!("{before} {value}: {refused}"));
        let terms = ModulePlan::function(&plan, PlanMode::Terms);
        let against: Vec<PlanSource> = terms.read_partials.iter().map(|partial| terms.reads[partial.read]).collect();
        assert_eq!(against, [PlanSource::Param(0)], "{before} {value}");
        assert!(HiddenCast::of_a_commit(before, &value).is_empty(), "{before} {value}");
    }
}

/// A net that two sources drive, combined by a `resolve` of the author's.
struct ResolvedNet;

impl ResolvedNet {
    /// The drives whose way to the value of the net, `resolve` being `body`, has a cast to a float of another width.
    fn rounded(body: &str) -> Vec<PlanSource> {
        let source = format!(
            "fn narrow(x: f64) -> f64 {{ (x as f32) as f64 }}
nature Total;
impl Discrete<f64> for Total {{}}
impl Resolve<f64> for Total {{ fn resolve<const N: usize>(d: [f64; N]) -> f64 {{ {body} }} }}
module Source(net: Total) {{ level: f64 = 1.0; net = level; }}
module Top() {{ signal net: Total; let first = Source(net); let second = Source(net); }}
"
        );
        let ir = SourceElaboration::ir(&source, "Top");
        let resolver = ir.bodies().find(|held| held.name().contains("$resolve~2")).expect("the resolver of two drives");
        let plan = BodyPlan::build(resolver).expect("the resolver plans");
        let source_of = |cast: &RoundedCast| match cast.place {
            CastPlace::Function { function, read, .. } => plan.functions()[function as usize].reads[read as usize],
            _ => panic!("a resolver has one function: {cast:?}"),
        };
        RoundedCast::of(resolver, &plan).iter().map(source_of).collect()
    }
}

#[test]
fn a_cast_inside_a_resolve_rounds_every_drive_of_the_net() {
    // the difference of the resolver reads the rounding, 0 for a small move of a drive: the run must know it to give no derivative
    for body in ["((d.iter().sum()) as f32) as f64", "narrow(d.iter().sum())"] {
        assert_eq!(ResolvedNet::rounded(body), [PlanSource::Carrier(0), PlanSource::Carrier(1)], "{body}");
    }
    assert!(ResolvedNet::rounded("d.iter().sum()").is_empty(), "a sum casts nothing");
}

/// A load `M` on a convolution whose kernel reads no param.
struct KernelLoad;

impl KernelLoad {
    /// The casts of the load, the kernel, the steady gain and the response of its convolution being `parts`.
    fn casts(parts: &str) -> Vec<RoundedCast> {
        let source = format!("fn narrow(x: f64) -> f64 {{ (x as f32) as f64 }}\npub module M(p: Electrical) {{ r: f64 = 2.0; }}\nanalog for M {{ i(p) +> convolve(p, {parts}) / r; }}");
        RoundedModule::casts_of(&ModulePlan::of(&source))
    }
}

#[test]
fn a_kernel_that_rounds_its_lag_is_told_as_the_time() {
    // an event that moves the end of a step moves the lag, and the kernel is differenced along it
    for kernel in ["|lag| (lag as f32) as f64", "narrow"] {
        let casts = KernelLoad::casts(&format!("{kernel}, 1.0, |f| (1.0, 0.0)"));
        let [cast] = casts.as_slice() else { panic!("one cast of {kernel}: {casts:?}") };
        assert_eq!((&cast.place, cast.written.as_str()), (&CastPlace::Time, "the kernel of convolution 0"), "{kernel}");
    }
}

#[test]
fn a_kernel_whose_lag_is_not_rounded_is_not_told() {
    // the second rounds the frequency, which no param and no event moves
    for parts in ["|lag| lag * 2.0, 1.0, |f| (1.0, 0.0)", "|lag| lag, 1.0, |f| (1.0, (f as f32) as f64)"] {
        assert!(KernelLoad::casts(parts).is_empty(), "{parts}");
    }
}

#[test]
fn a_commit_without_a_delay_is_told_by_its_place_among_the_commits_and_the_records() {
    // a delay of 0 is a delay: another value of what it reads may make it another
    let source = "
pub module Top() { hold: f64 = 0.0; signal level: Bit<f64> = 0.0; signal other: Bit<f64> = 0.0; }
digital for Top {
    on at(1u) { level <- 1.0 after hold; other <- 2.0; if other > 1.0 { emit(\"seen\", level: level); level <- 3.0 after 1u; } level <- 4.0; }
    on level.changed() { other <- level; }
}
";
    let ir = SourceElaboration::ir(source, "Top");
    let body = ir.bodies().find(|held| held.name() == "Top").expect("the top");
    let told: Vec<(u32, u32)> = ImmediateCommit::of(body).iter().map(|commit| (commit.reaction, commit.write)).collect();
    assert_eq!(told, [(0, 1), (0, 2), (0, 4), (1, 0)]);
}

#[test]
fn a_narrower_float_rebuilt_from_its_bits_is_still_rounded() {
    // the difference of the code reads steps of the `f16`, 0 for a small move of the potential, whose true derivative is 1
    let there_and_back = |float: &str, bits: &str| format!("cast::<{bits}, {float}>(cast::<{float}, {bits}>(v(p) as {float}).unwrap_or(0_{bits})).unwrap_or(0.0 as {float}) as f64");
    let casts = |value: String| RoundedModule::casts(&format!("signal wide: Bit<f64> = 0.0; }}\nanalog for M {{ i(p) +> v(p) / r; }}\ndigital for M {{ on at(1u) {{ wide <- {value}; }} }}"));
    for (float, bits) in [("f16", "u16"), ("f32", "u32")] {
        let found = casts(there_and_back(float, bits));
        let [cast] = found.as_slice() else { panic!("one cast through {bits}: {found:?}") };
        assert_eq!(cast.written, "the commit to `wide`");
    }
    assert!(casts(there_and_back("f64", "u64")).is_empty(), "the bits of an `f64` keep every digit");
}
