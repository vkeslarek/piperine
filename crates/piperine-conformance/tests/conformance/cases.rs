//! The cases of each part of the specification, checked and run as their headers say. One test per folder of `cases/`: it judges every case and reports
//! all the broken ones at once.

use std::path::Path;

use piperine_conformance::case_file::CaseFile;
use piperine_conformance::case_runner::{CaseRunner, CaseVerdict};
use piperine_conformance::expressions::ExpressionSet;
use piperine_conformance::suite_designs::SuiteDesigns;
use piperine_parity::compile_cache::CompileCache;

/// The cases of the suite, by part.
pub struct CaseSuite;

impl CaseSuite {
    /// The folders of `cases/` a ledger row may cite, one per part.
    pub const PARTS: [&str; 9] = ["values_1", "values_2", "carriers", "structure", "behavior", "execution", "library_1", "library_2", "appendices"];

    /// Judges every case of `part`; fails with one paragraph per broken case.
    fn hold(part: &str) {
        let cache = CompileCache::shared();
        let broken: Vec<String> = CaseFile::of_part(part).into_iter().filter_map(|case| CaseSuite::fault(case, cache)).collect();
        assert!(broken.is_empty(), "{} broken cases:\n{}", broken.len(), broken.join("\n"));
    }

    /// The report of a case that is broken, or whose header has a fault.
    fn fault(case: Result<CaseFile, String>, cache: &CompileCache) -> Option<String> {
        match case {
            Err(fault) => Some(fault),
            Ok(case) => match CaseRunner::judge(&case, cache) {
                CaseVerdict::Held => None,
                CaseVerdict::Broken { wanted, given } => Some(format!("{} (items {})\n  wanted {wanted}\n  given  {given}", case.name, case.items.join(", "))),
            },
        }
    }

    /// The planted case `name`, judged whole.
    fn planted(name: &str) -> CaseVerdict {
        let case = CaseFile::read(&format!("runner/{name}.msl")).unwrap_or_else(|fault| panic!("{fault}"));
        CaseRunner::judge(&case, CompileCache::shared())
    }

    /// The planted case `name` with `written` in its header in the place of `replaced`, judged whole.
    fn planted_as(name: &str, replaced: &str, written: &str) -> CaseVerdict {
        let name = format!("runner/{name}.msl");
        let text = std::fs::read_to_string(CaseFile::directory().join(&name)).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!(text.contains(replaced), "{name} holds `{replaced}`");
        let case = CaseFile::of_text(&name, &text.replace(replaced, written)).unwrap_or_else(|fault| panic!("{fault}"));
        CaseRunner::judge(&case, CompileCache::shared())
    }

    /// The verdict of a planted case that broke.
    fn broken(wanted: &str, given: &str) -> CaseVerdict {
        CaseVerdict::Broken { wanted: wanted.to_string(), given: given.to_string() }
    }
}

#[test]
fn a_case_whose_checks_all_ran_and_passed_is_held() {
    assert_eq!(CaseSuite::planted("passing"), CaseVerdict::Held);
}

#[test]
fn a_check_that_did_not_run_breaks_the_case() {
    assert_eq!(CaseSuite::planted("missing_check"), CaseSuite::broken("every check ran and passed", "`1.2` did not run"));
}

#[test]
fn a_check_that_did_not_pass_breaks_the_case() {
    assert_eq!(CaseSuite::planted("failing_check"), CaseSuite::broken("every check ran and passed", "`1.2` did not pass"));
}

#[test]
fn a_run_that_fails_with_its_code_is_held_and_one_that_ends_is_broken() {
    assert_eq!(CaseSuite::planted("failing_run"), CaseVerdict::Held);
    let ended = CaseSuite::planted_as("passing", "//! expect: run op\n//! checks: 1.1, 1.2\n", "//! expect: fail op E0501\n");
    assert_eq!(ended, CaseSuite::broken("the run fails with E0501", "the run ended without a failure"));
}

#[test]
fn a_run_whose_claims_are_so_is_held_and_one_that_is_not_as_the_header_says_is_broken() {
    let held = "every check ran and passed";
    assert_eq!(CaseSuite::planted("claims"), CaseVerdict::Held);
    let magnitude = CaseSuite::planted_as("claims", "at 1k is 2 within", "at 1k is 3 within");
    assert_eq!(magnitude, CaseSuite::broken(held, "1.1: `mag(Top.a)` at 1k is 2e0, not 3e0 within AC_MAGNITUDE"));
    let count = CaseSuite::planted_as("claims", "solved count 1", "solved count 2");
    assert_eq!(count, CaseSuite::broken(held, "1.2: the run wrote 1 records of `solved`, not 2"));
    let absent = CaseSuite::planted_as("claims", "solved count 1", "traced count 0");
    let CaseVerdict::Broken { given, .. } = absent else { panic!("the design has no stream `traced`") };
    assert!(given.starts_with("the run failed: E0801: `traced` names no record stream of the design"), "{given}");
}

#[test]
fn a_check_a_module_of_the_library_writes_is_held_when_the_header_lists_it() {
    assert_eq!(CaseSuite::planted("library_check"), CaseVerdict::Held);
    let unlisted = CaseSuite::planted_as("library_check", "1.1 setup", "1.1 hold");
    assert_eq!(unlisted, CaseSuite::broken("every check ran and passed", "`hold` did not run; `setup` ran and is not in the header"));
}

#[test]
fn the_suite_compiles_at_most_200_designs() {
    // every design is compiled through `SuiteDesigns`, which fails the compile that passes the bound
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut uncounted = Vec::new();
    for folder in ["src", "tests/conformance"] {
        let entries = std::fs::read_dir(directory.join(folder)).unwrap_or_else(|error| panic!("{folder}: {error}"));
        for file in entries.map(|entry| entry.unwrap_or_else(|error| panic!("{folder}: {error}")).path()).filter(|file| !file.ends_with(SuiteDesigns::FILE)) {
            let text = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
            uncounted.extend(SuiteDesigns::COMPILING_CALLS.iter().filter(|call| text.contains(**call)).map(|call| format!("{} calls `{call}`", file.display())));
        }
    }
    assert!(uncounted.is_empty(), "designs compiled outside the count:\n{}", uncounted.join("\n"));
    // the run cases and the expressions alone, which a run of one part does not reach
    let cases = CaseSuite::PARTS.iter().flat_map(|part| CaseFile::of_part(part)).filter(|case| case.as_ref().is_ok_and(CaseFile::compiles)).count();
    assert_eq!(SuiteDesigns::too_many(cases + ExpressionSet::DESIGNS), None);
}

#[test]
fn values_1_hold() {
    CaseSuite::hold("values_1");
}

#[test]
fn values_2_hold() {
    CaseSuite::hold("values_2");
}

#[test]
fn carriers_hold() {
    CaseSuite::hold("carriers");
}

#[test]
fn structure_hold() {
    CaseSuite::hold("structure");
}

#[test]
fn behavior_hold() {
    CaseSuite::hold("behavior");
}

#[test]
fn execution_hold() {
    CaseSuite::hold("execution");
}

#[test]
fn library_1_hold() {
    CaseSuite::hold("library_1");
}

#[test]
fn library_2_hold() {
    CaseSuite::hold("library_2");
}

#[test]
fn appendices_hold() {
    CaseSuite::hold("appendices");
}
