//! `DependencyTree`: the packages of a resolved project as the lines of a tree.

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::manifest::{Dependency, ManifestSource, Version};
use crate::resolver::{PackageGraph, ResolvedPackage};

/// Where a line of the tree comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeSource {
    /// The root package.
    Root,
    /// A `path` dependency, as its manifest writes the path.
    Path(PathBuf),
    /// A git dependency.
    Git {
        /// The URL as written.
        url: String,
        /// The commit it resolved to.
        commit: String,
    },
}

/// One line of the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeLine {
    /// 0 for the root package.
    pub depth: usize,
    /// The key of the dependency in its dependent's manifest; the package's name for the root.
    pub dependency: String,
    /// The package's name.
    pub package: String,
    /// The package's version.
    pub version: Version,
    /// Where the package comes from.
    pub source: TreeSource,
    /// Listed before: its dependencies are not listed again.
    pub repeated: bool,
}

/// The packages of a resolved project, depth first, each dependency in manifest order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyTree {
    /// The lines, the root package's first.
    pub lines: Vec<TreeLine>,
}

impl DependencyTree {
    /// The tree of `graph`.
    pub fn of(graph: &PackageGraph) -> DependencyTree {
        let mut walk = TreeWalk { graph, listed: BTreeSet::new(), lines: Vec::new() };
        if let Some(root) = graph.packages.first() {
            walk.list(root, 0, root.manifest.package.name.clone(), TreeSource::Root);
        }
        DependencyTree { lines: walk.lines }
    }
}

/// The depth-first walk that writes the lines of a tree.
struct TreeWalk<'g> {
    /// The resolved project.
    graph: &'g PackageGraph,
    /// The crates listed already, by index.
    listed: BTreeSet<usize>,
    /// The lines so far.
    lines: Vec<TreeLine>,
}

impl<'g> TreeWalk<'g> {
    /// Lists `package`, reached as `dependency`, and its own dependencies when it was not listed before.
    fn list(&mut self, package: &'g ResolvedPackage, depth: usize, dependency: String, source: TreeSource) {
        let repeated = !self.listed.insert(package.crate_id.index());
        let manifest = &package.manifest.package;
        self.lines.push(TreeLine { depth, dependency, package: manifest.name.clone(), version: manifest.version, source, repeated });
        if repeated {
            return;
        }
        for wanted in &package.manifest.dependencies {
            let child = self.child(package, wanted);
            let source = match &wanted.source {
                ManifestSource::Path(path) => TreeSource::Path(PathBuf::from(path)),
                // The resolver gives every package of a git dependency its commit.
                ManifestSource::Git { url, .. } => TreeSource::Git { url: url.clone(), commit: child.commit.clone().unwrap_or_default() },
            };
            self.list(child, depth + 1, wanted.name.clone(), source);
        }
    }

    /// The package that the dependency `wanted` of `dependent` resolved to.
    fn child(&self, dependent: &ResolvedPackage, wanted: &Dependency) -> &'g ResolvedPackage {
        let edge = self.graph.graph.crates()[dependent.crate_id.index()].dependencies.iter().find(|edge| edge.name == wanted.name);
        let edge = edge.expect("the resolver gives each dependency of a manifest its edge in the crate graph");
        &self.graph.packages[edge.crate_id.index()]
    }
}
