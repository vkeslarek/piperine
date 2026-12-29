//! The binary's command line (checks C2, C5, C7 and C8): the real `piperine` binary is run as a child process; its name, the commands
//! `--help` lists, `--version`, and the exit code 2 of a usage error.

use std::path::{Path, PathBuf};
use super::process::PiperineProcess;

/// The `--help` text of the binary, read for its command list.
struct HelpText;

impl HelpText {
    /// The command names under the `Commands:` heading of a `--help` text.
    fn commands_listed(help: &str) -> Vec<String> {
        let section = help.split("Commands:").nth(1).unwrap_or_else(|| panic!("no `Commands:` heading in\n{help}"));
        section
            .lines()
            .skip(1)
            .take_while(|l| l.starts_with("  "))
            .filter_map(|l| l.split_whitespace().next().map(str::to_string))
            .collect()
    }
}

/// The workspace manifest at the repository root.
struct WorkspaceManifest;

impl WorkspaceManifest {
    /// `version = "..."` of `[workspace.package]` in the root manifest.
    fn workspace_version() -> String {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
        let manifest = std::fs::read_to_string(&root).unwrap_or_else(|e| panic!("{}: {e}", root.display()));
        let section = manifest.split("[workspace.package]").nth(1).expect("a [workspace.package] table");
        let line = section.lines().find(|l| l.trim_start().starts_with("version")).expect("a workspace version");
        line.split('"').nth(1).expect("a quoted version").to_string()
    }
}

#[test]
fn the_binary_is_named_piperine() {
    // CLI-01 AC 2: the binary target of `piperine-cli` is `piperine`
    let path = PathBuf::from(env!("CARGO_BIN_EXE_piperine"));
    assert_eq!(path.file_stem().and_then(|s| s.to_str()), Some("piperine"), "{}", path.display());
    assert!(path.is_file(), "{} is not built", path.display());
}

#[test]
fn help_lists_exactly_the_commands() {
    // CLI-01 AC 5, HII-11 and PYH-17: exactly `check`, `build`, `run`, `test`, `new`, `clean`, `fmt`, `info`, `abi-check` and `py`, and
    // CLP-12 AC 2: `add`, `remove`, `tree`, `update` and `repl`, exit 0
    let out = PiperineProcess::piperine(&["--help"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    let mut listed = HelpText::commands_listed(&PiperineProcess::text(&out.stdout));
    listed.sort();
    let mut want = ["check", "build", "run", "test", "new", "clean", "fmt", "info", "abi-check", "py", "add", "remove", "tree", "update", "repl"].map(str::to_string).to_vec();
    want.sort();
    assert_eq!(listed, want, "{}", PiperineProcess::text(&out.stdout));
}

#[test]
fn version_prints_the_workspace_version() {
    // CLI-01 AC 6: `piperine` and the workspace version, exit 0
    let out = PiperineProcess::piperine(&["--version"]);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert_eq!(PiperineProcess::text(&out.stdout), format!("piperine {}\n", WorkspaceManifest::workspace_version()));
}

#[test]
fn help_lists_the_commands_and_version_prints_the_version() {
    // the Book's cli~3cd92481: `piperine --help` lists the commands and `piperine --version` prints the version
    let help = PiperineProcess::piperine(&["--help"]);
    assert_eq!(help.status.code(), Some(0), "{}", PiperineProcess::text(&help.stderr));
    // ten commands, and the five of cli-packages
    assert_eq!(HelpText::commands_listed(&PiperineProcess::text(&help.stdout)).len(), 15, "{}", PiperineProcess::text(&help.stdout));
    let version = PiperineProcess::piperine(&["--version"]);
    assert_eq!(version.status.code(), Some(0), "{}", PiperineProcess::text(&version.stderr));
    assert_eq!(PiperineProcess::text(&version.stdout), format!("piperine {}\n", WorkspaceManifest::workspace_version()));
}

#[test]
fn an_unknown_command_or_flag_exits_2() {
    // CLI-01 AC 7: a command or a flag the system does not define prints the usage error on
    // standard error, nothing on standard output, and exits 2
    for args in [&["frobnicate"][..], &["--frobnicate"], &["run", "--frobnicate"]] {
        let out = PiperineProcess::piperine(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", PiperineProcess::text(&out.stderr));
        let err = PiperineProcess::text(&out.stderr);
        assert!(err.starts_with("error:") && err.contains("Usage:"), "{args:?}: the usage error on standard error:\n{err}");
        assert!(out.stdout.is_empty(), "{args:?}: nothing on standard output: {}", PiperineProcess::text(&out.stdout));
    }
}

#[test]
fn smo02_the_batch_flags_are_listed() {
    // SMO-02: `run` takes the four flags of a batch; an optimization is written as a key alone (U2 (a))
    let help = PiperineProcess::piperine(&["run", "--help"]);
    assert_eq!(help.status.code(), Some(0), "{}", PiperineProcess::text(&help.stderr));
    let text = PiperineProcess::text(&help.stdout);
    for flag in ["--sweeps <AXIS>", "--mc <KEY=VALUE,..>", "--vary <ENTRY>", "--jobs <N>"] {
        assert!(text.contains(flag), "`{flag}` in\n{text}");
    }
    assert!(!text.contains("--optimize"), "{text}");
}
