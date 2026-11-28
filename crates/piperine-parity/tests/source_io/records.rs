//! `emit` as an ordinary function of `std` (code-clarity T117 and T118, Part I §3.2.11 to §3.2.15, Part VI §19), run from
//! MSL source on the Rust backend: the function writes the records the form `emit!` wrote, byte for byte, and a user
//! function with a named variadic forwards its caller's fields to it.

use std::path::Path;

use piperine_api::{Field, Record};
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

    /// The Rust the backend generates for `Bench` of `file`.
    fn generated(file: &str) -> String {
        let ir = std::sync::Arc::new(RUN.project(file).elaborate("Bench").unwrap_or_else(|rejection| panic!("{rejection}")));
        piperine_transpile::Transpiler::new(ir).expect("the model transpiles").source().expect("its source")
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

    /// `generated` with the column dropped from each source position `file.msl:line:column` it names.
    fn without_columns(generated: &str) -> String {
        let mut out = String::new();
        for (index, part) in generated.split(".msl:").enumerate() {
            if index > 0 {
                out.push_str(".msl:");
                let line_end = part.find(|c: char| !c.is_ascii_digit()).unwrap_or(part.len());
                let column_end = part[line_end..].strip_prefix(':').map_or(line_end, |rest| line_end + 1 + rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len()));
                out.push_str(&part[..line_end]);
                out.push_str(&part[column_end..]);
            } else {
                out.push_str(part);
            }
        }
        out
    }
}

#[test]
fn emit_writes_the_records_it_wrote_before() {
    // §19 (T118): one model written with `emit!("edges", tag = .., ..)` and with `emit("edges", tag: .., ..)`, its `log`
    // written by the library's `log` over `emit`, gives the same records and the same generated Rust
    let (bang, call) = (Written::records("emit_bang.msl"), Written::records("emit_call.msl"));
    assert!(bang.iter().filter(|record| record.stream == "edges").count() >= 2, "the reaction runs at the rising edges: {bang:?}");
    assert!(bang.iter().any(|record| record.stream == "log"), "`log` writes its records: {bang:?}");
    assert_eq!(call, bang);
    // the two files differ in their names and in the column of a field, which only the origins the comments name hold
    let generated_call = Written::without_columns(&Written::generated("emit_call.msl").replace("emit_call.msl", "emit_bang.msl"));
    assert_eq!(generated_call, Written::without_columns(&Written::generated("emit_bang.msl")));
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
        assert_eq!(record.fields[0].1, Field::Int(2));
        assert_eq!(record.fields[1].1, Field::Int(edge as i128));
        assert_eq!(record.fields[2].1, Field::Text("rise".into()));
    }
}

#[test]
fn finish_and_check_are_the_writers_of_the_reserved_streams() {
    // §19 rule 4 (code-clarity T119): `require`, `cover` and `target` write the stream `checks` through `check`, `fatal`
    // writes `sim` through `finish`, each with the fields it was given and no other
    let records = Written::records("reserved.msl");
    let checks: Vec<&Record> = records.iter().filter(|record| ReservedStream::Checks.is(&record.stream)).collect();
    let kinds: Vec<&Field> = checks.iter().map(|record| &record.fields[0].1).collect();
    assert!(checks.len() >= 6 && kinds.contains(&&Field::Text("require".into())) && kinds.contains(&&Field::Text("target".into())), "{checks:?}");
    let first_edge: Vec<(&str, &Field)> = checks[0].fields.iter().map(|(name, field)| (name.as_str(), field)).collect();
    assert_eq!(first_edge, [("kind", &Field::Text("require".into())), ("name", &Field::Text("counting".into())), ("pass", &Field::Bool(true))]);
    let target: Vec<&str> = checks[2].fields.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(target, ["kind", "name", "margin"]);
    let ending: Vec<&Record> = records.iter().filter(|record| ReservedStream::Simulation.is(&record.stream)).collect();
    assert_eq!(ending.len(), 1, "{ending:?}");
    let fields: Vec<(&str, &Field)> = ending[0].fields.iter().map(|(name, field)| (name.as_str(), field)).collect();
    assert_eq!(fields, [("finish", &Field::Bool(true)), ("failed", &Field::Bool(true)), ("msg", &Field::Text("three edges".into()))]);
}

#[test]
fn an_emit_given_a_reserved_stream_is_refused_at_elaboration() {
    // §19 rule 4 and rule 10: the stream a function is given is known when the call is elaborated, and `sim` is `finish`'s
    let rejection = RUN.project("reserved_given.msl").elaborate("Bench").expect_err("`emit` writes `sim`");
    assert!(rejection.to_string().contains("E0603"), "{rejection}");
}

#[test]
fn the_texts_of_the_reserved_streams_are_in_one_file() {
    // the names `sim` and `checks` are spelled once, in `piperine-ir`'s `ReservedStream`; every other source of the
    // workspace finds the streams through it (a line of a test module or a comment is no source of the name)
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&crates).expect("the crates") {
        let crate_root = entry.expect("a crate").path();
        let source_root = crate_root.join("src");
        // the repository guards name files called `checks`, not the stream
        if source_root.is_dir() && !crate_root.ends_with("piperine-repository-guards") {
            Written::spelling_sites(&source_root, &mut found);
        }
    }
    let spelled: Vec<String> = found.into_iter().filter(|site| !site.starts_with("piperine-ir/src/reserved.rs")).collect();
    assert!(spelled.is_empty(), "the reserved streams are named by `ReservedStream`, not by their texts: {spelled:?}");
}
