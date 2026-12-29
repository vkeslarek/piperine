//! Whether a session's run is fused (design.md §8.5, §8.6): fused by default, and each reason it is not (the host's
//! choice, the `Declared` time-point rule asked, a `settle` event) a named line of
//! `RunOutcome::fusion`, which also lists the design's domains and each instance left out with its reason.
//! A host may force the mode of every fused domain (`RequestOptions::fusion_mode`); else each runs its rule's.
#![cfg(unix)]

use std::fs;
use std::path::PathBuf;

use piperine_api::fusion::FusionOff;
use piperine_api::{Project, RequestOverrides, RunSpec, Session, Advanced};
use piperine_digital_solver::landing::TimePointRule;
use piperine_plan::{FusionChoice, FusionExclusion, FusionMode, FusionModeRequest};
use piperine_solver::prelude::{AnalysisContext, TransientAnalysisOptions};
use piperine_transpile::Settings;
use piperine_parity::compile_cache::CompileCache;

/// A design and the sessions opened over it, each building into the cache of this value.
struct FusionSession {
    _directory: tempfile::TempDir,
    file: PathBuf,
    settings: Settings,
}

impl FusionSession {
    /// A clock, a counter of its rising edges and a step that reads the count: the counter and the step are one domain,
    /// the clock (a commit with `after`) is left out. `extra` is added to the top's body.
    fn counter(extra: &str) -> FusionSession {
        let text = format!(
            "module Osc(out clk: Bit = false) {{\n    f: f64 = 100M where f > 0.0;\n}}\ndigital for Osc {{\n    on clk.changed() {{\n        clk <- !clk after 0.5 / f;\n    }}\n}}\n\n\
             module Src(in clk: Bit, out q: Bit<u32> = 0) {{}}\ndigital for Src {{\n    on clk.rise() {{\n        q <- q + 1;\n    }}\n}}\n\n\
             module Mix(in a: Bit<u32>, out y: Bit<u32>) {{\n    y = (a ^ (a >> 3)) + 7;\n}}\n\n\
             module Tap(in clk: Bit) {{}}\ndigital for Tap {{ on settle() {{ emit(\"settled\", t: now()); }} }}\n\n\
             module Top() {{\n    signal clk: Bit;\n    signal n: Bit<u32>;\n    signal m: Bit<u32>;\n    let osc = Osc(clk);\n    let src = Src(clk, n);\n    let mix = Mix(n, m);\n{extra}}}\n"
        );
        FusionSession::of(&text)
    }

    /// The design `text`, in a file of its own directory.
    fn of(text: &str) -> FusionSession {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("counter.msl");
        fs::write(&file, text).expect("write");
        let settings = CompileCache::shared().settings();
        FusionSession { _directory: directory, file, settings }
    }

    /// The `op` run of the design, its options changed by `options`.
    fn open(&self, options: impl FnOnce(&mut RunSpec)) -> Session {
        let project = Project::file(&self.file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), ..RequestOverrides::default() };
        let mut spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        options(&mut spec);
        Session::open(&project, &spec, &self.settings).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The bytes of the digital net `name` after 1 us of a transient of `session`.
    fn after_a_microsecond(session: &mut Session, name: &str) -> Vec<u8> {
        let circuit = Advanced::circuit(session).expect("a circuit");
        let result = circuit.transient(TransientAnalysisOptions::new(1e-6, 1e-8), AnalysisContext::default()).expect("tran").solve().unwrap_or_else(|e| panic!("{e}"));
        let last = result.get(result.len() - 1).expect("the last point");
        last.digital_named(name).unwrap_or_else(|| panic!("the net `{name}` in the result")).to_vec()
    }
}

#[test]
fn a_run_is_fused_by_default_and_says_so() {
    let design = FusionSession::counter("");
    let mut fused = design.open(|_| {});
    let report = &fused.outcome().fusion;
    assert!(report.decision.is_fused(), "{}", report.text());
    assert_eq!(report.decision.reasons(), &[]);
    assert_eq!(report.text().lines().next(), Some("fused"));
    // the fused run holds what the run of every instance as its own device holds
    let mut members = design.open(|spec| spec.options.fusion = Some(FusionChoice::Members));
    for net in ["Top.n", "Top.m"] {
        assert_eq!(FusionSession::after_a_microsecond(&mut fused, net), FusionSession::after_a_microsecond(&mut members, net), "{net}");
    }
}

