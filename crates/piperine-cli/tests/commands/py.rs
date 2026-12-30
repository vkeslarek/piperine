//! The `py` submenu of the binary, run as a child process: its help, its flags and
//! the usage errors of a flag or command it does not define. The setup `py init` performs is
//! tested with the command that writes it.

use super::process::PiperineProcess;

/// The text of a finished run's standard output and standard error.
struct Streams;

impl Streams {
    /// `(standard output, standard error)` of `out`.
    fn of(out: &std::process::Output) -> (String, String) {
        (PiperineProcess::text(&out.stdout), PiperineProcess::text(&out.stderr))
    }
}

#[test]
fn py_help_lists_init() {
    // PYH-17.3: `piperine py --help` lists `init`, exit 0
    let out = PiperineProcess::piperine(&["py", "--help"]);
    let (stdout, stderr) = Streams::of(&out);
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    let section = stdout.split("Commands:").nth(1).unwrap_or_else(|| panic!("no `Commands:` heading in\n{stdout}"));
    let listed: Vec<&str> = section.lines().skip(1).take_while(|l| l.starts_with("  ")).filter_map(|l| l.split_whitespace().next()).filter(|name| *name != "help").collect();
    assert_eq!(listed, ["init"], "{stdout}");
}

#[test]
fn py_alone_prints_its_help() {
    // PYH-17.3: `piperine py` with no subcommand shows the help of `py`: its usage and `init`
    let out = PiperineProcess::piperine(&["py"]);
    let (stdout, stderr) = Streams::of(&out);
    let help = format!("{stdout}{stderr}");
    assert!(help.contains("Usage: piperine py") && help.contains("init"), "the help of `py`:\n{help}");
    assert!(!help.contains("error:"), "help, not a usage error:\n{help}");
}

#[test]
fn py_init_help_names_its_flags() {
    // PYH-17: `--source`, `--python`, `--venv`, `--run` and `--force`, and the optional DIR
    let out = PiperineProcess::piperine(&["py", "init", "--help"]);
    let (stdout, stderr) = Streams::of(&out);
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    for needle in ["--source <PATH>", "--python <PYTHON>", "--venv <DIR>", "--run <RUN>", "--force", "[dir]"] {
        assert!(stdout.to_lowercase().contains(&needle.to_lowercase()), "`{needle}` missing from\n{stdout}");
    }
}

#[test]
fn an_invalid_py_flag_is_a_usage_error() {
    // PYH-17: a flag `py init` does not define, a flag without its value and an empty name are
    // usage errors: exit 2, the error on standard error, nothing on standard output
    for args in [&["py", "init", "--frobnicate"][..], &["py", "init", "--run"], &["py", "init", "--run", ""], &["py", "init", "--python", ""], &["py", "init", "--source"], &["py", "init", "a", "b"]] {
        let out = PiperineProcess::piperine(args);
        let (stdout, stderr) = Streams::of(&out);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(stderr.starts_with("error:"), "{args:?}: the usage error:\n{stderr}");
        assert!(stdout.is_empty(), "{args:?}: nothing on standard output: {stdout}");
    }
}

#[test]
fn py_test_is_not_a_command() {
    // Q7: pytest is the runner; the CLI adds no `py test`
    let out = PiperineProcess::piperine(&["py", "test"]);
    let (stdout, stderr) = Streams::of(&out);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.starts_with("error:") && stderr.contains("test"), "{stderr}");
    assert!(stdout.is_empty(), "{stdout}");
}

// ---- `py init` (PYH-17, T24): run with a recording interpreter in place of Python -----------

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use super::project_directories::ProjectDirectory;

/// A stand-in for the Python interpreter: a shell script that logs its arguments, makes the
/// directory `-m venv` names (with a copy of itself as the venv's interpreter) and fails
/// `-m pip install` when `FAKE_PIP_FAIL` is set.
struct RecordingInterpreter {
    /// The directory holding the script and its log.
    directory: tempfile::TempDir,
}

impl RecordingInterpreter {
    /// A fresh interpreter with an empty log.
    fn new() -> RecordingInterpreter {
        let directory = tempfile::tempdir().expect("temporary");
        let script = "#!/bin/sh\necho \"$0 $*\" >> \"$FAKE_LOG\"\ncase \"$*\" in\n  \"-m venv \"*) mkdir -p \"$3/bin\" && cp \"$0\" \"$3/bin/python\" ;;\n  \"-m pip install\"*) if [ -n \"$FAKE_PIP_FAIL\" ]; then echo \"pip exploded\" >&2; exit 1; fi ;;\nesac\n";
        let path = directory.path().join("python");
        std::fs::write(&path, script).expect("a script");
        Command::new("chmod").arg("+x").arg(&path).status().expect("chmod");
        RecordingInterpreter { directory }
    }

    /// The path of the script.
    fn path(&self) -> PathBuf {
        self.directory.path().join("python")
    }

