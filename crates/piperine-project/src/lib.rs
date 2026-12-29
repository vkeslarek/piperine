//! Packages: the manifest, the dependencies it names and the lockfile that pins them.
//!
//! - `manifest`: `Piperine.toml` read into a `ProjectManifest`; `lockfile`: `Piperine.lock`;
//! - `resolver`: the walk from the root package that locates every dependency; `git`: the checkouts of git packages;
//! - `manifest_edit`: a change of `[dependencies]` that keeps every other byte; `dependency_tree`: the resolved packages
//!   as the lines of a tree;
//! - `error`: a fault found while reading a package, as a coded diagnostic.
//!
//! Data path: `ProjectManifest` → `Resolver` → `PackageGraph` → `Lockfile`, whose faults are a `PackageError`.

#![deny(missing_docs)]

use std::path::{Path, PathBuf};

use piperine_language::pom::Design;

pub mod dependency_tree;
pub mod error;
pub mod git;
pub mod lockfile;
pub mod manifest;
pub mod manifest_edit;
pub mod resolver;

pub use dependency_tree::{DependencyTree, TreeLine, TreeSource};
pub use error::PackageError;
pub use lockfile::{LockChange, LockedPackage, Lockfile};
pub use manifest_edit::{ManifestEdit, ManifestEditError};
pub use manifest::{Dependency, GitRef, ProjectManifest, Package, Requirement, ManifestSource, Version};
pub use git::GitCheckout;
pub use resolver::{LockUpdate, ResolverOptions, PackageGraph, ResolvedPackage, Resolver};

/// A project: the directory holding a `Piperine.toml`.
pub struct ProjectRoot;

impl ProjectRoot {
    /// Finds the root directory of the current project by looking for Piperine.toml.
    /// Starts from `current_dir` and traverses up the directory tree.
    pub fn find_root(current_dir: &Path) -> Option<PathBuf> {
        let mut dir = current_dir.to_path_buf();
        loop {
            if dir.join("Piperine.toml").exists() {
                return Some(dir);
            }
            if !dir.pop() {
                return None;
            }
        }
    }

    /// Resolve the package at `dir` and read every crate of its graph, `std` last. A package error
    /// returns no design; a language error is a diagnostic of the design that is returned.
    pub fn load(dir: &Path) -> Result<Design, Vec<PackageError>> {
        let packages = Resolver::resolve(dir, ResolverOptions::default())?;
        Ok(Design::load_crates(packages.graph))
    }
}
