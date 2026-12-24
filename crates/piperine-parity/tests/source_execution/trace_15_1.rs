//! The instant of docs/spec §15.1, run from source: `Front` of §0 with its input crossing the upper threshold as its
//! clock rises at 10 ns. The records list what each reaction read, in the order the reactions ran (§19 rule 8: by
//! microstep, then by source order within the instance).

use piperine_api::{RecordField, Record, RequestOverrides};

use crate::from_source::SourceOutcome;

/// `Front` as §0 writes it, with a record added to each reaction and reactions that only record. The clock commits at 0
/// with 10 ns of delay, so `clk <- H` is due at `(10 ns, 0)`. The input ramps at 62500003.125 V/s and passes the upper
/// threshold, 0.625 V, at 10 ns less half a femtosecond, so the crossing lands on the 10 ns tick.
const TRACE: &str = "\
module Front(vin: Electrical, in clk: Bit, out q: Bit = false) {
    vth: f64 = 0.6;
    hyst: f64 = 50m;
    signal above_th: Bit = false;
    signal d: Bit;
    signal over: Tracked;
    signal under: Tracked;
    d = above_th;
}

analog for Front {
    potential(over) +> v(vin) - vth - hyst / 2.0;
    potential(under) +> vth - hyst / 2.0 - v(vin);
}

digital for Front {
    on above(over) {
        emit(\"crossing\", d: if d { 1 } else { 0 }, q: if q { 1 } else { 0 });
        above_th <- true;
    }
    on above(under) { above_th <- false; }
    on clk.rise() {
        emit(\"rise\", clk: if clk { 1 } else { 0 }, d: if d { 1 } else { 0 }, q: if q { 1 } else { 0 });
        q <- d;
    }
    on above_th.changed() { emit(\"above_th\", value: if above_th { 1 } else { 0 }, d: if d { 1 } else { 0 }, q: if q { 1 } else { 0 }); }
    on d.changed() { emit(\"d\", value: if d { 1 } else { 0 }, q: if q { 1 } else { 0 }); }
    on q.changed() { emit(\"q\", value: if q { 1 } else { 0 }); }
    on settle() { emit(\"settle\", above_th: if above_th { 1 } else { 0 }, d: if d { 1 } else { 0 }, q: if q { 1 } else { 0 }); }
}

module Ramp(a: Electrical) {}
analog for Ramp { v(a) +> now() * 62500003.125; }

module Clock(out clk: Bit = false) {}
digital for Clock { on at(0.0) { clk <- true after 10n; } }

module Top() {
    signal vin: Electrical;
    signal clk: Bit;
    signal q: Bit;
    let ramp = Ramp(vin);
    let clock = Clock(clk);
    let front = Front(vin, clk, q);
}
";

/// The trace read from the records of a run.
struct Trace;

impl Trace {
    /// The stream of `record` without its instance path.
    fn name(record: &Record) -> &str {
        record.stream.rsplit('.').next().unwrap_or(&record.stream)
    }

    /// Each field of `record` with its integer.
    fn fields(record: &Record) -> Vec<(&str, i128)> {
        record
            .fields
            .iter()
            .map(|(name, value)| match value {
                RecordField::Integer(found) => (name.as_str(), *found),
                other => panic!("an integer field `{name}`: {other:?}"),
            })
            .collect()
    }
}

#[test]
fn proof03_ac3_trace_15_1_runs_source_records_list() {
    let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(12e-9), max_step: Some(1e-9), ..RequestOverrides::default() };
    let run = SourceOutcome::of(TRACE, overrides).unwrap_or_else(|f| panic!("{f}"));
    let instant: Vec<&Record> = run.records.iter().filter(|record| (record.time.expect("a time") - 10e-9).abs() < 1e-16).collect();
    let found: Vec<(&str, Vec<(&str, i128)>)> = instant.iter().map(|record| (Trace::name(record), Trace::fields(record))).collect();
    // (10 ns, 0): the crossing and `clk.rise()`, both reading the old `d`; (10 ns, 1): `above_th` applied, `d` follows,
    // and `q` does not change; then the settle phase
    let expected: Vec<(&str, Vec<(&str, i128)>)> = vec![
        ("crossing", vec![("d", 0), ("q", 0)]),
        ("rise", vec![("clk", 1), ("d", 0), ("q", 0)]),
        ("above_th", vec![("value", 1), ("d", 1), ("q", 0)]),
        ("d", vec![("value", 1), ("q", 0)]),
        ("settle", vec![("above_th", 1), ("d", 1), ("q", 0)]),
    ];
    assert_eq!(found, expected);
}
