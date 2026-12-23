//! `Verdict`: pass or fail of one run under `piperine test`. The records of the
//! reserved `checks` stream are the checks; a check whose `pass` is not true fails
//! the run, except a `cover`, which counts its hits by name and never fails.
//! Every check record counts, a passing one too: what a terminal hides never reaches
//! this type's input as a filter. A `sim` record with `failed = true` (what `fatal` writes) fails
//! the run with its `msg`. The last
//! margin of each `target` is kept and never fails it (the user's decision X3: a target informs, `require` is the constraint).

use piperine_ir::{ReservedField, ReservedStream};

use crate::record::{ApiRecordField, Record, RecordSink};

/// The checks of a run and the ones that failed.
#[derive(Debug, Clone, PartialEq)]
pub struct ApiVerdict {
    checks: usize,
    failed: Vec<Record>,
    /// The first `sim` record whose `failed` is true: a `fatal` the model called.
    fatal: Option<Record>,
    /// The last margin of each target name, in the order of its first record.
    targets: Vec<(String, f64)>,
    /// The hits of each `cover` name, in the order of its first record; 0 for one never hit.
    covers: Vec<(String, usize)>,
}

impl ApiVerdict {
    /// An empty verdict: no check seen, none failed. Hand it to a run as a `RecordSink`.
    pub fn new() -> ApiVerdict {
        ApiVerdict { checks: 0, failed: Vec::new(), fatal: None, targets: Vec::new(), covers: Vec::new() }
    }

    /// Judges `records`, the whole record stream of a run, through the sink: counts those of
    /// the `checks` stream and keeps those whose `pass` is not true. A `checks` record
    /// with no `pass` field (a `target`, which reports a margin) counts and does not fail.
    pub fn judge(records: &[Record]) -> ApiVerdict {
        let mut verdict = ApiVerdict::new();
        for record in records {
            verdict.record(record);
        }
        verdict
    }

    /// Whether no check failed and no `fatal` was called.
    pub fn passed(&self) -> bool {
        self.failed.is_empty() && self.fatal.is_none()
    }

    /// The first `sim` record whose `failed` is true (a `fatal(msg)` of the model), with
    /// its `msg` among its fields.
    pub fn fatal(&self) -> Option<&Record> {
        self.fatal.as_ref()
    }

    /// The margin of each target, the last record of each name, in the order of the first record
    /// of each name. A margin that is no real is NaN, so it shows and never reads as met.
    pub fn targets(&self) -> &[(String, f64)] {
        &self.targets
    }

    /// The hits of each `cover`, by name, in the order of the first record of each name. A cover never hit is
    /// there with 0 and fails nothing.
    pub fn covers(&self) -> &[(String, usize)] {
        &self.covers
    }

    /// How many checks the run wrote, passing ones included.
    pub fn checks(&self) -> usize {
        self.checks
    }

    /// The checks that failed, in the order they were written.
    pub fn failed(&self) -> &[Record] {
        &self.failed
    }
}

impl ApiVerdict {
    /// Whether `record` is the fatal one of a run: a `sim` record whose `failed` is true.
    pub fn is_fatal(record: &Record) -> bool {
        ReservedStream::Simulation.is(&record.stream) && record.holds(ReservedField::Failed.name())
    }
}

impl Default for ApiVerdict {
    fn default() -> Self {
        ApiVerdict::new()
    }
}

