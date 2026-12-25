//! `emit` as an ordinary function of `std` (Part I §3.2.11 to §3.2.15, Part VI §19), run from
//! MSL source: the function writes one record per site, and a user function with a named variadic
//! forwards its caller's fields to it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use piperine_api::{RecordField, Record};
use piperine_ir::ReservedStream;
use piperine_parity::source::run::SourceRun;

/// The models of `tests/records`.
const RUN: SourceRun = SourceRun::in_directory("tests/records");

/// The records and the generated Rust of one model file.
struct Written;

impl Written {
    /// Every record `Bench` of `file` writes in its 4 ns transient.
    fn records(file: &str) -> Vec<Record> {
        RUN.records_of(file, "Bench")
    }

    /// The Rust the transpiler generates for `Bench` of `file`.
    fn generated(file: &str) -> String {
        let ir = std::sync::Arc::new(RUN.project(file).elaborate("Bench").unwrap_or_else(|rejection| panic!("{rejection}")));
        piperine_transpile::Transpiler::new(ir).expect("the model transpiles").source().expect("its source")
    }

    /// The directory of the workspace crate `name`.
    fn crate_root(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(name)
    }

    /// The workspace crates a user runs: the command line, the Python host and the MCU, with every crate their
    /// `[dependencies]` reach. A tool of the tests is none of them.
    fn shipped_crates() -> BTreeSet<String> {
        let mut shipped = BTreeSet::new();
        let mut reached: Vec<String> = ["piperine-cli", "piperine-python", "piperine-mcu"].map(String::from).to_vec();
        while let Some(name) = reached.pop() {
            if shipped.contains(&name) {
                continue;
            }
            let manifest = std::fs::read_to_string(Written::crate_root(&name).join("Cargo.toml")).unwrap_or_else(|error| panic!("{name}: {error}"));
            let manifest: toml::Table = manifest.parse().unwrap_or_else(|error| panic!("{name}: {error}"));
            let dependencies = manifest.get("dependencies").and_then(toml::Value::as_table);
            reached.extend(dependencies.into_iter().flat_map(|table| table.keys()).filter(|key| Written::crate_root(key).is_dir()).cloned());
            shipped.insert(name);
        }
        shipped
    }

    /// The sites under `directory` that spell `"sim"` or `"checks"` outside a comment and before the file's test module,
    /// as `crate/src/path.rs:line`.
    fn spelling_sites(directory: &Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(directory).expect("a directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                Written::spelling_sites(&path, found);
                continue;
            }
            if path.extension().is_none_or(|extension| extension != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("a source file");
            for (index, line) in text.lines().enumerate() {
                if line.contains("#[cfg(test)]") {
                    break;
                }
                if !line.trim_start().starts_with("//") && (line.contains("\"sim\"") || line.contains("\"checks\"")) {
                    let relative = path.strip_prefix(Path::new(env!("CARGO_MANIFEST_DIR")).join("..")).unwrap_or(&path);
                    found.push(format!("{}:{}", relative.display(), index + 1));
                }
            }
        }
    }
}

#[test]
fn emit_writes_the_records_it_wrote_before() {
    // §19: `emit("edges", tag: .., count: .., ..)` writes one record of `edges` per rising edge with its fields in the
    // order written, and the library's `log`, a function over `emit`, writes one of `log` beside it
    let records = Written::records("emit_call.msl");
    let edges: Vec<&Record> = records.iter().filter(|record| record.stream == "edges").collect();
    assert!(edges.len() >= 2, "the reaction runs at the rising edges: {records:?}");
    for (index, record) in edges.iter().enumerate() {
        let names: Vec<&str> = record.fields.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["tag", "count", "odd", "half"], "{record:?}");
        assert_eq!(record.fields[0].1, RecordField::Text("rise".into()));
        assert_eq!(record.fields[1].1, RecordField::Integer(index as i128));
        assert_eq!(record.fields[2].1, RecordField::Bool(index % 2 == 1));
        let (variant, form, payload) = if index > 1 { ("Some", "Tuple", format!("(\"0\", Scalar(Integer({})))", index / 2)) } else { ("None", "Unit", String::new()) };
        let half = format!("Composite(Variant {{ enum_name: \"Option<u8>\", variant: \"{variant}\", form: {form}, optional: true, fields: [{payload}] }})");
        assert_eq!(format!("{:?}", record.fields[3].1), half, "half at edge {index}");
    }
    assert!(records.iter().any(|record| record.stream == "log"), "`log` writes its records: {records:?}");
    // the generated Rust names the site of each record by its stream and its source position
    let generated = Written::generated("emit_call.msl");
    assert!(generated.contains("// emit to stream `edges` @ emit_call.msl:"), "{generated}");
}

