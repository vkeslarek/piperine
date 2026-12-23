//! The streams of a design are global (§19): a stream is its name, whatever instances write it.

use piperine_api::{ApiRecordField, Record};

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
fn strm01_ac6_model_writes_emit_log_accept_log_not() {
    // STRM-01 AC 6 (§19 rule 12): `log` is an ordinary stream. A model writes it with a field `std`'s `log` does not
    // have, and both sites are records of the one stream
    let modules = "module M() {}\ndigital for M { on at(1u) { emit(\"log\", value: 3u8); log(Severity::Info, \"hi\"); } }\n";
    let text = RecordSource::design(modules, "    let m = M();\n");
    let records = RecordRun::records(&text);
    assert_eq!(StreamReading::places(&records), [(1_000_000_000, "Top.m", "log"), (1_000_000_000, "Top.m", "log")]);
    let fields: Vec<Vec<&str>> = records.iter().map(|r| r.fields.iter().map(|(name, _)| name.as_str()).collect()).collect();
    assert_eq!(fields, [vec!["value"], vec!["severity", "msg"]]);
    assert_eq!(records[0].fields[0].1, ApiRecordField::Integer(3));
    assert_eq!(records[1].fields[1].1, ApiRecordField::Text("hi".into()));
}
