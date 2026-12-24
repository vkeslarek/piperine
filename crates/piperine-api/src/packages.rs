//! `Packages`: the package operations of the command line (`add`, `remove`, `update`, `tree`). The rules of each are here:
//! the name a dependency takes, what is refused and what is restored when a resolution fails.

use std::path::{Component, Path, PathBuf};

use piperine_language::msl::{Diagnostic, Span};
use piperine_language::pom::CrateGraph;
use piperine_project::manifest::MANIFEST;
use piperine_project::{LockUpdate, Lockfile, ManifestEdit, ManifestEditError, PackageError, PackageGraph, ProjectManifest, ProjectRoot, Resolver, ResolverOptions};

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
    pub fn root(directory: Option<&Path>) -> Result<PathBuf, Failure> {
        if let Some(directory) = directory {
            if directory.join(MANIFEST).is_file() {
                return Ok(directory.to_path_buf());
            }
            let message = format!("no `{MANIFEST}` in `{}`", directory.display());
            return Err(Packages::no_manifest(directory, message));
        }
        let start = std::env::current_dir().map_err(|error| Failure::Io { path: ".".into(), error })?;
        ProjectRoot::find_root(&start).ok_or_else(|| {
            let message = format!("no `{MANIFEST}` found in `{}` or any directory above it", start.display());
            Packages::no_manifest(&start, message)
        })
    }

    /// `source` as the manifest of the package at `root` writes it, when a relative path of it was typed in the directory
    /// `from`: the same directory, relative to `root`. An absolute path and a git source are written as given. A `..` that
    /// crosses a symbolic link is read as the system reads it.
    pub fn written_source(root: &Path, from: &Path, source: &ManifestSource) -> Result<ManifestSource, Failure> {
        let ManifestSource::Path(path) = source else { return Ok(source.clone()) };
        if Path::new(path).is_absolute() {
            return Ok(source.clone());
        }
        let root = root.canonicalize().map_err(|error| Failure::Io { path: root.to_path_buf(), error })?;
        let typed = from.join(path);
        let mut target = Packages::without_dots(&typed);
        // where leaving out `name/..` names another place, `name` is a link: the system's own reading is taken
        if let Ok(real) = typed.canonicalize() {
            if target.canonicalize().ok().as_ref() != Some(&real) {
                target = real;
            }
        }
        match Packages::relative(&root, &target) {
            Some(written) => Ok(ManifestSource::Path(written)),
            None => Err(Failure::Host { code: "P0010", message: format!("a manifest holds UTF-8 text: the directory `{}` is not", target.display()) }),
        }
    }

    /// `path` with no `.` and with each `..` taking away the name before it.
    fn without_dots(path: &Path) -> PathBuf {
        let mut plain = PathBuf::new();
        for component in path.components() {
            match component {
                Component::CurDir => {}
                Component::ParentDir => {
                    plain.pop();
                }
                other => plain.push(other),
            }
        }
        plain
    }

    /// The way from the directory `base` to `target`, both absolute and without dots, with `/` between its names; `target`
    /// itself when they share no root; `None` when it is not UTF-8.
    fn relative(base: &Path, target: &Path) -> Option<String> {
        let (base, names): (Vec<Component>, Vec<Component>) = (base.components().collect(), target.components().collect());
        let shared = base.iter().zip(&names).take_while(|(one, other)| one == other).count();
        if shared == 0 {
            return target.to_str().map(str::to_string);
        }
        let mut way: Vec<&str> = vec![".."; base.len() - shared];
        for name in &names[shared..] {
            way.push(name.as_os_str().to_str()?);
        }
        Some(if way.is_empty() { ".".to_string() } else { way.join("/") })
    }

    /// Adds a dependency, resolves, and on any failure restores the manifest. A key that is not the located
    /// package's own name is written with `package`, so a git source is fetched before the manifest is edited.
    pub fn add(root: &Path, name: Option<&str>, source: &ManifestSource, resolution: Resolution) -> Result<AddedDependency, Failure> {
        let package = Packages::package_name(root)?;
        let name = match name {
            Some(name) => name.to_string(),
            None => Packages::default_name(root, source)?,
        };
        if CrateGraph::new().add_crate(&name, PathBuf::new()).is_err() {
            let message = format!("`{name}` cannot be the name of a dependency: an identifier that is no keyword and not `std`; give one as `piperine add <name> ...`");
            return Err(Failure::Host { code: "P0010", message });
        }
        let mut edit = ManifestEdit::open(root).map_err(|error| Packages::refused(error, &package))?;
        // a name already there is refused by the edit, before any repository is read
        let located = if edit.dependencies().contains(&name) {
            None
        } else {
            Resolver::located_name(root, source, Packages::options(LockUpdate::Keep, resolution))
        };
        edit.add(&name, source, located.as_deref()).map_err(|error| Packages::refused(error, &package))?;
        Packages::commit(&edit, root, resolution, &package)?;
        Ok(AddedDependency { name, source: source.clone() })
    }

    /// Removes a dependency and resolves, which drops its lockfile entries; on a failure the manifest is restored.
    pub fn remove(root: &Path, name: &str, resolution: Resolution) -> Result<(), Failure> {
        let package = Packages::package_name(root)?;
        let mut edit = ManifestEdit::open(root).map_err(|error| Packages::refused(error, &package))?;
        edit.remove(name).map_err(|error| Packages::refused(error, &package))?;
        Packages::commit(&edit, root, resolution, &package)
    }

    /// Resolves again every recorded commit, or those of `package`; the changes of commit.
    pub fn update(root: &Path, package: Option<&str>, resolution: Resolution) -> Result<Vec<LockChange>, Failure> {
        let update = match package {
            None => LockUpdate::All,
            Some(name) => {
                Packages::refuse_unlocked(root, name)?;
                LockUpdate::Package(name.to_string())
            }
        };
        let graph = Packages::resolve(root, update, resolution)?;
        let moved = |change: &LockChange| matches!((&change.before, &change.after), (Some(before), Some(after)) if before != after);
        Ok(graph.lock_changes.into_iter().filter(moved).collect())
    }

    /// The tree of the resolved project.
    pub fn tree(root: &Path, resolution: Resolution) -> Result<DependencyTree, Failure> {
        Ok(DependencyTree::of(&Packages::resolve(root, LockUpdate::Keep, resolution)?))
    }

    /// The packages of `root`, resolved as `update` and `resolution` say.
    fn resolve(root: &Path, update: LockUpdate, resolution: Resolution) -> Result<PackageGraph, Failure> {
        Resolver::resolve(root, Packages::options(update, resolution)).map_err(Failure::Package)
    }

    /// What `update` and `resolution` allow of the resolver.
    fn options(update: LockUpdate, resolution: Resolution) -> ResolverOptions {
        ResolverOptions { update, locked: resolution.locked, offline: resolution.offline }
    }

    /// Writes the edited manifest and resolves it; when either fails the manifest holds again the bytes it held.
    fn commit(edit: &ManifestEdit, root: &Path, resolution: Resolution, package: &str) -> Result<(), Failure> {
        let done = edit.write().map_err(|error| Packages::refused(error, package)).and_then(|()| Packages::resolve(root, LockUpdate::Keep, resolution).map(|_| ()));
        let Err(failure) = done else { return Ok(()) };
        match edit.restore() {
            Ok(()) => Err(failure),
            // a manifest left edited is worse news than the reason: both are told
            Err(error) => match (failure, Packages::refused(error, package)) {
                (Failure::Package(mut reasons), Failure::Package(restore)) => {
                    reasons.extend(restore);
                    Err(Failure::Package(reasons))
                }
                (_, restore) => Err(restore),
            },
        }
    }

    /// The name of the package at `root`.
    fn package_name(root: &Path) -> Result<String, Failure> {
        Ok(ProjectManifest::load(root).map_err(Failure::Package)?.package.name)
    }

    /// The key a dependency takes when none is given: the `[package] name` at a path, the last segment of a git URL
    /// without `.git`.
    fn default_name(root: &Path, source: &ManifestSource) -> Result<String, Failure> {
        match source {
            ManifestSource::Path(path) => {
                let target = root.join(path);
                if !target.join(MANIFEST).is_file() {
                    let message = format!("dependency `{path}` is not at `{}`: no `{MANIFEST}` there", target.display());
                    let diagnostic = Diagnostic::new("E0172", message, Span::new(0, 0), "no package at this path");
                    let file = root.join(MANIFEST);
                    let text = std::fs::read_to_string(&file).map_err(|error| Failure::Io { path: file.clone(), error })?;
                    return Err(Failure::Package(vec![PackageError { file, text, diagnostic }]));
                }
                Packages::package_name(&target)
            }
            ManifestSource::Git { url, .. } => {
                let trimmed = url.trim_end_matches('/');
                let trimmed = trimmed.strip_suffix(".git").unwrap_or(trimmed).trim_end_matches('/');
                // `user@host:name` has no `/` before the name
                Ok(trimmed.rsplit(['/', ':']).next().unwrap_or(trimmed).to_string())
            }
        }
    }

    /// `P0010` when the lockfile holds no package called `name`, listing those it holds.
    fn refuse_unlocked(root: &Path, name: &str) -> Result<(), Failure> {
        let lockfile = Lockfile::load(root).map_err(|error| Failure::Package(vec![error]))?.unwrap_or_default();
        let mut locked: Vec<String> = lockfile.packages.into_iter().map(|package| package.name).collect();
        locked.sort();
        locked.dedup();
        if locked.iter().any(|held| held == name) {
            return Ok(());
        }
        let held = if locked.is_empty() { "the lockfile is empty".to_string() } else { format!("it locks {}", Packages::listed(&locked)) };
        Err(Failure::Host { code: "P0010", message: format!("`{name}` is not a package of the lockfile: {held}") })
    }

    /// A refused edit of the manifest of the package `package`.
    fn refused(error: ManifestEditError, package: &str) -> Failure {
        match error {
            ManifestEditError::Package(errors) => Failure::Package(errors),
            ManifestEditError::Present { name } => Failure::Host { code: "P0010", message: format!("`{name}` is already a dependency of `{package}`") },
            ManifestEditError::Absent { name, dependencies } => {
                let held = if dependencies.is_empty() { "it has no dependency".to_string() } else { format!("its dependencies are {}", Packages::listed(&dependencies)) };
                Failure::Host { code: "P0010", message: format!("`{name}` is not a dependency of `{package}`: {held}") }
            }
        }
    }

    /// Names between backticks, separated by commas.
    fn listed(names: &[String]) -> String {
        names.iter().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", ")
    }

    /// `E0170` for the directory `directory`.
    fn no_manifest(directory: &Path, message: String) -> Failure {
        let diagnostic = Diagnostic::new("E0170", message, Span::new(0, 0), "a package holds a `Piperine.toml`");
        Failure::Package(vec![PackageError { file: directory.join(MANIFEST), text: String::new(), diagnostic }])
    }
}
