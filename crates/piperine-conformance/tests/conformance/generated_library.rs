//! Every signature of Appendix H, tried: each method and associated constant of H.1 to H.7 is accepted with the operand and result types of its row, on every
//! receiver its section names, and refused when the result is annotated with another type. All the accepted cases share one program, and all the refused ones
//! another.

use std::path::Path;

use piperine_conformance::signatures::{MethodTables, SignatureProgram};
use piperine_language_fixtures::spec_tables::SpecTables;

use crate::generated_grammar::GeneratedPrograms;

/// The tables of Appendix H.
struct LibraryAppendix;

impl LibraryAppendix {
    /// The rows of its sections of methods.
    fn tables() -> MethodTables {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec/appendix_h_library.md");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        MethodTables::SECTIONS.iter().fold(MethodTables::default(), |tables, section| tables.with(section, SpecTables::table_rows(&SpecTables::section(&text, &format!("## {section} ")))))
    }

    /// How the program differs from what its cases say.
    fn differences(name: &str, program: &SignatureProgram) -> Vec<String> {
        match GeneratedPrograms::new().diagnostics(name, &program.text()) {
            Ok(found) => program.differences(&found),
            Err(failure) => vec![failure],
        }
    }
}

#[test]
fn every_method_has_the_signature_of_its_row() {
    let [accepted, refused] = LibraryAppendix::tables().programs().unwrap_or_else(|faults| panic!("{} rows with no case:\n{}", faults.len(), faults.join("\n")));
    assert!(accepted.cases.len() > 400 && refused.cases.len() > 400, "{} accepted and {} refused cases", accepted.cases.len(), refused.cases.len());
    let differences = [LibraryAppendix::differences("accepted.msl", &accepted), LibraryAppendix::differences("refused.msl", &refused)].concat();
    assert!(differences.is_empty(), "{} cases differ from their rows:\n{}", differences.len(), differences.join("\n"));
}

#[test]
fn a_signature_with_no_case_fails_by_name() {
    let planted = ["`halved`", "`a half of the value`", ""].map(str::to_string).to_vec();
    let faults = LibraryAppendix::tables().with("H.2", vec![planted]).programs().expect_err("the row cannot be read");
    assert_eq!(faults, ["H.2 `halved`: the declaration `a half of the value` cannot be read"]);
}
