//! The token that cancels a run: a transient whose token is cancelled ends between two accepted steps with
//! `Failure::Cancelled`, a token nothing cancels changes nothing, and what crosses a thread is `Send`.

use std::path::Path;

use piperine_api::{CancelToken, Failure, Project, Record, RequestOverrides, RunSink, RunSpec, Session, SessionState, Table};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// A counter that emits one record for each microsecond of the run, and an RC the solver steps.
const TWENTY_RECORDS: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c >= 0.0; }\nanalog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\nmodule Osc(out clk: Bit = false) {}\ndigital for Osc {\n    on clk.changed() { clk <- !clk after 500n; }\n}\nmodule Counter(in clk: Bit) {\n    signal count: Bit<u8> = 0;\n}\ndigital for Counter {\n    on clk.rise() {\n        count <- count + 1;\n        emit(\"edge\", t: now(), count: count);\n    }\n}\n\nmodule Top() {\n    signal clk: Bit;\n    signal a: Electrical;\n    signal b: Electrical;\n    let osc = Osc(clk);\n    let counter = Counter(clk);\n    let source = Vsource(a, gnd);\n    let r1 = Resistor(a, b) { r: 1k };\n    let c1 = Capacitor(b, gnd) { c: 1n };\n}\n";

/// A sink that keeps the records and cancels `token` at the first.
struct CancelAtFirst {
    token: CancelToken,
    kept: Vec<Record>,
}

impl RunSink for CancelAtFirst {
    fn record(&mut self, record: &Record) {
        self.kept.push(record.clone());
        self.token.cancel();
    }
}

/// The runs of this module: a 20 us transient of `TWENTY_RECORDS`.
struct CountedRun;

impl CountedRun {
    /// The project of the design written in `dir`, and its request.
    fn requested(dir: &Path) -> (Project, RunSpec) {
        let file = dir.join("counted.msl");
        std::fs::write(&file, TWENTY_RECORDS).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(20e-6), max_step: Some(100e-9), print: vec!["b".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        (project, spec)
    }

    /// The run of `spec`, its records to `sink`.
    fn run(project: &Project, spec: &RunSpec, sink: &mut dyn RunSink) -> Result<Table, Failure> {
        Session::open(project, spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}")).run(sink)
    }
}

/// What holds at compile time: a type a worker thread hands to another.
struct SendMark;

impl SendMark {
    /// Compiles only for a `T` another thread may own.
    fn holds<T: Send>() {}
}

#[test]
fn smo19_ac8_a_cancelled_transient_ends_between_two_steps() {
    let dir = tempfile::tempdir().expect("tmp");
    let (project, mut spec) = CountedRun::requested(dir.path());
    let mut whole = Kept(Vec::new());
    CountedRun::run(&project, &spec, &mut whole).unwrap_or_else(|f| panic!("{f}"));
    assert!(whole.0.len() >= 10, "the whole run writes {} records", whole.0.len());

    let token = CancelToken::new();
    spec.options.cancel = Some(token.clone());
    let mut sink = CancelAtFirst { token, kept: Vec::new() };
    let stopped = CountedRun::run(&project, &spec, &mut sink);
    assert!(matches!(stopped, Err(Failure::Cancelled)), "{stopped:?}");
    assert!(!sink.kept.is_empty() && sink.kept.len() < whole.0.len(), "{} of {} records", sink.kept.len(), whole.0.len());
    assert_eq!(sink.kept[..], whole.0[..sink.kept.len()], "what was delivered is the start of the whole run");
}

#[test]
fn smo19_a_token_nothing_cancels_changes_no_row() {
    let dir = tempfile::tempdir().expect("tmp");
    let (project, mut spec) = CountedRun::requested(dir.path());
    let without = CountedRun::run(&project, &spec, &mut Kept(Vec::new())).unwrap_or_else(|f| panic!("{f}"));
    spec.options.cancel = Some(CancelToken::new());
    let with = CountedRun::run(&project, &spec, &mut Kept(Vec::new())).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(with, without);
}

#[test]
fn smo19_send_marks() {
    SendMark::holds::<Failure>();
    SendMark::holds::<Table>();
    SendMark::holds::<Record>();
    SendMark::holds::<RunSpec>();
    SendMark::holds::<Project>();
    SendMark::holds::<CancelToken>();
}

#[test]
fn a_cancelled_operating_point_leaves_a_session_that_never_ran() {
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("counted.msl");
    std::fs::write(&file, TWENTY_RECORDS).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), print: vec!["b".into()], ..RequestOverrides::default() };
    let mut spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let whole = CountedRun::run(&project, &spec, &mut Kept(Vec::new())).unwrap_or_else(|f| panic!("{f}"));
    let token = CancelToken::new();
    spec.options.cancel = Some(token.clone());
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    token.cancel();
    let stopped = session.run(&mut Kept(Vec::new()));
    assert!(matches!(stopped, Err(Failure::Cancelled)), "{stopped:?}");
    assert_eq!(session.state(), SessionState::Ready);
    token.reset();
    assert_eq!(session.run(&mut Kept(Vec::new())).unwrap_or_else(|f| panic!("{f}")), whole);
}
