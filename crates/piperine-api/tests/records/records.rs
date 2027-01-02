//! `emit` records from a run (spec edge 7): `Session::run` hands
//! every record to the host's sink as the solver delivers it, decoded by its site
//! (`Ir::record_at`) and its stream's layout (contract D1, D2). Each fixture is MSL written by
//! the test; its expected records are read from that source and from `std/io.msl` (`require`
//! emits `checks` with `kind`, `name` and `pass`) and `docs/spec/part_vi_io.md`, cited at each
//! assertion. Every session builds into a cache directory of this target.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use piperine_api::{TableCell, RecordField, Failure, RequestOverrides, Project, Record, Session, Streams, Verdict, Advanced};
use piperine_solver::prelude::{CircuitBuilder, Sink, Solver, TransientAnalysisOptions};
use piperine_solver::protocol::{SideAnalysisKind, SideObservation, ObservationKind};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// A source across a resistor: the analog part every fixture's top holds.
const ANALOG: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n";

/// The designs of the records tests: modules and their placements, and the two-stream design.
pub(super) struct RecordSource;

impl RecordSource {
    /// `module Top() { <a source and a resistor>; <placements> }` over the modules `modules`.
    pub(super) fn design(modules: &str, placements: &str) -> String {
        format!("{ANALOG}\n{modules}\nmodule Top() {{\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) {{ dc: 1.0 }};\n    let r1 = Resistor(a, gnd) {{ r: 1k }};\n{placements}}}\n")
    }

    /// Two modules emitting `s` (at 1 us) and `t` (at 2 us), `M` placed as `m` and `n`, `N` as `o`.
    fn two_streams() -> String {
        RecordSource::design(
            "module M() {}\ndigital for M { on at(1u) { emit(\"s\", a: 1.0); } }\nmodule N() {}\ndigital for N { on at(2u) { emit(\"t\", a: 2.0); } }\n",
            "    let m = M();\n    let n = M();\n    let o = N();\n",
        )
    }
}

/// A 5 us transient of a design, and the records or the table it kept.
pub(super) struct RecordRun;

impl RecordRun {
    /// The records of `analysis` (to `stop` for a transient) of the lone file `path`, top `Top`.
    fn records_of(path: &Path, top: &str, analysis: &str, stop: Option<f64>) -> Result<Vec<Record>, Failure> {
        let project = Project::file(path).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some(analysis.into()), stop, top: Some(top.into()), max_step: stop.map(|s| s / 100.0), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        let mut kept = Kept::default();
        session.run(&mut kept)?;
        let records = kept.0;
        Ok(records)
    }

    /// The records of a 5 us transient of `text`.
    pub(super) fn records(text: &str) -> Vec<Record> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, text).expect("write");
        RecordRun::records_of(&file, "Top", "transient", Some(5e-6)).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The records of a 5 us transient of `text`, the run keeping only the streams `keep` names.
    pub(super) fn kept_records(text: &str, keep: &[&str]) -> Result<Vec<Record>, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, text).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            analysis: Some("transient".into()),
            stop: Some(5e-6),
            top: Some("Top".into()),
            max_step: Some(5e-8),
            streams: keep.iter().map(|s| s.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        let mut kept = Kept::default();
        session.run(&mut kept)?;
        let records = kept.0;
        Ok(records)
    }

    /// The table of a 5 us transient of `text` (max step 50 ns, `print_step` when given), or the failure.
    fn table_of(text: &str, print_step: Option<f64>) -> Result<piperine_api::Table, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, text).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            analysis: Some("transient".into()),
            stop: Some(5e-6),
            top: Some("Top".into()),
            max_step: Some(5e-8),
            print_step,
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(&mut Kept::default())
    }
}

/// What the records and the table of a run are read as: stream names and the time column.
struct RecordReading;

impl RecordReading {
    /// The `<instance> <stream>` pairs of `records`, sorted.
    fn named(records: &[Record]) -> Vec<(String, String)> {
        let mut all: Vec<(String, String)> = records.iter().map(|r| (r.instance.clone(), r.stream.clone())).collect();
        all.sort();
        all
    }

    fn time_column(table: &piperine_api::Table) -> Vec<f64> {
        table
            .rows
            .iter()
            .map(|row| match &row[0] {
                piperine_api::TableCell::Real(t) => *t,
                other => panic!("the time column holds a real, found {other:?}"),
            })
            .collect()
    }
}

#[test]
fn an_emit_gives_one_record_with_time_instance_stream_and_fields() {
    // CLI-06 AC 1: one timer at 1 us, one emit with `a` then `b`
    let text = RecordSource::design("module M() {}\ndigital for M { on at(1u) { emit(\"s\", a: 1.5, b: true); } }\n", "    let m = M();\n");
    let all = RecordRun::records(&text);
    assert_eq!(all.len(), 1, "{all:?}");
    let r = &all[0];
    assert!((r.time.expect("a time") - 1e-6).abs() <= 1e-15, "the timer's instant, to the solver's tick: {}", r.time.expect("a time"));
    assert_eq!((r.instance.as_str(), r.stream.as_str()), ("Top.m", "s"));
    assert_eq!(r.fields, [("a".to_string(), RecordField::Real(1.5)), ("b".to_string(), RecordField::Bool(true))]);

    // task T14: bytes of another length than the stream's layout are a failure, never a
    // truncated record. `s` is `a: f64` (8 bytes) then `b: bool` (1 byte at 8), rounded up to the
    // alignment 8: 16 bytes in all; the record above is decoded from such bytes, one short is not
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("bench.msl");
    std::fs::write(&file, &text).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let session = {
                Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    };
    let streams = Streams::of(Arc::new(Advanced::ir(&session).clone()));
    let mut bytes = vec![0u8; 16];
    bytes[..8].copy_from_slice(&1.5f64.to_le_bytes());
    bytes[8] = 1;
    let observation = |bytes: Vec<u8>| SideObservation {
        path: "Top.m.s".into(),
        analysis: SideAnalysisKind::Transient,
        time: 1e-6, microstep: 0,
        kind: ObservationKind::Record { site: Some((0, 0)), bytes },
    };
    let whole = streams.decode(&observation(bytes.clone())).expect("a record").unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(whole.fields, r.fields, "16 bytes decode as the run's record");
    bytes.pop();
    let short = streams.decode(&observation(bytes)).expect("a record observation");
    assert!(matches!(&short, Err(Failure::Backend(m)) if m.contains("15 bytes")), "{short:?}");
}

