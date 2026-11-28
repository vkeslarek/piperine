//! `emit` as an ordinary function of `std` (code-clarity T117 and T118, Part I §3.2.11 to §3.2.15, Part VI §19), run from
//! MSL source on the Rust backend: the function writes the records the form `emit!` wrote, byte for byte, and a user
//! function with a named variadic forwards its caller's fields to it.

use piperine_api::{Field, Record};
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
