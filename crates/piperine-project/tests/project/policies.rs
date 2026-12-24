//! Scope: the resolver under `--locked`, `--offline` and the update of one package, and what a resolution reports it
//! changed in the lockfile. Every repository is a local one in a temporary directory; no test contacts the network.

use crate::support;

use std::fs;
use std::path::{Path, PathBuf};

use piperine_project::{GitCheckout, LockChange, LockUpdate, Lockfile, PackageError, PackageGraph, Resolver, ResolverOptions};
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
        Upstream::at(&base.join(format!("{name}-repo")), name)
    }

    /// The package `name` in the repository `directory`.
    fn at(directory: &Path, name: &str) -> Upstream {
        let repository = GitRepository::repository(directory);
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

    /// The update of every package.
    fn update() -> ResolverOptions {
        ResolverOptions { update: LockUpdate::All, ..ResolverOptions::default() }
    }

    /// The update of the package `name`.
    fn update_of(name: &str) -> ResolverOptions {
        ResolverOptions { update: LockUpdate::Package(name.to_string()), ..ResolverOptions::default() }
    }

    /// `--offline`.
    fn offline() -> ResolverOptions {
        ResolverOptions { offline: true, ..ResolverOptions::default() }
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
    assert!(fetched.len() == 1 && fetched[0].to_str().unwrap().contains("util-repo"), "{fetched:?}");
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
fn locked_refuses_an_entry_that_says_otherwise() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let app = Application::new(&base, &[&util.line("")]);
    let second = util.advance("second");
    let entry = util.entry("", &util.first);
    for (text, reason) in [
        // The package at that commit is `util` 1.0.0.
        (format!("version = 1\n{}", entry.replace("1.0.0", "0.9.0")), "it does not match what resolves for `util`"),
        (format!("version = 1\n{}", entry.replace("name = \"util\"", "name = \"utility\"")), "no dependency asks for `utility`, and it does not match what resolves for `util`"),
        (format!("version = 1\n{entry}{}", util.entry("?branch=dev", &util.first)), "no dependency asks for `util`"),
        // Two commits of one source.
        (format!("version = 1\n{entry}{}", util.entry("", &second)), "it does not match what resolves for `util`"),
    ] {
        app.write_lock(&text);
        let error = app.refuse(Policy::locked());
        assert_eq!(error.code(), "E0176", "{text}");
        assert_eq!(error.diagnostic.message, format!("the lockfile is out of date and `--locked` forbids changing it: {reason}"));
        assert_eq!(app.lock(), Some(text));
    }
}

#[test]
fn locked_reads_what_the_lockfile_says_and_not_its_bytes() {
    let (_tmp, base) = PackageDirectory::workspace();
    let (util, cells) = (Upstream::new(&base, "util"), Upstream::new(&base, "cells"));
    let app = Application::new(&base, &[&util.line(""), &cells.line("")]);
    let (first, second) = (cells.entry("", &cells.first), util.entry("", &util.first));
    let exact = format!("version = 1\n{first}{second}");
    for text in [exact.replace('\n', "\r\n"), format!("# by hand\n{exact}"), format!("version = 1\n{second}{first}")] {
        app.write_lock(&text);
        let graph = app.resolve(Policy::locked());
        assert_eq!((Reading::commit(&graph, "util"), Reading::commit(&graph, "cells")), (util.first.clone(), cells.first.clone()));
        assert_eq!(graph.lock_changes, Vec::<LockChange>::new());
        assert_eq!(app.lock(), Some(text));
    }
    // Without the switch the lockfile is written as the resolver writes it.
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

#[test]
fn a_repository_holds_the_commits_it_was_given() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let repository = base.join("util-repo");
    assert!(GitCheckout::holds(&repository, &util.first));
    let tree = util.repository.head().unwrap().peel_to_tree().unwrap().id().to_string();
    for (directory, commit) in [
        (&repository, "0123456789abcdef0123456789abcdef01234567"),
        (&repository, &util.first[..39]),
        (&repository, "main"),
        (&repository, ""),
        // An object of the repository that is no commit.
        (&repository, tree.as_str()),
        (&base.join("nowhere"), util.first.as_str()),
        // A directory inside a repository is not one.
        (&repository.join("src"), util.first.as_str()),
    ] {
        assert!(!GitCheckout::holds(directory, commit), "{}: `{commit}`", directory.display());
    }
    assert!(!base.join("nowhere").exists());
}

#[test]
fn offline_uses_a_checked_out_commit_with_the_repository_gone() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let app = Application::new(&base, &[&util.line("")]);
    app.resolve(ResolverOptions::default());
    let lock = app.lock();
    fs::remove_dir_all(base.join("util-repo")).unwrap();
    let graph = app.resolve(Policy::offline());
    assert_eq!((Reading::commit(&graph, "util"), Reading::source(&graph, "util")), (util.first.clone(), "// first\n".to_string()));
    assert_eq!(app.lock(), lock);
}