#[test]
fn a_record_holds_its_declared_fields_only() {
    // EU-15 AC 1 (§19): a stream's record layout is its declared fields, laid out at the next
    // offset their alignment allows, and nothing after them. `s` is `ok: bool` alone: a `bool`
    // carrier is its one value byte, so the record is 1 byte; one byte decodes as the record, and
    // the two bytes the layout once held (a value, then a trailing `maybe`) are a failure, never
    // a truncated or a padded record
    let text = RecordSource::design("module M() {}\ndigital for M { on at(1u) { emit(\"s\", ok: true); } }\n", "    let m = M();\n");
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("bench.msl");
    std::fs::write(&file, &text).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let streams = Streams::of(Arc::new(Advanced::ir(&session).clone()));
    let decode = |bytes: Vec<u8>| {
        let observation = SideObservation { path: "Top.m.s".into(), analysis: SideAnalysisKind::Transient, time: 1e-6, microstep: 0, kind: ObservationKind::Record { site: Some((0, 0)), bytes } };
        streams.decode(&observation).expect("a record observation")
    };
    let record = decode(vec![1]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(record.fields, [("ok".to_string(), RecordField::Bool(true))], "the declared field and no other");
    let long = decode(vec![1, 0]);
    assert!(matches!(&long, Err(Failure::Backend(m)) if m.contains("2 bytes where the stream's layout holds 1")), "{long:?}");
}

#[test]
fn a_require_is_a_pass_or_a_fail() {
    // EU-15 AC 2 (std/io.msl `require`): a `require` that holds is a record with `pass = true`
    // and the run is a pass; one that does not is `pass = false` and the verdict fails it. No
    // record is a third thing: `pass` is a `bool`
    let m = "module M() { ok: bool = true; }\ndigital for M { on at(1u) { require(\"held\", ok); } }\n";
    let held = RecordRun::records(&RecordSource::design(m, "    let m = M();\n"));
    assert_eq!(held.iter().map(|r| r.fields[2].1.clone()).collect::<Vec<_>>(), [RecordField::Bool(true)], "{held:?}");
    assert!(Verdict::judge(&held).passed());
    let failed = RecordRun::records(&RecordSource::design(m, "    let m = M() { ok: false };\n"));
    assert_eq!(failed.iter().map(|r| r.fields[2].1.clone()).collect::<Vec<_>>(), [RecordField::Bool(false)], "{failed:?}");
    let verdict = Verdict::judge(&failed);
    assert!(!verdict.passed());
    assert_eq!((verdict.checks(), verdict.failed().len()), (1, 1));
}

#[test]
fn a_fatal_record_ends_the_run() {
    // EU-15 AC 3 (std/io.msl `fatal`): `emit("sim", finish: true, failed: true, msg: msg)`;
    // a `sim` record that says `failed` is a failed verdict carrying the message, and the run
    // ends at its instant: the rows stop at 2 us in a run to 5 us
    let m = "module M() {}\ndigital for M { on at(2u) { fatal(\"boom\"); } }\n";
    let text = RecordSource::design(m, "    let m = M();\n");
    let all = RecordRun::records(&text);
    let verdict = Verdict::judge(&all);
    assert!(!verdict.passed(), "{all:?}");
    let fatal = verdict.fatal().expect("the fatal record");
    assert_eq!(fatal.fields.last(), Some(&("msg".to_string(), RecordField::Text("boom".into()))));
    let times = RecordReading::time_column(&RecordRun::table_of(&text, None).unwrap_or_else(|f| panic!("{f}")));
    let last = *times.last().expect("rows");
    assert!((last - 2e-6).abs() <= 1e-12, "the last row is at the fatal instant, not 5 us: {last}");
}

#[test]
fn a_stream_filter_never_hides_a_fatal() {
    // §22.6.2 rule 3: `fatal` marks the run as failed. The run keeps `trip` alone, and the `fatal` at 2 us is still delivered,
    // so a verdict fails; a plain `finish` in its place stays filtered, as every other record of `sim`
    let source = |end: &str| {
        let modules = format!("module M() {{}}\ndigital for M {{ on at(1u) {{ emit(\"trip\", x: 1u8); emit(\"other\", x: 1u8); }} on at(2u) {{ {end} }} }}\n");
        RecordSource::design(&modules, "    let m = M();\n")
    };
    let failed = RecordRun::kept_records(&source("fatal(\"boom\");"), &["trip"]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(failed.iter().map(|record| record.stream.as_str()).collect::<Vec<_>>(), ["trip", "sim"], "{failed:?}");
    let verdict = Verdict::judge(&failed);
    let fatal = verdict.fatal().expect("the fatal record");
    assert_eq!(fatal.fields.last(), Some(&("msg".to_string(), RecordField::Text("boom".into()))));
    assert!(!verdict.passed());
    let ended = RecordRun::kept_records(&source("finish();"), &["trip"]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(ended.iter().map(|record| record.stream.as_str()).collect::<Vec<_>>(), ["trip"], "{ended:?}");
}

#[test]
fn records_arrive_in_time_order() {
    // CLI-06 AC 3: timers written at 3 us, 1 us, 2 us arrive at 1, 2, 3 us
    let m = "module M() {}\ndigital for M {\n    on at(3u) { emit(\"s\", k: 3); }\n    on at(1u) { emit(\"s\", k: 1); }\n    on at(2u) { emit(\"s\", k: 2); }\n}\n";
    let all = RecordRun::records(&RecordSource::design(m, "    let m = M();\n"));
    let seen: Vec<(i64, RecordField)> = all.iter().map(|r| ((r.time.expect("a time") * 1e9).round() as i64, r.fields[0].1.clone())).collect();
    assert_eq!(seen, [(1000, RecordField::Integer(1)), (2000, RecordField::Integer(2)), (3000, RecordField::Integer(3))]);
}

#[test]
fn a_text_field_is_the_sources_literal() {
    // CLI-06 AC 4: a text never crosses the ABI; it is the site's literal
    let m = "module M() {}\ndigital for M { on at(1u) { emit(\"log\", msg: \"overrange\"); } }\n";
    let all = RecordRun::records(&RecordSource::design(m, "    let m = M();\n"));
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0].fields, [("msg".to_string(), RecordField::Text("overrange".into()))]);
}

#[test]
fn a_failed_require_is_one_checks_record_with_pass_false() {
    // CLI-06 AC 6; std/io.msl: `require(name, pass)` is `emit("checks", kind: "require",
    // name: name, pass: pass)`
    let m = "module M() {}\ndigital for M { on at(1u) { require(\"lim\", false); } }\n";
    let all = RecordRun::records(&RecordSource::design(m, "    let m = M();\n"));
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0].stream, "checks");
    assert_eq!(
        all[0].fields,
        [("kind".to_string(), RecordField::Text("require".into())), ("name".to_string(), RecordField::Text("lim".into())), ("pass".to_string(), RecordField::Bool(false))]
    );
}

