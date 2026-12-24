//! Every position and every forbidden form of Appendix B, tried: the programs `placement` makes of the rows of B.2.1 and B.3.6 are accepted or refused as
//! the cells of their rows say. `GeneratedPrograms` checks programs made in memory, for this module and for `generated_library`.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use piperine_api::{Failure, Project};
use piperine_conformance::placement::{ForbiddenForms, GeneratedProgram, PlacementTable};
use piperine_language_fixtures::spec_tables::SpecTables;

/// The front end over programs written by the suite.
pub struct GeneratedPrograms {
    directory: tempfile::TempDir,
}

impl GeneratedPrograms {
    /// How many programs are checked at once.
    const AT_ONCE: usize = 3;

    /// A directory for the programs, with the two files `include_str` names in them.
    pub fn new() -> GeneratedPrograms {
        let directory = tempfile::tempdir().expect("a directory for the programs");
        for name in ["one.txt", "two.txt"] {
            std::fs::write(directory.path().join(name), "text\n").expect("a file to include");
        }
        GeneratedPrograms { directory }
    }

    /// The code and the line, from 1, of every diagnostic of the program `text`, an error or a warning; the text of a failure that has none.
    pub fn diagnostics(&self, name: &str, text: &str) -> Result<Vec<(String, usize)>, String> {
        let path: PathBuf = self.directory.path().join(name);
        std::fs::write(&path, text).expect("the program is written");
        let mut project = Project::file(&path).map_err(|failure| failure.to_string())?;
        project.set_deny_warnings(true);
        let failures = project.check().err().unwrap_or_default();
        let mut placed = Vec::new();
        for failure in &failures {
            let Failure::Diagnostics { design, found, .. } = failure else { return Err(failure.to_string()) };
            for found in found {
                let files = design.files();
                let file = files.get(found.file.index()).ok_or_else(|| format!("{} in no file", found.diagnostic.code))?;
                let own = Path::new(file.name()).file_name() == path.file_name();
                let before = &file.text().as_bytes()[..found.diagnostic.span().start.min(file.text().len())];
                // line 0 is no line of the program: the diagnostic is in another file
                let line = if own { before.iter().filter(|byte| **byte == b'\n').count() + 1 } else { 0 };
                placed.push((found.diagnostic.code.to_string(), line));
            }
        }
        Ok(placed)
    }

    /// How the programs differ from what their rows say, one text per program.
    fn differences(&self, programs: &[GeneratedProgram]) -> Vec<String> {
        let waiting = Mutex::new(programs.iter().enumerate());
        let next = || waiting.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).next();
        let difference = |(number, program): (usize, &GeneratedProgram)| match self.diagnostics(&format!("program_{number}.msl"), &program.text) {
            Ok(given) => program.difference(&given.into_iter().map(|(code, _)| code).collect::<Vec<_>>()),
            Err(failure) => Some(format!("{}: {failure}\n{}", program.name, program.text)),
        };
        std::thread::scope(|scope| {
            let workers: Vec<_> = (0..GeneratedPrograms::AT_ONCE).map(|_| scope.spawn(|| std::iter::from_fn(next).filter_map(difference).collect::<Vec<_>>())).collect();
            workers.into_iter().flat_map(|worker| worker.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))).collect()
        })
    }

    /// Checks the programs of a table, those `open` names apart: each of them is in the table and still differs from its row, so a cell the text settles
    /// leaves the list.
    fn hold_but(open: &[OpenCell], programs: Result<Vec<GeneratedProgram>, Vec<String>>) {
        let programs = programs.unwrap_or_else(|faults| panic!("{} rows with no case:\n{}", faults.len(), faults.join("\n")));
        let (waiting, settled): (Vec<_>, Vec<_>) = programs.into_iter().partition(|program| open.iter().any(|cell| cell.program == program.name));
        for cell in open {
            let held: Vec<GeneratedProgram> = waiting.iter().filter(|program| program.name == cell.program).cloned().collect();
            assert!(!held.is_empty(), "the open cell `{}` is no program of the table ({})", cell.program, cell.reason);
            let differing = GeneratedPrograms::new().differences(&held).len();
            assert_eq!(differing, held.len(), "the open cell `{}` does what its row says: take it from the list ({})", cell.program, cell.reason);
        }
        GeneratedPrograms::hold(Ok(settled));
    }

    /// Checks the programs of a table; fails with every fault of the table, or with every program that differs.
    fn hold(programs: Result<Vec<GeneratedProgram>, Vec<String>>) {
        let programs = programs.unwrap_or_else(|faults| panic!("{} rows with no case:\n{}", faults.len(), faults.join("\n")));
        let differences = GeneratedPrograms::new().differences(&programs);
        assert!(differences.is_empty(), "{} of {} programs differ from their rows:\n{}", differences.len(), programs.len(), differences.join("\n"));
    }
}

/// A cell of B.2.1 that two sentences of the specification answer apart, so that no answer of the front end is the wrong one until the text is settled.
struct OpenCell {
    /// The name of its program.
    program: &'static str,
    /// The sentences that disagree.
    reason: &'static str,
}

/// The cells that wait for the text.
const OPEN_CELLS: [OpenCell; 2] = [
    OpenCell {
        program: "row 1, bound of a range index: an expression of stage `param`",
        reason: "row 1 marks the bound `†`, so a param read is structural there; the list of structural positions of §8.1.2 leaves the bound out",
    },
    OpenCell {
        program: "row 22, guard: an `emit`",
        reason: "row 22 admits an `emit` in a guard; §19 rule 10 admits it in a reaction and in `analog` alone, and §13 rule 2 names the guard apart from the reaction body",
    },
];

/// The two tables of Appendix B.
struct GrammarTables;

impl GrammarTables {
    /// The body rows of the section `heading` of Appendix B.
    fn rows(heading: &str) -> Vec<Vec<String>> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec/appendix_b_grammar.md");
        SpecTables::table_rows(&SpecTables::section(&std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())), heading))
    }

    /// The programs of the placement table of these rows.
    fn placement(rows: &[Vec<String>]) -> Result<Vec<GeneratedProgram>, Vec<String>> {
        PlacementTable::of_rows(rows).map_err(|fault| vec![fault])?.programs()
    }
}

#[test]
fn every_position_admits_what_its_row_admits() {
    let rows = GrammarTables::rows("### B.2.1");
    assert_eq!(rows.len(), 24, "the positions of B.2.1");
    GeneratedPrograms::hold_but(&OPEN_CELLS, GrammarTables::placement(&rows));
}

#[test]
fn every_forbidden_form_is_refused_with_its_code() {
    GeneratedPrograms::hold(ForbiddenForms::of_rows(&GrammarTables::rows("### B.3.6")).programs());
}

#[test]
fn a_row_with_no_case_fails_by_name() {
    let planted = |cells: &[&str]| cells.iter().map(|cell| cell.to_string()).collect::<Vec<_>>();
    let mut positions = GrammarTables::rows("### B.2.1");
    positions.push(planted(&["25", "head of a `when`", "`const`", "no", "no", "`E0188`"]));
    assert_eq!(GrammarTables::placement(&positions), Err(vec!["row 25 (`head of a `when``) has no program".to_string()]));
    let mut forms = GrammarTables::rows("### B.3.6");
    forms.push(planted(&["`goto` statements", "`E0900`", "a loop"]));
    assert_eq!(ForbiddenForms::of_rows(&forms).programs(), Err(vec!["the form ``goto` statements` has no program".to_string()]));
}
