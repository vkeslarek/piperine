//! The params a design has a gradient against and the reads a request makes a body declare partials for: `GradientReach` and `GradientReads` on small designs.

use std::collections::BTreeSet;

use piperine_ir::{InstanceId, Ir};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_plan::{BodyGradientReads, GradientObstacle, GradientReach, GradientReads};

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
fn no_request_reads_nothing_of_any_body() {
    let design = GradientDesign::new();
    let reads = GradientReads::of(&design.ir, &[]);
    assert!(reads.is_empty());
    for body in design.ir.bodies() {
        assert!(reads.body(body.id()).is_empty(), "{}", body.name());
    }
    assert_eq!(reads, GradientReads::default());
}