#[test]
fn offline_checks_out_a_commit_the_cached_repository_holds() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let app = Application::new(&base, &[&util.line("")]);
    app.resolve(ResolverOptions::default());
    let lock = app.lock().unwrap();
    // The cached repository goes on to the second commit; the lockfile goes back to the first, which is no longer
    // checked out.
    let second = util.advance("second");
    app.resolve(Policy::update());
    app.write_lock(&lock);
    let home = app.fetched().remove(0);
    fs::remove_dir_all(home.join(&util.first)).unwrap();
    // The repository can be reached and has a third commit: a fetch would bring it.
    let third = util.advance("third");
    let graph = app.resolve(Policy::offline());
    assert_eq!((Reading::commit(&graph, "util"), Reading::source(&graph, "util")), (util.first.clone(), "// first\n".to_string()));
    assert!(GitCheckout::holds(&home.join("db"), &second) && !GitCheckout::holds(&home.join("db"), &third));
    assert_eq!(app.lock(), Some(lock));
    // And with the repository gone.
    fs::remove_dir_all(home.join(&util.first)).unwrap();
    fs::remove_dir_all(base.join("util-repo")).unwrap();
    assert_eq!(Reading::source(&app.resolve(Policy::offline()), "util"), "// first\n");
}

#[test]
fn offline_refuses_a_commit_that_is_not_cached() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let app = Application::new(&base, &[&util.line("")]);
    app.resolve(ResolverOptions::default());
    let lock = app.lock();
    // What `piperine clean` leaves. The repository can be reached: only the switch refuses.
    fs::remove_dir_all(app.directory.join("target")).unwrap();
    let error = app.refuse(Policy::offline());
    assert_eq!((error.code(), Reading::underlined(&error)), ("E0172", "util"));
    assert_eq!(error.diagnostic.message, format!("dependency `util` is not cached at commit `{}` and `--offline` forbids fetching it", util.first));
    assert_eq!((app.lock(), app.fetched().len()), (lock, 0));
    // A cached repository that lacks the commit is not fetched into either.
    app.resolve(ResolverOptions::default());
    let second = util.advance("second");
    let moved = app.lock().unwrap().replace(&util.first, &second);
    app.write_lock(&moved);
    let error = app.refuse(Policy::offline());
    assert_eq!(error.code(), "E0172");
    assert!(error.diagnostic.message.contains("`util`") && error.diagnostic.message.contains(&second), "{}", error.diagnostic.message);
    let home = app.fetched().remove(0);
    assert!(!GitCheckout::holds(&home.join("db"), &second) && !home.join(&second).exists());
    assert_eq!(app.lock(), Some(moved));
}

#[test]
fn offline_refuses_a_dependency_the_lockfile_lacks() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let app = Application::new(&base, &[&util.line("")]);
    let error = app.refuse(Policy::offline());
    assert_eq!((error.code(), Reading::underlined(&error)), ("E0172", "util"));
    assert_eq!(error.diagnostic.message, "dependency `util` is not in the lockfile and `--offline` forbids resolving it");
    assert_eq!((app.lock(), app.fetched().len()), (None, 0));
    // The cached repository holds the commit a revision names: without an entry it is refused all the same.
    app.resolve(ResolverOptions::default());
    let lock = app.lock();
    app.depend(&[&util.line(&format!(", rev = \"{}\"", util.first))]);
    assert_eq!(app.refuse(Policy::offline()).code(), "E0172");
    assert_eq!(app.lock(), lock);
}

#[test]
fn offline_refuses_an_update() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let app = Application::new(&base, &[&util.line("")]);
    app.resolve(ResolverOptions::default());
    let lock = app.lock();
    let second = util.advance("second");
    for update in [LockUpdate::All, LockUpdate::Package("util".to_string())] {
        let error = app.refuse(ResolverOptions { update, ..Policy::offline() });
        assert_eq!((error.code(), Reading::underlined(&error)), ("E0172", "util"));
        assert_eq!(error.diagnostic.message, "dependency `util` is to be updated and `--offline` forbids fetching it");
        assert_eq!(app.lock(), lock);
    }
    assert!(!GitCheckout::holds(&app.fetched().remove(0).join("db"), &second));
}

