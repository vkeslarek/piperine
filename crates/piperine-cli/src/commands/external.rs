//! `ExternalCommand`: `piperine <name>` for a name the binary does not have, which runs the program `piperine-<name>` of
//! `PATH`.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::PathBuf;

use piperine_api::Failure;

use crate::cli::Out;
use crate::exit::CliExit;
use crate::render::diagnostic::DiagnosticReport;

/// `piperine <name> [args]`: the name and what was written after it.
pub struct ExternalCommand {
    /// The command's name.
    pub name: String,
    /// The arguments of the program.
    pub arguments: Vec<OsString>,
}

impl ExternalCommand {
    /// Runs `piperine-<name>` and exits with its code.
    pub fn execute(&self, _out: &Out, err: &mut dyn Write) -> CliExit {
        let failure = Failure::Host { code: "P0001", message: "running an external command is not built yet (cli-packages T33)".to_string() };
        // a closed standard error leaves nothing to tell; the command fails either way
        let _ = DiagnosticReport::write(&failure, err);
        CliExit::Failed
    }
}

/// The `piperine-*` programs of `PATH`.
pub struct ExternalPrograms;

impl ExternalPrograms {
    /// The file `piperine-<name>` (with the platform's executable suffix) in the first directory of `path` that holds it
    /// as an executable file.
    pub fn find(_name: &str, _path: &OsStr) -> Option<PathBuf> {
        // not built yet (cli-packages T33): the command that asks refuses before then
        None
    }

    /// Every command name `piperine-*` gives in `path`, once, sorted.
    pub fn names(_path: &OsStr) -> Vec<String> {
        // not built yet (cli-packages T33): the command that asks refuses before then
        Vec::new()
    }
}
