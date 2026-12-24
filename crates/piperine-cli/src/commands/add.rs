//! `AddCommand`: `piperine add`.

use std::io::Write;
use std::path::PathBuf;

use piperine_api::{ManifestSource, Failure, Resolution};

use crate::cli::Out;
use crate::exit::CliExit;
use crate::render::diagnostic::DiagnosticReport;

/// `piperine add`: the package, and the dependency to write in it.
pub struct AddCommand {
    /// Package directory, or discover one upward from the current directory.
    pub project: Option<PathBuf>,
    /// What `--locked` and `--offline` allow of the resolution.
    pub resolution: Resolution,
    /// The dependency's key; chosen from the source when none is given.
    pub name: Option<String>,
    /// Where the dependency is.
    pub source: ManifestSource,
}

impl AddCommand {
    /// Runs the command.
    pub fn execute(&self, _out: &Out, err: &mut dyn Write) -> CliExit {
        let failure = Failure::Host { code: "P0001", message: "`piperine add` is not built yet (cli-packages T16)".to_string() };
        // a closed standard error leaves nothing to tell; the command fails either way
        let _ = DiagnosticReport::write(&failure, err);
        CliExit::Failed
    }
}