#[test]
fn offline_and_locked_resolve_a_filled_cache() {
    let (_tmp, base) = PackageDirectory::workspace();
    let (util, cells) = (Upstream::new(&base, "util"), Upstream::new(&base, "cells"));
    let app = Application::new(&base, &[&util.line(""), &cells.line("")]);
    app.resolve(ResolverOptions::default());
    let lock = app.lock();
    fs::remove_dir_all(base.join("util-repo")).unwrap();
    fs::remove_dir_all(base.join("cells-repo")).unwrap();
    let both = ResolverOptions { locked: true, ..Policy::offline() };
    let graph = app.resolve(both.clone());
    assert_eq!((Reading::commit(&graph, "util"), Reading::commit(&graph, "cells")), (util.first.clone(), cells.first.clone()));
    assert_eq!(app.lock(), lock);
    // With the cache cleared both switches still name the dependency and its commit.
    fs::remove_dir_all(app.directory.join("target")).unwrap();
    let error = app.refuse(both);
    assert_eq!(error.code(), "E0172");
    assert!(error.diagnostic.message.contains("`util`") && error.diagnostic.message.contains(&util.first), "{}", error.diagnostic.message);
    assert_eq!(app.lock(), lock);
}

#[test]
fn update_follows_a_tag_that_moved() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let tag = |commit: &str| GitRepository::tag(&util.repository, "v1", git2::Oid::from_str(commit).unwrap());
    tag(&util.first);
    let app = Application::new(&base, &[&util.line(", tag = \"v1\"")]);
    app.resolve(ResolverOptions::default());
    let second = util.advance("second");
    tag(&second);
    // Without an update the recorded commit holds.
    assert_eq!(Reading::commit(&app.resolve(ResolverOptions::default()), "util"), util.first);
    let graph = app.resolve(Policy::update());
    assert_eq!((Reading::commit(&graph, "util"), Reading::source(&graph, "util")), (second.clone(), "// second\n".to_string()));
    assert_eq!(graph.lock_changes, [util.change("?tag=v1", Some(&util.first), Some(&second))]);
    assert_eq!(app.lock(), Some(format!("version = 1\n{}", util.entry("?tag=v1", &second))));
}

#[test]
fn update_follows_a_new_default_branch() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let app = Application::new(&base, &[&util.line("")]);
    app.resolve(ResolverOptions::default());
    // The old default branch stays where it is.
    GitRepository::branch(&util.repository, "trunk", git2::Oid::from_str(&util.first).unwrap());
    GitRepository::switch(&util.repository, "trunk");
    let second = util.advance("second");
    let graph = app.resolve(Policy::update());
    assert_eq!(Reading::commit(&graph, "util"), second);
    assert_eq!(graph.lock_changes, [util.change("", Some(&util.first), Some(&second))]);
}

#[test]
fn update_refuses_a_branch_that_is_gone() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    GitRepository::branch(&util.repository, "dev", git2::Oid::from_str(&util.first).unwrap());
    let app = Application::new(&base, &[&util.line(", branch = \"dev\"")]);
    app.resolve(ResolverOptions::default());
    let lock = app.lock();
    util.repository.find_branch("dev", git2::BranchType::Local).unwrap().delete().unwrap();
    let error = app.refuse(Policy::update());
    assert_eq!((error.code(), Reading::underlined(&error)), ("E0172", "util"));
    assert!(error.diagnostic.message.contains("dev"), "{}", error.diagnostic.message);
    assert_eq!(app.lock(), lock);
}

#[test]
fn update_of_one_package_moves_it_and_keeps_the_others() {
    let (_tmp, base) = PackageDirectory::workspace();
    let (util, cells) = (Upstream::new(&base, "util"), Upstream::new(&base, "cells"));
    let app = Application::new(&base, &[&util.line(""), &cells.line("")]);
    app.resolve(ResolverOptions::default());
    let (util_second, cells_second) = (util.advance("second"), cells.advance("second"));
    let graph = app.resolve(Policy::update_of("util"));
    assert_eq!((Reading::commit(&graph, "util"), Reading::source(&graph, "util")), (util_second.clone(), "// second\n".to_string()));
    assert_eq!((Reading::commit(&graph, "cells"), Reading::source(&graph, "cells")), (cells.first.clone(), "// first\n".to_string()));
    assert_ne!(cells_second, cells.first);
    assert_eq!(graph.lock_changes, [util.change("", Some(&util.first), Some(&util_second))]);
    assert_eq!(app.lock(), Some(format!("version = 1\n{}{}", cells.entry("", &cells.first), util.entry("", &util_second))));
}

