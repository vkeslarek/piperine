//! The project commands of the binary (phases 5 and 6): `check`, `build`, `test`, `new`, `clean` and `fmt`, each run as the real `piperine`
//! child process on
//! projects on disk (`examples/rc` and the fixtures under `tests/projects/`). A project that a
//! test changes is copied to a temporary directory first.
//! Every child gets `PIPERINE_CACHE_DIR` set (a shared temporary directory, or one of the
//! test's own); no test sets a variable of its own process.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use super::process::PiperineProcess;
use super::project_directories::{ProjectDirectory, ENTRY};

/// Sources whose formatting `piperine fmt` changes, with the text it must give.
struct FormatterInput;

impl FormatterInput {
    /// `examples/rc/src/lib.msl` with its first member re-spaced and a trailing comment after it,
    /// and the text the formatter gives for it: the member in the printer's layout and the comment
    /// after it, one space before it.
    fn unformatted_lib() -> (String, String) {
        let lib = std::fs::read_to_string(ProjectDirectory::rc().join("src/lib.msl")).expect("the rc library");
        let member = "    r: f64 where r > 0.0;";
        assert!(lib.contains(member), "examples/rc is formatted:\n{lib}");
        (lib.replace(member, "  r:f64   where r>0.0;     // why r > 0"), lib.replace(member, "    r: f64 where r > 0.0; // why r > 0"))
    }

    /// `examples/rc/benches/step.msl` with its last member re-spaced and three blank lines and an
    /// own-line comment after it, and the formatted text: the member in the printer's layout, one
    /// blank line, and the comment at the body's indentation before the closing brace.
    fn unformatted_step() -> (String, String) {
        let step = std::fs::read_to_string(ProjectDirectory::rc().join("benches/step.msl")).expect("the rc bench");
        let member = "    let mon = Monitor(vout);\n";
        assert!(step.contains(member), "examples/rc is formatted:\n{step}");
        (
            step.replace(member, "        let mon = Monitor( vout );\n\n\n\n// the monitor is last\n"),
            step.replace(member, "    let mon = Monitor(vout);\n\n    // the monitor is last\n"),
        )
    }

    /// A copy of `examples/rc` with both sources unformatted and a third, formatted source;
    /// returns the temporary directory, the project and the two formatted texts expected.
    fn unformatted_rc() -> (tempfile::TempDir, PathBuf, String, String) {
        let (tmp, dir) = ProjectDirectory::copy_of(&ProjectDirectory::rc(), "rc");
        let ((lib, lib_formatted), (step, step_formatted)) = (FormatterInput::unformatted_lib(), FormatterInput::unformatted_step());
        std::fs::write(dir.join("src/lib.msl"), lib).expect("a file");
        std::fs::write(dir.join("benches/step.msl"), step).expect("a file");
        std::fs::write(dir.join("src/parts.msl"), "/// A part with nothing in it.\npub module Part() {}\n").expect("a file");
        (tmp, dir, lib_formatted, step_formatted)
    }
}

// ---- check (CLI-14) -------------------------------------------------------------------------

#[test]
fn check_runs_every_stage_and_builds_no_design() {
    // CLI-14 AC 1: parse, type-check and elaborate every run, building no design. The three
    // runs of `broken_benches` fail in three different stages, and all three are reported:
    // a syntax error (E0900, parse), a type error (E0180, typeck) and a `where` clause that is
    // false for a param (E0317, elaborate). The stage lines name each.
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("broken_benches"), &["check"]);
    let err = PiperineProcess::text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    for needle in ["E0900", "syntax.msl:1", "error: parse failed", "E0180", "types.msl:2", "error: typeck failed", "E0317", "values.msl:6", "error: elaborate failed"] {
        assert!(err.contains(needle), "`{needle}` missing from\n{err}");
    }
    // builds no design: a compiler that does not exist and an empty cache, and the good project
    // still checks; the cache stays empty because no design was compiled
    let cache = tempfile::tempdir().expect("tmp");
    let out = PiperineProcess::piperine_with(&ProjectDirectory::rc(), cache.path(), Some("/no/such/rustc"), &["check"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(std::fs::read_dir(cache.path()).expect("a directory").count(), 0, "check wrote into the cache");
}

#[test]
fn a_name_that_resolves_to_nothing_fails_at_resolve_and_not_at_parse() {
    // the source parses: what fails is the resolution of its names
    let directory = tempfile::tempdir().expect("tmp");
    let file = directory.path().join("undeclared.msl");
    std::fs::write(&file, "module Top() { let r = Nothing(); }\n").expect("write");
    let cache = tempfile::tempdir().expect("tmp");
    let out = PiperineProcess::piperine_with(directory.path(), cache.path(), None, &["check", "undeclared.msl"]);
    let err = PiperineProcess::text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains("error: resolve failed") && !err.contains("parse failed"), "{err}");
}

#[test]
fn check_prints_ok_with_the_counts() {
    // CLI-14 AC 2: `ok: <package> (<c> crates, <r> runs)` on standard output, exit 0, nothing
    // on standard error. `rc` is two crates (itself and the embedded `std`) with two runs; `with_dependency` is
    // three (itself, `parts` and `std`) with one run.
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::rc(), &["check"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "ok: rc (2 crates, 2 runs)\n");
    assert_eq!(PiperineProcess::text(&out.stderr), "");
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("with_dependency"), &["check"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "ok: with_dependency (3 crates, 1 runs)\n");
}

