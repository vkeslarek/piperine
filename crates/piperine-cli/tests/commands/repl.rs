//! `piperine repl` through the binary, its standard input a pipe: sessions on a copy of `examples/rc`, a source of 1 V
//! into 1 kOhm and 1 nF, so `vout` is `1 - exp(-t/tau)` with `tau` 1 us, and the run `step` prints every 1 us to 5 us.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use piperine_parity::compile_cache::CompileCache;

use super::process::PiperineProcess;
use super::project_directories::ProjectDirectory;

/// A `piperine repl` fed its lines through a pipe.
struct PipedShell;

impl PipedShell {
    /// `piperine <args>` in `dir`, `input` piped into its standard input.
    fn piped(dir: &Path, args: &[&str], input: &str) -> Output {
        let mut child = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_piperine")))
            .args(args)
            .current_dir(dir)
            .env("PIPERINE_CACHE_DIR", CompileCache::shared().path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("piperine starts");
        // a shell that ended before it read closes the pipe: what it printed and its exit code say why
        let _ = child.stdin.take().expect("a pipe").write_all(input.as_bytes());
        child.wait_with_output().expect("piperine ends")
    }

    /// `piperine repl` on a fresh copy of `examples/rc`.
    fn on_rc(input: &str) -> Output {
        let dir = ProjectDirectory::rc_copy();
        PipedShell::piped(dir.path(), &["repl"], input)
    }
}

/// The tables and values of a standard output.
struct ShellOutput;

impl ShellOutput {
    /// The rows of each transient table of `out`, as (time, `vout`): the lines after each line of column names.
    fn tables(out: &str) -> Vec<Vec<(f64, f64)>> {
        let mut tables: Vec<Vec<(f64, f64)>> = Vec::new();
        for line in out.lines() {
            let cells = PiperineProcess::cells(line);
            if cells == ["time", "Step.vin", "Step.vout"] {
                tables.push(Vec::new());
            } else if let ([time, _, vout], Some(table)) = (cells.as_slice(), tables.last_mut())
                && let (Ok(time), Ok(vout)) = (time.parse(), vout.parse())
            {
                table.push((time, vout));
            }
        }
        tables
    }

    /// The value of the line `<path> = <value>`.
    fn value(out: &str, path: &str) -> f64 {
        let prefix = format!("{path} = ");
        let line = out.lines().find_map(|line| line.strip_prefix(prefix.as_str()));
        line.unwrap_or_else(|| panic!("no `{path} =` line in\n{out}")).parse().expect("a number")
    }

    /// Checks `rows` against the step response of time constant `tau`, the times being `times` microseconds.
    fn is_step_response(rows: &[(f64, f64)], times: &[u32], tau: f64) {
        assert_eq!(rows.len(), times.len(), "{rows:?}");
        for ((time, vout), micros) in rows.iter().zip(times) {
            let expected_time = f64::from(*micros) * 1e-6;
            assert!((time - expected_time).abs() <= 1e-12, "the time of {rows:?}");
            // the parity contract's 1e-3, on a swing of 1 V
            assert!((vout - (1.0 - (-expected_time / tau).exp())).abs() <= 1e-3, "vout at {expected_time}: {vout}");
        }
    }
}

#[test]
fn open_run_print_quit_prints_the_header_the_table_and_the_value() {
    let out = PiperineProcess::stdout_of(&PipedShell::on_rc("open step\nrun\nprint vout\nquit\n"));
    let lines: Vec<&str> = out.lines().collect();
    // the header, the record of the crossing (the passing check is hidden), the column names, six rows, the value
    assert_eq!(lines.len(), 10, "{out}");
    assert_eq!(lines[0], "run step: transient, top Step");
    assert!(lines[1].starts_with('@') && lines[1].contains(" Step.mon trip v="), "{out}");
    assert_eq!(PiperineProcess::cells(lines[2]), ["time", "Step.vin", "Step.vout"]);
    ShellOutput::is_step_response(&ShellOutput::tables(&out)[0], &[0, 1, 2, 3, 4, 5], 1e-6);
    let vout = ShellOutput::value(lines[9], "vout");
    assert!((vout - (1.0 - (-5.0_f64).exp())).abs() <= 1e-3, "{vout}");
}

#[test]
fn a_run_named_on_the_command_line_is_opened_first() {
    let dir = ProjectDirectory::rc_copy();
    let out = PiperineProcess::stdout_of(&PipedShell::piped(dir.path(), &["repl", "step"], "run\n"));
    assert_eq!(out.lines().next(), Some("run step: transient, top Step"), "{out}");
    ShellOutput::is_step_response(&ShellOutput::tables(&out)[0], &[0, 1, 2, 3, 4, 5], 1e-6);
}

#[test]
fn set_before_run_changes_the_result() {
    // 2 kOhm doubles the time constant; written as an integer and as a real
    for written in ["2000", "2e3"] {
        let input = format!("open step\nset r1.r={written}\nprint r1.r\nrun\n");
        let out = PiperineProcess::stdout_of(&PipedShell::on_rc(&input));
        assert_eq!(ShellOutput::value(&out, "r1.r"), 2000.0, "{out}");
        ShellOutput::is_step_response(&ShellOutput::tables(&out)[0], &[0, 1, 2, 3, 4, 5], 2e-6);
    }
}

#[test]
fn continue_prints_only_the_new_rows() {
    let out = PiperineProcess::stdout_of(&PipedShell::on_rc("open step\nrun\ncontinue 7e-6\n"));
    let tables = ShellOutput::tables(&out);
    assert_eq!(tables.len(), 2, "{out}");
    ShellOutput::is_step_response(&tables[0], &[0, 1, 2, 3, 4, 5], 1e-6);
    ShellOutput::is_step_response(&tables[1], &[6, 7], 1e-6);
}

#[test]
fn run_twice_is_refused_by_the_library_and_the_shell_goes_on() {
    let out = PipedShell::on_rc("open step\nrun\nrun\nprint vout\n");
    let err = PiperineProcess::text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains("P0012") && err.contains("it has already run to its stop"), "{err}");
    let stdout = PiperineProcess::text(&out.stdout);
    assert_eq!(ShellOutput::tables(&stdout).len(), 1, "{stdout}");
    assert!(ShellOutput::value(&stdout, "vout") > 0.99, "{stdout}");
}

