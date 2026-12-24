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
    fn piped(dir: &Path, args: &[&str], input: impl AsRef<[u8]>) -> Output {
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
        let _ = child.stdin.take().expect("a pipe").write_all(input.as_ref());
        child.wait_with_output().expect("piperine ends")
    }

    /// `piperine repl` on a fresh copy of `examples/rc`.
    fn on_rc(input: &str) -> Output {
        let dir = ProjectDirectory::rc_copy();
        PipedShell::piped(dir.path(), &["repl"], input)
    }
}

/// The params of every kind a `set` reads, on one instance of a design whose run `op` prints them.
struct ParamsOfEveryKind;

impl ParamsOfEveryKind {
    /// The design: number widths, an integer wider than `i128`, a real, a flag, a `str` and a composite param.
    const BENCH: &str = "struct Gain { num: f64, en: bool, wide: UInt<200> }\n\
module Holder(a: Electrical) { h: f16 = 0.5; s: f32 = 0.5; q: f128 = 0.5; u: UInt<256> = 7; x: f64 = 1.0; flag: bool = false; label: str = \"a\"; g: Gain = Gain { num: 1.0, en: false, wide: 1 }; }\n\
analog for Holder { i(a, gnd) +> v(a) / 1k; }\n\
module Source(p: Electrical) {}\n\
analog for Source { v(p, gnd) +> 1.0; }\n\
module Top() {\n    signal a: Electrical;\n    let v1 = Source(a);\n    let k = Holder(a);\n}\n";

    /// The package.
    const MANIFEST: &str = "[package]\nname = \"widths\"\nversion = \"0.1.0\"\n\n[run.op]\nbench = \"benches/w.msl\"\nanalysis = \"op\"\nprint = [\"k.h\", \"k.s\", \"k.q\", \"k.u\", \"k.x\", \"k.flag\", \"k.g.num\", \"k.g.en\", \"k.g.wide\"]\n";

    /// The package written in a temporary directory.
    fn written() -> tempfile::TempDir {
        ProjectDirectory::written(&[("Piperine.toml", ParamsOfEveryKind::MANIFEST), ("src/lib.msl", ""), ("benches/w.msl", ParamsOfEveryKind::BENCH)])
    }

    /// The result table of a standard output: from its line of column names on.
    fn table(out: &str) -> Vec<&str> {
        out.lines().skip_while(|line| PiperineProcess::cells(line) != ["signal", "value"]).collect()
    }

    /// The table `piperine run op --param ..` prints and the one the shell prints after `set`ting the same values.
    fn given_both_ways(values: &[(&str, &str)]) -> (String, String) {
        let dir = ParamsOfEveryKind::written();
        let mut args = vec!["run".to_string(), "op".to_string()];
        let mut input = "open op\n".to_string();
        for (path, value) in values {
            args.extend(["--param".to_string(), format!("{path}={value}")]);
            input.push_str(&format!("set {path}={value}\n"));
        }
        input.push_str("run\n");
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let run = PiperineProcess::stdout_of(&PiperineProcess::piperine_shared(dir.path(), &args));
        let shell = PiperineProcess::stdout_of(&PipedShell::piped(dir.path(), &["repl"], input));
        (ParamsOfEveryKind::table(&run).join("\n"), ParamsOfEveryKind::table(&shell).join("\n"))
    }

    /// The value cell of the row of `signal`.
    fn cell<'t>(table: &'t str, signal: &str) -> &'t str {
        let row = table.lines().map(PiperineProcess::cells).find(|cells| cells.first() == Some(&signal));
        row.unwrap_or_else(|| panic!("no row `{signal}` in\n{table}"))[1]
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

