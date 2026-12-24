//! `TreeCommand`: `piperine tree`.

use std::io::Write;
use std::path::PathBuf;

use piperine_api::{Packages, Resolution, TreeLine, TreeSource};

use crate::cli::Out;
use crate::commands::add::PackageReport;
use crate::exit::CliExit;

/// `piperine tree`: the package whose dependencies are listed.
pub struct TreeCommand {
    /// Package directory, or discover one upward from the current directory.
    pub project: Option<PathBuf>,
    /// What `--locked` and `--offline` allow of the resolution.
    pub resolution: Resolution,
}

impl TreeCommand {
    /// Exit 0 with a line per package of the resolved project, else exit 1 with the failure.
    pub fn execute(&self, out: &Out, err: &mut dyn Write) -> CliExit {
        let tree = Packages::root(self.project.as_deref()).and_then(|root| Packages::tree(&root, self.resolution));
        PackageReport::write(tree.map(|tree| tree.lines.iter().map(Self::line).collect()), out, err)
    }

    /// Two spaces a level, the dependency's key when it is not the package's name, the package and where it comes from,
    /// and ` (*)` for one listed before.
    fn line(line: &TreeLine) -> String {
        let key = if line.dependency == line.package { String::new() } else { format!("{}: ", line.dependency) };
        let source = match &line.source {
            TreeSource::Root => String::new(),
            TreeSource::Path(path) => format!(" (path {})", path.display()),
            TreeSource::Git { url, commit } => format!(" (git {url} {commit})"),
        };
        let repeated = if line.repeated { " (*)" } else { "" };
        format!("{}{key}{} v{}{source}{repeated}", "  ".repeat(line.depth), line.package, line.version)
    }
}