#[test]
fn update_of_one_package_moves_each_of_its_sources() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let tag = |commit: &str| GitRepository::tag(&util.repository, "v1", git2::Oid::from_str(commit).unwrap());
    tag(&util.first);
    // `mid` asks for the package at a tag, the application for its default branch.
    PackageDirectory::package(&base.join("mid"), "mid", "1.0.0", &[&util.line(", tag = \"v1\"")], "");
    let app = Application::new(&base, &["mid = { path = \"../mid\" }", &util.line("")]);
    app.resolve(ResolverOptions::default());
    let second = util.advance("second");
    tag(&second);
    let third = util.advance("third");
    let graph = app.resolve(Policy::update_of("util"));
    assert_eq!(graph.lock_changes, [util.change("", Some(&util.first), Some(&third)), util.change("?tag=v1", Some(&util.first), Some(&second))]);
}

#[test]
fn update_reports_each_commit_that_moved() {
    let (_tmp, base) = PackageDirectory::workspace();
    let (util, cells, still) = (Upstream::new(&base, "util"), Upstream::new(&base, "cells"), Upstream::new(&base, "still"));
    let app = Application::new(&base, &[&util.line(""), &still.line(""), &cells.line("")]);
    app.resolve(ResolverOptions::default());
    let (util_second, cells_second) = (util.advance("second"), cells.advance("second"));
    let graph = app.resolve(Policy::update());
    assert_eq!(graph.lock_changes, [cells.change("", Some(&cells.first), Some(&cells_second)), util.change("", Some(&util.first), Some(&util_second))]);
    assert_eq!(app.lock(), Some(format!("version = 1\n{}{}{}", cells.entry("", &cells_second), still.entry("", &still.first), util.entry("", &util_second))));
}

#[test]
fn update_with_nothing_new_changes_no_byte_and_reports_nothing() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let app = Application::new(&base, &[&util.line("")]);
    app.resolve(ResolverOptions::default());
    let lock = app.lock();
    for options in [Policy::update(), Policy::update_of("util")] {
        assert_eq!(app.resolve(options).lock_changes, Vec::<LockChange>::new());
        assert_eq!(app.lock(), lock);
    }
    // A name the lockfile lacks moves nothing, though `util` has a new commit.
    util.advance("second");
    assert_eq!(app.resolve(Policy::update_of("cells")).lock_changes, Vec::<LockChange>::new());
    assert_eq!(app.lock(), lock);
}

#[test]
fn update_leaves_a_rev_where_it_is() {
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let app = Application::new(&base, &[&util.line(&format!(", rev = \"{}\"", util.first))]);
    app.resolve(ResolverOptions::default());
    let lock = app.lock();
    util.advance("second");
    for options in [Policy::update(), Policy::update_of("util")] {
        let graph = app.resolve(options);
        assert_eq!(Reading::commit(&graph, "util"), util.first);
        assert_eq!(graph.lock_changes, Vec::<LockChange>::new());
        assert_eq!(app.lock(), lock);
    }
}

#[test]
fn a_failed_update_writes_nothing() {
    let (_tmp, base) = PackageDirectory::workspace();
    let (util, cells) = (Upstream::new(&base, "util"), Upstream::new(&base, "cells"));
    let app = Application::new(&base, &[&util.line(""), &cells.line("")]);
    app.resolve(ResolverOptions::default());
    let lock = app.lock();
    // `util` moves, then `cells` cannot be reached.
    util.advance("second");
    fs::remove_dir_all(base.join("cells-repo")).unwrap();
    let error = app.refuse(Policy::update());
    assert_eq!((error.code(), Reading::underlined(&error)), ("E0172", "cells"));
    assert_eq!(app.lock(), lock);
    // Of one package, the update needs that repository alone.
    app.resolve(Policy::update_of("util"));
    assert_ne!(app.lock(), lock);
}

