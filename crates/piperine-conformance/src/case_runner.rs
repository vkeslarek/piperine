//! A case judged against its header. The front end is always the first judge: a case that must run, and one that must fail in its run, is accepted
//! without a diagnostic before anything is compiled. Nothing is forgiven: one diagnostic more, a check that did not run and a panic all break the case.

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use piperine_api::{Failure, Project, Session, Verdict};
use piperine_parity::compile_cache::CompileCache;

use crate::case_file::{CaseExpectation, CaseFile, CaseRun, PlacedCode};

/// Whether a case did what its header says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaseVerdict {
    /// It did.
    Held,
    /// It did something else.
    Broken {
        /// What the header says.
        wanted: String,
        /// What happened.
        given: String,
    },
}

impl CaseVerdict {
    /// Held when `given` is what is `wanted`.
    fn of(wanted: String, given: String) -> CaseVerdict {
        if wanted == given { CaseVerdict::Held } else { CaseVerdict::Broken { wanted, given } }
    }
}

/// What the front end said of a program.
#[derive(Clone, Debug, PartialEq, Eq)]
struct FrontEndAnswer {
    /// Whether it was refused.
    refused: bool,
    /// Its diagnostics, sorted.
    found: Vec<PlacedCode>,
}

impl FrontEndAnswer {
    /// The answer as text: `accepted`, `refused: E0318 at 7:21, …`.
    fn text(&self) -> String {
        let answer = if self.refused { "refused" } else { "accepted" };
        if self.found.is_empty() { answer.to_string() } else { format!("{answer}: {}", self.found.iter().map(PlacedCode::to_string).collect::<Vec<_>>().join(", ")) }
    }
}

/// Judges cases.
pub struct CaseRunner;

impl CaseRunner {
    /// The most designs the suite may compile: its run cases and its drawn expressions together.
    pub const MOST_DESIGNS: usize = 120;

    /// The case judged whole: checked, and run when its header says so.
    pub fn judge(case: &CaseFile, cache: &CompileCache) -> CaseVerdict {
        match CaseRunner::check(case) {
            CaseVerdict::Held if case.compiles() => CaseRunner::run(case, cache),
            verdict => verdict,
        }
    }

    /// The case parsed, resolved, checked and elaborated, with no compiler: its diagnostics are the ones the header lists, none for a case that is run.
    pub fn check(case: &CaseFile) -> CaseVerdict {
        let wanted = match &case.expectation {
            CaseExpectation::Refuse(found) => FrontEndAnswer { refused: true, found: found.clone() },
            CaseExpectation::Warn(found) => FrontEndAnswer { refused: false, found: found.clone() },
            CaseExpectation::Accept | CaseExpectation::Run { .. } | CaseExpectation::Fail { .. } => FrontEndAnswer { refused: false, found: Vec::new() },
        };
        CaseVerdict::of(wanted.text(), CaseRunner::caught(|| CaseRunner::answer(&case.path).map_or_else(|failure| failure, |answer| answer.text())))
    }

    /// The case compiled and run as its header says; a case that is not run is `Held` here, for it says nothing of a run.
    pub fn run(case: &CaseFile, cache: &CompileCache) -> CaseVerdict {
        match &case.expectation {
            CaseExpectation::Accept | CaseExpectation::Refuse(_) | CaseExpectation::Warn(_) => CaseVerdict::Held,
            CaseExpectation::Run { run, checks } => {
                let given = CaseRunner::caught(|| match CaseRunner::verdict(case, run, cache) {
                    Ok(verdict) => CaseRunner::unheld(checks, &verdict),
                    Err(failure) => format!("the run failed: {}", CaseRunner::one_line(&failure)),
                });
                CaseVerdict::of("every check ran and passed".to_string(), given)
            }
            CaseExpectation::Fail { run, code } => {
                let given = CaseRunner::caught(|| match CaseRunner::verdict(case, run, cache) {
                    Ok(_) => "the run ended without a failure".to_string(),
                    Err(failure) => failure.code().filter(|given| given.as_str() == code).map_or_else(|| format!("the run failed: {}", CaseRunner::one_line(&failure)), |given| format!("the run fails with {}", given.as_str())),
                });
                CaseVerdict::of(format!("the run fails with {code}"), given)
            }
        }
    }

