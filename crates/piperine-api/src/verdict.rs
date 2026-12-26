//! `Verdict`: pass or fail of one run under `piperine test`. The checks of a verdict are
//! the records of the reserved `checks` stream that carry a `pass`, a `require` among them: one
//! whose `pass` is not true fails the run. Every one counts, a passing one too: what a terminal
//! hides never reaches this type's input as a filter. A `sim` record with `failed = true` (what
//! `fatal` writes) fails the run with its `msg`. A `cover` counts its hits by name and is no
//! check; a record with no `pass`, as a `target`, whose last margin of each instance is kept, is
//! none either (the user's decision X3: a target informs, `require` is the constraint).

use std::sync::{Arc, Mutex, PoisonError};

use piperine_ir::{ReservedField, ReservedStream};

use crate::record::{RecordField, Record};
use crate::run_sink::RunSink;

/// The last margin one instance wrote for one of its targets. Two instances of a module write targets of one name, which are two.
#[derive(Debug, Clone, PartialEq)]
pub struct TargetMargin {
    /// The path of the instance that wrote it.
    pub instance: String,
    /// The name of the target.
    pub name: String,
    /// The margin. One that is no real is NaN, so it shows and never reads as met.
    pub margin: f64,
}

impl TargetMargin {
    /// The full path of the target: its instance's, then its name (`Top.mon.gain`).
    pub fn label(&self) -> String {
        format!("{}.{}", self.instance, self.name)
    }

    /// The margin of the target a host asks as `asked`: a path, from the top or in full, names the target of one instance; a
    /// bare name is that of every instance that writes it, and the margin is the worst of theirs, one that is not finite being
    /// worse than any. `None` when no target is meant.
    pub fn worst(targets: &[TargetMargin], asked: &str) -> Option<f64> {
        let worse = |one: f64, other: f64| match (one.is_finite(), other.is_finite()) {
            (true, true) => one.min(other),
            (true, false) => other,
            (false, _) => one,
        };
        targets.iter().filter(|target| target.is_asked_as(asked)).map(|target| target.margin).reduce(worse)
    }

    /// Whether `margin` meets its target: finite, and at or above zero (§22.6.3 rule 7).
    pub fn is_met(margin: f64) -> bool {
        margin.is_finite() && margin >= 0.0
    }

    /// Whether `asked` names this target, by its name, its full path or its path below the top.
    fn is_asked_as(&self, asked: &str) -> bool {
        let label = self.label();
        self.name == asked || label == asked || label.split_once('.').is_some_and(|(_, below)| below == asked)
    }
}

/// The verdict of the run of a session, shared by the session and what delivers the records of each call of the host. It is the
/// one of the session wherever the session goes, another thread included.
#[derive(Debug, Clone, Default)]
pub(crate) struct RunVerdict(Arc<Mutex<Verdict>>);

impl RunVerdict {
    /// Judges `record`.
    pub(crate) fn record(&self, record: &Record) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).record(record);
    }

    /// The verdict as it stands.
    pub(crate) fn so_far(&self) -> Verdict {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// The checks of a run and the ones that failed.
#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    checks: usize,
    failed: Vec<Record>,
    /// The first `sim` record whose `failed` is true: a `fatal` the model called.
    fatal: Option<Record>,
    /// The last margin of each target of each instance, in the order of its first record.
    targets: Vec<TargetMargin>,
    /// The hits of each `cover` name, in the order of its first record; 0 for one never hit.
    covers: Vec<(String, usize)>,
    /// Whether every check of each name passed, in the order of its first record.
    requires: Vec<(String, bool)>,
}

impl Verdict {
    /// An empty verdict: no check seen, none failed. Hand it to a run as a `RunSink`.
    pub fn new() -> Verdict {
        Verdict { checks: 0, failed: Vec::new(), fatal: None, targets: Vec::new(), covers: Vec::new(), requires: Vec::new() }
    }

