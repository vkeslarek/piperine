//! Scope: `Piperine.lock`: the lockfile that records the commit
//! of each git package, its fixed format and order, the pin that survives a moved branch, and
//! (with `Options { update }`) the update, the pruning of stale entries, `E0176` for an invalid
//! file, and the offline resolution of a locked checkout. Every repository is a local one in a
//! temporary directory; no test contacts the network.

use super::resolved_graph::ResolvedGraph;
use crate::support;

use std::fs;
use std::path::Path;

use piperine_project::{LockUpdate, Lockfile, ResolverOptions, Resolver};
use support::{PackageDirectory, GitRepository};

/// The lockfile a resolution wrote beside an application.
struct LockFile;

impl LockFile {
    fn lock_of(app: &Path) -> String {
        fs::read_to_string(app.join("Piperine.lock")).unwrap()
    }
}

/// A repository holding one named package.
struct NamedRepository;

impl NamedRepository {
    /// A repository holding the package `name`, and its first commit.
    fn named_repository(dir: &Path, name: &str, lib_text: &str) -> (git2::Repository, git2::Oid) {
        let repo = GitRepository::repository(dir);
        let oid = GitRepository::commit(&repo, &ResolvedGraph::files(&PackageDirectory::package_files(name, "1.0.0", lib_text)), "first");
        (repo, oid)
    }
}

#[test]
fn the_lockfile_records_each_git_package() {
    let (_tmp, base) = PackageDirectory::workspace();
    let (util, util_oid) = NamedRepository::named_repository(&base.join("util-repo"), "util", "");
    let (cells, cells_oid) = NamedRepository::named_repository(&base.join("cells-repo"), "cells", "");
    GitRepository::tag(&cells, "v1", cells_oid);
    let app = PackageDirectory::package(
        &base.join("app"),
        "app",
        "1.0.0",
        &[&format!("util = {{ git = \"{}\" }}", GitRepository::url(&util)), &format!("cells = {{ git = \"{}\", tag = \"v1\" }}", GitRepository::url(&cells))],
        "",
    );
    ResolvedGraph::ok(&app);
    let expected = format!(
        "version = 1\n\n[[package]]\nname = \"cells\"\nversion = \"1.0.0\"\nsource = \"git+{}?tag=v1\"\ncommit = \"{cells_oid}\"\n\n[[package]]\nname = \"util\"\nversion = \"1.0.0\"\nsource = \"git+{}\"\ncommit = \"{util_oid}\"\n",
        GitRepository::url(&cells),
        GitRepository::url(&util)
    );
    assert_eq!(LockFile::lock_of(&app), expected);
    assert_eq!(util_oid.to_string().len(), 40);
    // `?branch=` and `?rev=` forms.
    let line_branch = format!("util = {{ git = \"{}\", branch = \"{}\" }}", GitRepository::url(&util), util.head().unwrap().shorthand().unwrap());
    let app = PackageDirectory::package(&base.join("app2"), "app2", "1.0.0", &[&line_branch], "");
    ResolvedGraph::ok(&app);
    assert!(LockFile::lock_of(&app).contains(&format!("source = \"git+{}?branch={}\"", GitRepository::url(&util), util.head().unwrap().shorthand().unwrap())));
    let app = PackageDirectory::package(&base.join("app3"), "app3", "1.0.0", &[&format!("util = {{ git = \"{}\", rev = \"{util_oid}\" }}", GitRepository::url(&util))], "");
    ResolvedGraph::ok(&app);
    assert!(LockFile::lock_of(&app).contains(&format!("source = \"git+{}?rev={util_oid}\"", GitRepository::url(&util))));
}

