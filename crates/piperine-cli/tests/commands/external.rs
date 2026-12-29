//! `piperine <name>` and `piperine --list` through the binary. The programs are shell scripts in temporary directories,
//! put on the `PATH` of the child alone.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use super::process::PiperineProcess;
use super::project_directories::ProjectDirectory;

/// A directory of `piperine-*` scripts.
struct Programs {
    directory: tempfile::TempDir,
}

impl Programs {
    fn new() -> Programs {
        Programs { directory: tempfile::tempdir().expect("tmp") }
    }

    /// The executable `piperine-<name>` holding `script`. A shell writes it: a file this process had open for writing
    /// could be held by a child another test forks at that moment, and then not be executed ("text file busy").
    fn script(self, name: &str, script: &str) -> Programs {
        let file = self.directory.path().join(format!("piperine-{name}"));
        let mut shell = Command::new("/bin/sh").args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"]).arg(&file).stdin(Stdio::piped()).spawn().expect("sh");
        shell.stdin.take().expect("a pipe").write_all(script.as_bytes()).expect("write");
        assert!(shell.wait().expect("sh ends").success(), "{} is not written", file.display());
        self
    }

    /// This directory before the `PATH` of the test.
    fn first_on_the_path(&self) -> OsString {
        let inherited = std::env::var_os("PATH").unwrap_or_default();
        let directories = std::iter::once(self.directory.path().to_path_buf()).chain(std::env::split_paths(&inherited));
        std::env::join_paths(directories).expect("a PATH")
    }

    /// `piperine <args>` in `dir`, with the `PATH` `path`.
    fn command(dir: &Path, path: &OsString, args: &[&str]) -> Command {
        let mut command = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_piperine")));
        command.args(args).current_dir(dir).env("PATH", path);
        command
    }

    /// `piperine <args>` in `dir`, with these programs first on `PATH`.
    fn piperine_in(&self, dir: &Path, args: &[&str]) -> Output {
        Programs::command(dir, &self.first_on_the_path(), args).output().expect("piperine runs")
    }

    /// `piperine <args>` in a directory that is in no package.
    fn piperine(&self, args: &[&str]) -> Output {
        let nowhere = tempfile::tempdir().expect("tmp");
        self.piperine_in(nowhere.path(), args)
    }

    /// A script that says what `PIPERINE_ROOT` is.
    fn root_teller() -> Programs {
        Programs::new().script("root", "#!/bin/sh\nprintf '%s\\n' \"${PIPERINE_ROOT-unset}\"\n")
    }
}

#[test]
fn hello_world_runs_piperine_hello_with_its_arguments() {
    let programs = Programs::new().script("hello", "#!/bin/sh\nprintf '<%s>\\n' \"$@\"\n");
    let out = programs.piperine(&["hello", "world", "two words"]);
    assert_eq!(PiperineProcess::stdout_of(&out), "<world>\n<two words>\n");
}

#[test]
fn flags_after_the_name_go_to_the_program() {
    let programs = Programs::new().script("hello", "#!/bin/sh\nprintf '<%s>\\n' \"$@\"\n");
    let out = programs.piperine(&["hello", "--project", "x", "--help", "--list", "--version"]);
    assert_eq!(PiperineProcess::stdout_of(&out), "<--project>\n<x>\n<--help>\n<--list>\n<--version>\n");
}

#[test]
fn the_exit_code_is_the_programs() {
    let programs = Programs::new().script("fail", "#!/bin/sh\nexit 7\n");
    let out = programs.piperine(&["fail"]);
    assert_eq!(out.status.code(), Some(7), "{}", PiperineProcess::text(&out.stderr));
    assert!(out.stderr.is_empty(), "piperine adds nothing: {}", PiperineProcess::text(&out.stderr));
}

#[test]
fn a_program_a_signal_ends_is_exit_1_and_said() {
    let programs = Programs::new().script("die", "#!/bin/sh\nkill -TERM $$\n");
    let err = PiperineProcess::failed(&programs.piperine(&["die"]), 1);
    assert_eq!(err, "error: `piperine-die` was ended by a signal\n");
}