    /// Judges `records`, the whole record stream of a run, through the sink: counts the checks
    /// and keeps those whose `pass` is not true.
    pub fn judge(records: &[Record]) -> Verdict {
        let mut verdict = Verdict::new();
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

    /// The margin of each target of each instance, the last record of each, in the order of the first record of each.
    pub fn targets(&self) -> &[TargetMargin] {
        &self.targets
    }

    /// The hits of each `cover`, by name, in the order of the first record of each name. A cover never hit is
    /// there with 0 and fails nothing.
    pub fn covers(&self) -> &[(String, usize)] {
        &self.covers
    }

    /// Each check, a `require` among them, by name, in the order of the first record of each name: false once any record of the
    /// name did not pass.
    pub fn requires(&self) -> &[(String, bool)] {
        &self.requires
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

impl Verdict {
    /// Whether `record` is the fatal one of a run: a `sim` record whose `failed` is true.
    pub fn is_fatal(record: &Record) -> bool {
        ReservedStream::Simulation.is(&record.stream) && record.holds(ReservedField::Failed.name())
    }

    /// Whether `record` fails the verdict of its run: a `fatal`, or a check that did not pass. What fails a verdict is shown
    /// to the host whatever streams it keeps.
    pub(crate) fn fails(record: &Record) -> bool {
        Verdict::is_fatal(record) || Verdict::is_failed_check(record)
    }

    /// Whether `record` is a check: one of the `checks` stream that carries a `pass` and is no `cover`, which counts hits.
    fn is_check(record: &Record) -> bool {
        let cover = record.fields.iter().any(|(name, field)| name == "kind" && matches!(field, RecordField::Text(kind) if kind == "cover"));
        ReservedStream::Checks.is(&record.stream) && !cover && record.fields.iter().any(|(name, _)| name == ReservedField::Pass.name())
    }

    /// Whether `record` is a check that did not pass: one whose `pass` is not true.
    fn is_failed_check(record: &Record) -> bool {
        Verdict::is_check(record) && !record.holds(ReservedField::Pass.name())
    }
}

impl Default for Verdict {
    fn default() -> Self {
        Verdict::new()
    }
}

impl RunSink for Verdict {
    /// A check is counted, and kept when its `pass` is not true; a `target` keeps its margin and a `cover` counts a hit when
    /// its `pass` is true; the first `sim` record whose `failed` is true is kept as the fatal one; every other record is
    /// dropped, so a run's memory holds the failures only.
    fn record(&mut self, record: &Record) {
        if self.fatal.is_none() && Verdict::is_fatal(record) {
            self.fatal = Some(record.clone());
        }
        if !ReservedStream::Checks.is(&record.stream) {
            return;
        }
        let field = |name: &str| record.fields.iter().find(|(n, _)| n == name).map(|(_, f)| f);
        let text = |name: &str| match field(name) {
            Some(RecordField::Text(text)) => Some(text),
            _ => None,
        };
        let (kind, name) = (text("kind").map(String::as_str), text("name"));
        match (kind, name) {
            (Some("cover"), Some(name)) => {
                let hit = usize::from(record.holds(ReservedField::Pass.name()));
                match self.covers.iter_mut().find(|(n, _)| n == name) {
                    Some(kept) => kept.1 += hit,
                    None => self.covers.push((name.clone(), hit)),
                }
            }
            (Some("target"), Some(name)) => {
                let margin = match field(ReservedField::Margin.name()) {
                    Some(RecordField::Real(margin)) => *margin,
                    _ => f64::NAN,
                };
                match self.targets.iter_mut().find(|kept| kept.instance == record.instance && kept.name == *name) {
                    Some(kept) => kept.margin = margin,
                    None => self.targets.push(TargetMargin { instance: record.instance.clone(), name: name.clone(), margin }),
                }
            }
            _ => {}
        }
        if !Verdict::is_check(record) {
            return;
        }
        self.checks += 1;
        let failed = Verdict::is_failed_check(record);
        if let Some(name) = name {
            match self.requires.iter_mut().find(|(n, _)| n == name) {
                Some(kept) => kept.1 &= !failed,
                None => self.requires.push((name.clone(), !failed)),
            }
        }
        if failed {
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
        fn check(name: &str, pass: RecordField) -> Record {
            Record {
                time: Some(1e-6),
                point: None,
                microstep: 0,
                instance: "Top.mon".into(),
                stream: "checks".into(),
                fields: vec![("kind".into(), RecordField::Text("require".into())), ("name".into(), RecordField::Text(name.into())), ("pass".into(), pass)],
                iteration: None,
                analysis: None,
            }
        }

        fn other(stream: &str) -> Record {
            Record { time: Some(0.0), point: None, microstep: 0, instance: "Top.mon".into(), stream: stream.into(), fields: vec![("pass".into(), RecordField::Bool(false))], iteration: None, analysis: None }
        }

        fn sim(fields: Vec<(String, RecordField)>) -> Record {
            Record { time: Some(2e-9), point: None, microstep: 0, instance: "Top.m".into(), stream: "sim".into(), fields, iteration: None, analysis: None }
        }

        fn margin(instance: &str, name: &str, margin: f64) -> TargetMargin {
            TargetMargin { instance: instance.into(), name: name.into(), margin }
        }

        fn target(name: &str, margin: RecordField) -> Record {
            Record {
                time: Some(1e-6),
                point: None,
                microstep: 0,
                instance: "Top.mon".into(),
                stream: "checks".into(),
                fields: vec![("kind".into(), RecordField::Text("target".into())), ("name".into(), RecordField::Text(name.into())), ("margin".into(), margin)],
                iteration: None,
                analysis: None,
            }
        }
    }

    #[test]
    fn only_a_false_pass_fails_a_check() {
        // CLI-16 AC 1: every check record counts, the passing ones included; a record of
        // another stream is no check, even when it has a `pass` field that is false
        let records = [VerdictRecord::check("a", RecordField::Bool(true)), VerdictRecord::other("trip"), VerdictRecord::check("b", RecordField::Bool(true)), VerdictRecord::other("sim")];
        let verdict = Verdict::judge(&records);
        assert!(verdict.passed());
        assert_eq!(verdict.checks(), 2);
        assert!(verdict.failed().is_empty());
        // a run with no check at all passes with zero
        let none = Verdict::judge(&[VerdictRecord::other("trip")]);
        assert!(none.passed() && none.checks() == 0);
        // a `target` is no check of the verdict: it neither counts nor fails (the user's ruling, 2026-12-25, which
        // corrects this pin of CLI-16 AC 1: `test` judges and counts `require` only)
        let target = VerdictRecord::target("m", RecordField::Real(0.1));
        let verdict = Verdict::judge(&[target]);
        assert!(verdict.passed() && verdict.checks() == 0);
        // a false `pass` fails, and the failing record is kept as written, in order
        let (first, second) = (VerdictRecord::check("c", RecordField::Bool(false)), VerdictRecord::check("d", RecordField::Bool(false)));
        let verdict = Verdict::judge(&[VerdictRecord::check("a", RecordField::Bool(true)), first.clone(), VerdictRecord::check("b", RecordField::Bool(true)), second.clone()]);
        assert!(!verdict.passed());
        assert_eq!(verdict.checks(), 4);
        assert_eq!(verdict.failed(), [first, second]);
    }

    #[test]
    fn a_verdict_counts_checks_and_keeps_only_the_failed_as_they_arrive() {
        // LR-16: the sink counts every check, keeps the failed in order
        let mut verdict = Verdict::new();
        let bad = VerdictRecord::check("b", RecordField::Bool(false));
        verdict.record(&VerdictRecord::check("a", RecordField::Bool(true)));
        assert_eq!((verdict.checks(), verdict.failed().len()), (1, 0));
        verdict.record(&bad);
        verdict.record(&VerdictRecord::check("c", RecordField::Bool(true)));
        assert_eq!(verdict.checks(), 3);
        assert!(!verdict.passed());
        assert_eq!(verdict.failed(), [bad]);
    }

    #[test]
    fn a_record_of_another_stream_never_decides() {
        // LR-16: a record of another stream is neither counted nor kept, whatever its `pass`
        let mut verdict = Verdict::new();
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
        let boom = VerdictRecord::sim(vec![("finish".into(), RecordField::Bool(true)), ("failed".into(), RecordField::Bool(true)), ("msg".into(), RecordField::Text("boom".into()))]);
        let later = VerdictRecord::sim(vec![("failed".into(), RecordField::Bool(true)), ("msg".into(), RecordField::Text("second".into()))]);
        let verdict = Verdict::judge(&[VerdictRecord::check("a", RecordField::Bool(true)), boom.clone(), later]);
        assert!(!verdict.passed());
        assert_eq!(verdict.fatal(), Some(&boom));
        assert_eq!(verdict.checks(), 1);
        assert!(verdict.failed().is_empty(), "no check failed");
    }

    #[test]
    fn a_finish_record_does_not_fail_the_verdict() {
        // FIX-02 AC 4: `finish()` writes `sim` with `finish = true` and no `failed`
        let finish = VerdictRecord::sim(vec![("finish".into(), RecordField::Bool(true))]);
        let verdict = Verdict::judge(&[VerdictRecord::check("a", RecordField::Bool(true)), finish]);
        assert!(verdict.passed());
        assert_eq!(verdict.fatal(), None);
        // a `failed` that is false is no fatal either
        assert!(Verdict::judge(&[VerdictRecord::sim(vec![("failed".into(), RecordField::Bool(false))])]).passed());
    }

    #[test]
    fn the_last_record_of_each_target_is_kept_in_first_seen_order() {
        // HII-16 AC 1: the last margin of each name, in the order of each name's first record
        let records = [VerdictRecord::target("gain", RecordField::Real(0.5)), VerdictRecord::target("power", RecordField::Real(2.0)), VerdictRecord::target("gain", RecordField::Real(0.25)), VerdictRecord::target("power", RecordField::Real(1.0)), VerdictRecord::target("gain", RecordField::Real(0.125))];
        let verdict = Verdict::judge(&records);
        assert_eq!(verdict.targets(), [VerdictRecord::margin("Top.mon", "gain", 0.125), VerdictRecord::margin("Top.mon", "power", 1.0)]);
        // a margin that is no real shows as NaN
        assert!(Verdict::judge(&[VerdictRecord::target("x", RecordField::Bool(true))]).targets()[0].margin.is_nan());
    }

    #[test]
    fn a_target_is_one_instance_s_and_a_bare_name_takes_the_worst() {
        let of = |instance: &str, margin: f64| Record { instance: instance.into(), ..VerdictRecord::target("gain", RecordField::Real(margin)) };
        let verdict = Verdict::judge(&[of("Top.a.mon", -1.0), of("Top.b.mon", 0.5), of("Top.a.mon", -0.5), of("Top.b.mon", 1.0)]);
        assert_eq!(verdict.targets(), [VerdictRecord::margin("Top.a.mon", "gain", -0.5), VerdictRecord::margin("Top.b.mon", "gain", 1.0)]);
        let asked = |name: &str| TargetMargin::worst(verdict.targets(), name);
        assert_eq!(asked("gain"), Some(-0.5), "the last written is met and the other is not");
        assert_eq!((asked("Top.b.mon.gain"), asked("b.mon.gain")), (Some(1.0), Some(1.0)));
        // neither the end of a path nor the path of an instance is a target
        assert_eq!((asked("mon.gain"), asked("Top.b.mon"), asked("power")), (None, None, None));
        let unread = [VerdictRecord::margin("Top.a", "gain", f64::NAN), VerdictRecord::margin("Top.b", "gain", -9.0)];
        assert!(TargetMargin::worst(&unread, "gain").is_some_and(f64::is_nan), "a margin that is no number is the worst");
        // §22.6.3 rule 7: an infinite margin meets nothing, so it is the worst too, and no finite one hides it
        for endless in [f64::INFINITY, f64::NEG_INFINITY] {
            for pair in [[endless, 1.0], [1.0, endless]] {
                let written = pair.map(|margin| VerdictRecord::margin("Top.a", "gain", margin));
                assert_eq!(TargetMargin::worst(&written, "gain"), Some(endless), "{pair:?}");
            }
            assert!(!TargetMargin::is_met(endless), "{endless}");
        }
        assert_eq!([0.0, 1.0, -1e-300, f64::NAN].map(TargetMargin::is_met), [true, true, false, false]);
    }

    #[test]
    fn a_require_passes_when_every_record_of_its_name_does() {
        let (passed, failed) = (RecordField::Bool(true), RecordField::Bool(false));
        let cover = Record { fields: vec![("kind".into(), RecordField::Text("cover".into())), ("name".into(), RecordField::Text("seen".into())), ("pass".into(), failed.clone())], ..VerdictRecord::check("seen", failed.clone()) };
        let records = [VerdictRecord::check("a", passed.clone()), VerdictRecord::check("b", failed.clone()), VerdictRecord::check("a", failed), VerdictRecord::target("t", RecordField::Real(0.5)), cover];
        assert_eq!(Verdict::judge(&records).requires(), [("a".to_string(), false), ("b".to_string(), false)]);
        // the checks alone are counted and listed: neither the target nor the cover is
        assert_eq!((Verdict::judge(&records).checks(), Verdict::judge(&records).failed().len()), (3, 2));
        let twice = [VerdictRecord::check("a", passed.clone()), VerdictRecord::check("a", passed)];
        assert_eq!(Verdict::judge(&twice).requires(), [("a".to_string(), true)]);
    }

    #[test]
    fn a_negative_margin_does_not_fail() {
        // HII-16 AC 3 (decision X3): a target never fails a run, whatever its sign
        let verdict = Verdict::judge(&[VerdictRecord::target("gain", RecordField::Real(-3.0))]);
        assert!(verdict.passed());
        assert_eq!(verdict.targets(), [VerdictRecord::margin("Top.mon", "gain", -3.0)]);
        assert_eq!(verdict.checks(), 0);
    }
}
