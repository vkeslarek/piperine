//! `RemoveCommand`: `piperine remove`.

use std::io::Write;
use std::path::PathBuf;

use piperine_api::{Packages, Resolution};

use crate::cli::Out;
use crate::commands::add::PackageReport;
use crate::exit::CliExit;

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
    /// Exit 0 with `removed <name>`, else exit 1 with the failure and the manifest as it was.
    pub fn execute(&self, out: &Out, err: &mut dyn Write) -> CliExit {
        let removed = Packages::root(self.project.as_deref()).and_then(|root| Packages::remove(&root, &self.name, self.resolution));
        PackageReport::write(removed.map(|()| vec![format!("removed {}", self.name)]), out, err)
    }
}
