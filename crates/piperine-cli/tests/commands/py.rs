//! The `py` submenu of the binary (PYH-17, T23), run as a child process: its help, its flags and
//! the usage errors of a flag or command it does not define. The setup `py init` performs is
//! tested with the command that writes it.

use super::process::PiperineProcess;

/// The text of a finished run's standard output and standard error.
fn streams(out: &std::process::Output) -> (String, String) {
    (PiperineProcess::text(&out.stdout), PiperineProcess::text(&out.stderr))
}

#[test]
fn py_help_lists_init() {
    // PYH-17.3: `piperine py --help` lists `init`, exit 0
    let out = PiperineProcess::piperine(&["py", "--help"]);
    let (stdout, stderr) = streams(&out);
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    let section = stdout.split("Commands:").nth(1).unwrap_or_else(|| panic!("no `Commands:` heading in\n{stdout}"));
    let listed: Vec<&str> = section.lines().skip(1).take_while(|l| l.starts_with("  ")).filter_map(|l| l.split_whitespace().next()).filter(|name| *name != "help").collect();
    assert_eq!(listed, ["init"], "{stdout}");
}

#[test]
fn py_alone_prints_its_help() {
    // PYH-17.3: `piperine py` with no subcommand shows the help of `py`: its usage and `init`
    let out = PiperineProcess::piperine(&["py"]);
    let (stdout, stderr) = streams(&out);
    let help = format!("{stdout}{stderr}");
    assert!(help.contains("Usage: piperine py") && help.contains("init"), "the help of `py`:\n{help}");
    assert!(!help.contains("error:"), "help, not a usage error:\n{help}");
}

#[test]
fn py_init_help_names_its_flags() {
    // PYH-17: `--source`, `--python`, `--venv`, `--run` and `--force`, and the optional DIR
    let out = PiperineProcess::piperine(&["py", "init", "--help"]);
    let (stdout, stderr) = streams(&out);
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    for needle in ["--source <DIR>", "--python <PYTHON>", "--venv <DIR>", "--run <RUN>", "--force", "[dir]"] {
        assert!(stdout.to_lowercase().contains(&needle.to_lowercase()), "`{needle}` missing from\n{stdout}");
    }
}

#[test]
fn py_init_flags_parse() {
    // PYH-17: every flag and the directory parse; the command then fails for its own reason, not
    // as a usage error (exit 2 is the usage error)
    let out = PiperineProcess::piperine(&["py", "init", "somewhere", "--source", "src", "--python", "python3", "--venv", "env", "--run", "step", "--force"]);
    assert_ne!(out.status.code(), Some(2), "a usage error:\n{}", PiperineProcess::text(&out.stderr));
}

#[test]
fn an_invalid_py_flag_is_a_usage_error() {
    // PYH-17: a flag `py init` does not define, a flag without its value and an empty name are
    // usage errors: exit 2, the error on standard error, nothing on standard output
    for args in [&["py", "init", "--frobnicate"][..], &["py", "init", "--run"], &["py", "init", "--run", ""], &["py", "init", "--python", ""], &["py", "init", "--source"], &["py", "init", "a", "b"]] {
        let out = PiperineProcess::piperine(args);
        let (stdout, stderr) = streams(&out);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(stderr.starts_with("error:"), "{args:?}: the usage error:\n{stderr}");
        assert!(stdout.is_empty(), "{args:?}: nothing on standard output: {stdout}");
    }
}

#[test]
fn py_test_is_not_a_command() {
    // Q7: pytest is the runner; the CLI adds no `py test`
    let out = PiperineProcess::piperine(&["py", "test"]);
    let (stdout, stderr) = streams(&out);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.starts_with("error:") && stderr.contains("test"), "{stderr}");
    assert!(stdout.is_empty(), "{stdout}");
}