#[test]
fn a_program_that_cannot_start_is_exit_1_naming_it() {
    let programs = Programs::new().script("lost", "#!/no/such/interpreter\n");
    let err = PiperineProcess::failed(&programs.piperine(&["lost"]), 1);
    let file = programs.directory.path().join("piperine-lost");
    assert!(err.contains(&file.display().to_string()), "{err}");
}

#[test]
fn piperine_root_is_the_package_found_upward() {
    let project = ProjectDirectory::written(&[("Piperine.toml", "[package]\nname = \"p\"\nversion = \"0.1.0\"\n"), ("a/b/keep", "")]);
    let out = Programs::root_teller().piperine_in(&project.path().join("a/b"), &["root"]);
    let root = std::fs::canonicalize(project.path()).expect("the project");
    assert_eq!(PiperineProcess::stdout_of(&out), format!("{}\n", root.display()));
}

#[test]
fn piperine_root_is_unset_outside_a_package() {
    let programs = Programs::root_teller();
    let nowhere = tempfile::tempdir().expect("tmp");
    // also when the caller's environment names one
    let out = Programs::command(nowhere.path(), &programs.first_on_the_path(), &["root"]).env("PIPERINE_ROOT", "/elsewhere").output().expect("piperine runs");
    assert_eq!(PiperineProcess::stdout_of(&out), "unset\n");
}

#[test]
fn an_unknown_command_exits_2_listing_the_built_in_ones() {
    let out = Programs::new().piperine(&["frobnicate", "now"]);
    let err = PiperineProcess::failed(&out, 2);
    assert!(out.stdout.is_empty(), "{}", PiperineProcess::text(&out.stdout));
    assert!(err.starts_with("error: no such command: `frobnicate`; the commands are check, build, run, test, new, clean, fmt, info, add, remove, tree, update, repl, abi-check, py\n"), "{err}");
    assert!(err.contains("Usage:"), "{err}");
}

#[test]
fn an_empty_path_entry_is_not_the_working_directory() {
    let programs = Programs::new().script("here", "#!/bin/sh\necho ran\n");
    let path = OsString::from(":/no/such/directory:");
    let out = Programs::command(programs.directory.path(), &path, &["here"]).output().expect("piperine runs");
    let err = PiperineProcess::failed(&out, 2);
    assert!(err.contains("no such command: `here`"), "{err}");
}

#[test]
fn list_shows_the_built_in_commands_and_the_external_ones() {
    let programs = Programs::new().script("zed", "#!/bin/sh\n").script("hello", "#!/bin/sh\n");
    // these programs alone, so that none of the machine's own is listed
    let path = OsString::from(programs.directory.path());
    let out = Programs::command(programs.directory.path(), &path, &["--list"]).output().expect("piperine runs");
    let text = PiperineProcess::stdout_of(&out);
    let lines: Vec<&str> = text.lines().collect();
    let names: Vec<&str> = lines.iter().filter_map(|line| line.split_whitespace().next()).collect();
    assert_eq!(names, ["check", "build", "run", "test", "new", "clean", "fmt", "info", "add", "remove", "tree", "update", "repl", "abi-check", "py", "hello", "zed"], "{text}");
    assert_eq!(lines[lines.len() - 2..], ["hello  (piperine-hello)", "zed  (piperine-zed)"], "{text}");
}

#[test]
fn list_leaves_out_a_program_a_built_in_command_shadows() {
    let programs = Programs::new().script("check", "#!/bin/sh\n").script("py", "#!/bin/sh\n").script("checker", "#!/bin/sh\n");
    let path = OsString::from(programs.directory.path());
    let out = Programs::command(programs.directory.path(), &path, &["--list"]).output().expect("piperine runs");
    let text = PiperineProcess::stdout_of(&out);
    let external: Vec<&str> = text.lines().filter(|line| line.contains("(piperine-")).collect();
    assert_eq!(external, ["checker  (piperine-checker)"], "{text}");
}

#[test]
fn a_built_in_command_wins_over_a_program_of_its_name() {
    let programs = Programs::new().script("check", "#!/bin/sh\necho the program\nexit 9\n");
    let project = ProjectDirectory::rc_copy();
    let text = PiperineProcess::stdout_of(&programs.piperine_in(project.path(), &["check"]));
    assert!(!text.contains("the program"), "{text}");
}