#[test]
fn each_reason_a_run_is_not_fused_is_named() {
    let design = FusionSession::counter("");
    let asked = design.open(|spec| spec.options.fusion = Some(FusionChoice::Members));
    assert_eq!(asked.outcome().fusion.decision.reasons(), &[FusionOff::Asked]);
    assert_eq!(asked.outcome().fusion.text().lines().next(), Some("not fused: the host asked for no fusion"));
    let declared = design.open(|spec| spec.options.time_point_rule = Some(TimePointRule::Declared));
    assert_eq!(declared.outcome().fusion.decision.reasons(), &[FusionOff::DeclaredTimePoints]);
    assert_eq!(declared.outcome().fusion.text().lines().next(), Some("not fused: the host asked for the `Declared` time-point rule"));
    let settles = FusionSession::counter("    let tap = Tap(clk);\n").open(|_| {});
    assert_eq!(settles.outcome().fusion.decision.reasons(), &[FusionOff::SettleEvent]);
    assert_eq!(settles.outcome().fusion.text().lines().next(), Some("not fused: a `settle` event keeps the `Declared` time-point rule in force"));
    // every reason that holds is named, each on its line
    let both = design.open(|spec| {
        spec.options.fusion = Some(FusionChoice::Members);
        spec.options.time_point_rule = Some(TimePointRule::Declared);
    });
    assert_eq!(both.outcome().fusion.decision.reasons(), &[FusionOff::Asked, FusionOff::DeclaredTimePoints]);
    // and there are five reasons, no sixth: the match is exhaustive, so a new one fails to compile here until it is named
    for reason in [FusionOff::Asked, FusionOff::DeclaredTimePoints, FusionOff::SettleEvent, FusionOff::Gradients, FusionOff::Interactive] {
        let text = match reason {
            FusionOff::Asked => "the host asked for no fusion",
            FusionOff::DeclaredTimePoints => "the host asked for the `Declared` time-point rule",
            FusionOff::SettleEvent => "a `settle` event keeps the `Declared` time-point rule in force",
            FusionOff::Gradients => "the run computes gradients",
            FusionOff::Interactive => "the host stops the run at an instant or forces a carrier",
        };
        assert_eq!(reason.text(), text, "{reason:?}");
    }
}

#[test]
fn the_report_of_a_design_lists_its_domains_and_what_was_left_out() {
    let session = FusionSession::counter("").open(|_| {});
    let plan = &session.outcome().fusion.plan;
    assert_eq!(plan.domains.len(), 1, "{}", session.outcome().fusion.text());
    assert_eq!(plan.domains[0].members, ["Top.src", "Top.mix"]);
    assert_eq!(plan.left, [("Top.osc".to_string(), FusionExclusion::DelayedCommit)]);
    let text = session.outcome().fusion.text();
    assert!(text.contains("domain 1: Top.src, Top.mix"), "{text}");
    assert!(text.contains("left out: Top.osc: "), "{text}");
}

#[test]
fn a_forced_mode_is_the_mode_every_domain_runs() {
    let design = FusionSession::counter("");
    let mut values = Vec::new();
    for (request, mode) in [(FusionModeRequest::Full, FusionMode::Full), (FusionModeRequest::Tracked, FusionMode::Tracked)] {
        let mut session = design.open(|spec| spec.options.fusion_mode = Some(request));
        let report = &session.outcome().fusion;
        assert!(report.decision.is_fused(), "{}", report.text());
        let domains = report.plan.domains.len();
        assert_eq!(report.modes, vec![mode; domains], "{}", report.text());
        assert_eq!(report.text().lines().nth(1), Some(format!("runs: domain 1 {}", mode.text()).as_str()));
        values.push(["Top.n", "Top.m"].map(|net| FusionSession::after_a_microsecond(&mut session, net)));
    }
    assert_eq!(values[0], values[1], "the two forced modes hold the same values");
    // a run that is not fused runs no domain, whatever mode it asks for
    let members = design.open(|spec| {
        spec.options.fusion = Some(FusionChoice::Members);
        spec.options.fusion_mode = Some(FusionModeRequest::Tracked);
    });
    assert!(members.outcome().fusion.modes.is_empty());
}

#[test]
fn the_chosen_mode_is_the_rules() {
    let design = FusionSession::counter("");
    for options in [None, Some(FusionModeRequest::Chosen)] {
        let session = design.open(|spec| spec.options.fusion_mode = options);
        let report = &session.outcome().fusion;
        let plan = &report.plan;
        let chosen: Vec<FusionMode> = plan.domains.iter().map(|domain| domain.mode.mode).collect();
        assert_eq!(report.modes, chosen, "{}", report.text());
        assert_eq!(chosen, [FusionMode::Full], "the counter commits its one register on every edge: {}", report.text());
    }
}