    /// The lines the script logged, in order.
    fn log(&self) -> Vec<String> {
        std::fs::read_to_string(self.directory.path().join("log")).map(|text| text.lines().map(str::to_string).collect()).unwrap_or_default()
    }

    /// `piperine py init <args>` in `cwd` with this interpreter as `--python`.
    fn init(&self, cwd: &Path, args: &[&str], fail_pip: bool) -> Output {
        let mut command = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_piperine")));
        command.args(["py", "init", "--python"]).arg(self.path()).args(args).current_dir(cwd).env("FAKE_LOG", self.directory.path().join("log")).env_remove("PIPERINE_PYTHON_SOURCE").env_remove("PYTHON");
        if fail_pip {
            command.env("FAKE_PIP_FAIL", "1");
        }
        command.output().expect("the binary runs")
    }
}

/// A copy of `examples/rc` and a source directory that holds a `pyproject.toml`.
struct ProjectCopy {
    /// The temporary directory holding both.
    temporary: tempfile::TempDir,
}

impl ProjectCopy {
    /// A fresh scaffold.
    fn new() -> ProjectCopy {
        let temporary = tempfile::tempdir().expect("temporary");
        ProjectDirectory::copy(&ProjectDirectory::rc(), &temporary.path().join("rc"));
        std::fs::create_dir_all(temporary.path().join("pysrc")).expect("mkdir");
        std::fs::write(temporary.path().join("pysrc/pyproject.toml"), "[project]\nname = \"piperine\"\n").expect("a manifest");
        ProjectCopy { temporary }
    }

    /// The project directory.
    fn project(&self) -> PathBuf {
        self.temporary.path().join("rc")
    }

    /// The source directory.
    fn source(&self) -> String {
        self.temporary.path().join("pysrc").display().to_string()
    }

    /// The generated test.
    fn test_file(&self) -> PathBuf {
        self.project().join("tests/test_piperine.py")
    }
}

#[test]
fn py_init_creates_the_venv_and_the_test() {
    // PYH-17.1: `.venv` is created, the local source and pytest are installed into it, the test
    // is written, and `Piperine.toml` is unchanged
    let (fake, scaffold) = (RecordingInterpreter::new(), ProjectCopy::new());
    let manifest = std::fs::read_to_string(scaffold.project().join("Piperine.toml")).expect("a manifest");
    let out = fake.init(&scaffold.project(), &["--source", &scaffold.source()], false);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    assert!(scaffold.project().join(".venv/bin/python").is_file());
    let log = fake.log();
    assert!(log.iter().any(|line| line.ends_with("-m venv ./.venv")), "{log:?}");
    let install = log.iter().find(|line| line.contains("-m pip install")).unwrap_or_else(|| panic!("no install in {log:?}"));
    assert!(install.starts_with("./.venv/bin/python "), "installs into the venv: {install}");
    assert!(install.ends_with(&format!("{} pytest", scaffold.source())), "{install}");
    let test = std::fs::read_to_string(scaffold.test_file()).expect("the test is written");
    assert!(test.contains("import piperine") && test.contains("piperine.Project.open(PROJECT)") && test.contains("project.name == \"rc\""), "{test}");
    assert!(!test.contains("Session"), "no run, no session:\n{test}");
    assert_eq!(std::fs::read_to_string(scaffold.project().join("Piperine.toml")).expect("a manifest"), manifest);
    assert!(PiperineProcess::text(&out.stdout).contains("wrote"), "{}", PiperineProcess::text(&out.stdout));
}

#[test]
fn py_init_installs_a_wheel_as_it_is_and_shows_the_build_of_a_directory() {
    // `--source` is a wheel file or a source directory: a wheel is installed as it is, and a directory is built by pip,
    // which shows that build only with `--verbose`
    let (fake, scaffold) = (RecordingInterpreter::new(), ProjectCopy::new());
    let wheel = scaffold.temporary.path().join("piperine-0.0.0-py3-none-any.whl").display().to_string();
    std::fs::write(&wheel, "").expect("a wheel");
    for source in [&wheel, &scaffold.source()] {
        let out = fake.init(&scaffold.project(), &["--source", source], false);
        assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    }
    let installs: Vec<String> = fake.log().into_iter().filter(|line| line.contains("-m pip install")).collect();
    let expected = [format!("./.venv/bin/python -m pip install {wheel} pytest"), format!("./.venv/bin/python -m pip install --verbose {} pytest", scaffold.source())];
    assert_eq!(installs, expected);
}

#[test]
fn py_init_run_writes_a_test_that_runs_it() {
    // PYH-17.3: with `--run NAME` the generated test runs that run; the CLI runs nothing
    let (fake, scaffold) = (RecordingInterpreter::new(), ProjectCopy::new());
    let out = fake.init(&scaffold.project(), &["--source", &scaffold.source(), "--run", "step"], false);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    let test = std::fs::read_to_string(scaffold.test_file()).expect("the test is written");
    assert!(test.contains("piperine.Session(PROJECT, \"step\")") && test.contains("session.run()"), "{test}");
    assert!(fake.log().iter().all(|line| !line.contains("pytest ") || line.contains("pip install")), "pytest is installed, never run: {:?}", fake.log());
}

