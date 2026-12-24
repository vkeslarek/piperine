//! Scope: the resolver under `--locked`, `--offline` and the update of one package, and what a resolution reports it
//! changed in the lockfile. Every repository is a local one in a temporary directory; no test contacts the network.

use crate::support;

use std::fs;
use std::path::{Path, PathBuf};

use piperine_project::{LockChange, LockUpdate, Lockfile, PackageError, PackageGraph, Resolver, ResolverOptions};
use support::{GitRepository, PackageDirectory};

/// A git package of one file, in a repository of its own.
struct Upstream {
    /// The package's name.
    name: String,
    /// The repository.
    repository: git2::Repository,
    /// Its first commit, whose crate root is `// first`.
    first: String,
}

impl Upstream {
    /// The package `name` in the repository `<base>/<name>-repo`.
    fn new(base: &Path, name: &str) -> Upstream {
        let repository = GitRepository::repository(&base.join(format!("{name}-repo")));
        let files = PackageDirectory::package_files(name, "1.0.0", "// first\n");
        let first = GitRepository::commit(&repository, &files.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect::<Vec<_>>(), "first").to_string();
        Upstream { name: name.to_string(), repository, first }
    }

    /// The repository's address, as a manifest writes it.
    fn url(&self) -> String {
        GitRepository::url(&self.repository)
    }

    /// A new commit on the checked-out branch, whose crate root is `// <text>`.
    fn advance(&self, text: &str) -> String {
        GitRepository::commit(&self.repository, &[("src/lib.msl", &format!("// {text}\n"))], text).to_string()
    }

    /// The manifest line that asks for the package; `reference` is empty or `, branch = "dev"` and its like.
    fn line(&self, reference: &str) -> String {
        format!("{} = {{ git = \"{}\"{reference} }}", self.name, self.url())
    }

    /// The lockfile entry of the package at `commit`; `reference` is empty or `?branch=dev` and its like.
    fn entry(&self, reference: &str, commit: &str) -> String {
        format!("\n[[package]]\nname = \"{}\"\nversion = \"1.0.0\"\nsource = \"git+{}{reference}\"\ncommit = \"{commit}\"\n", self.name, self.url())
    }

    /// The change of the package's lockfile entry from `before` to `after`.
    fn change(&self, reference: &str, before: Option<&str>, after: Option<&str>) -> LockChange {
        LockChange { name: self.name.clone(), source: format!("git+{}{reference}", self.url()), before: before.map(str::to_string), after: after.map(str::to_string) }
    }
}

/// The application whose dependencies the tests resolve.
struct Application {
    /// The package directory.
    directory: PathBuf,
}

impl Application {
    /// The package `app` at `<base>/app` with these `[dependencies]` lines.
    fn new(base: &Path, dependencies: &[&str]) -> Application {
        let application = Application { directory: base.join("app") };
        application.depend(dependencies);
        application
    }

    /// Writes the manifest again with these `[dependencies]` lines.
    fn depend(&self, dependencies: &[&str]) {
        PackageDirectory::package(&self.directory, "app", "1.0.0", dependencies, "");
    }

    /// The graph a resolution with `options` gives.
    fn resolve(&self, options: ResolverOptions) -> PackageGraph {
        Resolver::resolve(&self.directory, options).unwrap_or_else(|errors| panic!("resolution failed: {errors:?}"))
    }

    /// The one error a resolution with `options` refuses with.
    fn refuse(&self, options: ResolverOptions) -> PackageError {
        let mut errors = Resolver::resolve(&self.directory, options).err().expect("the project was accepted");
        assert_eq!(errors.len(), 1, "{errors:?}");
        errors.remove(0)
    }

    /// The lockfile's text; `None` when there is none.
    fn lock(&self) -> Option<String> {
        fs::read_to_string(self.directory.join("Piperine.lock")).ok()
    }

    /// Writes the lockfile's text.
    fn write_lock(&self, text: &str) {
        PackageDirectory::write(&self.directory.join("Piperine.lock"), text);
    }

    /// The repository directories under `target/deps`: what was fetched.
    fn fetched(&self) -> Vec<PathBuf> {
        match fs::read_dir(self.directory.join("target/deps")) {
            Ok(entries) => entries.map(|e| e.unwrap().path()).collect(),
            Err(_) => Vec::new(),
        }
    }
}

/// The options of one resolution.
struct Policy;

impl Policy {
    /// `--locked`.
    fn locked() -> ResolverOptions {
        ResolverOptions { locked: true, ..ResolverOptions::default() }
    }
}

/// What the tests read of a resolved graph and of an error.
struct Reading;

impl Reading {
    /// The commit of the package `name`.
    fn commit(graph: &PackageGraph, name: &str) -> String {
        graph.packages.iter().find(|p| p.manifest.package.name == name).and_then(|p| p.commit.clone()).unwrap()
    }

