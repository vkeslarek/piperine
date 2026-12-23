//! The simulator's own records and the record streams a run names: a force and a release on `sim` (T22).

use piperine_api::{At, HostValue, Project, Record, RecordField, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// A divider with a node a host can hold, a child with a carrier, and an array of carriers.
const DESIGN: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\n\
analog for Resistor { i(p, n) +> v(p, n) / r; }\n\
module Source(p: Electrical) { }\n\
analog for Source { v(p) +> 1.0; }\n\
module Beat(out clk: Bit = false) { signal armed: Bit = false; }\n\
digital for Beat { on clk.changed() { clk <- !clk after 400n; emit(\"beat\", t: now()); } }\n\
module Top() {\n signal a: Electrical;\n signal b: Electrical;\n signal clk: Bit;\n signal bank: [Bit<u8>; 2] = [0; 2];\n\
 let v1 = Source(a);\n let r1 = Resistor(a, b) { r: 1k };\n let r2 = Resistor(b, gnd) { r: 1k };\n let beat = Beat(clk);\n}\n";

/// A record as the test writes it: the nanosecond, the instance and the fields.
type Written = (i64, String, Vec<(String, RecordField)>);

/// The forced runs of the test and their `sim` records.
struct ForcedRun;

impl ForcedRun {
    /// The records of a transient of 4 us that keeps `streams`, with a carrier, an element and a node forced and released.
    fn records(streams: &[&str]) -> Vec<Record> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("forced.msl");
        std::fs::write(&file, DESIGN).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            top: Some("Top".into()),
            analysis: Some("transient".into()),
            stop: Some(4e-6),
            print: vec!["b".into()],
            streams: streams.iter().map(|stream| stream.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.forceable("b").unwrap_or_else(|f| panic!("{f}"));
        session.force("beat.armed", HostValue::Bool(true), At::Time(1e-6)).unwrap_or_else(|f| panic!("{f}"));
        session.force("bank[1]", HostValue::Integer(7), At::Time(1.5e-6)).unwrap_or_else(|f| panic!("{f}"));
        session.force("b", HostValue::Real(2.5), At::Time(2e-6)).unwrap_or_else(|f| panic!("{f}"));
        session.release("beat.armed", At::Time(2.5e-6)).unwrap_or_else(|f| panic!("{f}"));
        session.release("bank[1]", At::Time(3e-6)).unwrap_or_else(|f| panic!("{f}"));
        session.release("b", At::Time(3.5e-6)).unwrap_or_else(|f| panic!("{f}"));
        let mut kept = Kept::default();
        session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        kept.0
    }

    /// The records of `sim`, in the order they came.
    fn simulator(records: &[Record]) -> Vec<Written> {
        let of_simulator = records.iter().filter(|record| record.stream == "sim");
        of_simulator.map(|record| ((record.time * 1e9).round() as i64, record.instance.clone(), record.fields.clone())).collect()
    }

    /// The record the simulator is to write: `value` is given for a force alone.
    fn written(nanosecond: i64, instance: &str, kind: &str, target: &str, value: Option<&str>) -> Written {
        let fields = [("kind", Some(kind)), ("target", Some(target)), ("value", value)];
        let given = fields.into_iter().filter_map(|(name, text)| Some((name.to_string(), RecordField::Text(text?.to_string()))));
        (nanosecond, instance.to_string(), given.collect())
    }
}

#[test]
fn strm01_ac5_simulator_writes_record_own_force_record_run() {
    // spec-closure C270 and HIII-03 AC 5: one record on `sim` for each, whether or not the run names `sim`, with the path of a
    // node as the author wrote it and never the name of the row that holds it
    let expected = [
        ForcedRun::written(1000, "Top.beat", "force", "Top.beat.armed", Some("true")),
        ForcedRun::written(1500, "Top", "force", "Top.bank[1]", Some("7")),
        ForcedRun::written(2000, "Top", "force", "Top.b", Some("2.5")),
        ForcedRun::written(2500, "Top.beat", "release", "Top.beat.armed", None),
        ForcedRun::written(3000, "Top", "release", "Top.bank[1]", None),
        ForcedRun::written(3500, "Top", "release", "Top.b", None),
    ];
    let all = ForcedRun::records(&[]);
    assert_eq!(ForcedRun::simulator(&all), expected);
    let named = ForcedRun::records(&["beat"]);
    assert_eq!(ForcedRun::simulator(&named), expected, "a run that keeps one stream still gets them");
    let beats = |records: &[Record]| records.iter().filter(|record| record.stream == "beat").count();
    assert!(beats(&named) > 0 && beats(&named) == beats(&all), "the stream the run names is delivered as before");
}
