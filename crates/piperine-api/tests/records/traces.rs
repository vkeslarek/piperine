//! Scope: traces as records of the host library (D15, Q5): an `emit` in
//! `analog` is delivered as a `Record` of its stream with the Newton iteration and the analysis,
//! and only when the run names the stream in `streams`. Each fixture is MSL written by the test
//! and run.

use piperine_api::{RecordField, RequestOverrides, Project, Record, Session};
use piperine_solver::protocol::SideAnalysisKind;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// A node held at 0.3 V by a source and traced at every evaluation, to the streams `conv` and `aux`.
const BENCH: &str = "module Top() { signal a: Electrical; }\nanalog for Top { v(a, gnd) +> 0.3; emit(\"conv\", v: v(a, gnd), who: \"top\"); emit(\"aux\", v: v(a, gnd)); }\n";

/// Two nodes over 1 ohm to ground. In `Top` the flow of `(a, gnd)` is the 1 of the `if` and the 3 * 2 of `noisy`, both contributed after
/// the first trace that reads it, by statements that write traces of their own. `x` changes between the traces.
const FLOW_BENCH: &str = "pub module Load(p: Electrical) {}\nanalog for Load { i(p, gnd) +> v(p, gnd); }\n\
fn noisy(x: f64) -> f64 { emit(\"t\", v: x); 3.0 * x }\n\
module Top() { k: f64 = 2.0; signal a: Electrical; let load = Load(a); }\n\
analog for Top {\n    let x = 1.0;\n    emit(\"t\", v: i(a, gnd) + 10.0 * x);\n    if k > 0.5 { x = 4.0; emit(\"t\", v: x); i(a, gnd) +> 1.0; }\n\
    i(a, gnd) +> noisy(2.0);\n    emit(\"t\", v: 100.0 * x + i(a, gnd));\n}\n";

/// The bench `BENCH` and its runs.
struct Bench;

impl Bench {
    /// The records of an operating point of `BENCH` that names `streams`.
    fn records(streams: &[&str]) -> Vec<Record> {
        Self::records_of(BENCH, streams)
    }

    /// The records of an operating point of the bench `source` that names `streams`.
    fn records_of(source: &str, streams: &[&str]) -> Vec<Record> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["a".into()], streams: streams.iter().map(|s| s.to_string()).collect(), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        let mut kept = Kept::default();
        session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        let records = kept.0;
        records
    }
}

#[test]
fn traces_are_recorded_only_for_a_named_stream() {
    // AO-09 AC 6 (Q5): the stream `conv` named, its records arrive; none named, none arrive; only `aux`
    // named, `aux`'s records arrive and no `conv` record does.
    let named = Bench::records(&["conv"]);
    assert!(!named.is_empty());
    for record in &named {
        assert_eq!((record.instance.as_str(), record.stream.as_str()), ("Top", "conv"));
        assert_eq!(record.analysis, Some(SideAnalysisKind::OperatingPoint));
        assert!(record.iteration.is_some(), "a trace carries its Newton iteration");
        // the value field, then the site's text field
        assert!(matches!(record.fields.as_slice(), [(v, RecordField::Real(_)), (who, RecordField::Text(text))] if v == "v" && who == "who" && text == "top"), "{:?}", record.fields);
    }
    // the last evaluation is at the operating point, 0.3 V
    let last = named.last().expect("a record");
    assert!(matches!(last.fields[0].1, RecordField::Real(x) if (x - 0.3).abs() <= 1e-12), "{:?}", last.fields);
    assert!(Bench::records(&[]).is_empty(), "no stream named, no trace");
    let other = Bench::records(&["aux"]);
    assert!(!other.is_empty() && other.iter().all(|record| record.stream == "aux"), "only `aux` named: no `conv` record arrives, {other:?}");
}

#[test]
fn a_trace_reads_the_whole_flow_and_the_records_keep_the_order_written() {
    // §11 rule 1: the flow is 1 + 3 * 2 = 7 wherever it is read, and §19 rule 3 writes each record at every evaluation, in the order of
    // the block: 7 + 10 * 1 with the `x` of that place, the 4 of the `if`, the 2 of `noisy`, 100 * 4 + 7
    let records = Bench::records_of(FLOW_BENCH, &["t"]);
    let values: Vec<f64> = records.iter().map(|record| match record.fields.as_slice() {
        [(name, RecordField::Real(value))] if name == "v" => *value,
        other => panic!("one real `v`: {other:?}"),
    }).collect();
    assert!(!values.is_empty(), "no record");
    for evaluation in values.chunks(4) {
        assert_eq!(evaluation, [17.0, 4.0, 2.0, 407.0], "{values:?}");
    }
}
