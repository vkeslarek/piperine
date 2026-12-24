//! `TreeCommand`: `piperine tree`.

use std::io::Write;
use std::path::PathBuf;

use piperine_api::{Failure, Resolution};

use crate::cli::Out;
use crate::exit::CliExit;
use crate::render::diagnostic::DiagnosticReport;

/// `piperine tree`: the package whose dependencies are listed.
pub struct TreeCommand {
    /// Package directory, or discover one upward from the current directory.
    pub project: Option<PathBuf>,
    /// What `--locked` and `--offline` allow of the resolution.
    pub resolution: Resolution,
}

impl TreeCommand {
    /// Runs the command.
    pub fn execute(&self, _out: &Out, err: &mut dyn Write) -> CliExit {
        let failure = Failure::Host { code: "P0001", message: "`piperine tree` is not built yet (cli-packages T18)".to_string() };
        // a closed standard error leaves nothing to tell; the command fails either way
        let _ = DiagnosticReport::write(&failure, err);
        CliExit::Failed
    }
}
