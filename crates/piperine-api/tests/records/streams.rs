//! The record streams of a design: they are global (§19), so a stream is its name, whatever instances write it; and the simulator's
//! own records of a force and a release on `sim`.

use piperine_api::{At, HostValue, Project, Record, RecordField, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

use super::records::{RecordRun, RecordSource};

/// The records of a run, read as the stream, the instance and the femtosecond of each.
struct StreamReading;

impl StreamReading {
    /// `(tick, instance, stream)` of each record, in the order the host received them; a tick is a femtosecond.
    fn places(records: &[Record]) -> Vec<(i64, &str, &str)> {
        records.iter().map(|r| ((r.time.expect("a time") / 1e-15).round() as i64, r.instance.as_str(), r.stream.as_str())).collect()
    }
}

#[test]
fn strm01_ac1_identify_stream_name_alone_across_design_records() {
    // STRM-01 AC 1 (§19 rule 8): two modules and three instances write `s`, one stream: the name keeps every site, and
    // the records come in time order, those of one instant in the order of the instance paths
    let modules = "module M() {}\ndigital for M { on at(2u) { emit(\"s\", a: 1u8); } }\n\
                   module N() {}\ndigital for N { on at(1u) { emit(\"s\", b: 2u8); } }\n";
    let text = RecordSource::design(modules, "    let m1 = M();\n    let n = N();\n    let m2 = M();\n");
    let records = RecordRun::kept_records(&text, &["s"]).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(StreamReading::places(&records), [(1_000_000_000, "Top.n", "s"), (2_000_000_000, "Top.m1", "s"), (2_000_000_000, "Top.m2", "s")]);
}

#[test]
fn strm01_ac1_records_of_one_microstep_come_in_the_order_of_paths() {
    // §19 rule 8, §4 rule 2: the instance paths are compared segment by segment, the indexes as numbers. The instances are
    // written against that order: `z` before the loop, whose element 10 comes after element 2, and the top's own site last
    let modules = "module M() {}\ndigital for M { on at(1u) { emit(\"s\", a: 1u8); } }\n\
                   module Wrap() { let inner = M(); }\n\
                   digital for Top { on at(1u) { emit(\"s\", a: 1u8); } }\n";
    let text = RecordSource::design(modules, "    let z = M();\n    for k in 0..11 { let cell = M(); }\n    let b = Wrap();\n    let b1 = M();\n");
    let records = RecordRun::kept_records(&text, &["s"]).unwrap_or_else(|failure| panic!("{failure}"));
    let seen: Vec<String> = records.iter().map(|record| record.instance.clone()).collect();
    let mut expected = vec!["Top".to_string(), "Top.b.inner".to_string(), "Top.b1".to_string()];
    expected.extend((0..11).map(|k| format!("Top.cell[{k}]")));
    expected.push("Top.z".to_string());
    assert_eq!(seen, expected);
}

#[test]
fn records_of_one_reaction_come_in_the_order_written_whatever_their_streams_are_named() {
    // §19 rules 3 and 8: every record in the order written; inside one microstep and one instance, the order of the source
    let modules = "module M() {}\ndigital for M { on at(1u) { emit(\"b\", k: 1u8); emit(\"a\", k: 2u8); emit(\"b\", k: 3u8); } }\n";
    let text = RecordSource::design(modules, "    let m = M();\n");
    let records = RecordRun::kept_records(&text, &["a", "b"]).unwrap_or_else(|failure| panic!("{failure}"));
    let written: Vec<(&str, &RecordField)> = records.iter().map(|record| (record.stream.as_str(), &record.fields[0].1)).collect();
    assert_eq!(written, [("b", &RecordField::Integer(1)), ("a", &RecordField::Integer(2)), ("b", &RecordField::Integer(3))]);
}

#[test]
fn strm01_ac6_model_writes_emit_log_accept_log_not() {
    // STRM-01 AC 6 (§19 rule 12): `log` is an ordinary stream. A model writes it with a field `std`'s `log` does not
    // have, and both sites are records of the one stream
    let modules = "module M() {}\ndigital for M { on at(1u) { emit(\"log\", value: 3u8); log(Severity::Info, \"hi\"); } }\n";
    let text = RecordSource::design(modules, "    let m = M();\n");
    let records = RecordRun::records(&text);
    assert_eq!(StreamReading::places(&records), [(1_000_000_000, "Top.m", "log"), (1_000_000_000, "Top.m", "log")]);
    let fields: Vec<Vec<&str>> = records.iter().map(|r| r.fields.iter().map(|(name, _)| name.as_str()).collect()).collect();
    assert_eq!(fields, [vec!["value"], vec!["severity", "msg"]]);
    assert_eq!(records[0].fields[0].1, RecordField::Integer(3));
    assert_eq!(records[1].fields[1].1, RecordField::Text("hi".into()));
}

#[test]
fn a_stream_is_of_the_instance_whose_body_emits_it() {
    // §19 rule 16: a dot of a name is part of the name and addresses no instance. `Top` emits `held.trip` beside its child `held`
    // that emits `trip`, a hoisted operator or a module of its own, with other fields: two streams, each of its emitter
    let operator = "module Trip(limit: f64) -> f64 { signal n: Bit = false; limit }\ndigital for Trip { on init() { emit(\"trip\", x: 1.0); } }\n";
    let module = "module Trip() { signal n: Bit = false; }\ndigital for Trip { on init() { emit(\"trip\", x: 1.0); } }\n";
    for (child, placed, given) in [(operator, "Trip(4.0)", "held"), (module, "Trip()", "4.0")] {
        let modules = format!("{child}digital for Top {{ on init() {{ emit(\"held.trip\", ready: true, y: 3u8, z: {given}); }} }}\n");
        let text = RecordSource::design(&modules, &format!("    let held = {placed};\n"));
        let records = RecordRun::kept_records(&text, &["held.trip", "trip"]).unwrap_or_else(|failure| panic!("{failure}"));
        let mut places = StreamReading::places(&records);
        places.sort_unstable();
        assert_eq!(places, [(0, "Top", "held.trip"), (0, "Top.held", "trip")]);
        let fields = |stream: &str| records.iter().filter(|record| record.stream == stream).map(|record| record.fields.clone()).collect::<Vec<_>>();
        assert_eq!(fields("trip"), [vec![("x".to_string(), RecordField::Real(1.0))]]);
        assert_eq!(fields("held.trip"), [vec![("ready".to_string(), RecordField::Bool(true)), ("y".to_string(), RecordField::Integer(3)), ("z".to_string(), RecordField::Real(4.0))]]);
        // one kept by its name keeps no other
        let one = RecordRun::kept_records(&text, &["held.trip"]).unwrap_or_else(|failure| panic!("{failure}"));
        assert_eq!(StreamReading::places(&one), [(0, "Top", "held.trip")]);
    }
}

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
        of_simulator.map(|record| ((record.time.expect("a time") * 1e9).round() as i64, record.instance.clone(), record.fields.clone())).collect()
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