    /// The text of the crate root of the package `name`.
    fn source(graph: &PackageGraph, name: &str) -> String {
        fs::read_to_string(&graph.graph.crates().iter().find(|c| c.name == name).unwrap().root).unwrap()
    }

    /// The text an error's span underlines.
    fn underlined(error: &PackageError) -> &str {
        &error.text[error.diagnostic.span().range()]
    }
}

#[test]
fn changes_are_the_added_the_removed_and_the_moved() {
    let (one, two) = ("1".repeat(40), "2".repeat(40));
    let entry = |name: &str, version: &str, source: &str, commit: &str| format!("\n[[package]]\nname = \"{name}\"\nversion = \"{version}\"\nsource = \"{source}\"\ncommit = \"{commit}\"\n");
    let lockfile = |entries: &[String]| Lockfile::parse(&format!("version = 1\n{}", entries.concat())).unwrap();
    // Written out of order: the changes are sorted, not the entries.
    let before = lockfile(&[
        entry("util", "1.0.0", "git+/u?tag=v1", &one),
        entry("util", "1.0.0", "git+/u?branch=dev", &one),
        entry("gone", "1.0.0", "git+/g", &one),
        entry("bumped", "1.0.0", "git+/b", &one),
        entry("same", "1.0.0", "git+/s", &one),
    ]);
    let after = lockfile(&[
        entry("util", "1.0.0", "git+/u?tag=v1", &two),
        entry("util", "1.0.0", "git+/u?branch=dev", &two),
        entry("same", "1.0.0", "git+/s", &one),
        entry("bumped", "2.0.0", "git+/b", &one),
        entry("added", "1.0.0", "git+/a", &two),
    ]);
    let change = |name: &str, source: &str, before: Option<&String>, after: Option<&String>| LockChange { name: name.to_string(), source: source.to_string(), before: before.cloned(), after: after.cloned() };
    assert_eq!(
        Lockfile::changes(&before, &after),
        [
            change("added", "git+/a", None, Some(&two)),
            change("gone", "git+/g", Some(&one), None),
            change("util", "git+/u?branch=dev", Some(&one), Some(&two)),
            change("util", "git+/u?tag=v1", Some(&one), Some(&two)),
        ]
    );
    assert_eq!(Lockfile::changes(&after, &after), Vec::<LockChange>::new());
}

#[test]
fn a_resolution_reports_what_it_changed_in_the_lockfile() {
    let (_tmp, base) = PackageDirectory::workspace();
    let (util, cells) = (Upstream::new(&base, "util"), Upstream::new(&base, "cells"));
    let app = Application::new(&base, &[&util.line("")]);
    assert_eq!(app.resolve(ResolverOptions::default()).lock_changes, [util.change("", None, Some(&util.first))]);
    assert_eq!(app.resolve(ResolverOptions::default()).lock_changes, Vec::<LockChange>::new());
    app.depend(&[&cells.line("")]);
    assert_eq!(app.resolve(ResolverOptions::default()).lock_changes, [cells.change("", None, Some(&cells.first)), util.change("", Some(&util.first), None)]);
}

#[test]
fn locked_refuses_a_dependency_the_lockfile_lacks() {
    let (_tmp, base) = PackageDirectory::workspace();
    let (util, cells) = (Upstream::new(&base, "util"), Upstream::new(&base, "cells"));
    let app = Application::new(&base, &[&util.line("")]);
    app.resolve(ResolverOptions::default());
    let lock = app.lock();
    app.depend(&[&util.line(""), &cells.line("")]);
    let error = app.refuse(Policy::locked());
    assert_eq!(error.code(), "E0176");
    assert_eq!(error.diagnostic.message, "dependency `cells` is not in the lockfile and `--locked` forbids adding it");
    assert_eq!(error.file, app.directory.join("Piperine.toml"));
    assert_eq!(Reading::underlined(&error), "cells");
    assert_eq!(app.lock(), lock);
    // Nothing was fetched for it: `util`, resolved before, is the only repository.
    let fetched = app.fetched();
    assert!(fetched.len() == 1 && fetched[0].to_str().unwrap().ends_with("util-repo"), "{fetched:?}");
    // The same repository at another reference is another source, and as absent.
    GitRepository::tag(&util.repository, "v1", git2::Oid::from_str(&util.first).unwrap());
    app.depend(&[&util.line(", tag = \"v1\"")]);
    let error = app.refuse(Policy::locked());
    assert_eq!((error.code(), Reading::underlined(&error)), ("E0176", "util"));
    assert_eq!(app.lock(), lock);
}