#[test]
fn a_locked_commit_is_kept_when_the_branch_moves() {
    let (_tmp, base) = PackageDirectory::workspace();
    let (util, first) = NamedRepository::named_repository(&base.join("util-repo"), "util", "// first\n");
    let app = PackageDirectory::package(&base.join("app"), "app", "1.0.0", &[&format!("util = {{ git = \"{}\" }}", GitRepository::url(&util))], "");
    ResolvedGraph::ok(&app);
    let second = GitRepository::commit(&util, &[("src/lib.msl", "// second\n")], "second");
    assert_ne!(first, second);
    let graph = ResolvedGraph::ok(&app);
    assert_eq!(graph.packages[1].commit, Some(first.to_string()));
    assert_eq!(fs::read_to_string(&graph.graph.crates()[1].root).unwrap(), "// first\n");
    assert!(LockFile::lock_of(&app).contains(&first.to_string()) && !LockFile::lock_of(&app).contains(&second.to_string()));
}

#[test]
fn no_git_package_no_lockfile() {
    let (_tmp, base) = PackageDirectory::workspace();
    let app = PackageDirectory::package(&base.join("app"), "app", "1.0.0", &["util = { path = \"../util\" }"], "");
    PackageDirectory::package(&base.join("util"), "util", "1.0.0", &[], "");
    ResolvedGraph::ok(&app);
    assert!(!app.join("Piperine.lock").exists());
}

#[test]
fn the_lockfile_is_deterministic() {
    let (_tmp, base) = PackageDirectory::workspace();
    let (util, _) = NamedRepository::named_repository(&base.join("util-repo"), "util", "");
    let (basis, _) = NamedRepository::named_repository(&base.join("base-repo"), "base", "");
    // `util` is written first; the lockfile still lists `base` first.
    let app = PackageDirectory::package(
        &base.join("app"),
        "app",
        "1.0.0",
        &[&format!("util = {{ git = \"{}\" }}", GitRepository::url(&util)), &format!("base = {{ git = \"{}\" }}", GitRepository::url(&basis))],
        "",
    );
    ResolvedGraph::ok(&app);
    let first = LockFile::lock_of(&app);
    ResolvedGraph::ok(&app);
    assert_eq!(LockFile::lock_of(&app), first);
    let names: Vec<&str> = first.lines().filter(|l| l.starts_with("name = ")).collect();
    assert_eq!(names, ["name = \"base\"", "name = \"util\""]);
    assert!(first.ends_with('\n') && !first.ends_with("\n\n"));
    // The same repository is not listed twice for two dependents.
    PackageDirectory::package(&base.join("mid"), "mid", "1.0.0", &[&format!("util = {{ git = \"{}\" }}", GitRepository::url(&util))], "");
    let app2 = PackageDirectory::package(&base.join("app2"), "app2", "1.0.0", &[&format!("util = {{ git = \"{}\" }}", GitRepository::url(&util)), "mid = { path = \"../mid\" }"], "");
    ResolvedGraph::ok(&app2);
    assert_eq!(LockFile::lock_of(&app2).matches("[[package]]").count(), 1);
}

#[test]
fn update_moves_the_lock_to_the_new_commit() {
    let (_tmp, base) = PackageDirectory::workspace();
    let (util, first) = NamedRepository::named_repository(&base.join("util-repo"), "util", "// first\n");
    let app = PackageDirectory::package(&base.join("app"), "app", "1.0.0", &[&format!("util = {{ git = \"{}\" }}", GitRepository::url(&util))], "");
    ResolvedGraph::ok(&app);
    let second = GitRepository::commit(&util, &[("src/lib.msl", "// second\n")], "second");
    let graph = Resolver::resolve(&app, ResolverOptions { update: LockUpdate::All, ..ResolverOptions::default() }).unwrap();
    assert_eq!(graph.packages[1].commit, Some(second.to_string()));
    assert_eq!(fs::read_to_string(&graph.graph.crates()[1].root).unwrap(), "// second\n");
    assert!(LockFile::lock_of(&app).contains(&second.to_string()) && !LockFile::lock_of(&app).contains(&first.to_string()));
    // Without the option the new pin holds.
    assert_eq!(ResolvedGraph::ok(&app).packages[1].commit, Some(second.to_string()));
}

