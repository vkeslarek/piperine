//! The rows of `GAPS.md` decided by a re-run from source (PROOF-01): each model of `tests/reruns/` is elaborated by the front
//! end, compiled and run on the solver. Every expected value is computed here from the rule the test cites, never read back
//! from the model.
#![cfg(unix)]

use piperine_api::{ApiRecordField, Record, Streams};
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::source::run::SourceRun;

/// The model files of `tests/reruns/`.
const RERUNS: SourceRun = SourceRun::in_directory("tests/reruns");

/// How far the solver's `gmin` and round-off may move a node of a resistive divider of kilohms, relative to its value: not a
/// tolerance of a rule.
const SOLVE: f64 = 1e-8;

/// The re-runs, each one a method the tests of this module call.
struct Reruns;

impl Reruns {
    /// Every record of the 15 ns transient of `top` of `ack_within.msl`, as `(instant in ticks, instance, fields)`.
    fn checks_of(top: &str) -> Vec<Record> {
        let built = BuiltDesign::of(&RERUNS.project("ack_within.msl"), top);
        let streams = Streams::of(built.ir.clone());
        let seen = built.run(15e-9, 1e-9);
        seen.all().iter().filter_map(|observation| streams.decode(observation)).map(|record| record.unwrap_or_else(|failure| panic!("{failure}"))).collect()
    }

    /// The value of the field `name` of `record`.
    fn field<'r>(record: &'r Record, name: &str) -> &'r ApiRecordField {
        &record.fields.iter().find(|(field, _)| field == name).unwrap_or_else(|| panic!("no field `{name}` in {record:?}")).1
    }

    /// §22.5.2, `std/monitor.msl`: with `n = 2` and no acknowledge, the edges at 2.5 and 7.5 ns find `waiting` 0 and 1 (below
    /// `n`, a pass) and the edge at 12.5 ns finds 2 (a failure); an acknowledge at every edge checks nothing.
    fn ack_within() {
        let records = Self::checks_of("Unanswered");
        let instants: Vec<i64> = records.iter().map(|record| (record.time * 1e15).round() as i64).collect();
        assert_eq!(instants, [2_500_000, 7_500_000, 12_500_000], "one check per rising edge: {records:?}");
        for record in &records {
            assert_eq!(record.instance, "Unanswered.monitor");
            assert_eq!(record.stream, "checks");
            assert_eq!(Self::field(record, "kind"), &ApiRecordField::Text("require".to_string()));
            assert_eq!(Self::field(record, "name"), &ApiRecordField::Text("ack_within_n".to_string()));
        }
        let passes: Vec<&ApiRecordField> = records.iter().map(|record| Self::field(record, "pass")).collect();
        assert_eq!(passes, [&ApiRecordField::Bool(true), &ApiRecordField::Bool(true), &ApiRecordField::Bool(false)]);
        assert_eq!(Self::checks_of("Acknowledged"), Vec::<Record>::new(), "an answered request is no check");
    }

    /// L9: `limvds` as the limiter of `limit` converges to the unlimited solution, 5 V over 1 kOhm and 1 mS: 2.5 V.
    fn limiter_as_a_function_value() {
        let solved = RERUNS.operating_point("limvds.msl", "Bench", &["mid"]);
        assert!((solved[0] - 2.5).abs() <= SOLVE * 2.5, "v(mid) is 2.5 V, the operating point has {:?}", solved[0]);
    }

    /// §1 rules 5 and 6: `a = 2^99` and `b = 3` over `UInt<100>` give `2^99 + 3`, `3 * 2^99 mod 2^100 = 2^99` and
    /// `3 << 98 = 2^99 + 2^98`; `-3 * 7` over `Int<65>` is -21. A wide value is its `u64` limbs, low first (ABI §4.2).
    fn wide_integers() {
        let top = 1u128 << 99;
        let wanted = [(top + 3).to_le_bytes().to_vec(), top.to_le_bytes().to_vec(), (top | (1u128 << 98)).to_le_bytes().to_vec(), (-21i128).to_le_bytes().to_vec()];
        RERUNS.assert_commits("wide.msl", &["sum", "product", "shifted", "scaled"], &wanted);
    }
}

#[test]
fn proof01_ac1_ackwithin_limvds_function_value_integers_wider_than() {
    // PROOF-01 AC 1, GAPS L58
    Reruns::ack_within();
    Reruns::limiter_as_a_function_value();
    Reruns::wide_integers();
}

#[test]
fn d3_runs_from_source() {
    // GAPS D3, §8.2.14: the checker refuses the model with the spec's own code, `E0333`
    match RERUNS.project("instance_value.msl").compile("Bench") {
        Ok(_) => panic!("an instance without a result read as a value was accepted"),
        Err(refused) => {
            assert_eq!(refused.stage, "typeck", "{refused}");
            let codes: Vec<String> = refused.diagnostics.iter().map(|found| found.diagnostic.code.to_string()).collect();
            assert_eq!(codes, ["E0333"], "{refused}");
        }
    }
}

#[test]
fn wide_runs_from_source() {
    // PROOF-01 AC 1, GAPS §4.7-b: integers wider than 64 bits through the compiled backend
    Reruns::wide_integers();
}

#[test]
fn h9_runs_from_source() {
    // GAPS H9, §8.2.23: 1 kOhm and 2 kOhm in parallel are 2/3 kOhm; under the 1 kOhm feed from 1 V that is 0.4 V
    let ir = RERUNS.project("generation.msl").elaborate("Bench").unwrap_or_else(|refused| panic!("{refused}"));
    assert!(ir.instance_at("Bench.load[1]").is_some(), "the second iteration's instance");
    assert!(ir.instance_at("Bench.load[2]").is_none(), "a range of two has no third");
    let solved = RERUNS.operating_point("generation.msl", "Bench", &["mid"]);
    assert!((solved[0] - 0.4).abs() <= SOLVE * 0.4, "v(mid) is 0.4 V, the operating point has {:?}", solved[0]);
}
