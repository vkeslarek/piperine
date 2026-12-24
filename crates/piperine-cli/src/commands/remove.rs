//! `RemoveCommand`: `piperine remove`.

use std::io::Write;
use std::path::PathBuf;

use piperine_api::{Failure, Resolution};

use crate::cli::Out;
use crate::exit::CliExit;
use crate::render::diagnostic::DiagnosticReport;

/// `piperine remove`: the package and the dependency to take out of it.
pub struct RemoveCommand {
    /// Package directory, or discover one upward from the current directory.
    pub project: Option<PathBuf>,
    /// What `--locked` and `--offline` allow of the resolution.
    pub resolution: Resolution,
    /// The dependency's key.
    pub name: String,
}

impl RemoveCommand {
    /// Runs the command.
    pub fn execute(&self, _out: &Out, err: &mut dyn Write) -> CliExit {
        let failure = Failure::Host { code: "P0001", message: "`piperine remove` is not built yet (cli-packages T17)".to_string() };
        // a closed standard error leaves nothing to tell; the command fails either way
        let _ = DiagnosticReport::write(&failure, err);
        CliExit::Failed
    }
}