#[test]
fn a_user_wrapper_over_emit_writes_the_record() {
    // §3.2.14, §3.2.15 (T117): `note("notes", 2, n, kind)` writes one record of `notes` whose fields are `note`'s own
    // `level`, then the forwarded `n` and `kind`, in that order
    let notes: Vec<Record> = Written::records("wrapper.msl").into_iter().filter(|record| record.stream == "notes").collect();
    assert!(notes.len() >= 2, "one record per rising edge: {notes:?}");
    for (edge, record) in notes.iter().enumerate() {
        let names: Vec<&str> = record.fields.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["level", "n", "kind"], "{record:?}");
        assert_eq!(record.fields[0].1, RecordField::Integer(2));
        assert_eq!(record.fields[1].1, RecordField::Integer(edge as i128));
        assert_eq!(record.fields[2].1, RecordField::Text("rise".into()));
    }
}

#[test]
fn finish_and_check_are_the_writers_of_the_reserved_streams() {
    // §19 rule 4 (code-clarity T119): `require`, `cover` and `target` write the stream `checks` through `check`, `fatal`
    // writes `sim` through `finish`, each with the fields it was given and no other
    let records = Written::records("reserved.msl");
    let checks: Vec<&Record> = records.iter().filter(|record| ReservedStream::Checks.is(&record.stream)).collect();
    let kinds: Vec<&RecordField> = checks.iter().map(|record| &record.fields[0].1).collect();
    assert!(checks.len() >= 6 && kinds.contains(&&RecordField::Text("require".into())) && kinds.contains(&&RecordField::Text("target".into())), "{checks:?}");
    let first_edge: Vec<(&str, &RecordField)> = checks[0].fields.iter().map(|(name, field)| (name.as_str(), field)).collect();
    assert_eq!(first_edge, [("kind", &RecordField::Text("require".into())), ("name", &RecordField::Text("counting".into())), ("pass", &RecordField::Bool(true))]);
    let target: Vec<&str> = checks[2].fields.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(target, ["kind", "name", "margin"]);
    let ending: Vec<&Record> = records.iter().filter(|record| ReservedStream::Simulation.is(&record.stream)).collect();
    assert_eq!(ending.len(), 1, "{ending:?}");
    let fields: Vec<(&str, &RecordField)> = ending[0].fields.iter().map(|(name, field)| (name.as_str(), field)).collect();
    assert_eq!(fields, [("finish", &RecordField::Bool(true)), ("failed", &RecordField::Bool(true)), ("msg", &RecordField::Text("three edges".into()))]);
}

#[test]
fn an_emit_given_a_reserved_stream_is_refused_at_elaboration() {
    // §19 rule 4 and rule 10: the stream a function is given is known when the call is elaborated, and `sim` is `finish`'s
    let rejection = RUN.project("reserved_given.msl").elaborate("Bench").expect_err("`emit` writes `sim`");
    assert!(rejection.to_string().contains("E0603"), "{rejection}");
}

#[test]
fn the_texts_of_the_reserved_streams_are_in_one_file() {
    // the names `sim` and `checks` are spelled once, in `piperine-ir`'s `ReservedStream`; every other source the hosts are
    // built from finds the streams through it (a line of a test module or a comment is no source of the name)
    let mut found = Vec::new();
    let shipped = Written::shipped_crates();
    assert!(["piperine-ir", "piperine-solver", "piperine-api"].iter().all(|name| shipped.contains(*name)), "the closure holds the pipeline: {shipped:?}");
    for name in &shipped {
        Written::spelling_sites(&Written::crate_root(name).join("src"), &mut found);
    }
    let spelled: Vec<String> = found.into_iter().filter(|site| !site.starts_with("piperine-ir/src/reserved.rs")).collect();
    assert!(spelled.is_empty(), "the reserved streams are named by `ReservedStream`, not by their texts: {spelled:?}");
}
