//! `ListCommand`: `piperine --list`, the built-in commands and the external ones.

use std::io::Write;

use piperine_api::Failure;

use crate::cli::Out;
use crate::exit::CliExit;
use crate::render::diagnostic::DiagnosticReport;

/// `piperine --list`.
pub struct ListCommand;

impl ListCommand {
    /// Prints every command.
    pub fn execute(&self, _out: &Out, err: &mut dyn Write) -> CliExit {
        let failure = Failure::Host { code: "P0001", message: "`piperine --list` is not built yet (cli-packages T34)".to_string() };
        // a closed standard error leaves nothing to tell; the command fails either way
        let _ = DiagnosticReport::write(&failure, err);
        CliExit::Failed
    }
}