#[test]
fn py_init_flags_parse() {
    // PYH-17: the directory and each flag are read: `rc` is the project, `--source` what is installed, `--python` the
    // interpreter (`init` gives it), `--venv` where the environment is made, `--run` what the test runs, and `--force`
    // replaces the edited test
    let (fake, scaffold) = (RecordingInterpreter::new(), ProjectCopy::new());
    std::fs::create_dir_all(scaffold.project().join("tests")).expect("mkdir");
    std::fs::write(scaffold.test_file(), "# mine\n").expect("an edit");
    let out = fake.init(scaffold.temporary.path(), &["rc", "--source", &scaffold.source(), "--venv", "env", "--run", "step", "--force"], false);
    assert_eq!(out.status.code(), Some(0), "{}", PiperineProcess::text(&out.stderr));
    let log = fake.log();
    assert!(log.iter().any(|line| line.ends_with("-m venv env")), "{log:?}");
    assert!(log.iter().any(|line| line.starts_with("env/bin/python -m pip install ") && line.ends_with(&format!("{} pytest", scaffold.source()))), "{log:?}");
    assert!(!scaffold.project().join(".venv").exists(), "`--venv` names the only environment");
    let test = std::fs::read_to_string(scaffold.test_file()).expect("the test is written");
    assert!(test.contains("piperine.Session(PROJECT, \"step\")"), "{test}");
}

#[test]
fn py_init_a_second_run_keeps_the_venv_and_the_test_until_forced() {
    // PYH-17.1/17.3: the second run reuses the venv (no second `-m venv`) and leaves an edited
    // test alone; `--force` replaces it
    let (fake, scaffold) = (RecordingInterpreter::new(), ProjectCopy::new());
    let args = ["--source", &scaffold.source()];
    assert_eq!(fake.init(&scaffold.project(), &args, false).status.code(), Some(0));
    std::fs::write(scaffold.test_file(), "# mine\n").expect("an edit");
    let again = fake.init(&scaffold.project(), &args, false);
    assert_eq!(again.status.code(), Some(0), "{}", PiperineProcess::text(&again.stderr));
    assert_eq!(fake.log().iter().filter(|line| line.contains("-m venv")).count(), 1, "{:?}", fake.log());
    assert_eq!(std::fs::read_to_string(scaffold.test_file()).expect("the test"), "# mine\n");
    let text = PiperineProcess::text(&again.stdout);
    assert!(text.contains("reused") && text.contains("kept"), "{text}");
    let forced = fake.init(&scaffold.project(), &["--source", &scaffold.source(), "--force"], false);
    assert_eq!(forced.status.code(), Some(0), "{}", PiperineProcess::text(&forced.stderr));
    assert!(std::fs::read_to_string(scaffold.test_file()).expect("the test").contains("import piperine"));
}

#[test]
fn py_init_names_the_failing_step() {
    // PYH-17.2: a missing project, source, interpreter, run or a failed install fails with
    // exit 1 and an error that names the step; a failed install leaves no test file
    let (fake, scaffold) = (RecordingInterpreter::new(), ProjectCopy::new());
    let source = scaffold.source();

    let empty = tempfile::tempdir().expect("temporary");
    let out = fake.init(empty.path(), &["--source", &source], false);
    assert_eq!(PiperineProcess::failed(&out, 1), "error: project .: there is no `Piperine.toml` in this directory\n", "no Piperine.toml");

    let out = fake.init(&scaffold.project(), &["--source", "/no/such/source"], false);
    assert!(PiperineProcess::failed(&out, 1).starts_with("error: source /no/such/source"), "missing source");

    let out = fake.init(&scaffold.project(), &["--source", &source, "--run", "nope"], false);
    assert_eq!(PiperineProcess::failed(&out, 1), "error: run `nope`: the project . has no such run; the available runs are: op, step\n", "unknown run");

    let out = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_piperine"))).args(["py", "init", "--python", "/no/such/python", "--source", &source]).current_dir(scaffold.project()).output().expect("runs");
    assert!(PiperineProcess::failed(&out, 1).starts_with("error: interpreter `/no/such/python`"), "missing interpreter");
    assert!(!scaffold.test_file().exists() && !scaffold.project().join(".venv").exists(), "nothing was written");

    let out = fake.init(&scaffold.project(), &["--source", &source], true);
    let err = PiperineProcess::failed(&out, 1);
    assert!(err.contains("pip exploded") && err.contains("error: install:"), "failed install:\n{err}");
    assert!(!scaffold.test_file().exists(), "a failed install leaves no test");
}
