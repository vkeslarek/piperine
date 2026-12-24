//! `DependencyTree`: the packages of a resolved project as the lines of a tree.

use std::path::PathBuf;

use crate::manifest::Version;
use crate::resolver::PackageGraph;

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
    pub fn of(_graph: &PackageGraph) -> DependencyTree {
        // not built yet (cli-packages T11): no command asks for a tree before then
        DependencyTree { lines: Vec::new() }
    }
}
