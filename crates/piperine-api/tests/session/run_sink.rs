//! The sink a host lends a run (SMO-18): it borrows a local of the host for the length of one call, sees each record of the
//! run in the order the solver delivers them, and what it kept is read once the call returns.

use std::path::Path;

use piperine_api::{JsonRecord, Project, Record, RequestOverrides, RunSink, RunSpec, Session, Unobserved};
use piperine_parity::compile_cache::CompileCache;

/// Two emitters on their own clocks, so the records of two streams interleave: `fast` each 100 ns and `slow` each 250 ns.
const TWO_CLOCKS: &str = "module Ticker(out clk: Bit = false) {\n    half: f64 = 50n where half > 0.0;\n}\ndigital for Ticker {\n    on clk.changed() { clk <- !clk after half; }\n}\n\nmodule Fast(in clk: Bit) {}\ndigital for Fast { on clk.rise() { emit(\"fast\", t: now()); } }\nmodule Slow(in clk: Bit) {}\ndigital for Slow { on clk.rise() { emit(\"slow\", t: now()); } }\n\nmodule Top() {\n    signal a: Bit;\n    signal b: Bit;\n    let first = Ticker(a);\n    let second = Ticker(b) { half: 125n };\n    let fast = Fast(a);\n    let slow = Slow(b);\n}\n";

/// A sink that borrows the host's own list.
struct Borrowing<'l> {
    kept: &'l mut Vec<Record>,
}

impl RunSink for Borrowing<'_> {
    fn record(&mut self, record: &Record) {
        self.kept.push(record.clone());
    }
}

/// The runs of this module: a 2 us transient of `TWO_CLOCKS`.
struct ClockRun;

impl ClockRun {
    /// The project of the design written in `dir`, and its request.
    fn requested(dir: &Path) -> (Project, RunSpec) {
        let file = dir.join("clocks.msl");
        std::fs::write(&file, TWO_CLOCKS).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(2e-6), print: vec!["a".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        (project, spec)
    }

    /// A session of `spec`.
    fn session(project: &Project, spec: &RunSpec) -> Session {
        Session::open(project, spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }
}

#[test]
fn smo18_ac7_a_borrowed_sink_sees_each_record_in_order() {
    let dir = tempfile::tempdir().expect("tmp");
    let (project, mut spec) = ClockRun::requested(dir.path());
    let written = dir.path().join("records.jsonl");
    spec.options.record_file = Some(written.clone());
    let mut kept: Vec<Record> = Vec::new();
    ClockRun::session(&project, &spec).run(&mut Borrowing { kept: &mut kept }).unwrap_or_else(|f| panic!("{f}"));

    // the list is the host's own local, read with no `Rc` once the call is over
    assert!(["fast", "slow"].iter().all(|stream| kept.iter().any(|record| record.stream == *stream)), "both streams are delivered: {kept:?}");
    assert!(kept.windows(2).all(|pair| pair[0].time <= pair[1].time), "in time order: {kept:?}");
    let mut lines = Vec::new();
    kept.iter().for_each(|record| JsonRecord::write(record, &mut lines).expect("a vector takes writes"));
    assert_eq!(String::from_utf8_lossy(&lines), std::fs::read_to_string(&written).expect("the records file"), "the order of the records file");
}

#[test]
fn smo18_a_run_that_nothing_observes_gives_the_same_table() {
    let dir = tempfile::tempdir().expect("tmp");
    let (project, spec) = ClockRun::requested(dir.path());
    let mut kept: Vec<Record> = Vec::new();
    let observed = ClockRun::session(&project, &spec).run(&mut Borrowing { kept: &mut kept }).unwrap_or_else(|f| panic!("{f}"));
    let unobserved = ClockRun::session(&project, &spec).run(&mut Unobserved).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(unobserved, observed);
    assert!(!kept.is_empty());
}
