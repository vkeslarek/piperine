//! `AddCommand`: `piperine add`; [`PackageReport`], how each package command tells what it did.

use std::io::Write;
use std::path::{Path, PathBuf};

use piperine_api::{AddedDependency, Failure, GitRef, ManifestSource, Packages, Resolution};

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
    /// Exit 0 with `added <name> (<source>)`, else exit 1 with the failure and the manifest as it was.
    pub fn execute(&self, out: &Out, err: &mut dyn Write) -> CliExit {
        let added = Packages::root(self.project.as_deref()).and_then(|root| self.add(&root));
        PackageReport::write(added.map(|added| vec![format!("added {} ({})", added.name, Self::described(&added.source))]), out, err)
    }

    /// Adds the dependency to the package at `root`, a relative `--path` read from the directory the command runs in.
    fn add(&self, root: &Path) -> Result<AddedDependency, Failure> {
        let here = std::env::current_dir().map_err(|error| Failure::Io { path: ".".into(), error })?;
        let source = Packages::written_source(root, &here, &self.source)?;
        Packages::add(root, self.name.as_deref(), &source, self.resolution)
    }

    /// `path <path>`, or `git <url>` with the reference the manifest names.
    fn described(source: &ManifestSource) -> String {
        match source {
            ManifestSource::Path(path) => format!("path {path}"),
            ManifestSource::Git { url, reference } => match reference {
                GitRef::DefaultBranch => format!("git {url}"),
                GitRef::Branch(branch) => format!("git {url} branch {branch}"),
                GitRef::Tag(tag) => format!("git {url} tag {tag}"),
                GitRef::Rev(rev) => format!("git {url} rev {rev}"),
            },
        }
    }
}

/// What a package command prints: its lines on standard output, or the failure on standard error and nothing else.
pub(crate) struct PackageReport;

impl PackageReport {
    /// Exit 0 with every line of `done` written, else exit 1 with the report of its failure.
    pub(crate) fn write(done: Result<Vec<String>, Failure>, out: &Out, err: &mut dyn Write) -> CliExit {
        match done {
            Ok(lines) => {
                let mut out = out.borrow_mut();
                let wrote = lines.iter().try_for_each(|line| writeln!(out, "{line}")).and_then(|()| out.flush());
                match wrote {
                    Ok(()) => CliExit::Done,
                    Err(error) => {
                        // a closed standard error leaves nothing to tell; the command fails either way
                        let _ = writeln!(err, "error: cannot write to standard output: {error}");
                        CliExit::Failed
                    }
                }
            }
            Err(failure) => {
                // as above
                let _ = DiagnosticReport::write(&failure, err);
                CliExit::Failed
            }
        }
    }
}