#[test]
fn a_failed_line_makes_the_exit_code_1() {
    let out = PipedShell::on_rc("bogus\nopen step\ncontinue 7e-6\nset r1.r=-1\nprint r1.r\nprint out\nopen nothing\nprint r1.r\nquit\n");
    let err = PiperineProcess::text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    for said in ["`bogus` is no command", "run it to its stop first", "E0802", "E0801: `out` names nothing", "no run named `nothing`"] {
        assert!(err.contains(said), "no `{said}` in\n{err}");
    }
    // the refused `set` changed nothing, and the `open` that failed left the session open
    let stdout = PiperineProcess::text(&out.stdout);
    assert_eq!(stdout, "run step: transient, top Step\nr1.r = 1.000000e3\nr1.r = 1.000000e3\n");
}

#[test]
fn the_end_of_input_ends_the_shell() {
    // the last line has no newline
    let out = PipedShell::on_rc("open step");
    assert_eq!(PiperineProcess::stdout_of(&out), "run step: transient, top Step\n");
}

#[test]
fn info_prints_the_tables_of_piperine_info() {
    let dir = ProjectDirectory::rc_copy();
    let shell = PiperineProcess::stdout_of(&PipedShell::piped(dir.path(), &["repl"], "open step\ninfo\n"));
    let info = PiperineProcess::stdout_of(&PiperineProcess::piperine_shared(dir.path(), &["info", "step"]));
    let (header, tables) = info.split_once('\n').expect("a header line");
    assert_eq!(header, "info step: top Step");
    assert_eq!(shell, format!("run step: transient, top Step\n{tables}"));
}

#[test]
fn open_of_a_batch_run_is_refused() {
    let dir = ProjectDirectory::rc_copy();
    let manifest = dir.path().join("Piperine.toml");
    let swept = "\n[run.swept]\nbench = \"benches/step.msl\"\nanalysis = \"op\"\nsweeps = [{ param = \"r1.r\", values = [1e3, 2e3] }]\n";
    std::fs::write(&manifest, ProjectDirectory::read(&manifest) + swept).expect("the manifest");
    let out = PipedShell::piped(dir.path(), &["repl"], "open swept\nrun\n");
    let err = PiperineProcess::text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains("P0010: a batch has no session: run it with `piperine run`"), "{err}");
    assert!(err.contains("P0012: no session is open"), "{err}");
    assert!(out.stdout.is_empty(), "{}", PiperineProcess::text(&out.stdout));
}

#[test]
fn no_prompt_in_a_pipe() {
    let out = PipedShell::on_rc("open step\nquit\n");
    assert_eq!(PiperineProcess::stdout_of(&out), "run step: transient, top Step\n");
    assert!(!PiperineProcess::text(&out.stderr).contains("piperine>"), "{}", PiperineProcess::text(&out.stderr));
}

#[test]
fn a_project_that_does_not_load_fails_before_the_input_is_read() {
    let empty = tempfile::tempdir().expect("tmp");
    let out = PipedShell::piped(empty.path(), &["repl"], "bogus\n");
    let err = PiperineProcess::failed(&out, 1);
    assert!(err.contains("E0170"), "{err}");
    assert!(!err.contains("bogus"), "the line was read: {err}");
    assert!(out.stdout.is_empty(), "{}", PiperineProcess::text(&out.stdout));
}