#[test]
fn two_urls_never_share_a_cache_directory() {
    let name = |url: &str| GitCheckout::cache_name(url).unwrap();
    assert_ne!(name("https://h/a/b"), name("https://h/a_b"));
    for (url, readable) in [("https://h/a/b", "https___h_a_b-"), ("https://h/a_b", "https___h_a_b-")] {
        assert!(name(url).starts_with(readable), "{}", name(url));
        // The name is one directory, whose hash does not change between runs or versions.
        assert!(name(url).chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')), "{}", name(url));
    }
    // git's own `printf %s https://h/a/b | git hash-object --stdin`.
    assert_eq!(name("https://h/a/b"), "https___h_a_b-483fef87cdc6a5a26df1b4d55cd544ca945e3b9d");
    // One repository spelled two ways has one directory.
    assert_eq!(name("https://h/a/b.git/"), name("https://h/a/b"));
    // Two long addresses that differ at their end only, each a name a file system takes.
    let long = format!("https://h/{}", "a".repeat(400));
    assert_ne!(name(&format!("{long}/one")), name(&format!("{long}/two")));
    assert!(name(&long).len() <= 255);
}

#[test]
fn two_repositories_of_like_paths_are_resolved_apart() {
    let (_tmp, base) = PackageDirectory::workspace();
    // Every `/` as `_`, both paths are the same text; both packages are `util`, so no name check tells them apart.
    let (inner, flat) = (Upstream::at(&base.join("one/util"), "util"), Upstream::at(&base.join("one_util"), "util"));
    let (inner_commit, flat_commit) = (inner.advance("inner"), flat.advance("flat"));
    let line = |key: &str, package: &Upstream| format!("{key} = {{ git = \"{}\", package = \"util\" }}", package.url());
    let app = Application::new(&base, &[&line("u1", &inner), &line("u2", &flat)]);
    let graph = app.resolve(ResolverOptions::default());
    let read: Vec<_> = graph.packages[1..].iter().map(|p| (p.commit.clone().unwrap(), fs::read_to_string(p.directory.join("src/lib.msl")).unwrap())).collect();
    assert_eq!(read, [(inner_commit, "// inner\n".to_string()), (flat_commit, "// flat\n".to_string())]);
    assert_eq!(app.fetched().len(), 2);
}

#[test]
fn a_reference_name_that_is_not_utf8_is_passed_over() {
    use std::os::unix::ffi::OsStrExt;
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    GitRepository::tag(&util.repository, "v1", git2::Oid::from_str(&util.first).unwrap());
    GitRepository::branch(&util.repository, "dev", git2::Oid::from_str(&util.first).unwrap());
    // Sorted before every other branch and tag. git takes the name: only Rust's text does not.
    for kind in ["heads", "tags"] {
        let name = std::ffi::OsStr::from_bytes(b"a\xff");
        fs::write(util.repository.path().join("refs").join(kind).join(name), format!("{}\n", util.first)).unwrap();
    }
    for reference in ["", ", branch = \"dev\"", ", tag = \"v1\""] {
        let app = Application::new(&base, &[&util.line(reference)]);
        for options in [Policy::update(), Policy::update()] {
            assert_eq!(Reading::commit(&app.resolve(options), "util"), util.first, "{reference}");
        }
        fs::remove_dir_all(&app.directory).unwrap();
    }
    // An absent branch is still refused, and named.
    let app = Application::new(&base, &[&util.line(", branch = \"nope\"")]);
    let error = app.refuse(ResolverOptions::default());
    assert_eq!((error.code(), Reading::underlined(&error)), ("E0172", "util"));
    assert!(error.diagnostic.message.contains("the repository has no `refs/heads/nope`"), "{}", error.diagnostic.message);
}

#[test]
fn a_default_branch_whose_name_is_not_utf8_is_followed() {
    use std::os::unix::ffi::OsStrExt;
    let (_tmp, base) = PackageDirectory::workspace();
    let util = Upstream::new(&base, "util");
    let app = Application::new(&base, &[&util.line("")]);
    app.resolve(ResolverOptions::default());
    let second = util.advance("second");
    let git = util.repository.path();
    fs::write(git.join("refs/heads").join(std::ffi::OsStr::from_bytes(b"a\xff")), format!("{second}\n")).unwrap();
    fs::write(git.join("HEAD"), b"ref: refs/heads/a\xff\n").unwrap();
    assert_eq!(Reading::commit(&app.resolve(Policy::update()), "util"), second);
}
