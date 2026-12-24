//! `DependencyTree`: the lines of a resolved project.

use std::path::{Path, PathBuf};

use piperine_project::manifest::Version;
use piperine_project::{DependencyTree, TreeLine, TreeSource};

use crate::resolved_graph::ResolvedGraph;
use crate::support::{GitRepository, PackageDirectory};

/// The lines a tree is expected to hold, written by hand.
struct Expected;

impl Expected {
    /// A line of version `1.<minor>.0`.
    fn line(depth: usize, dependency: &str, package: &str, minor: u64, source: TreeSource, repeated: bool) -> TreeLine {
        let version = Version { major: 1, minor, patch: 0 };
        TreeLine { depth, dependency: dependency.to_string(), package: package.to_string(), version, source, repeated }
    }

    /// A `path` source.
    fn path(path: &str) -> TreeSource {
        TreeSource::Path(PathBuf::from(path))
    }

    /// The lines of the resolved package at `root`.
    fn tree(root: &Path) -> Vec<TreeLine> {
        DependencyTree::of(&ResolvedGraph::ok(root)).lines
    }
}

#[test]
fn a_package_alone_is_one_line() {
    let (_directory, base) = PackageDirectory::workspace();
    let app = PackageDirectory::package(&base.join("app"), "app", "1.2.0", &[], "");
    assert_eq!(Expected::tree(&app), [Expected::line(0, "app", "app", 2, TreeSource::Root, false)]);
}

#[test]
fn dependencies_are_listed_in_manifest_order_under_their_dependent() {
    let (_directory, base) = PackageDirectory::workspace();
    PackageDirectory::package(&base.join("leaf"), "leaf", "1.3.0", &[], "");
    PackageDirectory::package(&base.join("zed"), "zed", "1.1.0", &["leaf = { path = \"../leaf\" }"], "");
    PackageDirectory::package(&base.join("abc"), "abc", "1.2.0", &[], "");
    let deps = ["zed = { path = \"../zed\" }", "abc = { path = \"../abc\" }"];
    let app = PackageDirectory::package(&base.join("app"), "app", "1.0.0", &deps, "");
    assert_eq!(
        Expected::tree(&app),
        [
            Expected::line(0, "app", "app", 0, TreeSource::Root, false),
            Expected::line(1, "zed", "zed", 1, Expected::path("../zed"), false),
            Expected::line(2, "leaf", "leaf", 3, Expected::path("../leaf"), false),
            Expected::line(1, "abc", "abc", 2, Expected::path("../abc"), false),
        ]
    );
}

#[test]
fn a_package_reached_twice_is_marked_and_not_expanded() {
    let (_directory, base) = PackageDirectory::workspace();
    PackageDirectory::package(&base.join("leaf"), "leaf", "1.3.0", &[], "");
    PackageDirectory::package(&base.join("shared"), "shared", "1.2.0", &["leaf = { path = \"../leaf\" }"], "");
    PackageDirectory::package(&base.join("left"), "left", "1.1.0", &["shared = { path = \"../shared\" }"], "");
    let deps = ["left = { path = \"../left\" }", "shared = { path = \"../shared\" }"];
    let app = PackageDirectory::package(&base.join("app"), "app", "1.0.0", &deps, "");
    assert_eq!(
        Expected::tree(&app),
        [
            Expected::line(0, "app", "app", 0, TreeSource::Root, false),
            Expected::line(1, "left", "left", 1, Expected::path("../left"), false),
            Expected::line(2, "shared", "shared", 2, Expected::path("../shared"), false),
            Expected::line(3, "leaf", "leaf", 3, Expected::path("../leaf"), false),
            Expected::line(1, "shared", "shared", 2, Expected::path("../shared"), true),
        ]
    );
}

#[test]
fn a_git_dependency_carries_its_url_and_commit() {
    let (_directory, base) = PackageDirectory::workspace();
    let repository = GitRepository::repository(&base.join("remote"));
    let files = PackageDirectory::package_files("lib", "1.1.0", "");
    let commit = GitRepository::commit(&repository, &ResolvedGraph::files(&files), "one").to_string();
    let url = GitRepository::url(&repository);
    let dependency = format!("lib = {{ git = \"{url}\" }}");
    let app = PackageDirectory::package(&base.join("app"), "app", "1.0.0", &[dependency.as_str()], "");
    let lines = Expected::tree(&app);
    assert_eq!(commit.len(), 40);
    assert_eq!(lines[1], Expected::line(1, "lib", "lib", 1, TreeSource::Git { url, commit }, false));
    assert_eq!(lines.len(), 2);
}

#[test]
fn a_dependency_under_another_key_keeps_both_names() {
    let (_directory, base) = PackageDirectory::workspace();
    PackageDirectory::package(&base.join("resistor"), "resistor", "1.1.0", &[], "");
    let dependency = "res = { path = \"../resistor\", package = \"resistor\" }";
    let app = PackageDirectory::package(&base.join("app"), "app", "1.0.0", &[dependency], "");
    assert_eq!(Expected::tree(&app)[1], Expected::line(1, "res", "resistor", 1, Expected::path("../resistor"), false));
}
