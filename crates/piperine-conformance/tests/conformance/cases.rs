//! The cases of each part of the specification, checked and run as their headers say. One test per folder of `cases/`: it judges every case and reports
//! all the broken ones at once.

use piperine_conformance::case_file::CaseFile;
use piperine_conformance::case_runner::{CaseRunner, CaseVerdict};
use piperine_conformance::expressions::ExpressionSet;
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
    let text = std::fs::read_to_string(CaseFile::directory().join("runner/passing.msl")).expect("the planted case");
    let header = "//! expect: run op\n//! checks: 1.1, 1.2\n";
    assert!(text.contains(header), "the planted case has its header");
    let case = CaseFile::of_text("runner/passing.msl", &text.replace(header, "//! expect: fail op E0501\n")).expect("a header");
    assert_eq!(CaseRunner::judge(&case, CompileCache::shared()), CaseSuite::broken("the run fails with E0501", "the run ended without a failure"));
}

#[test]
fn the_suite_compiles_at_most_120_designs() {
    let compiled = CaseSuite::PARTS.iter().flat_map(|part| CaseFile::of_part(part)).filter(|case| case.as_ref().is_ok_and(CaseFile::compiles)).count();
    assert_eq!(CaseRunner::too_many_designs(compiled, ExpressionSet::DESIGNS), None);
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
