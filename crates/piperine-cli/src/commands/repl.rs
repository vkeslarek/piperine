//! `ReplCommand`: `piperine repl`.

use std::io::Write;
use std::path::PathBuf;

use piperine_api::{Failure, Resolution};

use crate::cli::Out;
use crate::exit::CliExit;
use crate::render::diagnostic::DiagnosticReport;

/// `piperine repl`: the package and the run the shell opens first.
pub struct ReplCommand {
    /// Package directory, or discover one upward from the current directory.
    pub project: Option<PathBuf>,
    /// What `--locked` and `--offline` allow of the resolution.
    pub resolution: Resolution,
    /// The run to open first.
    pub run: Option<String>,
}

impl ReplCommand {
    /// Runs the command.
    pub fn execute(&self, _out: &Out, err: &mut dyn Write) -> CliExit {
        let failure = Failure::Host { code: "P0001", message: "`piperine repl` is not built yet (cli-packages T37)".to_string() };
        // a closed standard error leaves nothing to tell; the command fails either way
        let _ = DiagnosticReport::write(&failure, err);
        CliExit::Failed
    }
}