#[test]
fn check_renders_every_diagnostic_and_exits_1() {
    // Book claims held here: errors~a1afa480
    // CLI-14 AC 3: every diagnostic of every run, no `ok` line, exit 1. A type error in the
    // bench of a copy of `rc` is seen by both of its runs (`op` and `step` share it) and
    // reported with its code, file and line; the two runs share the source, so it is reported
    // once.
    let (_tmp, dir) = ProjectDirectory::copy_of(&ProjectDirectory::rc(), "rc");
    let bench = dir.join("benches/step.msl");
    let source = std::fs::read_to_string(&bench).expect("the bench");
    std::fs::write(&bench, source.replace("level: f64 = 0.5;", "level: bool = 0.5;")).expect("a write");
    // the line of `level` in the bench (line 5 since `examples/rc` is committed formatted, T49)
    let line = source[..source.find("level: f64 = 0.5;").expect("the bench declares `level`")].lines().count();
    let out = PiperineProcess::piperine_shared(&dir, &["check"]);
    let err = PiperineProcess::text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert_eq!(PiperineProcess::text(&out.stdout), "", "no ok line");
    assert!(err.contains("E0180") && err.contains(&format!("step.msl:{line}:")), "{err}");
    assert_eq!(err.matches("error: typeck failed").count(), 1, "one report for two runs:\n{err}");
    // the broken fixture's three runs print three reports, none dropped
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("broken_benches"), &["check"]);
    assert_eq!(PiperineProcess::text(&out.stdout), "");
    assert_eq!(PiperineProcess::text(&out.stderr).matches("\nerror: ").count() + usize::from(PiperineProcess::text(&out.stderr).starts_with("error: ")), 3, "{}", PiperineProcess::text(&out.stderr));
}