#[test]
fn set_gives_the_value_param_gives_for_every_type() {
    // CLP-10 AC 3. 2^128 + 1 is past `i128`; 0.1 in an `f128` through an `f64` would print its further digits
    let long = "340282366920938463463374607431768211457";
    let values = [("k.h", "0.1"), ("k.s", "0.1"), ("k.q", "0.1"), ("k.u", long), ("k.x", "inf"), ("k.flag", "true"), ("k.g.num", "0.1"), ("k.g.en", "true"), ("k.g.wide", long)];
    let (run, shell) = ParamsOfEveryKind::given_both_ways(&values);
    assert_eq!(shell, run);
    let expected = [("Top.k.h", "0.1"), ("Top.k.s", "0.1"), ("Top.k.q", "0.1"), ("Top.k.u", long), ("Top.k.x", "inf"), ("Top.k.flag", "true"), ("Top.k.g.num", "1.000000e-1"), ("Top.k.g.en", "true"), ("Top.k.g.wide", long)];
    for (signal, value) in expected {
        assert_eq!(ParamsOfEveryKind::cell(&shell, signal), value, "{signal}:\n{shell}");
    }
}

#[test]
fn set_reads_a_nan_and_a_radix_literal_as_param_does() {
    let (run, shell) = ParamsOfEveryKind::given_both_ways(&[("k.x", "nan"), ("k.u", "0x1_0000_0000_0000_0000")]);
    assert_eq!(shell, run);
    assert_eq!(ParamsOfEveryKind::cell(&shell, "Top.k.x"), "NaN");
    assert_eq!(ParamsOfEveryKind::cell(&shell, "Top.k.u"), "18446744073709551616");
}

#[test]
fn a_str_param_is_refused_by_set_as_by_param() {
    let dir = ParamsOfEveryKind::written();
    let run = PiperineProcess::piperine_shared(dir.path(), &["run", "op", "--param", "k.label=b"]);
    let shell = PipedShell::piped(dir.path(), &["repl"], "open op\nset k.label=b\n");
    // one code; `set` comes after the elaboration, which a `str` param selects, and says that
    for (out, said) in [(&run, "`Top.k.label` is a `str` param"), (&shell, "`Top.k.label` is a structural param")] {
        let err = PiperineProcess::text(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{err}");
        assert!(err.contains("E0803") && err.contains(said), "{err}");
    }
}

#[test]
fn a_fatal_during_run_fails_the_line_and_the_shell_goes_on() {
    let out = PipedShell::piped(&ProjectDirectory::fixture("fatal_run"), &["repl"], "open fatal\nrun\nprint a\n");
    let err = PiperineProcess::text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.lines().any(|line| line == "fatal at 2.000000e-6: boom"), "{err}");
    let stdout = PiperineProcess::text(&out.stdout);
    assert!(stdout.lines().any(|line| PiperineProcess::cells(line) == ["2.000000e-6", "1.000000e0"]), "the rows up to the fatal: {stdout}");
    assert_eq!(ShellOutput::value(&stdout, "a"), 1.0, "{stdout}");
}

#[test]
fn a_line_that_is_not_utf8_fails_and_the_shell_goes_on() {
    let dir = ProjectDirectory::rc_copy();
    let out = PipedShell::piped(dir.path(), &["repl"], b"print \xff\nopen step\n");
    let err = PiperineProcess::text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains("error: the line is not UTF-8"), "{err}");
    assert_eq!(PiperineProcess::text(&out.stdout), "run step: transient, top Step\n");
}

#[test]
fn set_on_a_finished_transient_holds_from_the_next_continue() {
    // 5 kOhm from 5 us on: what is left of the step, e^-5, then decays with tau = 5 us
    let out = PiperineProcess::stdout_of(&PipedShell::on_rc("open step\nrun\nset r1.r=5000\ncontinue 7e-6\nprint r1.r\n"));
    let tables = ShellOutput::tables(&out);
    assert_eq!(tables.len(), 2, "{out}");
    assert_eq!(tables[1].len(), 2, "{out}");
    for ((_, vout), after) in tables[1].iter().zip([1e-6_f64, 2e-6]) {
        let expected = 1.0 - (-5.0 - after / 5e-6).exp();
        assert!((vout - expected).abs() <= 1e-3, "{after} after the set: {vout} against {expected}");
    }
    assert_eq!(ShellOutput::value(&out, "r1.r"), 5000.0, "{out}");
}

#[test]
fn set_on_a_finished_operating_point_is_refused() {
    let out = PipedShell::on_rc("open op\nrun\nset r1.r=2000\n");
    let err = PiperineProcess::text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains("P0012") && err.contains("its analysis is no transient"), "{err}");
}