    /// The fault of a suite that compiles `cases` run cases and `expressions` designs of drawn expressions, `None` within the bound.
    pub fn too_many_designs(cases: usize, expressions: usize) -> Option<String> {
        let designs = cases + expressions;
        (designs > CaseRunner::MOST_DESIGNS).then(|| format!("the suite compiles {designs} designs ({cases} run cases, {expressions} of expressions); at most {} are allowed: join the run cases of one section in one design", CaseRunner::MOST_DESIGNS))
    }

    /// What the front end says of the file at `path`; the text of a failure that is no diagnostic.
    fn answer(path: &Path) -> Result<FrontEndAnswer, String> {
        let mut project = Project::file(path).map_err(|failure| CaseRunner::one_line(&failure))?;
        match project.check() {
            Err(failures) => Ok(FrontEndAnswer { refused: true, found: CaseRunner::placed(path, &failures)? }),
            Ok(checked) if checked.warnings.is_empty() => Ok(FrontEndAnswer { refused: false, found: Vec::new() }),
            Ok(_) => {
                // a warning is given as text; the same check with warnings as errors gives its code and its place
                project.set_deny_warnings(true);
                let denied = project.check().err().unwrap_or_default();
                Ok(FrontEndAnswer { refused: false, found: CaseRunner::placed(path, &denied)? })
            }
        }
    }

    /// The code and the place of every diagnostic of `failures`, sorted; the text of the first one that has none.
    fn placed(path: &Path, failures: &[Failure]) -> Result<Vec<PlacedCode>, String> {
        let mut placed = Vec::new();
        for failure in failures {
            let Failure::Diagnostics { design, found, .. } = failure else { return Err(CaseRunner::one_line(failure)) };
            let files = design.files();
            for found in found {
                let file = files.get(found.file.index()).ok_or_else(|| format!("{} in no file", found.diagnostic.code))?;
                let place = CaseRunner::place(file.text(), found.diagnostic.span().start);
                let own = path.file_name().is_some_and(|name| Path::new(file.name()).file_name() == Some(name));
                placed.push(PlacedCode { code: found.diagnostic.code.to_string(), place: if own { place } else { format!("{}:{place}", file.name()) } });
            }
        }
        placed.sort();
        Ok(placed)
    }

    /// `line:column` of the byte at `offset`, both from 1, as a report writes them.
    fn place(text: &str, offset: usize) -> String {
        let before = &text.as_bytes()[..offset.min(text.len())];
        let line = before.iter().filter(|byte| **byte == b'\n').count() + 1;
        let column = before.iter().rev().take_while(|byte| **byte != b'\n').count() + 1;
        format!("{line}:{column}")
    }

    /// The checks of the case's run.
    fn verdict(case: &CaseFile, run: &CaseRun, cache: &CompileCache) -> Result<Verdict, Failure> {
        let project = Project::file(&case.path)?;
        // the header's keys were read with the header
        let overrides = run.overrides().map_err(Failure::Backend)?;
        let spec = project.request(None, &overrides)?;
        let mut session = Session::open(&project, &spec, &cache.settings())?;
        let mut verdict = Verdict::new();
        session.run(&mut verdict)?;
        Ok(verdict)
    }

    /// What of `checks` did not hold: a name that never ran, one that did not pass, a `require` the header does not list, any other check that failed.
    fn unheld(checks: &[String], verdict: &Verdict) -> String {
        let ran: BTreeSet<&str> = verdict.requires().iter().map(|(name, _)| name.as_str()).collect();
        let mut faults: Vec<String> = checks.iter().filter(|check| !ran.contains(check.as_str())).map(|check| format!("`{check}` did not run")).collect();
        faults.extend(verdict.requires().iter().filter(|(_, passed)| !passed).map(|(name, _)| format!("`{name}` did not pass")));
        faults.extend(ran.iter().filter(|name| !checks.iter().any(|check| check == *name)).map(|name| format!("`{name}` ran and is not in the header")));
        if faults.is_empty() && !verdict.passed() {
            faults.push(format!("another check failed: {:?} {:?}", verdict.failed(), verdict.fatal()));
        }
        if faults.is_empty() { "every check ran and passed".to_string() } else { faults.join("; ") }
    }