#[test]
fn check_writes_the_host_report_byte_for_byte() {
    // T4/PYH-06.2: `piperine check` writes the host library's one report; the one-error
    // `type_error` fixture is the oracle, so the CLI bytes and `Failure::report` must be equal.
    let project = ProjectDirectory::fixture("type_error");
    let failures = piperine_api::Project::at(&project).expect("the fixture opens").check().expect_err("the fixture has one error");
    assert_eq!(failures.len(), 1, "one error");
    let expected = failures[0].report();
    let out = PiperineProcess::piperine_shared(&project, &["check"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(PiperineProcess::text(&out.stdout), "");
    assert_eq!(PiperineProcess::text(&out.stderr), expected);
}

#[test]
fn check_without_a_run_types_the_whole_package() {
    // GN-08 AC 2 (S3; CLI-14 AC 4 moved): a project with no run is type-checked whole, so the line
    // no longer says type checking needs a run
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("no_run"), &["check"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "ok: no_run (2 crates, 0 runs)\n");
}

#[test]
fn check_takes_a_lone_file() {
    // CLI-14 AC 5: `check <file>.msl` checks that file's crate with the top rule of a session
    // (the one module without ports is the top); a type error in it is exit 1 with E0180
    let tmp = tempfile::tempdir().expect("tmp");
    let good = tmp.path().join("lone.msl");
    std::fs::copy(ProjectDirectory::fixture("two_runs").join("src/lib.msl"), &good).expect("a copy");
    let out = PiperineProcess::piperine_shared(tmp.path(), &["check", "lone.msl"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "ok: lone (2 crates, 0 runs)\n");
    let bad = tmp.path().join("bad.msl");
    std::fs::write(&bad, "module Top() {\n    flag: bool = 1.5;\n}\n").expect("a write");
    let out = PiperineProcess::piperine_shared(tmp.path(), &["check", "bad.msl"]);
    assert_eq!(out.status.code(), Some(1), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "");
    assert!(PiperineProcess::text(&out.stderr).contains("E0180") && PiperineProcess::text(&out.stderr).contains("bad.msl:2"), "{}", PiperineProcess::text(&out.stderr));
}

// ---- build (CLI-15) -------------------------------------------------------------------------

#[test]
fn build_prints_one_line_per_run() {
    // Book claims held here: cli~00319f47
    // CLI-15 AC 1, IR-P2 AC 8: one line per run, in manifest order, `built <name>: compiled | cached`, and never an `interp` line. On an empty
    // cache the first run of `rc` compiles; the second run has the same design (both name the bench's `Step`), so it is found cached.
    let cache = tempfile::tempdir().expect("tmp");
    let out = PiperineProcess::piperine_with(&ProjectDirectory::rc(), cache.path(), None, &["build"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "built op: compiled\nbuilt step: cached\n");
    assert!(PiperineProcess::text(&out.stdout).lines().all(|line| !line.contains("interp")), "no line is an interpreter's");
    // two runs of one design: the first compiles it, the second finds it cached
    let cache = tempfile::tempdir().expect("tmp");
    let out = PiperineProcess::piperine_with(&ProjectDirectory::fixture("two_runs"), cache.path(), None, &["build"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "built first: compiled\nbuilt second: cached\n");
    // a run named on the command line is the only one built
    let cache = tempfile::tempdir().expect("tmp");
    let out = PiperineProcess::piperine_with(&ProjectDirectory::fixture("two_runs"), cache.path(), None, &["build", "second"]);
    assert_eq!(PiperineProcess::text(&out.stdout), "built second: compiled\n");
    // a name that is no run is a usage error
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("two_runs"), &["build", "third"]);
    assert_eq!(out.status.code(), Some(2), "{}", PiperineProcess::text(&out.stderr));
}

#[test]
fn a_second_build_is_cached_and_compiles_nothing() {
    // CLI-15 AC 2: the second build of an unchanged project says `cached` for every Rust run and
    // invokes the compiler for no design. The compiler is a wrapper that logs every argument
    // list and runs the real `rustc`; the first build logs at least one compile (an invocation
    // that makes a library), the second logs none (the version probe that keys the cache is
    // not a design build).
    let cache = tempfile::tempdir().expect("tmp");
    let tools = tempfile::tempdir().expect("tmp");
    let log = tools.path().join("calls.log");
    let wrapper = tools.path().join("rustc-wrapper");
    std::fs::write(&wrapper, format!("#!/bin/sh\necho \"$*\" >> {}\nexec rustc \"$@\"\n", log.display())).expect("a wrapper");
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).expect("executable");
    }
    let compiles = || std::fs::read_to_string(&log).unwrap_or_default().lines().filter(|l| l.contains("--crate-type")).count();
    let wrapper = wrapper.to_str().expect("a path");
    let first = PiperineProcess::piperine_with(&ProjectDirectory::rc(), cache.path(), Some(wrapper), &["build"]);
    assert_eq!(first.status.code(), Some(0), "{}", PiperineProcess::text(&first.stderr));
    assert!(PiperineProcess::text(&first.stdout).contains("compiled"), "{}", PiperineProcess::text(&first.stdout));
    let after_first = compiles();
    assert!(after_first >= 1, "the first build compiled nothing: {}", std::fs::read_to_string(&log).unwrap_or_default());
    let second = PiperineProcess::piperine_with(&ProjectDirectory::rc(), cache.path(), Some(wrapper), &["build"]);
    assert_eq!(second.status.code(), Some(0), "{}", PiperineProcess::text(&second.stderr));
    assert_eq!(PiperineProcess::text(&second.stdout), "built op: cached\nbuilt step: cached\n");
    assert_eq!(compiles(), after_first, "the second build invoked the compiler on a design");
}

#[test]
fn verbose_prints_a_source_path_that_exists() {
    // CLI-15 AC 3: after each compiled or cached line, a line with the path of the generated
    // Rust source, and the file exists (the cached line too)
    let cache = tempfile::tempdir().expect("tmp");
    let out = PiperineProcess::piperine_with(&ProjectDirectory::rc(), cache.path(), None, &["build", "--verbose"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    let stdout = PiperineProcess::text(&out.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 4, "{stdout}");
    assert_eq!(lines[0], "built op: compiled");
    assert_eq!(lines[2], "built step: cached");
    for path in [lines[1], lines[3]] {
        assert!(Path::new(path).is_file(), "`{path}` is not a file");
        assert!(std::fs::read_to_string(path).expect("source").contains("fn "), "`{path}` holds no Rust");
    }
}

#[test]
fn build_goes_on_after_a_failing_run_and_exits_1() {
    // CLI-15 AC 4: the middle run fails its type check; its error is rendered on standard
    // error, the runs before and after it are still built, and the exit code is 1
    let cache = tempfile::tempdir().expect("tmp");
    let out = PiperineProcess::piperine_with(&ProjectDirectory::fixture("one_good_one_bad"), cache.path(), None, &["build"]);
    assert_eq!(out.status.code(), Some(1), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "built good: compiled\nbuilt also_good: cached\n");
    let err = PiperineProcess::text(&out.stderr);
    assert!(err.contains("E0180") && err.contains("bad.msl:2") && err.contains("error: typeck failed"), "{err}");
}

#[test]
fn test_runs_every_run_or_the_named_ones() {
    // Book claims held here: digital~4830dc9c
    // CLI-16 AC 1: every run in manifest order (`good`, `bad`), or only the runs named, in the
    // order named; a name that is no run is a usage error
    let dir = ProjectDirectory::fixture("one_pass_one_fail");
    let all = PiperineProcess::lines_of(&PiperineProcess::piperine_shared(&dir, &["test"]));
    assert!(all[0].starts_with("PASS good ") && all[1].starts_with("FAIL bad "), "{all:?}");
    let named = PiperineProcess::lines_of(&PiperineProcess::piperine_shared(&dir, &["test", "bad", "good"]));
    assert!(named[0].starts_with("FAIL bad ") && named.iter().any(|l| l.starts_with("PASS good ")), "{named:?}");
    assert_eq!(named.last().map(String::as_str), Some("2 runs, 1 passed, 1 failed"));
    let one = PiperineProcess::lines_of(&PiperineProcess::piperine_shared(&dir, &["test", "good"]));
    assert_eq!(one, ["PASS good (1 checks)", "1 runs, 1 passed, 0 failed"]);
    let out = PiperineProcess::piperine_shared(&dir, &["test", "nope"]);
    assert_eq!(out.status.code(), Some(2), "{}", PiperineProcess::text(&out.stderr));
}

#[test]
fn test_prints_pass_with_the_check_count() {
    // CLI-16 AC 2: `PASS <name> (<n> checks)`. In `examples/rc` the `op` run writes no check and
    // `step` writes the one `require` of its monitor. The count includes passing checks the
    // terminal hides: `run step` prints no `checks` line by default (CLI-06 AC 9) and `test`
    // still counts it, so the hiding changes neither the count nor the verdict.
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::rc(), &["test"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "PASS op (0 checks)\nPASS step (1 checks)\n2 runs, 2 passed, 0 failed\n");
    let hidden = PiperineProcess::text(&PiperineProcess::piperine_shared(&ProjectDirectory::rc(), &["run", "step"]).stdout);
    assert!(!hidden.contains(" checks "), "a passing check is hidden on the terminal:\n{hidden}");
    let shown = PiperineProcess::text(&PiperineProcess::piperine_shared(&ProjectDirectory::rc(), &["run", "step", "--all-checks"]).stdout);
    assert_eq!(shown.lines().filter(|l| l.contains(" checks ")).count(), 1, "{shown}");
}

#[test]
fn test_prints_fail_and_the_failing_records() {
    // Book claims held here: cli~9ed0890c
    // CLI-16 AC 3: `FAIL <name> (<k> of <n> checks failed)` then the line of each failing
    // record, and exit 1; the monitor requires `v <= 0.1` at the 0.5 V crossing, which is false
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("failing_require"), &["test"]);
    assert_eq!(out.status.code(), Some(1), "{}", PiperineProcess::text(&out.stderr));
    let lines = PiperineProcess::lines_of(&out);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[0], "FAIL fails (1 of 1 checks failed)");
    assert!(lines[1].starts_with('@') && lines[1].ends_with(" Fails.mon checks kind=\"require\" name=\"under_limit\" pass=false"), "{}", lines[1]);
    assert_eq!(lines[2], "1 runs, 0 passed, 1 failed");
    // of two checks' worth of a run, only the failing record is listed: `bad` of the mixed project
    let mixed = PiperineProcess::lines_of(&PiperineProcess::piperine_shared(&ProjectDirectory::fixture("one_pass_one_fail"), &["test", "bad"]));
    assert_eq!(mixed[0], "FAIL bad (1 of 1 checks failed)");
    assert!(mixed[1].contains("pass=false"), "{mixed:?}");
}

#[test]
fn test_prints_no_table_and_no_other_record() {
    // Book claims held here: cli~3c91ac79
    // CLI-16 AC 4: `rc`'s `step` also writes a `trip` record and a table of `time`, `vin` and
    // `vout`; none reaches standard output, only the verdict and the count
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::rc(), &["test", "step"]);
    assert_eq!(PiperineProcess::text(&out.stdout), "PASS step (1 checks)\n1 runs, 1 passed, 0 failed\n");
    // a failing run lists its failing check and nothing else either
    let out = PiperineProcess::text(&PiperineProcess::piperine_shared(&ProjectDirectory::fixture("failing_require"), &["test"]).stdout);
    assert!(!out.contains("time") && !out.contains(" sim ") && out.matches('@').count() == 1, "{out}");
}

#[test]
fn test_prints_fail_fatal_with_the_message() {
    // Book claims held here: cli~906cefdd
    // HII-15 AC 2: a run whose bench calls `fatal("brownout")` is `FAIL <run> (fatal at <t>: <msg>)` and
    // exit 1; the other run of the project still runs and passes
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("fatal_and_target"), &["test", "brown"]);
    assert_eq!(out.status.code(), Some(1), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "FAIL brown (fatal at 1.000000e-6: brownout)\n1 runs, 0 passed, 1 failed\n");
}