#[test]
fn a_design_without_emit_gives_no_record() {
    // CLI-06 AC 8: the divider twin has no `emit` site
    let divider: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/twins/divider.msl");
    let all = RecordRun::records_of(&divider, "Divider", "op", None).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(all, []);
}

#[test]
fn a_reserved_stream_keeps_its_name_and_its_site() {
    // spec edge 7: `checks` is reserved (docs/spec/part_vi_io.md); its record keeps the stream
    // name and the instance path of the reaction that wrote it, here the second of two monitors
    let m = "module M() { ok: bool = true; }\ndigital for M { on at(1u) { require(\"held\", ok); } }\n";
    let all = RecordRun::records(&RecordSource::design(m, "    let first = M();\n    let second = M() { ok: false };\n"));
    let mut seen: Vec<(&str, &str, &RecordField)> = all.iter().map(|r| (r.instance.as_str(), r.stream.as_str(), &r.fields[2].1)).collect();
    seen.sort_by_key(|(i, _, _)| *i);
    assert_eq!(seen, [("Top.first", "checks", &RecordField::Bool(true)), ("Top.second", "checks", &RecordField::Bool(false))]);
}

#[test]
fn keep_matches_a_stream_name_or_its_full_path() {
    // CLI-12 AC 1: an entry is a stream's name (every instance's stream of that name) or one
    // stream's `<instance path>.<stream>`; two instances of `M` each emit `s` at 1 us, `o` emits
    // `t` at 2 us
    let text = RecordSource::two_streams();
    let pair = |i: &str, s: &str| (i.to_string(), s.to_string());
    let all = RecordRun::kept_records(&text, &[]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(RecordReading::named(&all), [pair("Top.m", "s"), pair("Top.n", "s"), pair("Top.o", "t")]);
    let by_name = RecordRun::kept_records(&text, &["s"]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(RecordReading::named(&by_name), [pair("Top.m", "s"), pair("Top.n", "s")]);
    let by_path = RecordRun::kept_records(&text, &["Top.m.s"]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(RecordReading::named(&by_path), [pair("Top.m", "s")]);
    let both = RecordRun::kept_records(&text, &["Top.m.s", "t"]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(RecordReading::named(&both), [pair("Top.m", "s"), pair("Top.o", "t")]);
    // the reserved stream is a stream like any other: `checks` of a design with a `require`
    // is kept by name and dropped by its absence
    let checked = RecordSource::design("module R() {}\ndigital for R { on at(1u) { require(\"ok\", true); emit(\"s\", a: 1.0); } }\n", "    let r = R();\n");
    let only_s = RecordRun::kept_records(&checked, &["s"]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(RecordReading::named(&only_s), [pair("Top.r", "s")]);
    let only_checks = RecordRun::kept_records(&checked, &["checks"]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(RecordReading::named(&only_checks), [pair("Top.r", "checks")]);
}

#[test]
fn a_filter_entry_that_matches_nothing_is_e0801() {
    // CLI-12 AC 2: E0801 naming the entry, at open, before any analysis; a name with the right
    // instance and the wrong stream, and a stream of no design, both match nothing
    let text = RecordSource::two_streams();
    for entry in ["nothing", "Top.m.t", "Top.zzz.s"] {
        match RecordRun::kept_records(&text, &["s", entry]) {
            Err(Failure::Host { code: "E0801", message }) => assert!(message.contains(entry), "{message}"),
            other => panic!("`{entry}`: expected E0801, found {:?}", other.map(|r| r.len())),
        }
    }
}

#[test]
fn a_run_ended_by_finish_gives_its_rows_to_the_instant() {
    // FIX-02 AC 1: `finish()` at 2 us in a run to 5 us gives rows up to 2 us and no row past it,
    // and no short-run failure, with and without a print step (0.5 us: rows 0, 0.5, .., 2.0 us).
    let m = "module M() {}\ndigital for M { on at(2u) { finish(); } }\n";
    let text = RecordSource::design(m, "    let m = M();\n");
    let every_step = RecordRun::table_of(&text, None).unwrap_or_else(|f| panic!("{f}"));
    let times = RecordReading::time_column(&every_step);
    let last = *times.last().expect("rows");
    assert!((last - 2e-6).abs() <= 1e-12, "the last row is at the finish instant, not 5 us: {last}");
    let gridded = RecordRun::table_of(&text, Some(0.5e-6)).unwrap_or_else(|f| panic!("{f}"));
    let times = RecordReading::time_column(&gridded);
    assert_eq!(times.len(), 5, "rows at 0, 0.5, 1.0, 1.5 and 2.0 us: {times:?}");
    assert!((times[4] - 2e-6).abs() <= 1e-12, "{times:?}");
}

#[test]
fn a_digital_only_run_without_finish_reaches_its_stop() {
    // FIX-02 AC 5 (CLI-05 AC 11) rested on a digital-only top stepping nothing; HII-17 (L56) closed
    // that: the same bench now runs to its stop with no `finish` to excuse it, and the record of the
    // instant at 2 us is delivered. A run that genuinely ends short is the recorder's `reached`
    // rule, held by `recorder::tests::the_recorder_reports_the_time_of_the_last_step_it_saw`
    let m = "module M() {}\ndigital for M { on at(2u) { emit(\"s\", a: 1.0); } }\nmodule Top() { let m = M(); }\n";
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("bench.msl");
    std::fs::write(&file, m).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(5e-6), top: Some("Top".into()), ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let mut kept = Kept::default();
    let table = session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(table.rows.last().expect("rows")[0], TableCell::Real(5e-6));
    let records = kept.0;
    assert_eq!(records.iter().filter(|r| r.stream == "s").count(), 1, "{records:?}");
}

#[test]
fn a_stream_named_like_a_signal_of_the_same_record_size_keeps_the_signals_changes() {
    // a record of `v: u8` and `some: bool` is 2 bytes, the size of an `Option<u8>` (a presence byte and the value): the stream `q`
    // and the signal `Top.q` share the path, and the write of the stream's pin is no change of the signal (part VI §19). The
    // run holds `q` at `Some(42)` from 1 us on, and the stream's two records show the value before and after
    let text = "module Top() { signal q: Bit<Option<u8>>; }\n\
                digital for Top { on at(1u) { q <- Some(42); } on q.changed() { emit(\"q\", v: q.unwrap_or(7u8), some: q.is_some()); } }\n";
    let table = RecordRun::table_of(text, None).unwrap_or_else(|f| panic!("{f}"));
    let column = table.columns.iter().position(|name| name == "Top.q").expect("the signal is a column");
    let last = table.rows.last().expect("rows")[column].clone();
    let held = Some(42u8);
    assert_eq!(format!("{last:?}"), format!("Composite(Variant {{ enum_name: \"Option<u8>\", variant: \"Some\", form: Tuple, optional: true, fields: [(\"0\", Scalar(Integer({})))] }})", held.expect("a value")), "the signal ends at what it was committed");
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("bench.msl");
    std::fs::write(&file, text).expect("write");
    let seen = RecordRun::records_of(&file, "Top", "transient", Some(5e-6)).unwrap_or_else(|f| panic!("{f}"));
    let values: Vec<(&RecordField, &RecordField)> = seen.iter().map(|r| (&r.fields[0].1, &r.fields[1].1)).collect();
    assert_eq!(values, [(&RecordField::Integer(7), &RecordField::Bool(false)), (&RecordField::Integer(42), &RecordField::Bool(true))], "None at the start, then Some(42)");
}

#[test]
fn a_false_finish_field_does_not_end_the_run() {
    // FIX-01 AC 3 at the host (§19 rule 4): `finish` is the field a host reads to end the run, and only a true one does;
    // the language writes it true alone (code-clarity T119), but a record may carry it false
    let simulation = |fields: Vec<(String, RecordField)>| Record { time: Some(1e-9), point: None, microstep: 0, instance: "Top".into(), stream: "sim".into(), fields, iteration: None, analysis: None };
    assert!(simulation(vec![("finish".into(), RecordField::Bool(true))]).holds("finish"));
    assert!(!simulation(vec![("finish".into(), RecordField::Bool(false))]).holds("finish"), "false does not end the run");
    assert!(!simulation(vec![("msg".into(), RecordField::Text("note".into()))]).holds("finish"), "an unknown field does not end the run");
}

#[test]
fn a_run_reads_its_printed_nets_and_its_streams() {
    // DP-P3 AC 6 (OQ2(a)): the run reads the streams it keeps and the `sim` streams (a `finish` ends the run whatever
    // streams the host asked for), and every stream when it keeps none
    let text = RecordSource::two_streams();
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("bench.msl");
    std::fs::write(&file, &text).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let mut streams = Streams::of(Arc::new(Advanced::ir(&session).clone()));
    assert_eq!(streams.read_paths(), streams.paths(), "a run that keeps none reads every stream");
    assert!(!streams.reads_traces(), "and no trace, which a run asks for by name");
    streams.keep(&["t".to_string()]).unwrap_or_else(|f| panic!("{f}"));
    let read = streams.read_paths();
    assert!(read.contains(&"Top.o.t".to_string()), "the kept stream: {read:?}");
    assert!(!read.iter().any(|path| path.ends_with(".s")), "a stream it does not keep is not read: {read:?}");
}

#[test]
fn a_design_with_no_finish_has_the_reserved_stream_of_the_simulator() {
    // §19 rule 2: the warnings of the run and the forces of the host go to `sim`, whether or not the model writes it
    let kept = RecordRun::kept_records(&RecordSource::two_streams(), &["sim"]).unwrap_or_else(|f| panic!("{f}"));
    assert!(kept.is_empty(), "and nothing the model writes is shown: {kept:?}");

    // the same stream in a run that writes a record of the simulator: a design with no `finish` and no `emit`, whose `cross`
    // of `ln(v(a) - 2.0)` with `a` at 1 V is not finite at any solution (`W0501`, §17.3). Keeping `sim` shows the warning,
    // which holds `kind`, `code` and `msg` under the instance that raised it (§19 rule 15)
    let text = RecordSource::design("module M(a: Electrical) { signal level: Tracked; }\nanalog for M { potential(level) +> (v(a) - 2.0).ln(); }\ndigital for M { on cross(level) { } }\n", "    let m = M(a);\n");
    let warnings = RecordRun::kept_records(&text, &["sim"]).unwrap_or_else(|f| panic!("{f}"));
    assert!(!warnings.is_empty(), "the warning of the run is on `sim`");
    for warning in &warnings {
        assert_eq!((warning.instance.as_str(), warning.stream.as_str()), ("Top.m", "sim"), "{warning:?}");
        let mut names: Vec<&str> = warning.fields.iter().map(|(name, _)| name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["code", "kind", "msg"], "{warning:?}");
        let field = |name: &str| warning.fields.iter().find(|(n, _)| n == name).map(|(_, value)| value.clone());
        assert_eq!(field("kind"), Some(RecordField::Text("warning".into())), "{warning:?}");
        assert_eq!(field("code"), Some(RecordField::Text("W0501".into())), "{warning:?}");
        assert!(matches!(field("msg"), Some(RecordField::Text(_))), "{warning:?}");
    }
}

#[test]
fn the_table_and_the_records_of_a_run_are_those_of_a_sink_that_reads_everything() {
    // the digital corpus (the Book's `Blinky`): a run that reads only its printed nets and its streams gives the table and the
    // records the model defines, the rows and the records a sink that reads everything gave before: three edges, and on the
    // 0.25 us grid the clock high in [0.5, 1) and [1.5, 2) us and the count of the rises at or before each row
    let (table, records) = super::digital_only::StreamRun::run_streams(super::digital_only::BLINKY, 2e-6, Some(0.25e-6), Vec::new()).unwrap_or_else(|f| panic!("{f}"));
    let times: Vec<TableCell> = table.rows.iter().map(|row| row[0].clone()).collect();
    assert_eq!(times, (0..=8).map(|k| TableCell::Real(k as f64 * 0.25e-6)).collect::<Vec<_>>());
    let clock: Vec<TableCell> = table.rows.iter().map(|row| row[1].clone()).collect();
    assert_eq!(clock, [false, false, true, true, false, false, true, true, false].map(TableCell::Bool));
    let counts: Vec<TableCell> = table.rows.iter().map(|row| row[2].clone()).collect();
    assert_eq!(counts, [0, 0, 1, 1, 1, 1, 2, 2, 2].map(TableCell::Integer));
    let edges: Vec<&Record> = records.iter().filter(|record| record.stream == "edge").collect();
    assert_eq!(edges.len(), 2, "the rises at 0.5 and 1.5 us: {records:?}");
}

#[test]
fn diag03_ac3_warning_raised_run_write_record_sim() {
    // DIAG-03 AC 3, §19 rule 15: the simulator's warning is a record on `sim` with `kind`, `code` and `msg`, under the
    // instance that raised it, whatever streams the run keeps. The source holds `a` at 1 V, so `ln(v(a) - 2.0)` is not
    // finite at any solution (`W0501`, §17.3); `--deny-warnings` fails the run with that code. The run keeps `edge`, a stream of
    // the design (a name no `emit` writes is `E0801`), and not `sim`
    let text = RecordSource::design("module M(a: Electrical) { signal level: Tracked; }\nanalog for M { potential(level) +> (v(a) - 2.0).ln(); }\ndigital for M { on cross(level) { } on at(1u) { emit(\"edge\", x: 1.0); } }\n", "    let m = M(a);\n");
    let records = RecordRun::kept_records(&text, &["edge"]);
    let records = records.unwrap_or_else(|failure| panic!("{failure}"));
    let warnings: Vec<&Record> = records.iter().filter(|record| record.stream == "sim").collect();
    assert!(!warnings.is_empty(), "{records:?}");
    for warning in warnings {
        assert_eq!(warning.instance, "Top.m", "{warning:?}");
        let field = |name: &str| warning.fields.iter().find(|(n, _)| n == name).map(|(_, value)| value.clone());
        assert_eq!(field("kind"), Some(RecordField::Text("warning".into())), "{warning:?}");
        assert_eq!(field("code"), Some(RecordField::Text("W0501".into())), "{warning:?}");
        assert!(matches!(field("msg"), Some(RecordField::Text(message)) if message.contains("cross")), "{warning:?}");
    }

    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("bench.msl");
    std::fs::write(&file, &text).expect("write");
    let mut project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    project.set_deny_warnings(true);
    let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(5e-6), top: Some("Top".into()), max_step: Some(5e-8), ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let denied = session.run(&mut Kept::default()).expect_err("a warning is an error when denied");
    assert!(matches!(denied, Failure::Host { code: "W0501", .. }), "{denied}");
}

#[test]
fn a_slew_without_one_of_its_limits_raises_no_warning() {
    // §22.2.10: a limit left out is no limit on that side, a use the module is for. The watch of that side has nothing to compare the
    // rate with, and must not say `W0501` (§17.3) at every solution. The operand goes from 0 to 2 V in 2 us and stays: the limited side
    // rises at 0.5 V/us, so it is at 1.5 V at 3 us, and the other follows the operand to 2 V
    let modules = "module Limited(x: Electrical) { signal seen: Bit = false; let up = slew(v(x), Some(0.5e6), None); let down = slew(v(x), None, Some(0.5e6)); }\n\
        module Ramp(x: Electrical) {}\nanalog for Ramp { v(x) +> (1.0e6 * now()).min(2.0); }\n\
        digital for Limited { on at(3u) { emit(\"r\", up: (up * 1000.0).round(), down: (down * 1000.0).round()); } }\n";
    let records = RecordRun::records(&RecordSource::design(modules, "    signal x: Electrical;\n    let ramp = Ramp(x);\n    let m = Limited(x);\n"));
    let [record] = records.as_slice() else { panic!("the one record of the design, found {records:?}") };
    assert_eq!(record.stream, "r", "{record:?}");
    assert_eq!(record.fields, [("up", 1500.0), ("down", 2000.0)].map(|(name, value)| (name.to_string(), RecordField::Real(value))), "{record:?}");
}

#[test]
fn elab08_ac2_text_chosen_run_time_field_emit_m() {
    // ELAB-08 AC 2 (§22.9.1 rule 3, ABI §1.7): a text chosen at run time is a field, written where it stands or returned by a
    // function; the record carries the text of the leaf the selector names. `k` is 0 at the start and 5 from 1 us on
    let text = "fn verdict(m: u8) -> str { if m > 3 { \"pass\" } else { \"fail\" } }\n\
                module Top() { signal k: Bit<u8> = 0; }\n\
                digital for Top { on at(1u) { k <- 5; } on k.changed() { emit(\"v\", here: if k > 3 { \"pass\" } else { \"fail\" }, there: verdict(k)); } }\n";
    let records = RecordRun::records(text);
    let fields: Vec<Vec<(&str, &RecordField)>> = records.iter().map(|r| r.fields.iter().map(|(name, value)| (name.as_str(), value)).collect()).collect();
    let fail = RecordField::Text("fail".into());
    let pass = RecordField::Text("pass".into());
    assert_eq!(fields, [vec![("here", &fail), ("there", &fail)], vec![("here", &pass), ("there", &pass)]]);
}

#[test]
fn a_commit_through_a_reference_the_run_chooses_writes_the_chosen_carrier() {
    // T690 (§3.1.6, P2.8): a reference bound by a `let`, chosen by an `if` or returned by a function, is the target of a
    // commit; the choice is made where the reference is bound. `s` is 0 at 1 us, so `low` stands for `e`, and 1 at 3 us, so
    // `high`, returned by `pick`, stands for `d`
    let text = "fn pick(s: bool, c: Bit<u8>, e: Bit<u8>) -> Bit<u8> { if s { c } else { e } }\n\
                module Top() { signal s: Bit<u8> = 0; signal d: Bit<u8> = 0; signal e: Bit<u8> = 0; }\n\
                digital for Top { on at(1u) { let low: Bit<u8> = if s > 0 { d } else { e }; low <- 7; } on at(2u) { s <- 1; } on at(3u) { let high: Bit<u8> = pick(s > 0, d, e); high <- 9; } on at(4u) { emit(\"v\", d: d, e: e); } }\n";
    let records = RecordRun::records(text);
    let fields: Vec<Vec<(&str, &RecordField)>> = records.iter().map(|r| r.fields.iter().map(|(name, value)| (name.as_str(), value)).collect()).collect();
    assert_eq!(fields, [vec![("d", &RecordField::Integer(9)), ("e", &RecordField::Integer(7))]]);
}

#[test]
fn elab08_ac3_record_field_enum_without_repr_enum_r() {
    // ELAB-08 AC 3 (ABI §1.7): an enum that holds a text has no `Repr`; the record carries its tag and the leaves of the variant
    let text = "enum R { T(str), N(u8) }\n\
                module Top() { signal k: Bit<u8> = 0; }\n\
                digital for Top { on at(1u) { k <- 5; } on k.changed() { emit(\"v\", r: if k > 3 { R::T(if k > 4 { \"big\" } else { \"small\" }) } else { R::N(k) }); } }\n";
    let records = RecordRun::records(text);
    let leaves: Vec<Vec<(String, TableCell)>> = records
        .iter()
        .map(|r| {
            let [(name, RecordField::Composite(value))] = r.fields.as_slice() else { panic!("one composite field: {:?}", r.fields) };
            assert_eq!(name, "r");
            value.leaves()
        })
        .collect();
    let leaf = |path: &str, cell: TableCell| (path.to_string(), cell);
    assert_eq!(
        leaves,
        [
            vec![leaf("", TableCell::Text("N".into())), leaf("N.0", TableCell::Integer(0))],
            vec![leaf("", TableCell::Text("T".into())), leaf("T.0", TableCell::Text("big".into()))],
        ]
    );
}

/// A sink that keeps the bytes of every record of a run, as the solver delivers them.
struct RecordBytes {
    /// The bytes of each record, in the order they came.
    kept: std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>,
}

impl Sink for RecordBytes {
    fn observe(&mut self, observation: &SideObservation) {
        if let ObservationKind::Record { bytes, .. } = &observation.kind {
            self.kept.borrow_mut().push(bytes.clone());
        }
    }
}

impl RecordBytes {
    /// The bytes of the records of a 5 us transient of `text`.
    fn of(text: &str) -> Vec<Vec<u8>> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, text).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(5e-6), top: Some("Top".into()), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        // the solver runs a circuit it owns: the session is left with an empty one, and is not run
        let empty = CircuitBuilder::new("empty").build().expect("an empty circuit");
        let circuit = std::mem::replace(Advanced::circuit(&mut session).expect("a circuit before any run"), empty);
        let kept = std::rc::Rc::default();
        let sink = RecordBytes { kept: std::rc::Rc::clone(&kept) };
        let mut solver = Solver::new(circuit).with_tran_opts(TransientAnalysisOptions::new(5e-6, 5e-8)).with_sink(Box::new(sink)).build();
        solver.tran().unwrap_or_else(|e| panic!("{e}")).solve().unwrap_or_else(|e| panic!("{e}"));
        drop(solver);
        kept.take()
    }
}

#[test]
fn the_leaves_of_the_variants_a_record_does_not_hold_are_zero() {
    // ABI §1.7: `R` holds a text, so it has no `Repr`: its tag at 0, then `T.0` (an index, 4 bytes) at 1, `N.0` at 5 and `V.x` at 6. One
    // site writes the four records, each of another variant than the one before it, so a byte left from an earlier record would show
    let text = "enum R { T(str), N(u8), V { x: f64 } }\n\
                module Top() { signal k: Bit<u8> = 0; }\n\
                digital for Top { on at(1u) { k <- 1; } on at(2u) { k <- 2; } on at(3u) { k <- 9; } on k.changed() {\n\
                emit(\"v\", r: if k == 1 { R::V { x: 1.5 } } else if k == 2 { R::T(if k > 1 { \"big\" } else { \"small\" }) } else { R::N(k) }); } }\n";
    let records = RecordBytes::of(text);
    assert_eq!(records.len(), 4, "the value `k` starts with and three changes: {records:?}");
    let number = |n: u8| [&[1u8, 0, 0, 0, 0, n][..], &[0; 8]].concat();
    assert_eq!(records[0], number(0), "`N`: the index and the real are zero");
    assert_eq!(records[1], [&[2u8, 0, 0, 0, 0, 0][..], &1.5f64.to_le_bytes()].concat(), "`V`: the index and the byte are zero");
    assert_eq!((records[2].len(), records[2][0]), (14, 0), "`T`");
    assert!(records[2][5..].iter().all(|byte| *byte == 0), "`T`: the byte and the real are zero: {:?}", records[2]);
    assert_eq!(records[3], number(9), "`N` again");
}

/// `Trip`, an operator whose reaction emits at 1 us, placed by `Mon` in an expression, by a `let` and inside another operator.
const OPERATOR_RECORDS: &str = "module Trip(x: f64) -> f64 { signal seen: Bit = false; x }\ndigital for Trip { on at(1u) { seen <- true; emit(\"trip\", x: x); require(\"inside\", true); } }\n\
    module Outer(x: f64) -> f64 { let inner = Trip(x); 2.0 * inner }\n\
    module Mon(p: Electrical) { let bound = Trip(1.0); let deep = Outer(3.0); }\n\
    analog for Mon { i(p, gnd) +> 1m * (bound + deep + Trip(2.0)); }\n\
    digital for Mon { on at(1u) { emit(\"trip\", x: 4.0); } }\n";

#[test]
fn an_anonymous_instance_records_under_its_own_path() {
    // CALL-03 AC 1 (§19 rules 1 and 2): a record carries the path of the instance whose code wrote it, one with a result included
    let design = RecordSource::design(OPERATOR_RECORDS, "    let mon = Mon(a);\n");
    let records = RecordRun::records(&design);
    let field = |record: &Record| match record.fields.as_slice() {
        [(name, RecordField::Real(value))] if name == "x" => *value,
        other => panic!("one real field `x`: {other:?}"),
    };
    let mut trips: Vec<(String, f64)> = records.iter().filter(|record| record.stream == "trip").map(|record| (record.instance.clone(), field(record))).collect();
    trips.sort_by(|a, b| a.1.total_cmp(&b.1));
    let expected = [("Top.mon.bound", 1.0), ("Top.mon.Trip#[0]", 2.0), ("Top.mon.deep.inner", 3.0), ("Top.mon", 4.0)];
    assert_eq!(trips, expected.map(|(path, value)| (path.to_string(), value)));
    // a reserved stream of an operator is the reserved stream
    let mut checks: Vec<&str> = records.iter().filter(|record| record.stream == "checks").map(|record| record.instance.as_str()).collect();
    checks.sort_unstable();
    assert_eq!(checks, ["Top.mon.Trip#[0]", "Top.mon.bound", "Top.mon.deep.inner"]);
    // a run keeps a stream by its name, which every instance writes, or by the path of one
    assert_eq!(RecordRun::kept_records(&design, &["trip"]).unwrap_or_else(|f| panic!("{f}")).len(), 4);
    let one = RecordRun::kept_records(&design, &["Top.mon.bound.trip"]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(one.iter().map(|record| record.instance.as_str()).collect::<Vec<_>>(), ["Top.mon.bound"]);
}

#[test]
fn core02_ac1_cover_never_hit_test_not_fail_verdict() {
    // CORE-02 AC 1 (§22.6.3): a `cover` is a hit count. `rare` is never hit, `seen` is hit once of two
    // records: neither fails the run, none counts as a check (a `cover` counts hits alone) and the hits are kept by name
    let m = "module M() {}\ndigital for M { on at(1u) { cover(\"rare\", false); cover(\"seen\", true); } on at(2u) { cover(\"seen\", false); } }\n";
    let all = RecordRun::records(&RecordSource::design(m, "    let m = M();\n"));
    let verdict = Verdict::judge(&all);
    assert!(verdict.passed(), "{all:?}");
    assert_eq!((verdict.checks(), verdict.failed().len()), (0, 0), "{all:?}");
    assert_eq!(verdict.covers(), [("rare".to_string(), 0), ("seen".to_string(), 1)]);
}

#[test]
fn a_check_of_a_kind_of_its_own_is_judged_and_counted_when_it_carries_a_pass() {
    // the rule of a verdict holds no list of kinds: a record of `checks` that carries a `pass` is judged and counted, a
    // `cover` counts hits alone, and one with no `pass`, as a `target`, is neither
    let m = "module M() {}\ndigital for M { on at(1u) { check(\"mine\", \"x\", pass: false); cover(\"seen\", false); target(\"gain\", -1.0); } }\n";
    let all = RecordRun::records(&RecordSource::design(m, "    let m = M();\n"));
    let verdict = Verdict::judge(&all);
    assert!(!verdict.passed(), "{all:?}");
    assert_eq!((verdict.checks(), verdict.failed().len()), (1, 1), "{all:?}");
    assert_eq!(verdict.requires(), [("x".to_string(), false)]);
}

#[test]
fn strm02_ac1_write_record_time_t_time_point_microstep() {
    // STRM-02 AC 1 (§19 rule 1): every record carries `t`, `n` and the path of its instance. The reaction at 1 us runs in
    // microstep 0 of that instant; its commit to `k` wakes the second reaction in microstep 1 of the same instant. `k.changed()`
    // also runs once at the start of the run, at time 0 (as in `elab08_ac2` below)
    let modules = "module M() { signal k: Bit<u8> = 0; }\ndigital for M { on at(1u) { k <- 1; emit(\"s\", seen: k); } on k.changed() { emit(\"s\", seen: k); } }\n";
    let records = RecordRun::records(&RecordSource::design(modules, "    let m = M();\n"));
    let places: Vec<(i64, u32, &str)> = records.iter().map(|r| ((r.time.expect("a time") / 1e-15).round() as i64, r.microstep, r.instance.as_str())).collect();
    assert_eq!(places, [(0, 0, "Top.m"), (1_000_000_000, 0, "Top.m"), (1_000_000_000, 1, "Top.m")], "{records:?}");
    let seen: Vec<&RecordField> = records.iter().map(|r| &r.fields[0].1).collect();
    assert_eq!(seen, [&RecordField::Integer(0), &RecordField::Integer(0), &RecordField::Integer(1)]);
}

#[test]
fn an_optional_reference_is_read_lifted_and_left_out() {
    // §3.2.8, ELAB-11 AC 2 and ELAB-07 AC 1: a reference passed to `Bit<u8>?` is `Some` of what it reads, the payload a
    // pattern binds is the value, and a parameter left out is `None`: `a` is 3, so 3 + 1, 3 and `true`, against 9, 9 and `false`
    let items = "fn seen(c: Bit<u8>?) -> u8 { match c { Some(x) => x + 1, None => 9 } }\n\
                 fn or_nine(c: Bit<u8>?) -> u8 { c.unwrap_or(9) }\n\
                 fn given(c: Bit<u8>?) -> bool { c.is_some() }\n";
    let top = "module Top() { signal a: Bit<u8> = 3; }\n\
               digital for Top { on at(1u) { emit(\"v\", x: seen(a), y: seen(), p: or_nine(a), q: or_nine(), g: given(a), h: given()); } }\n";
    let records = RecordRun::records(&format!("{items}{top}"));
    let [record] = records.as_slice() else { panic!("one record, found {records:?}") };
    let integer = |name: &str, value: i128| (name.to_string(), RecordField::Integer(value));
    let boolean = |name: &str, value: bool| (name.to_string(), RecordField::Bool(value));
    assert_eq!(record.fields, [integer("x", 4), integer("y", 9), integer("p", 3), integer("q", 9), boolean("g", true), boolean("h", false)]);
}

#[test]
fn prev_reads_a_returned_and_a_chosen_reference() {
    // ELAB-07 AC 2 (§3.1.6, §5.1.8): a returned reference is the receiver of a carrier method, parenthesized or bound, and
    // a reference the run chooses reads the `prev()` of the carrier chosen. `a` goes from 3 to 7 and `b` from 4 to 9 at
    // 1 us; `i` is 1, so `q` is `a` and `s` is `b`
    let items = "fn same(c: Bit<u8>) -> Bit<u8> { c }\n";
    let top = "module Top() { signal i: Bit<u8> = 1; signal a: Bit<u8> = 3; signal b: Bit<u8> = 4; }\n\
               digital for Top { on at(1u) { a <- 7; b <- 9; } \
               on at(2u) { let r: Bit<u8> = same(a); let q: Bit<u8> = if i > 0 { a } else { b }; let s: Bit<u8> = if i > 1 { a } else { b }; \
               emit(\"v\", p: same(a).prev(), g: (same(a)).prev(), r: r.prev(), q: q.prev(), s: s.prev(), n: same(a) + 1); } }\n";
    let records = RecordRun::records(&format!("{items}{top}"));
    let [record] = records.as_slice() else { panic!("one record, found {records:?}") };
    let integer = |name: &str, value: i128| (name.to_string(), RecordField::Integer(value));
    assert_eq!(record.fields, [integer("p", 3), integer("g", 3), integer("r", 3), integer("q", 3), integer("s", 4), integer("n", 8)]);
}

/// A 1 V source behind a 1 kohm divider into `b`, with 1 nF there, and a guard whose `require` never holds.
const GUARDED: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c >= 0.0; }\nanalog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\nmodule Guard() {}\ndigital for Guard { on settle() { require(\"biased\", false); } }\nmodule Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    let v1 = Vsource(a, gnd) { dc: 1.0 };\n    let r1 = Resistor(a, b) { r: 1k };\n    let r2 = Resistor(b, gnd) { r: 1k };\n    let c1 = Capacitor(b, gnd) { c: 1n };\n    let g = Guard();\n}\n";

/// The runs of `GUARDED` by the analyses that solve an operating point.
struct GuardedRun;

impl GuardedRun {
    /// The records of the run of `GUARDED` under `overrides`.
    fn records(overrides: RequestOverrides) -> Vec<Record> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, GUARDED).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), ..overrides };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        let mut kept = Kept::default();
        session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        kept.0
    }

    /// The time of `record`, which no sweep wrote.
    fn time(record: &Record) -> f64 {
        record.time.expect("a time")
    }

    /// The overrides of a run of `analysis`.
    fn of(analysis: &str) -> RequestOverrides {
        RequestOverrides { analysis: Some(analysis.into()), ..RequestOverrides::default() }
    }

    /// Holds the run under `overrides` to the one record of its one operating point, which fails its verdict (§16.2, §19).
    fn fails_at_its_operating_point(overrides: RequestOverrides) {
        let records = GuardedRun::records(overrides);
        let verdict = Verdict::judge(&records);
        assert!(!verdict.passed(), "{records:?}");
        assert_eq!((verdict.checks(), verdict.failed().len()), (1, 1), "{records:?}");
    }
}

#[test]
fn an_sp_run_delivers_the_records_of_its_operating_point() {
    let overrides = RequestOverrides { ports: Some(vec!["b".into()]), from: Some(1e3), to: Some(1e6), per_decade: Some(1), ..GuardedRun::of("sp") };
    GuardedRun::fails_at_its_operating_point(overrides);
}

#[test]
fn a_tf_run_delivers_the_records_of_its_operating_point() {
    GuardedRun::fails_at_its_operating_point(RequestOverrides { input: Some("v1".into()), output: Some("b".into()), ..GuardedRun::of("tf") });
}

#[test]
fn a_pz_run_delivers_the_records_of_its_operating_point() {
    GuardedRun::fails_at_its_operating_point(RequestOverrides { input: Some("v1".into()), output: Some("b".into()), ..GuardedRun::of("pz") });
}

#[test]
fn a_sens_run_delivers_the_records_of_its_operating_point_and_not_of_its_differences() {
    let overrides = RequestOverrides { print: vec!["b".into()], with_respect_to: vec!["r1.r".into(), "r2.r".into()], ..GuardedRun::of("sens") };
    GuardedRun::fails_at_its_operating_point(overrides);
}

#[test]
fn a_pss_run_delivers_the_records_of_its_operating_point_and_of_its_period() {
    let overrides = RequestOverrides { period: Some(4e-6), tstab: Some(8e-6), max_step: Some(1e-7), print: vec!["b".into()], ..GuardedRun::of("pss") };
    let records = GuardedRun::records(overrides);
    assert!(!Verdict::judge(&records).passed());
    // the operating point the shooting starts from, then the period from `tstab`: the warm-up and the shots deliver nothing
    assert_eq!(records.iter().filter(|r| GuardedRun::time(r) == 0.0).count(), 1, "{records:?}");
    assert!(records.iter().all(|r| GuardedRun::time(r) == 0.0 || (GuardedRun::time(r) > 8e-6 && GuardedRun::time(r) <= 12.5e-6)), "{records:?}");
    assert!(records.iter().any(|r| GuardedRun::time(r) > 8e-6), "{records:?}");
}

#[test]
fn an_emitted_struct_and_enum_with_derive_repr_are_the_record() {
    // COMPAT-02: an emitted struct and an emitted enum with `#[derive(Repr)]` are the fields of the record, the struct a
    // composite of its fields and the enum, which holds nothing, the name of its variant
    let text = "#[derive(Repr)]\nstruct Pair { a: u8, b: bool }\n#[derive(Repr)]\nenum Mode { Off, On }\n\
                module Top() {}\ndigital for Top { on at(1u) { emit(\"s\", p: Pair { a: 3, b: true }, m: Mode::On); } }\n";
    let records = RecordRun::records(text);
    let [record] = records.as_slice() else { panic!("one record: {records:?}") };
    let [(p, RecordField::Composite(pair)), (m, mode)] = record.fields.as_slice() else { panic!("a composite and a variant: {record:?}") };
    assert_eq!((p.as_str(), m.as_str()), ("p", "m"));
    assert_eq!(pair.leaves(), [("a".to_string(), TableCell::Integer(3)), ("b".to_string(), TableCell::Bool(true))]);
    assert_eq!(mode, &RecordField::Variant("On".to_string()));
}

#[test]
fn the_time_of_an_event_is_the_number_it_was_asked_at_in_one_go_and_continued() {
    // 500 ns is one of the ticks whose product by 1e-15 is one off the number 5e-7
    let at = 5e-7;
    // the discrete side holds this design alone: a design with an analog device keeps that side's count of a tick
    let design = "module E() { t0: f64 = 500n; }\ndigital for E { on at(t0) { emit(\"tick\", t: now(), d: now() - t0); } }\nmodule Top() {\n    let e = E();\n}\n";
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("bench.msl");
    std::fs::write(&file, design).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    for stops in [&[1e-6][..], &[3e-7, 1e-6]] {
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(stops[0]), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        let mut kept = Kept::default();
        session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        for stop in &stops[1..] {
            session.continue_to(*stop).unwrap_or_else(|f| panic!("{f}"));
            session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        }
        let record = &kept.0[0];
        assert_eq!(record.time, Some(at), "{stops:?}");
        assert_eq!(record.fields, [("t".to_string(), RecordField::Real(at)), ("d".to_string(), RecordField::Real(0.0))], "{stops:?}");
    }
}
