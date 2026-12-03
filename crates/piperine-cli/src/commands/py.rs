//! `PyInitCommand`: `piperine py init` (PYH-17), the setup of a project's Python environment.
//! This module holds the command's shape; the setup itself is written by the task that follows.

use std::io::Write;
use std::path::PathBuf;

use crate::cli::Out;
use crate::exit::CliExit;

/// `piperine py init`: the project and the choices that shape its environment.
pub struct PyInitCommand {
    /// The project directory; the current directory when none is named.
    pub dir: Option<PathBuf>,
    /// The `piperine-python` source to install.
    pub source: Option<PathBuf>,
    /// The interpreter that creates the venv.
    pub python: Option<String>,
    /// The virtual environment; `<dir>/.venv` when none is named.
    pub venv: Option<PathBuf>,
    /// The run the generated test runs.
    pub run: Option<String>,
    /// Replace an existing starting test.
    pub force: bool,
}

impl PyInitCommand {
    /// Exit 1 with an error naming the step that is not written yet.
    pub fn execute(&self, _out: &Out, err: &mut dyn Write) -> CliExit {
        // a closed standard error leaves nothing to tell; the command fails either way
        let _ = writeln!(err, "error: `piperine py init` is not implemented yet: the setup step has no code");
        CliExit::Failed
    }
}