#[test]
fn test_prints_target_margins_after_the_run_line() {
    // Book claims held here: cli~3bb4a4a0, cli~f6eae41a
    // HII-16 AC 1 to 3 (decision X3): `margins` writes `gain` twice (0.5, then -0.25) and `power`
    // twice (2, then 1.5); the last of each is printed in the order of the first, after the
    // PASS line, written as an optimization writes margins; no target counts as a check and the
    // negative margin does not fail the run (the user's ruling, 2026-12-25)
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("fatal_and_target"), &["test", "margins"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(
        PiperineProcess::text(&out.stdout),
        "PASS margins (0 checks)\n  targets: Margins.m.gain = -2.500000e-1, Margins.m.power = 1.500000e0\n1 runs, 1 passed, 0 failed\n"
    );
}

#[test]
fn a_run_that_does_not_complete_is_a_fail() {
    // CLI-16 AC 5: `FAIL <name> (did not run)` on standard output, the error on standard error.
    // `fails_after_emit` meets an infinity in its solve; `type_error` fails before any solve.
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("fails_after_emit"), &["test"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(PiperineProcess::text(&out.stdout), "FAIL grow (did not run)\n1 runs, 0 passed, 1 failed\n");
    assert!(PiperineProcess::text(&out.stderr).contains("contributed a NaN"), "{}", PiperineProcess::text(&out.stderr));
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("type_error"), &["test"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(PiperineProcess::text(&out.stdout), "FAIL main (did not run)\n1 runs, 0 passed, 1 failed\n");
    assert!(PiperineProcess::text(&out.stderr).contains("E0180"), "{}", PiperineProcess::text(&out.stderr));
}

#[test]
fn a_dc_run_of_a_design_with_records_is_refused_never_passed() {
    // CORE-05 AC 3: the records of a `dc` sweep are delivered, one group per point (the name is what the proofs
    // cite: such a run is still never passed over a failing check). `dc_require`'s monitor requires `v(a) <= 0.1` at
    // each time point over a divider: `v(a)` is 0.5 V in the `op` run, and 0, 0.25 and 0.5 V at the sweep's points
    let op = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("dc_require"), &["test", "op"]);
    assert_eq!(PiperineProcess::lines_of(&op)[0], "FAIL op (1 of 1 checks failed)", "{}", PiperineProcess::text(&op.stderr));
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("dc_require"), &["test", "sweep"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(PiperineProcess::lines_of(&out)[0], "FAIL sweep (2 of 3 checks failed)", "{}", PiperineProcess::text(&out.stderr));
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("dc_require"), &["run", "sweep"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    let text = PiperineProcess::text(&out.stdout);
    let failing: Vec<&str> = text.lines().filter(|line| line.contains("at_zero")).collect();
    assert_eq!(failing.len(), 2, "the two points that fail print their records: {text}");
    let stamped = |line: &str| line.split_once(' ').and_then(|(stamp, _)| stamp.strip_prefix('@')).and_then(|stamp| stamp.split_once('=')).is_some_and(|(name, _)| name.ends_with(".dc"));
    assert!(failing.iter().all(|line| stamped(line)), "a record of a sweep is stamped `@<swept param>=<value>`: {failing:?}");
}

#[test]
fn the_last_line_counts_and_the_exit_code_follows() {
    // CLI-16 AC 6: `<r> runs, <p> passed, <f> failed` is the last line; exit 0 when `f` is 0, 1
    // otherwise
    let ok = PiperineProcess::piperine_shared(&ProjectDirectory::rc(), &["test"]);
    assert_eq!(PiperineProcess::lines_of(&ok).last().map(String::as_str), Some("2 runs, 2 passed, 0 failed"));
    assert_eq!(ok.status.code(), Some(0));
    let mixed = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("one_pass_one_fail"), &["test"]);
    assert_eq!(PiperineProcess::lines_of(&mixed).last().map(String::as_str), Some("2 runs, 1 passed, 1 failed"));
    assert_eq!(mixed.status.code(), Some(1));
}

#[test]
fn a_project_without_a_run_passes_with_zero() {
    // CLI-16 AC 7
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("no_run"), &["test"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "0 runs, 0 passed, 0 failed\n");
}

#[test]
fn new_creates_the_four_files_and_says_created() {
    // Book claims held here: cli~bc9ef575
    // CLI-17 AC 1: the directory `<name>` holds `Piperine.toml`, `src/lib.msl`,
    // `benches/step.msl` and `.gitignore`, and `created <name>` is printed
    let tmp = tempfile::tempdir().expect("tmp");
    let out = PiperineProcess::piperine_shared(tmp.path(), &["new", "demo"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "created demo\n");
    let paths: Vec<String> = ProjectDirectory::files_under(&tmp.path().join("demo")).into_iter().map(|(p, _)| p).collect();
    assert_eq!(paths, [".gitignore", "Piperine.toml", "benches/step.msl", "src/lib.msl"]);
}

#[test]
fn new_writes_the_rc_example_under_the_new_name() {
    // CLI-17 AC 2: the files of `examples/rc` with the package name replaced by `<name>`
    // (the manifest's `name` and the bench's `use`); every other byte is the example's, and a
    // project named `rc` is the example itself
    let tmp = tempfile::tempdir().expect("tmp");
    assert_eq!(PiperineProcess::piperine_shared(tmp.path(), &["new", "filter"]).status.code(), Some(0));
    let want: Vec<(String, String)> = ProjectDirectory::files_under(&ProjectDirectory::rc())
        .into_iter()
        .map(|(path, text)| {
            let text = text.replace("name = \"rc\"", "name = \"filter\"").replace("use rc::", "use filter::");
            (path, text)
        })
        .collect();
    assert_eq!(ProjectDirectory::files_under(&tmp.path().join("filter")), want);
    assert_eq!(PiperineProcess::piperine_shared(tmp.path(), &["new", "rc"]).status.code(), Some(0));
    assert_eq!(ProjectDirectory::files_under(&tmp.path().join("rc")), ProjectDirectory::files_under(&ProjectDirectory::rc()));
}

#[test]
fn new_refuses_an_existing_directory() {
    // CLI-17 AC 3: nothing is written and the exit code is 1; what was there is untouched
    let tmp = tempfile::tempdir().expect("tmp");
    let dir = tmp.path().join("demo");
    std::fs::create_dir(&dir).expect("a directory");
    std::fs::write(dir.join("mine.txt"), "keep").expect("a file");
    let out = PiperineProcess::piperine_shared(tmp.path(), &["new", "demo"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(PiperineProcess::text(&out.stdout), "");
    assert!(PiperineProcess::text(&out.stderr).contains("`demo` already exists"), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(ProjectDirectory::files_under(&dir), [("mine.txt".to_string(), "keep".to_string())]);
}

#[test]
fn new_refuses_a_name_the_manifest_rule_forbids() {
    // CLI-17 AC 4: a hyphen, a leading digit, a keyword and `std` are no package names; each
    // writes nothing, exits 1 and states the rule
    let tmp = tempfile::tempdir().expect("tmp");
    for name in ["my-filter", "1filter", "module", "std", "a/b"] {
        let out = PiperineProcess::piperine_shared(tmp.path(), &["new", name]);
        assert_eq!(out.status.code(), Some(1), "{name}: {}", PiperineProcess::text(&out.stderr));
        assert_eq!(PiperineProcess::text(&out.stdout), "", "{name}");
        assert!(PiperineProcess::text(&out.stderr).contains(&format!("`{name}` is not a package name")) && PiperineProcess::text(&out.stderr).contains("one identifier"), "{name}: {}", PiperineProcess::text(&out.stderr));
    }
    assert_eq!(std::fs::read_dir(tmp.path()).expect("a directory").count(), 0, "a refused name wrote something");
}

#[test]
fn a_new_project_checks_runs_and_tests() {
    // CLI-17 AC 5: in a project `new` created, `check`, `run step` and `test` each exit 0
    let tmp = tempfile::tempdir().expect("tmp");
    assert_eq!(PiperineProcess::piperine_shared(tmp.path(), &["new", "demo"]).status.code(), Some(0));
    let dir = tmp.path().join("demo");
    for args in [&["check"][..], &["run", "step"], &["test"]] {
        let out = PiperineProcess::piperine_shared(&dir, args);
        assert_eq!(out.status.code(), Some(0), "{args:?}: {}", PiperineProcess::text(&out.stderr));
    }
    assert_eq!(PiperineProcess::text(&PiperineProcess::piperine_shared(&dir, &["check"]).stdout), "ok: demo (2 crates, 2 runs)\n");
}

#[test]
fn new_without_a_name_exits_2() {
    // CLI-01 AC 7: `new` takes one required name; none is a usage error
    let tmp = tempfile::tempdir().expect("tmp");
    let out = PiperineProcess::piperine_shared(tmp.path(), &["new"]);
    assert_eq!(out.status.code(), Some(2), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(std::fs::read_dir(tmp.path()).expect("a directory").count(), 0);
}

#[test]
fn clean_removes_the_target_directory() {
    // Book claims held here: cli~8ba7a6de
    // CLI-18 AC 1: `<project>/target` is removed and `removed target` is printed; the cache,
    // which `--cache` was not given for, is still there
    let (_tmp, dir, cache) = ProjectDirectory::project_with_target();
    let out = PiperineProcess::piperine_with(&dir, &cache, None, &["clean"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "removed target\n");
    assert!(!dir.join("target").exists());
    assert!(cache.join(ENTRY).join("design.so").is_file(), "the cache is removed only with --cache");
    // run from a subdirectory: the nearest `Piperine.toml` upward is the project
    std::fs::create_dir_all(dir.join("target")).expect("a target");
    let out = PiperineProcess::piperine_with(&dir.join("src"), &cache, None, &["clean"]);
    assert_eq!(PiperineProcess::text(&out.stdout), "removed target\n");
    assert!(!dir.join("target").exists());
}

#[test]
fn clean_cache_removes_the_compiled_cache() {
    // CLI-18 AC 2: `--cache` also removes the cache directory the settings name and says so on
    // standard error. The Independent Test: build, `clean --cache`, build prints `compiled`
    // again (a cached build prints `cached`).
    let (_tmp, dir, cache) = ProjectDirectory::project_with_target();
    let out = PiperineProcess::piperine_with(&dir, &cache, None, &["clean", "--cache"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "removed target\n");
    assert!(PiperineProcess::text(&out.stderr).contains(&cache.display().to_string()), "{}", PiperineProcess::text(&out.stderr));
    assert!(!cache.exists() && !dir.join("target").exists());
    let first = PiperineProcess::piperine_with(&dir, &cache, None, &["build", "step"]);
    assert_eq!(PiperineProcess::text(&first.stdout), "built step: compiled\n", "{}", PiperineProcess::text(&first.stderr));
    let again = PiperineProcess::piperine_with(&dir, &cache, None, &["build", "step"]);
    assert_eq!(PiperineProcess::text(&again.stdout), "built step: cached\n");
    assert_eq!(PiperineProcess::piperine_with(&dir, &cache, None, &["clean", "--cache"]).status.code(), Some(0));
    let third = PiperineProcess::piperine_with(&dir, &cache, None, &["build", "step"]);
    assert_eq!(PiperineProcess::text(&third.stdout), "built step: compiled\n", "{}", PiperineProcess::text(&third.stderr));
}

#[test]
fn clean_with_nothing_to_remove_exits_0() {
    // CLI-18 AC 3: no `target`, no cache directory: `nothing to remove` and exit 0, twice
    let (tmp, dir) = ProjectDirectory::copy_of(&ProjectDirectory::rc(), "rc");
    let cache = tmp.path().join("no_cache_here");
    for _ in 0..2 {
        let out = PiperineProcess::piperine_with(&dir, &cache, None, &["clean", "--cache"]);
        assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
        assert_eq!(PiperineProcess::text(&out.stdout), "nothing to remove\n");
        assert_eq!(PiperineProcess::text(&out.stderr), "");
    }
}

#[test]
fn clean_touches_nothing_else() {
    // CLI-18 AC 4: with `--cache` the project's sources and manifest, a file next to `target`,
    // a sibling of the cache directory and a file next to the project are all still there
    let (tmp, dir, cache) = ProjectDirectory::project_with_target();
    std::fs::write(dir.join("target_notes.txt"), "mine").expect("a file");
    std::fs::write(tmp.path().join("cache_sibling.txt"), "mine").expect("a file");
    std::fs::create_dir_all(tmp.path().join("other")).expect("a directory");
    std::fs::write(tmp.path().join("other/keep.txt"), "mine").expect("a file");
    let before: Vec<(String, String)> = ProjectDirectory::files_under(tmp.path()).into_iter().filter(|(p, _)| !p.starts_with("rc/target/") && !p.starts_with("cache/")).collect();
    let out = PiperineProcess::piperine_with(&dir, &cache, None, &["clean", "--cache"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(ProjectDirectory::files_under(tmp.path()), before);
}

#[test]
fn clean_cache_refuses_a_directory_it_does_not_own() {
    // CLI-18 AC 5 (verification F3): `PIPERINE_CACHE_DIR=. piperine clean --cache` in a project
    // removed the project. A cache directory that is or holds the project, the working directory
    // or the home directory, or that holds no `rust/` of the transpiler, is refused: nothing is
    // removed, exit 1, the reason on standard error. Every case runs in a temporary copy.
    let (tmp, dir, cache) = ProjectDirectory::project_with_target();
    let everything = ProjectDirectory::files_under(tmp.path());
    let refused = |out: &Output, why: &str| {
        assert_eq!(out.status.code(), Some(1), "{why}: {}", PiperineProcess::text(&out.stderr));
        assert_eq!(PiperineProcess::text(&out.stdout), "", "{why}");
        assert!(PiperineProcess::text(&out.stderr).contains("refused"), "{why}: {}", PiperineProcess::text(&out.stderr));
    };
    // the verifier's repro: the cache is the project itself, given relative
    refused(&PiperineProcess::piperine_with(&dir, Path::new("."), None, &["clean", "--cache"]), "the project");
    // the cache holds the project (its parent), and the cache is the working directory
    refused(&PiperineProcess::piperine_with(&dir, tmp.path(), None, &["clean", "--cache"]), "a parent of the project");
    refused(&PiperineProcess::piperine_with(&dir.join("src"), &dir.join("src"), None, &["clean", "--cache"]), "the working directory");
    // the cache is the home directory
    let home = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_piperine"))).args(["clean", "--cache"]).current_dir(&dir).env("HOME", &cache).env("PIPERINE_CACHE_DIR", &cache).output().expect("run piperine");
    refused(&home, "the home directory");
    // a directory with no `rust/` of the transpiler is no cache of compiled designs
    let foreign = tmp.path().join("foreign");
    std::fs::create_dir_all(&foreign).expect("a directory");
    std::fs::write(foreign.join("notes.txt"), "mine").expect("a file");
    refused(&PiperineProcess::piperine_with(&dir, &foreign, None, &["clean", "--cache"]), "no rust/");
    let mut expected = everything.clone();
    expected.push(("foreign/notes.txt".into(), "mine".into()));
    expected.sort();
    assert_eq!(ProjectDirectory::files_under(tmp.path()), expected, "a refused clean removes nothing, `target` included");
    // inside a real cache only what the layout writes goes: a file of the user's stays
    std::fs::write(cache.join("mine.txt"), "mine").expect("a file");
    std::fs::write(cache.join("rust/mine.txt"), "mine").expect("a file");
    let out = PiperineProcess::piperine_with(&dir, &cache, None, &["clean", "--cache"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert!(!cache.join(ENTRY).exists(), "the entry is removed");
    assert!(cache.join("mine.txt").is_file() && cache.join("rust/mine.txt").is_file(), "a file the layout does not write stays");
}

#[test]
fn fmt_rewrites_what_differs_and_names_it() {
    // Book claims held here: cli~e088bcbe
    // CLI-24 AC 1: every `.msl` under `src/` and `benches/` that differs is rewritten in place
    // and named by its project-relative path; a formatted one is not touched
    let (_tmp, dir, lib, step) = FormatterInput::unformatted_rc();
    let parts = dir.join("src/parts.msl");
    let parts_time = std::fs::metadata(&parts).and_then(|m| m.modified()).expect("a modification time");
    let out = PiperineProcess::piperine_shared(&dir, &["fmt"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "formatted src/lib.msl\nformatted benches/step.msl\n");
    assert_eq!(ProjectDirectory::read(&dir.join("src/lib.msl")), lib);
    assert_eq!(ProjectDirectory::read(&dir.join("benches/step.msl")), step);
    assert!(ProjectDirectory::read(&dir.join("src/lib.msl")).contains("; // why r > 0\n"), "the comment is read back");
    assert_eq!(std::fs::metadata(&parts).and_then(|m| m.modified()).expect("a modification time"), parts_time, "the formatted file is not rewritten");
    // the temporary file of the rename does not stay behind
    let names: Vec<String> = ProjectDirectory::files_under(&dir).into_iter().map(|(p, _)| p).filter(|p| p.contains(".tmp")).collect();
    assert!(names.is_empty(), "{names:?}");
}

#[test]
fn fmt_takes_files() {
    // CLI-24 AC 2: the files named, and only those
    let (_tmp, dir, _, step) = FormatterInput::unformatted_rc();
    let lib_before = ProjectDirectory::read(&dir.join("src/lib.msl"));
    let out = PiperineProcess::piperine_shared(&dir, &["fmt", "benches/step.msl"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "formatted benches/step.msl\n");
    assert_eq!(ProjectDirectory::read(&dir.join("benches/step.msl")), step);
    assert_eq!(ProjectDirectory::read(&dir.join("src/lib.msl")), lib_before);
}

#[test]
fn fmt_check_writes_nothing_and_exits_1_on_a_difference() {
    // Book claims held here: cli~41e380a0
    // CLI-24 AC 3: `would format <path>` for each file that differs, no byte changed, exit 1
    let (_tmp, dir, _, _) = FormatterInput::unformatted_rc();
    let before = ProjectDirectory::files_under(&dir);
    let out = PiperineProcess::piperine_shared(&dir, &["fmt", "--check"]);
    assert_eq!(out.status.code(), Some(1), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "would format src/lib.msl\nwould format benches/step.msl\n");
    assert_eq!(ProjectDirectory::files_under(&dir), before);
}

#[test]
fn fmt_skips_a_file_that_does_not_parse_and_exits_1() {
    // CLI-24 AC 4: the broken file's diagnostics on standard error, the file untouched, the
    // others formatted, exit 1
    let (_tmp, dir, lib, _) = FormatterInput::unformatted_rc();
    let broken = format!("{}module Broken( {{\n", ProjectDirectory::read(&dir.join("benches/step.msl")));
    std::fs::write(dir.join("benches/step.msl"), &broken).expect("a file");
    let out = PiperineProcess::piperine_shared(&dir, &["fmt"]);
    assert_eq!(out.status.code(), Some(1), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(ProjectDirectory::read(&dir.join("benches/step.msl")), broken, "the broken file is byte-equal");
    assert_eq!(ProjectDirectory::read(&dir.join("src/lib.msl")), lib);
    assert_eq!(PiperineProcess::text(&out.stdout), "formatted src/lib.msl\n");
    let err = PiperineProcess::text(&out.stderr);
    assert!(err.contains("benches/step.msl:") && err.contains("module Broken( {"), "the diagnostic with its file and excerpt:\n{err}");
    assert!(err.contains("error: benches/step.msl is left as it is"), "{err}");
}

#[test]
fn fmt_on_formatted_files_is_silent() {
    // CLI-24 AC 5: a second `fmt` finds every file formatted: nothing printed, exit 0
    let (_tmp, dir, _, _) = FormatterInput::unformatted_rc();
    assert_eq!(PiperineProcess::piperine_shared(&dir, &["fmt"]).status.code(), Some(0));
    let before = ProjectDirectory::files_under(&dir);
    let out = PiperineProcess::piperine_shared(&dir, &["fmt"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!((PiperineProcess::text(&out.stdout), PiperineProcess::text(&out.stderr)), (String::new(), String::new()));
    assert_eq!(ProjectDirectory::files_under(&dir), before);
}

#[test]
fn fmt_check_passes_on_the_rc_example_and_on_a_new_project() {
    // CLI-24 AC 6: `examples/rc` (a byte-equal copy) and a project `new` created are formatted
    let (tmp, dir) = ProjectDirectory::copy_of(&ProjectDirectory::rc(), "rc");
    assert_eq!(ProjectDirectory::files_under(&dir), ProjectDirectory::files_under(&ProjectDirectory::rc()));
    let out = PiperineProcess::piperine_shared(&dir, &["fmt", "--check"]);
    assert_eq!(out.status.code(), Some(0), "{}{}", PiperineProcess::text(&out.stdout), PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "");
    assert_eq!(PiperineProcess::piperine_shared(tmp.path(), &["new", "demo"]).status.code(), Some(0));
    let out = PiperineProcess::piperine_shared(&tmp.path().join("demo"), &["fmt", "--check"]);
    assert_eq!(out.status.code(), Some(0), "{}{}", PiperineProcess::text(&out.stdout), PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "");
}

/// The repository the CLI's own files are checked in.
struct Repository;

impl Repository {
    /// The repository root, two levels above this crate.
    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }
}

#[test]
fn fmt_check_passes_on_every_standard_library_file() {
    // PI-11 AC 2: `piperine fmt --check` names every file of `crates/piperine-language/std/` and exits 0
    // with no output, the standard library being in the formatter's form
    let std = Repository::root().join("crates/piperine-language/std");
    let mut files: Vec<String> = std::fs::read_dir(&std).expect("the std directory").map(|entry| entry.expect("an entry").path().to_string_lossy().into_owned()).filter(|path| path.ends_with(".msl")).collect();
    files.sort();
    assert!(files.len() >= 10, "the standard library holds its files: {files:?}");
    let mut args = vec!["fmt", "--check"];
    args.extend(files.iter().map(String::as_str));
    let out = PiperineProcess::piperine_shared(&std, &args);
    assert_eq!(out.status.code(), Some(0), "{}{}", PiperineProcess::text(&out.stdout), PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "");
}

#[test]
fn fmt_check_passes_in_examples_buck() {
    // PI-11 AC 2: `piperine fmt --check` in `examples/buck` exits 0 with no output
    let out = PiperineProcess::piperine_shared(&Repository::root().join("examples/buck"), &["fmt", "--check"]);
    assert_eq!(out.status.code(), Some(0), "{}{}", PiperineProcess::text(&out.stdout), PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "");
}

#[test]
fn test_prints_fail_with_the_fatal_message() {
    // FIX-02 AC 3: a run that called `fatal("boom")` at 2 us is `FAIL <name>` with the record's
    // message and time, and the exit code is 1
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("fatal_run"), &["test"]);
    assert_eq!(out.status.code(), Some(1), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "FAIL fatal (fatal at 2.000000e-6: boom)\n1 runs, 0 passed, 1 failed\n");
}

#[test]
fn test_passes_a_run_ended_by_finish() {
    // FIX-02 AC 4: `finish()` at 2 us after one passing check is `PASS <name> (1 checks)`
    let out = PiperineProcess::piperine_shared(&ProjectDirectory::fixture("finish_run"), &["test"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), "PASS finish (1 checks)\n1 runs, 1 passed, 0 failed\n");
}

/// What a failed command printed on standard error.
struct Stderr;

impl Stderr {
    /// The code lines of a failed command's standard error, one per diagnostic.
    fn code_lines(out: &Output) -> Vec<String> {
        PiperineProcess::text(&out.stderr).lines().filter(|l| l.len() == 5 && l.starts_with(['E', 'P'])).map(str::to_string).collect()
    }
}

#[test]
fn check_reports_one_error_per_unreached_item_kind() {
    // GN-08 AC 1, 2: a library with no `[run]` and a variant with one; the `fn`, the module, the
    // behavior block, the `const` and the `impl` function each fail with the code they have when
    // reached (`E0180`), and nothing reaches any of them
    for name in ["unreached_errors", "unreached_errors_run"] {
        let out = PiperineProcess::piperine_shared(&ProjectDirectory::fixture(name), &["check"]);
        assert_eq!(out.status.code(), Some(1), "{name}: {}", PiperineProcess::text(&out.stderr));
        assert_eq!(PiperineProcess::text(&out.stdout), "", "{name}");
        assert_eq!(Stderr::code_lines(&out), ["E0180"; 5], "{name}: one diagnostic per item kind: {}", PiperineProcess::text(&out.stderr));
    }
}

#[test]
fn build_and_run_fail_with_the_check_diagnostic() {
    // GN-09 AC 1: `build` and `run` fail with the diagnostics `check` prints, text and all
    let fixture = ProjectDirectory::fixture("unreached_errors_run");
    let checked = PiperineProcess::piperine_shared(&fixture, &["check"]);
    assert_eq!(Stderr::code_lines(&checked), ["E0180"; 5]);
    for command in ["build", "run"] {
        let out = PiperineProcess::piperine_shared(&fixture, &[command, "main"]);
        assert_eq!(out.status.code(), Some(1), "{command}: {}", PiperineProcess::text(&out.stderr));
        assert_eq!(PiperineProcess::text(&out.stderr), PiperineProcess::text(&checked.stderr), "{command} prints what check prints");
    }
}
