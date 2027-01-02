//! `PyInitCommand`: `piperine py init`, the setup of a project's Python environment.
//! It resolves the `piperine-python` source and the interpreter, creates or reuses the virtual
//! environment, installs the local package and pytest into it, and writes the starting test
//! `tests/test_piperine.py`. It never changes `Piperine.toml`, never runs pytest or discovers
//! tests, and never falls back to another environment: each failing step is named in the error.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use piperine_api::Project;

use crate::cli::Out;
use crate::exit::CliExit;

/// The variable that names the `piperine-python` source.
const SOURCE_VARIABLE: &str = "PIPERINE_PYTHON_SOURCE";

/// The variable that names the interpreter.
const PYTHON_VARIABLE: &str = "PYTHON";

/// Where the checkout keeps the package's manifest, below the checkout root.
const SOURCE_MANIFEST: &str = "crates/piperine-python/pyproject.toml";

/// The starting test, under the project.
const TEST_FILE: &str = "tests/test_piperine.py";

/// `piperine py init`: the project and the choices that shape its environment.
pub struct PyInitCommand {
    /// The project directory; the current directory when none is named.
    pub directory: Option<PathBuf>,
    /// The `piperine-python` source to install: its directory, or a wheel built from it.
    pub source: Option<PathBuf>,
    /// The interpreter that creates the venv.
    pub python: Option<String>,
    /// The virtual environment; `<directory>/.venv` when none is named.
    pub venv: Option<PathBuf>,
    /// The run the generated test runs.
    pub run: Option<String>,
    /// Replace an existing starting test.
    pub force: bool,
}

impl PyInitCommand {
    /// Exit 0 after reporting the venv and the test file; exit 1 with `error: <step>: <cause>`
    /// when a step fails, leaving no test file that claims success.
    pub fn execute(&self, out: &Out, err: &mut dyn Write) -> CliExit {
        match self.setup(out) {
            Ok(()) => CliExit::Done,
            Err(message) => {
                // a closed standard error leaves nothing to tell; the command fails either way
                let _ = writeln!(err, "error: {message}");
                CliExit::Failed
            }
        }
    }

    /// Runs every step in order; the first failure is the error.
    fn setup(&self, out: &Out) -> Result<(), String> {
        let directory = self.directory.clone().unwrap_or_else(|| PathBuf::from("."));
        if !directory.join("Piperine.toml").is_file() {
            return Err(format!("project {}: there is no `Piperine.toml` in this directory", directory.display()));
        }
        let project = Project::at(&directory).map_err(|failure| format!("project {}: {failure}", directory.display()))?;
        if let Some(run) = &self.run {
            if !project.runs().iter().any(|spec| spec.name == *run) {
                let available: Vec<&str> = project.runs().iter().map(|spec| spec.name.as_str()).collect();
                return Err(format!("run `{run}`: the project {} has no such run; the available runs are: {}", directory.display(), available.join(", ")));
            }
        }
        let source = self.resolve_source(&directory)?;
        let python = self.resolve_python()?;
        let venv = self.venv.clone().unwrap_or_else(|| directory.join(".venv"));
        let venv_python = VirtualEnvironment::python_of(&venv);
        let mut report = Vec::new();
        if venv_python.is_file() {
            report.push(format!("reused {}", venv.display()));
        } else {
            Self::run(Command::new(&python).args(["-m", "venv"]).arg(&venv), "venv", &format!("`{python} -m venv {}`", venv.display()))?;
            report.push(format!("created {}", venv.display()));
        }
        let mut install = Command::new(&venv_python);
        install.args(["-m", "pip", "install"]);
        if source.is_dir() {
            // a directory is built here, for minutes: pip shows the build's own output, as it comes, only when asked
            install.arg("--verbose");
        }
        Self::run(install.arg(&source).arg("pytest"), "install", &format!("`pip install {} pytest` in {}", source.display(), venv.display()))?;
        let test = directory.join(TEST_FILE);
        if test.exists() && !self.force {
            report.push(format!("kept {} (use --force to replace it)", test.display()));
        } else {
            let name = project.name();
            Self::write_test(&test, &StartingTest::text(name, self.run.as_deref()))?;
            report.push(format!("wrote {}", test.display()));
        }
        let mut out = out.borrow_mut();
        for line in report {
            writeln!(out, "{line}").map_err(|error| format!("standard output: {error}"))?;
        }
        out.flush().map_err(|error| format!("standard output: {error}"))
    }

