//! The walk of a matrix in processes of its own: what a process tells is read back as it was written, a process that breaks
//! costs its case and no other, a program that walks nothing is not started forever, and the twins of a matrix share one text.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use piperine_parity::spice::case_report::CaseReport;
use piperine_parity::spice::matrix::Matrix;
use piperine_parity::spice::matrix_walk::{MatrixWalk, WalkedMatrix};
use piperine_parity::spice::shared_twin::SharedTwin;

/// The matrix `scaffold/analyses`, walked by a shell script in the place of `walk_matrix`.
struct ScriptedWalk;

impl ScriptedWalk {
    /// The directory of the matrix.
    fn directory() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice/scaffold/analyses")
    }

    /// The cases of the matrix.
    fn cases() -> Vec<String> {
        Matrix::read(&Self::directory()).expect("the matrix").cases().into_iter().map(String::from).collect()
    }

    /// The walk by a script that runs `on_case` for each case it is given, the case in `$case`.
    fn walk(on_case: &str) -> WalkedMatrix {
        let scratch = tempfile::tempdir().expect("a scratch directory");
        let program = scratch.path().join("walk");
        std::fs::write(&program, format!("#!/bin/sh\nshift 2\nfor case in \"$@\"; do\n{on_case}\ndone\n")).expect("write the script");
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("the script runs");
        MatrixWalk::new(&program, "scaffold/analyses", &Self::directory()).expect("the matrix is complete").walk()
    }

    /// The names of the reports of `walked`, sorted.
    fn names(walked: &WalkedMatrix) -> Vec<String> {
        let mut names: Vec<String> = walked.reports().iter().map(|report| report.case.clone()).collect();
        names.sort();
        names
    }

    /// The cases of the matrix, sorted.
    fn sorted_cases() -> Vec<String> {
        let mut cases = Self::cases();
        cases.sort();
        cases
    }
}

#[test]
fn a_report_is_read_back_as_it_was_written() {
    let passed = CaseReport { case: "output".to_string(), cells: 2, comparisons: 34, seconds: 1.5, peak_kibibytes: 2048, failure: None };
    let failed = CaseReport { case: "transfer".to_string(), cells: 0, comparisons: 0, seconds: 0.5, peak_kibibytes: 4096, failure: Some("v(out) at 1:\nwanted 1, found 2".to_string()) };
    let output = format!("{}\n{}\n{}\n{}\n{}\n", CaseReport::started("output"), passed.lines(), CaseReport::started("transfer"), failed.lines(), CaseReport::started("noise"));
    assert_eq!(CaseReport::read(&output), (vec![passed, failed], Some("noise".to_string())));
}

#[test]
fn the_lines_of_a_case_are_written_out_when_it_ends_not_when_the_walk_does() {
    // the first case the script walks is ended only when the walk has written its line out: the script waits for the mark the
    // echo leaves, and fails the case when none comes
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let mark = scratch.path().join("echoed");
    let program = scratch.path().join("walk");
    let mark_path = mark.display();
    let script = format!("#!/bin/sh\nshift 2\nfirst=$1\necho \"passed $first cells=1 comparisons=3 seconds=0.1 peak_kibibytes=7\"\nshift\nfor wait in $(seq 100); do [ -e {mark_path} ] && break; sleep 0.1; done\n[ -e {mark_path} ] || exit 1\nfor case in \"$@\"; do echo \"passed $case cells=1 comparisons=3 seconds=0.1 peak_kibibytes=7\"; done\n");
    std::fs::write(&program, script).expect("write the script");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("the script runs");
    let walk = MatrixWalk::new(&program, "scaffold/analyses", &ScriptedWalk::directory()).expect("the matrix is complete");
    let written = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = written.clone();
    let walked = walk
        .echoing_to(move |line| {
            std::fs::write(&mark, "").expect("leave the mark");
            kept.lock().expect("the lines").push(line.to_string());
        })
        .walk();
    assert!(walked.reports().iter().all(|report| report.failure.is_none()), "{:?}", walked.reports());
    let written = written.lock().expect("the lines");
    assert_eq!(written.len(), ScriptedWalk::cases().len(), "{written:?}");
    assert!(written.iter().all(|line| line.starts_with("scaffold/analyses/passed ")), "{written:?}");
}