#[test]
fn locked_refuses_what_a_path_dependency_adds() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let app = Application::new(&base, &["mid = { path = \"../mid\" }"]);
    let mid = PackageDirectory::package(&base.join("mid"), "mid", "1.0.0", &[&util.line("")], "");
    let error = app.refuse(Policy::locked());
    assert_eq!((error.code(), Reading::underlined(&error)), ("E0176", "util"));
    assert_eq!(error.file, mid.join("Piperine.toml"));
    assert_eq!((app.lock(), app.fetched().len()), (None, 0));
}

#[test]
fn locked_refuses_a_stale_entry_and_writes_nothing() {
    let (_tmp, base) = PackageDirectory::workspace();
    let (util, cells) = (Upstream::new(&base, "util"), Upstream::new(&base, "cells"));
    let app = Application::new(&base, &[&util.line(""), &cells.line("")]);
    app.resolve(ResolverOptions::default());
    let lock = app.lock();
    app.depend(&[&util.line("")]);
    let error = app.refuse(Policy::locked());
    assert_eq!(error.code(), "E0176");
    assert_eq!(error.file, app.directory.join("Piperine.lock"));
    assert_eq!(error.diagnostic.message, "the lockfile is out of date and `--locked` forbids changing it: no dependency asks for `cells`");
    assert_eq!(app.lock(), lock);
    // With no dependency left, both entries are stale.
    app.depend(&[]);
    let error = app.refuse(Policy::locked());
    assert!(error.diagnostic.message.ends_with("no dependency asks for `cells`, `util`"), "{}", error.diagnostic.message);
    assert_eq!(app.lock(), lock);
}

#[test]
fn locked_refuses_a_lockfile_a_resolution_would_write_again() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let app = Application::new(&base, &[&util.line("")]);
    let exact = format!("version = 1\n{}", util.entry("", &util.first));
    for (text, reason) in [
        // The package at that commit is 1.0.0.
        (exact.replace("1.0.0", "0.9.0"), "it does not record `util` as resolved"),
        (format!("# by hand\n{exact}"), "its text is not the one a resolution writes"),
    ] {
        app.write_lock(&text);
        let error = app.refuse(Policy::locked());
        assert_eq!(error.code(), "E0176", "{reason}");
        assert_eq!(error.diagnostic.message, format!("the lockfile is out of date and `--locked` forbids changing it: {reason}"));
        assert_eq!(app.lock(), Some(text));
    }
    // Without the switch the same lockfile is written again.
    app.resolve(ResolverOptions::default());
    assert_eq!(app.lock(), Some(exact));
}

#[test]
fn locked_refuses_a_missing_lockfile_when_a_git_dependency_needs_one() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let app = Application::new(&base, &[&util.line("")]);
    let error = app.refuse(Policy::locked());
    assert_eq!((error.code(), Reading::underlined(&error)), ("E0176", "util"));
    assert_eq!(app.lock(), None);
    assert_eq!(app.fetched(), Vec::<PathBuf>::new());
}

#[test]
fn locked_passes_when_the_lockfile_is_exact() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let app = Application::new(&base, &[&util.line("")]);
    app.resolve(ResolverOptions::default());
    let lock = app.lock();
    assert_eq!(lock, Some(format!("version = 1\n{}", util.entry("", &util.first))));
    util.advance("second");
    let graph = app.resolve(Policy::locked());
    assert_eq!((Reading::commit(&graph, "util"), Reading::source(&graph, "util")), (util.first.clone(), "// first\n".to_string()));
    assert_eq!(graph.lock_changes, Vec::<LockChange>::new());
    assert_eq!(app.lock(), lock);
    // `--locked` alone may fetch what the lockfile records.
    fs::remove_dir_all(app.directory.join("target")).unwrap();
    let graph = app.resolve(Policy::locked());
    assert_eq!((Reading::commit(&graph, "util"), Reading::source(&graph, "util")), (util.first.clone(), "// first\n".to_string()));
    assert_eq!(app.lock(), lock);
}

#[test]
fn locked_passes_a_project_without_git_dependencies() {
    let (_tmp, base) = PackageDirectory::workspace();
    PackageDirectory::package(&base.join("near"), "near", "1.0.0", &[], "");
    let app = Application::new(&base, &["near = { path = \"../near\" }"]);
    assert_eq!(app.resolve(Policy::locked()).packages.len(), 2);
    assert_eq!(app.lock(), None);
}

#[test]
fn locked_refuses_an_update() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let app = Application::new(&base, &[&util.line("")]);
    app.resolve(ResolverOptions::default());
    let lock = app.lock();
    util.advance("second");
    for (update, message) in [(LockUpdate::All, "`--locked` forbids an update"), (LockUpdate::Package("util".to_string()), "`--locked` forbids an update of `util`")] {
        let error = app.refuse(ResolverOptions { update, ..Policy::locked() });
        assert_eq!((error.code(), error.diagnostic.message.as_str()), ("E0176", message));
        assert_eq!(app.lock(), lock);
    }
}
