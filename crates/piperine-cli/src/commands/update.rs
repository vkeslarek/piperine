//! `UpdateCommand`: `piperine update`.

use std::io::Write;
use std::path::PathBuf;

use piperine_api::{Failure, Resolution};

use crate::cli::Out;
use crate::exit::CliExit;
use crate::render::diagnostic::DiagnosticReport;

/// `piperine update`: the package and the lockfile entry to resolve again.
pub struct UpdateCommand {
    /// Package directory, or discover one upward from the current directory.
    pub project: Option<PathBuf>,
    /// What `--locked` and `--offline` allow of the resolution.
    pub resolution: Resolution,
    /// The package of the lockfile to update; every one when none is named.
    pub name: Option<String>,
}

impl UpdateCommand {
    /// Runs the command.
    pub fn execute(&self, _out: &Out, err: &mut dyn Write) -> CliExit {
        let failure = Failure::Host { code: "P0001", message: "`piperine update` is not built yet (cli-packages T19)".to_string() };
        // a closed standard error leaves nothing to tell; the command fails either way
        let _ = DiagnosticReport::write(&failure, err);
        CliExit::Failed
    }
}