#[test]
fn stale_entries_leave_the_lockfile() {
    let (_tmp, base) = PackageDirectory::workspace();
    let (util, first) = NamedRepository::named_repository(&base.join("util-repo"), "util", "// first\n");
    let default = util.head().unwrap().shorthand().unwrap().to_string();
    support::GitRepository::branch(&util, "dev", first);
    support::GitRepository::switch(&util, "dev");
    let dev = GitRepository::commit(&util, &[("src/lib.msl", "// dev\n")], "dev");
    support::GitRepository::switch(&util, &default);
    let app = PackageDirectory::package(&base.join("app"), "app", "1.0.0", &[&format!("util = {{ git = \"{}\", branch = \"{default}\" }}", GitRepository::url(&util))], "");
    ResolvedGraph::ok(&app);
    assert!(LockFile::lock_of(&app).contains(&first.to_string()) && LockFile::lock_of(&app).contains(&format!("?branch={default}")));
    // The `branch` is edited: the entry is replaced, not kept beside the new one.
    PackageDirectory::package(&base.join("app"), "app", "1.0.0", &[&format!("util = {{ git = \"{}\", branch = \"dev\" }}", GitRepository::url(&util))], "");
    let graph = ResolvedGraph::ok(&app);
    assert_eq!(graph.packages[1].commit, Some(dev.to_string()));
    let text = LockFile::lock_of(&app);
    assert_eq!(text.matches("[[package]]").count(), 1, "{text}");
    assert!(text.contains(&dev.to_string()) && text.contains("?branch=dev") && !text.contains(&first.to_string()), "{text}");
    // The dependency is removed: the entries go.
    PackageDirectory::package(&base.join("app"), "app", "1.0.0", &[], "");
    ResolvedGraph::ok(&app);
    assert_eq!(LockFile::lock_of(&app), "version = 1\n");
}

#[test]
fn an_invalid_lockfile_is_e0176() {
    let (_tmp, base) = PackageDirectory::workspace();
    let (util, _) = NamedRepository::named_repository(&base.join("util-repo"), "util", "");
    let app = PackageDirectory::package(&base.join("app"), "app", "1.0.0", &[&format!("util = {{ git = \"{}\" }}", GitRepository::url(&util))], "");
    for text in ["version = 1\n\n[[package]\nname = \"util", "version = 2\n", "[[package]]\nname = \"util\"\n"] {
        PackageDirectory::write(&app.join("Piperine.lock"), text);
        let mut errors = Resolver::resolve(&app, ResolverOptions::default()).err().expect("the lockfile was accepted");
        assert_eq!(errors.len(), 1, "{errors:?}");
        let error = errors.remove(0);
        assert_eq!(error.code(), "E0176", "{text}");
        assert_eq!(error.file, app.join("Piperine.lock"));
        assert_eq!(error.text, text);
        assert!(error.diagnostic.span().end <= text.len() + 1);
        assert!(!app.join("target/deps").exists(), "{text}: something was fetched");
    }
    let error = Resolver::resolve(&app, ResolverOptions { update: LockUpdate::All, ..ResolverOptions::default() }).err().unwrap().remove(0);
    assert_eq!(error.code(), "E0176");
}

#[test]
fn a_lockfile_error_at_the_end_of_the_text_marks_the_last_character() {
    // `toml` reports an empty span at the end of the text; a report underlines the character before it, as for a manifest
    let text = "version =";
    let error = Lockfile::parse(text).expect_err("the value is missing");
    assert_eq!(error.code(), "E0176");
    assert_eq!(error.diagnostic.span().range(), text.len() - 1..text.len());
}

