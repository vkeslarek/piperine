//! A param of a placer that an operand of one of its operators reads (Part III §8.3.1): the operand is the placer's
//! expression, so the param stays settable, and a `set` of it reaches the operator without another elaboration.


use piperine_api::{Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// `Top`: a source `s` that holds `a` at `Twice(k + 0.5)`, `k` a param of the source.
const SOURCE: &str = "module Twice(x: f64) -> f64 { 2.0 * x }\n\
    module Source(p: Electrical) { k: f64 = 1.0; }\nanalog for Source { v(p) +> Twice(k + 0.5); }\n\
    module Top() {\n    signal a: Electrical;\n    let s = Source(a);\n}\n";

/// Runs of `SOURCE`.
struct OperandRun;

impl OperandRun {
    /// The session of an operating point of `SOURCE` that prints `a`, with `params` set.
    fn session(params: Vec<(String, f64)>) -> Session {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("operand.msl");
        std::fs::write(&file, SOURCE).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["a".into()], params: params.into_iter().map(|(path, value)| (path, piperine_api::HostValue::Real(value))).collect(), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }
}

#[test]
fn call07_ac2_operand_reads_param_placer_host_sets_it() {
    // CALL-07 AC 2: `k` is no structural param, and `a` follows it: 2 (1 + 0.5) = 3 V, then 2 (2 + 0.5) = 5 V
    let listed = OperandRun::session(Vec::new()).metadata().params;
    let k = listed.iter().find(|param| param.path == "Top.s.k").unwrap_or_else(|| panic!("no Top.s.k in {listed:?}"));
    assert_eq!(k.structure, piperine_api::ParamStructure::Free, "`k` stays settable");
    for (params, expected) in [(Vec::new(), 3.0), (vec![("s.k".to_string(), 2.0)], 5.0)] {
        let table = OperandRun::session(params).run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        let TableCell::Real(found) = table.rows[0][1] else { panic!("a real, found {:?}", table.rows[0]) };
        assert!((found - expected).abs() < 1e-9, "a = {found}, expected {expected}");
    }
}
