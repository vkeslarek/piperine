//! `UpdateCommand`: `piperine update`.

use std::io::Write;
use std::path::PathBuf;

use piperine_api::{LockChange, Packages, Resolution};

use crate::cli::Out;
use crate::commands::add::PackageReport;
use crate::exit::CliExit;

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
    /// Exit 0 with `updated <package> <before> -> <after>` for each package whose commit changed, else exit 1 with the
    /// failure.
    pub fn execute(&self, out: &Out, err: &mut dyn Write) -> CliExit {
        let changes = Packages::root(self.project.as_deref()).and_then(|root| Packages::update(&root, self.name.as_deref(), self.resolution));
        PackageReport::write(changes.map(|changes| changes.iter().filter_map(Self::line).collect()), out, err)
    }

    /// The line of a package that moved; none for one added or gone.
    fn line(change: &LockChange) -> Option<String> {
        let (before, after) = (change.before.as_ref()?, change.after.as_ref()?);
        Some(format!("updated {} {before} -> {after}", change.name))
    }
}