impl RecordSink for ApiVerdict {
    /// A record of the `checks` stream is counted, and kept when its `pass` is not true (a
    /// `target` keeps its margin instead, a `cover` counts a hit when its `pass` is true); the first `sim` record whose `failed` is true is kept
    /// as the fatal one; every other record is dropped, so a run's memory
    /// holds the failures only.
    fn record(&mut self, record: &Record) {
        if self.fatal.is_none() && ApiVerdict::is_fatal(record) {
            self.fatal = Some(record.clone());
        }
        if !ReservedStream::Checks.is(&record.stream) {
            return;
        }
        self.checks += 1;
        let field = |name: &str| record.fields.iter().find(|(n, _)| n == name).map(|(_, f)| f);
        if field("kind") == Some(&ApiRecordField::Text("cover".into())) {
            let Some(ApiRecordField::Text(name)) = field("name") else { return };
            let hit = usize::from(field(ReservedField::Pass.name()) == Some(&ApiRecordField::Bool(true)));
            match self.covers.iter_mut().find(|(n, _)| n == name) {
                Some(kept) => kept.1 += hit,
                None => self.covers.push((name.clone(), hit)),
            }
            return;
        }
        if field("kind") == Some(&ApiRecordField::Text("target".into())) {
            let Some(ApiRecordField::Text(name)) = field("name") else { return };
            let margin = match field(ReservedField::Margin.name()) {
                Some(ApiRecordField::Real(margin)) => *margin,
                _ => f64::NAN,
            };
            match self.targets.iter_mut().find(|(n, _)| n == name) {
                Some(kept) => kept.1 = margin,
                None => self.targets.push((name.clone(), margin)),
            }
        }
        if field(ReservedField::Pass.name()).is_some_and(|pass| *pass != ApiRecordField::Bool(true)) {
            self.failed.push(record.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The records a verdict reads: checks, targets and the simulator's own.
    struct VerdictRecord;

    impl VerdictRecord {
        fn check(name: &str, pass: ApiRecordField) -> Record {
            Record {
                time: Some(1e-6),
                point: None,
                microstep: 0,
                instance: "Top.mon".into(),
                stream: "checks".into(),
                fields: vec![("kind".into(), ApiRecordField::Text("require".into())), ("name".into(), ApiRecordField::Text(name.into())), ("pass".into(), pass)],
                iteration: None,
                analysis: None,
            }
        }

        fn other(stream: &str) -> Record {
            Record { time: Some(0.0), point: None, microstep: 0, instance: "Top.mon".into(), stream: stream.into(), fields: vec![("pass".into(), ApiRecordField::Bool(false))], iteration: None, analysis: None }
        }

        fn sim(fields: Vec<(String, ApiRecordField)>) -> Record {
            Record { time: Some(2e-9), point: None, microstep: 0, instance: "Top.m".into(), stream: "sim".into(), fields, iteration: None, analysis: None }
        }

        fn target(name: &str, margin: ApiRecordField) -> Record {
            Record {
                time: Some(1e-6),
                point: None,
                microstep: 0,
                instance: "Top.mon".into(),
                stream: "checks".into(),
                fields: vec![("kind".into(), ApiRecordField::Text("target".into())), ("name".into(), ApiRecordField::Text(name.into())), ("margin".into(), margin)],
                iteration: None,
                analysis: None,
            }
        }
    }

    #[test]
    fn only_a_false_pass_fails_a_check() {
        // CLI-16 AC 1: every check record counts, the passing ones included; a record of
        // another stream is no check, even when it has a `pass` field that is false
        let records = [VerdictRecord::check("a", ApiRecordField::Bool(true)), VerdictRecord::other("trip"), VerdictRecord::check("b", ApiRecordField::Bool(true)), VerdictRecord::other("sim")];
        let verdict = ApiVerdict::judge(&records);
        assert!(verdict.passed());
        assert_eq!(verdict.checks(), 2);
        assert!(verdict.failed().is_empty());
        // a run with no check at all passes with zero
        let none = ApiVerdict::judge(&[VerdictRecord::other("trip")]);
        assert!(none.passed() && none.checks() == 0);
        // a `target` has no `pass`: it counts and does not fail
        let target = Record { fields: vec![("kind".into(), ApiRecordField::Text("target".into())), ("margin".into(), ApiRecordField::Real(0.1))], ..VerdictRecord::check("m", ApiRecordField::Bool(true)) };
        let verdict = ApiVerdict::judge(&[target]);
        assert!(verdict.passed() && verdict.checks() == 1);
        // a false `pass` fails, and the failing record is kept as written, in order
        let (first, second) = (VerdictRecord::check("c", ApiRecordField::Bool(false)), VerdictRecord::check("d", ApiRecordField::Bool(false)));
        let verdict = ApiVerdict::judge(&[VerdictRecord::check("a", ApiRecordField::Bool(true)), first.clone(), VerdictRecord::check("b", ApiRecordField::Bool(true)), second.clone()]);
        assert!(!verdict.passed());
        assert_eq!(verdict.checks(), 4);
        assert_eq!(verdict.failed(), [first, second]);
    }

    #[test]
    fn a_verdict_counts_checks_and_keeps_only_the_failed_as_they_arrive() {
        // LR-16: the sink counts every check, keeps the failed in order
        let mut verdict = ApiVerdict::new();
        let bad = VerdictRecord::check("b", ApiRecordField::Bool(false));
        verdict.record(&VerdictRecord::check("a", ApiRecordField::Bool(true)));
        assert_eq!((verdict.checks(), verdict.failed().len()), (1, 0));
        verdict.record(&bad);
        verdict.record(&VerdictRecord::check("c", ApiRecordField::Bool(true)));
        assert_eq!(verdict.checks(), 3);
        assert!(!verdict.passed());
        assert_eq!(verdict.failed(), [bad]);
    }

    #[test]
    fn a_record_of_another_stream_never_decides() {
        // LR-16: a record of another stream is neither counted nor kept, whatever its `pass`
        let mut verdict = ApiVerdict::new();
        verdict.record(&VerdictRecord::other("trip"));
        verdict.record(&VerdictRecord::other("sim"));
        assert!(verdict.passed());
        assert_eq!(verdict.checks(), 0);
        assert!(verdict.failed().is_empty());
    }

    #[test]
    fn a_fatal_record_fails_the_verdict_with_its_message() {
        // FIX-02 AC 2 and 3: a `sim` record whose `failed` is true fails the run and
        // `fatal()` returns it with its `msg`; the first one is kept
        let boom = VerdictRecord::sim(vec![("finish".into(), ApiRecordField::Bool(true)), ("failed".into(), ApiRecordField::Bool(true)), ("msg".into(), ApiRecordField::Text("boom".into()))]);
        let later = VerdictRecord::sim(vec![("failed".into(), ApiRecordField::Bool(true)), ("msg".into(), ApiRecordField::Text("second".into()))]);
        let verdict = ApiVerdict::judge(&[VerdictRecord::check("a", ApiRecordField::Bool(true)), boom.clone(), later]);
        assert!(!verdict.passed());
        assert_eq!(verdict.fatal(), Some(&boom));
        assert_eq!(verdict.checks(), 1);
        assert!(verdict.failed().is_empty(), "no check failed");
    }

    #[test]
    fn a_finish_record_does_not_fail_the_verdict() {
        // FIX-02 AC 4: `finish()` writes `sim` with `finish = true` and no `failed`
        let finish = VerdictRecord::sim(vec![("finish".into(), ApiRecordField::Bool(true))]);
        let verdict = ApiVerdict::judge(&[VerdictRecord::check("a", ApiRecordField::Bool(true)), finish]);
        assert!(verdict.passed());
        assert_eq!(verdict.fatal(), None);
        // a `failed` that is false is no fatal either
        assert!(ApiVerdict::judge(&[VerdictRecord::sim(vec![("failed".into(), ApiRecordField::Bool(false))])]).passed());
    }

    #[test]
    fn the_last_record_of_each_target_is_kept_in_first_seen_order() {
        // HII-16 AC 1: the last margin of each name, in the order of each name's first record
        let records = [VerdictRecord::target("gain", ApiRecordField::Real(0.5)), VerdictRecord::target("power", ApiRecordField::Real(2.0)), VerdictRecord::target("gain", ApiRecordField::Real(0.25)), VerdictRecord::target("power", ApiRecordField::Real(1.0)), VerdictRecord::target("gain", ApiRecordField::Real(0.125))];
        let verdict = ApiVerdict::judge(&records);
        assert_eq!(verdict.targets(), [("gain".to_string(), 0.125), ("power".to_string(), 1.0)]);
        // a margin that is no real shows as NaN
        assert!(ApiVerdict::judge(&[VerdictRecord::target("x", ApiRecordField::Bool(true))]).targets()[0].1.is_nan());
    }

    #[test]
    fn a_negative_margin_does_not_fail() {
        // HII-16 AC 3 (decision X3): a target never fails a run, whatever its sign
        let verdict = ApiVerdict::judge(&[VerdictRecord::target("gain", ApiRecordField::Real(-3.0))]);
        assert!(verdict.passed());
        assert_eq!(verdict.targets(), [("gain".to_string(), -3.0)]);
        assert_eq!(verdict.checks(), 1);
    }
}