    /// The text `work` gives, or the message it panicked with.
    fn caught(work: impl FnOnce() -> String) -> String {
        catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|payload| {
            let message = payload.downcast_ref::<String>().cloned().or_else(|| payload.downcast_ref::<&str>().map(|text| text.to_string()));
            format!("it panicked: {}", message.unwrap_or_default())
        })
    }

    /// The first line of a failure's text, with its code when it has one.
    fn one_line(failure: &Failure) -> String {
        let text = failure.to_string();
        let line = text.lines().find(|line| !line.trim().is_empty()).unwrap_or_default().trim().to_string();
        match failure.code() {
            Some(code) if !line.contains(code.as_str()) => format!("{}: {line}", code.as_str()),
            _ => line,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Judges the planted cases of `cases/runner/`.
    struct Planted;

    impl Planted {
        /// The planted case `name`, checked.
        fn checked(name: &str) -> CaseVerdict {
            CaseRunner::check(&CaseFile::read(&format!("runner/{name}.msl")).unwrap_or_else(|fault| panic!("{fault}")))
        }

        /// The verdict of a case that broke.
        fn broken(wanted: &str, given: &str) -> CaseVerdict {
            CaseVerdict::Broken { wanted: wanted.to_string(), given: given.to_string() }
        }

        /// The planted case `name` with `written` in its header in the place of `replaced`, checked.
        fn checked_as(name: &str, replaced: &str, written: &str) -> CaseVerdict {
            let name = format!("runner/{name}.msl");
            let text = std::fs::read_to_string(CaseFile::directory().join(&name)).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(text.contains(replaced), "{name} holds `{replaced}`");
            CaseRunner::check(&CaseFile::of_text(&name, &text.replace(replaced, written)).unwrap_or_else(|fault| panic!("{fault}")))
        }
    }

    #[test]
    fn a_case_that_does_what_it_says_is_held() {
        for name in ["accepted", "refused", "warned", "passing", "failing_run"] {
            assert_eq!(Planted::checked(name), CaseVerdict::Held, "{name}");
        }
    }

    #[test]
    fn an_accepted_case_with_a_diagnostic_is_broken() {
        assert_eq!(Planted::checked("accepted_with_a_warning"), Planted::broken("accepted", "accepted: W0101 at 5:25"));
        assert_eq!(Planted::checked_as("refused", "refuse E0210 at 5:25", "accept"), Planted::broken("accepted", "refused: E0210 at 5:25"));
        assert_eq!(Planted::checked_as("accepted", "accept", "refuse E0210 at 5:25"), Planted::broken("refused: E0210 at 5:25", "accepted"));
    }

    #[test]
    fn a_refusal_elsewhere_or_with_another_code_is_broken() {
        assert_eq!(Planted::checked_as("refused", "at 5:25", "at 5:5"), Planted::broken("refused: E0210 at 5:5", "refused: E0210 at 5:25"));
        assert_eq!(Planted::checked_as("refused", "E0210", "E0180"), Planted::broken("refused: E0180 at 5:25", "refused: E0210 at 5:25"));
        assert_eq!(Planted::checked("refused_twice"), Planted::broken("refused: E0210 at 5:25", "refused: E0210 at 5:25, E0210 at 6:25"));
        assert_eq!(Planted::checked_as("warned", "warn W0101", "refuse W0101"), Planted::broken("refused: W0101 at 5:25", "accepted: W0101 at 5:25"));
    }

    #[test]
    fn a_file_with_no_header_is_no_case() {
        assert_eq!(CaseFile::read("runner/no_header.msl"), Err("runner/no_header.msl: the header names no item (`//! items: 8.2.3`)".to_string()));
    }

    #[test]
    fn more_designs_than_the_bound_are_named() {
        assert_eq!(CaseRunner::too_many_designs(112, 8), None);
        assert_eq!(CaseRunner::too_many_designs(113, 8), Some("the suite compiles 121 designs (113 run cases, 8 of expressions); at most 120 are allowed: join the run cases of one section in one design".to_string()));
    }

    #[test]
    fn a_panic_breaks_the_case_and_not_the_suite() {
        assert_eq!(CaseRunner::caught(|| panic!("no such node")), "it panicked: no such node");
    }
}