    /// The `piperine-python` source: `--source`, else `PIPERINE_PYTHON_SOURCE`, else the checkout
    /// found upward from the project, then from the working directory. A named source is a built wheel file or a
    /// directory that holds a `pyproject.toml`.
    fn resolve_source(&self, directory: &Path) -> Result<PathBuf, String> {
        let named = self.source.clone().or_else(|| std::env::var_os(SOURCE_VARIABLE).filter(|v| !v.is_empty()).map(PathBuf::from));
        if let Some(source) = named {
            let wheel = source.is_file() && source.extension().is_some_and(|extension| extension == "whl");
            if wheel || source.join("pyproject.toml").is_file() {
                return Ok(source);
            }
            return Err(format!("source {}: no wheel and no pyproject.toml there; pass --source or set {SOURCE_VARIABLE} to a built wheel or the piperine-python directory", source.display()));
        }
        let here = std::env::current_dir().ok();
        for start in [std::fs::canonicalize(directory).ok(), here].into_iter().flatten() {
            for ancestor in start.ancestors() {
                if ancestor.join(SOURCE_MANIFEST).is_file() {
                    return Ok(ancestor.join("crates/piperine-python"));
                }
            }
        }
        Err(format!("source: no {SOURCE_MANIFEST} found upward from {}; pass --source or set {SOURCE_VARIABLE}", directory.display()))
    }

    /// The interpreter: `--python`, else `PYTHON`, else the first of `python3` and `python` that runs.
    fn resolve_python(&self) -> Result<String, String> {
        if let Some(python) = self.python.clone().or_else(|| std::env::var(PYTHON_VARIABLE).ok().filter(|v| !v.is_empty())) {
            return Self::probe(&python).map(|()| python);
        }
        let mut last = String::new();
        for candidate in ["python3", "python"] {
            match Self::probe(candidate) {
                Ok(()) => return Ok(candidate.to_string()),
                Err(message) => last = message,
            }
        }
        Err(last)
    }

    /// `Ok` when `python --version` runs.
    fn probe(python: &str) -> Result<(), String> {
        match Command::new(python).arg("--version").output() {
            Ok(output) if output.status.success() => Ok(()),
            Ok(output) => Err(format!("interpreter `{python}`: `--version` exited with {}", output.status)),
            Err(error) => Err(format!("interpreter `{python}`: {error}; pass --python or set {PYTHON_VARIABLE}")),
        }
    }

    /// Runs `command`; a failure to start or a non-zero exit is an error naming `step`.
    fn run(command: &mut Command, step: &str, what: &str) -> Result<(), String> {
        match command.status() {
            Ok(status) if status.success() => Ok(()),
            Ok(status) => Err(format!("{step}: {what} exited with {status}")),
            Err(error) => Err(format!("{step}: {what} did not start: {error}")),
        }
    }

    /// Writes `text` to `path`, creating its directory.
    fn write_test(path: &Path, text: &str) -> Result<(), String> {
        let io = |error: std::io::Error| format!("test file {}: {error}", path.display());
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(io)?;
        }
        std::fs::write(path, text).map_err(io)
    }
}

/// Where a virtual environment keeps its interpreter.
struct VirtualEnvironment;

impl VirtualEnvironment {
    /// The interpreter inside `venv`, by the platform's layout.
    fn python_of(venv: &Path) -> PathBuf {
        if cfg!(windows) { venv.join("Scripts").join("python.exe") } else { venv.join("bin").join("python") }
    }
}

/// The text of the starting test.
struct StartingTest;

impl StartingTest {
    /// A test that opens the project, and with `run` also runs that run and checks the table is not empty.
    fn text(name: &str, run: Option<&str>) -> String {
        let mut text = format!(
            "\"\"\"A starting test of the `{name}` project, run with pytest from this environment.\"\"\"\n\nfrom pathlib import Path\n\nimport piperine\n\nPROJECT = Path(__file__).resolve().parent.parent\n\n\ndef test_the_project_opens():\n    project = piperine.Project.open(PROJECT)\n    assert project.name == \"{name}\"\n"
        );
        if let Some(run) = run {
            text.push_str(&format!("\n\ndef test_the_run_runs():\n    with piperine.Session(PROJECT, {run:?}) as session:\n        table = session.run()\n    assert len(table) > 0\n"));
        }
        text
    }
}