#[test]
fn a_process_that_breaks_fails_its_case_and_the_cases_after_it_are_walked() {
    let walked = ScriptedWalk::walk("echo \"started $case\"\nif [ \"$case\" = ac ]; then echo broken >&2; kill -SEGV $$; fi\necho \"passed $case cells=1 comparisons=3 seconds=0.1 peak_kibibytes=7\"");
    assert_eq!(ScriptedWalk::names(&walked), ScriptedWalk::sorted_cases(), "every case has one report");
    let failed: Vec<&CaseReport> = walked.reports().iter().filter(|report| report.failure.is_some()).collect();
    assert_eq!(failed.iter().map(|report| report.case.as_str()).collect::<Vec<_>>(), ["ac"]);
    let message = walked.totals().expect_err("a walk with a failure has no totals");
    assert!(message.contains("failed ac") && message.contains("broken") && message.contains("signal"), "{message}");
}

#[test]
fn a_walk_without_a_failure_adds_the_cells_and_the_comparisons_of_every_part() {
    let walked = ScriptedWalk::walk("echo \"started $case\"\necho \"passed $case cells=1 comparisons=3 seconds=0.1 peak_kibibytes=7\"");
    let cases = ScriptedWalk::cases().len();
    assert_eq!(walked.totals(), Ok((cases, 3 * cases)));
    assert!(walked.peak_kibibytes() >= 7);
}

#[test]
fn a_program_that_walks_nothing_fails_every_case() {
    let walked = ScriptedWalk::walk("echo refused >&2\nexit 2");
    assert_eq!(ScriptedWalk::names(&walked), ScriptedWalk::sorted_cases());
    assert!(walked.reports().iter().all(|report| report.failure.as_ref().is_some_and(|failure| failure.contains("refused"))), "{:?}", walked.reports());
}

#[test]
fn a_case_no_cell_has_is_no_part_of_a_walk() {
    let walk = || MatrixWalk::new(Path::new("walk"), "scaffold/analyses", &ScriptedWalk::directory()).expect("the matrix is complete");
    for refused in [walk().without(&["nowhere"]).err(), walk().only("nowhere").err()] {
        assert_eq!(refused.as_deref(), Some("no cell of scaffold/analyses has the case `nowhere`"));
    }
}

#[test]
fn two_twins_that_differ_in_name_and_length_have_one_text() {
    let short = SharedTwin::text("//! Twin of `a.cir`.\nmod devices;\n\n/// The twin.\nmodule Short() {\n    let r1 = Load(a);\n}\n").expect("a twin");
    let long = SharedTwin::text("//! Twin of `b.cir`.\n//! It says more.\nmod devices;\n\n/// The twin,\n/// at length.\nmodule Longer() {\n    let r1 = Load(a);\n}\n").expect("a twin");
    let start = |text: &str| text.lines().position(|line| line.starts_with("/// The twin"));
    assert_eq!(start(&short), Some(SharedTwin::LINES_BEFORE_THE_MODULE));
    assert_eq!(start(&long), start(&short));
    let module = |text: &str| text.lines().skip_while(|line| !line.starts_with("module")).map(str::to_string).collect::<Vec<String>>();
    assert_eq!(module(&short), module(&long));
    assert_eq!(module(&short)[0], "module Twin() {");
}

#[test]
fn a_text_without_one_module_without_ports_is_no_twin() {
    for text in ["use std::spice::passive::Resistor;\n", "module A() {\n}\nmodule B() {\n}\n"] {
        assert!(SharedTwin::text(text).is_err(), "{text}");
    }
    let late = format!("{}module A() {{\n}}\n", "\n".repeat(SharedTwin::LINES_BEFORE_THE_MODULE + 1));
    assert!(SharedTwin::text(&late).is_err());
}