#[test]
fn a_lockfile_commit_must_be_forty_lowercase_hex_digits() {
    let (_tmp, base) = PackageDirectory::workspace();
    let (util, first) = NamedRepository::named_repository(&base.join("util-repo"), "util", "");
    let app = PackageDirectory::package(&base.join("app"), "app", "1.0.0", &[&format!("util = {{ git = \"{}\" }}", GitRepository::url(&util))], "");
    let source = format!("git+{}", GitRepository::url(&util));
    let upper = first.to_string().to_uppercase();
    let short = first.to_string()[..39].to_string();
    for bad in ["zz", "main", "..", "", upper.as_str(), short.as_str()] {
        let text = format!("version = 1\n\n[[package]]\nname = \"util\"\nversion = \"1.0.0\"\nsource = \"{source}\"\ncommit = \"{bad}\"\n");
        PackageDirectory::write(&app.join("Piperine.lock"), &text);
        for options in [ResolverOptions::default(), ResolverOptions { update: LockUpdate::All, ..ResolverOptions::default() }] {
            let mut errors = Resolver::resolve(&app, options).err().expect("the lockfile was accepted");
            assert_eq!(errors.len(), 1, "{bad}: {errors:?}");
            let error = errors.remove(0);
            assert_eq!(error.code(), "E0176", "{bad}");
            assert_eq!(error.file, app.join("Piperine.lock"));
            assert_eq!(&error.text[error.diagnostic.span().range()], format!("\"{bad}\""), "{bad}");
            assert!(!app.join("target/deps").exists(), "{bad}: something was fetched");
        }
    }
    // A good one is accepted.
    let text = format!("version = 1\n\n[[package]]\nname = \"util\"\nversion = \"1.0.0\"\nsource = \"{source}\"\ncommit = \"{first}\"\n");
    PackageDirectory::write(&app.join("Piperine.lock"), &text);
    ResolvedGraph::ok(&app);
}

#[test]
fn a_locked_checkout_needs_no_repository() {
    let (_tmp, base) = PackageDirectory::workspace();
    let (util, first) = NamedRepository::named_repository(&base.join("util-repo"), "util", "// kept\n");
    let app = PackageDirectory::package(&base.join("app"), "app", "1.0.0", &[&format!("util = {{ git = \"{}\" }}", GitRepository::url(&util))], "");
    ResolvedGraph::ok(&app);
    // The repository, and the clone made of it, are gone.
    fs::remove_dir_all(base.join("util-repo")).unwrap();
    for entry in fs::read_dir(app.join("target/deps")).unwrap() {
        fs::remove_dir_all(entry.unwrap().path().join("db")).unwrap();
    }
    let graph = ResolvedGraph::ok(&app);
    assert_eq!(graph.packages[1].commit, Some(first.to_string()));
    assert_eq!(fs::read_to_string(&graph.graph.crates()[1].root).unwrap(), "// kept\n");
}

#[test]
fn only_the_root_lockfile_counts() {
    let (_tmp, base) = PackageDirectory::workspace();
    // `base` has two commits; its head is the second.
    let (base_repo, old) = NamedRepository::named_repository(&base.join("base-repo"), "base", "");
    let mut again = PackageDirectory::package_files("base", "1.0.0", "");
    again.push(("marker.txt".to_string(), "newer".to_string()));
    let head = GitRepository::commit(&base_repo, &ResolvedGraph::files(&again), "second");
    assert_ne!(old, head);
    // `util`'s own committed lockfile pins `base` at the OLD commit: a resolver that honoured it
    // would check `base` out at `old`.
    let util = GitRepository::repository(&base.join("util-repo"));
    let source = format!("git+{}", GitRepository::url(&base_repo));
    let mut all = PackageDirectory::package_files("util", "1.0.0", "");
    for (name, text) in all.iter_mut() {
        if name == "Piperine.toml" {
            text.push_str(&format!("\n[dependencies]\nbase = {{ git = \"{}\" }}\n", GitRepository::url(&base_repo)));
        }
    }
    all.push(("Piperine.lock".to_string(), format!("version = 1\n\n[[package]]\nname = \"base\"\nversion = \"1.0.0\"\nsource = \"{source}\"\ncommit = \"{old}\"\n")));
    GitRepository::commit(&util, &ResolvedGraph::files(&all), "util with a lockfile");
    let app = PackageDirectory::package(&base.join("app"), "app", "1.0.0", &[&format!("util = {{ git = \"{}\" }}", GitRepository::url(&util))], "");
    let graph = ResolvedGraph::ok(&app);
    let locked_base = graph.packages.iter().find(|p| p.manifest.package.name == "base").expect("base resolved");
    assert_eq!(locked_base.commit, Some(head.to_string()), "the dependency's lockfile must be ignored");
    assert!(LockFile::lock_of(&app).contains(&head.to_string()) && !LockFile::lock_of(&app).contains(&old.to_string()));
}
