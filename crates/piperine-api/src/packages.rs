//! `Packages`: the package operations of the command line (`add`, `remove`, `update`, `tree`). The rules of each are here:
//! the name a dependency takes, what is refused and what is restored when a resolution fails.

use std::path::{Path, PathBuf};

pub use piperine_project::{DependencyTree, GitRef, LockChange, ManifestSource, TreeLine, TreeSource};

use crate::failure::Failure;
use crate::project::Resolution;

/// The dependency a package gained.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedDependency {
    /// The key it has in `[dependencies]`.
    pub name: String,
    /// The source written for it.
    pub source: ManifestSource,
}

/// The package operations of the command line.
pub struct Packages;

impl Packages {
    /// The package directory a command works in: `directory`, else the nearest `Piperine.toml` upward from the working
    /// directory (`E0170` when none). Nothing is resolved.
    pub fn root(_directory: Option<&Path>) -> Result<PathBuf, Failure> {
        Err(Packages::unbuilt("finding the package of a command is not built yet (cli-packages T15)"))
    }

    /// Adds a dependency, resolves, and on any failure restores the manifest.
    pub fn add(_root: &Path, _name: Option<&str>, _source: &ManifestSource, _resolution: Resolution) -> Result<AddedDependency, Failure> {
        Err(Packages::unbuilt("adding a dependency is not built yet (cli-packages T15)"))
    }

    /// Removes a dependency and resolves, which drops its lockfile entries; on a failure the manifest is restored.
    pub fn remove(_root: &Path, _name: &str, _resolution: Resolution) -> Result<(), Failure> {
        Err(Packages::unbuilt("removing a dependency is not built yet (cli-packages T15)"))
    }

    /// Resolves again every recorded commit, or those of `package`; the changes of commit.
    pub fn update(_root: &Path, _package: Option<&str>, _resolution: Resolution) -> Result<Vec<LockChange>, Failure> {
        Err(Packages::unbuilt("updating the lockfile is not built yet (cli-packages T15)"))
    }

    /// The tree of the resolved project.
    pub fn tree(_root: &Path, _resolution: Resolution) -> Result<DependencyTree, Failure> {
        Err(Packages::unbuilt("the tree of a package is not built yet (cli-packages T15)"))
    }

    /// The refusal of an operation that is not built.
    fn unbuilt(message: &str) -> Failure {
        Failure::Host { code: "P0001", message: message.to_string() }
    }
}
