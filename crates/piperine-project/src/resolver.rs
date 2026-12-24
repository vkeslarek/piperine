//! The resolver: a depth-first walk from the root package that locates every dependency and
//! returns the crate graph. A package is identified by where it is, so a package reached twice
//! is one crate.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use piperine_language::msl::{Diagnostic, Span};
use piperine_language::pom::{CrateGraph, CrateId, GraphError};

use crate::error::PackageError;
use crate::git::{GitCheckout, GitError};
use crate::lockfile::{LOCKFILE, LockChange, LockedPackage, Lockfile};
use crate::manifest::{Dependency, GitRef, MANIFEST, ProjectManifest, ManifestSource};

/// Which recorded commits a resolution ignores.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum LockUpdate {
    /// None: every recorded commit is used (§3.6.13).
    #[default]
    Keep,
    /// Every one: each reference is resolved again.
    All,
    /// Those of the lockfile's packages of this name.
    Package(String),
}

/// What a resolution may do beyond reading.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResolverOptions {
    /// The recorded commits to ignore, resolving those references again and rewriting the lockfile.
    pub update: LockUpdate,
    /// The lockfile is never written: a resolution that would change or create it is `E0176`.
    pub locked: bool,
    /// No repository is fetched: a commit that is not cached is `E0172`.
    pub offline: bool,
}

/// The packages of a project as a crate graph, and what each crate was read from.
#[derive(Debug, Clone, PartialEq)]
pub struct PackageGraph {
    /// The root package is the first crate.
    pub graph: CrateGraph,
    /// One per crate of `graph`, in crate order.
    pub packages: Vec<ResolvedPackage>,
    /// What this resolution changed in the lockfile, sorted by name, then source; empty when nothing changed.
    pub lock_changes: Vec<LockChange>,
}

/// A package the walk located.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPackage {
    /// The package's crate in the resolved graph.
    pub crate_id: CrateId,
    /// The package directory, canonical.
    pub directory: PathBuf,
    /// The package's validated manifest.
    pub manifest: ProjectManifest,
    /// The commit of a package fetched by git.
    pub commit: Option<String>,
}

/// Where a package is: the thing two dependencies must share to be one crate.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Identity {
    Path(PathBuf),
    /// A repository and the commit checked out of it.
    Git(String, String),
}

/// Diagnostics that prevent package resolution.
type Errors = Vec<PackageError>;

/// Why no commit of a git dependency could be used.
enum CheckoutFault {
    /// Git could not fetch it or check it out.
    Git(GitError),
    /// `--locked`, and the lockfile records no commit for it.
    LockedOut,
    /// `--offline`, and the lockfile records no commit for it.
    OfflineUnrecorded,
    /// `--offline`, and an update asks for the commit its reference names now.
    OfflineUpdate,
    /// `--offline`, and the recorded commit is neither checked out nor in the cached repository.
    OfflineUncached(String),
}

impl From<GitError> for CheckoutFault {
    fn from(error: GitError) -> CheckoutFault {
        CheckoutFault::Git(error)
    }
}

impl CheckoutFault {
    /// The fault as a package error at the name of `dependency`, in the manifest of the package at `dir`.
    fn report(&self, dir: &Path, dependency: &Dependency) -> PackageError {
        let name = &dependency.name;
        let (code, message, label) = match self {
            CheckoutFault::Git(e) => ("E0172", format!("dependency `{name}` cannot be fetched: {e}"), "git could not provide this"),
            CheckoutFault::LockedOut => ("E0176", format!("dependency `{name}` is not in the lockfile and `--locked` forbids adding it"), "not in the lockfile"),
            CheckoutFault::OfflineUnrecorded => ("E0172", format!("dependency `{name}` is not in the lockfile and `--offline` forbids resolving it"), "not in the lockfile"),
            CheckoutFault::OfflineUpdate => ("E0172", format!("dependency `{name}` is to be updated and `--offline` forbids fetching it"), "needs its repository"),
            CheckoutFault::OfflineUncached(commit) => ("E0172", format!("dependency `{name}` is not cached at commit `{commit}` and `--offline` forbids fetching it"), "not cached"),
        };
        Resolver::fault(dir, dependency.name_span, code, message, label, None)
    }
}

/// State of a depth-first package walk and the lockfile entries it collects.
struct ResolverWalk {
    /// The commit the lockfile records for each git source.
    lock: HashMap<String, String>,
    /// `--locked`: a source without a recorded commit is refused.
    locked: bool,
    /// `--offline`: no repository but a cached one is read.
    offline: bool,
    /// The git sources whose recorded commit an update ignores.
    updated: BTreeSet<String>,
    /// The git packages of this run: what the lockfile will say.
    recorded: BTreeSet<LockedPackage>,
    /// `<root package>/target/deps`: the repositories and checkouts of git dependencies.
    dependencies: PathBuf,
    /// The commit each git source resolved to in this run.
    resolved: HashMap<String, String>,
    graph: CrateGraph,
    packages: Vec<ResolvedPackage>,
    ids: HashMap<Identity, CrateId>,
    /// The packages being walked, outermost first, with their names.
    stack: Vec<(Identity, String)>,
}

impl ResolverWalk {
    /// Make the crate of the package at `dir` and walk its dependencies.
    fn enter(&mut self, dir: &Path, identity: Identity, manifest: ProjectManifest, commit: Option<String>) -> Result<CrateId, Errors> {
        let name = manifest.package.name.clone();
        let id = self.graph.add_crate(&name, Resolver::crate_root(dir)).map_err(|e| vec![Resolver::graph_fault(dir, Span::new(0, 0), &e)])?;
        self.ids.insert(identity.clone(), id);
        self.packages.push(ResolvedPackage { crate_id: id, directory: dir.to_path_buf(), manifest: manifest.clone(), commit });
        self.stack.push((identity, name));
        for dependency in &manifest.dependencies {
            let child = self.dependency(dir, dependency)?;
            self.graph.add_dependency(id, &dependency.name, child).map_err(|e| vec![Resolver::graph_fault(dir, dependency.name_span, &e)])?;
        }
        self.stack.pop();
        Ok(id)
    }

    /// The directory holding the commit of `url` that `reference` names: the repository is
    /// cloned or fetched into `<deps>/<url>/db`, and the commit checked out into
    /// `<deps>/<url>/<commit>`.
    fn checkout(&mut self, url: &str, reference: &GitRef) -> Result<(PathBuf, String), CheckoutFault> {
        let home = self.dependencies.join(Resolver::sanitize(&GitCheckout::normalize_url(url)));
        let source = GitCheckout::source_text(&GitCheckout::normalize_url(url), reference);
        let commit = match self.resolved.get(&source) {
            Some(commit) => commit.clone(),
            None => {
                let commit = self.select_commit(url, reference, &source, &home)?;
                self.resolved.insert(source, commit.clone());
                commit
            }
        };
        let checkout = home.join(&commit);
        if !checkout.is_dir() {
            // Checked out beside, then renamed: a failure leaves no commit directory.
            let partial = home.join(format!("{commit}.partial"));
            let _ = std::fs::remove_dir_all(&partial);
            let db = home.join("db");
            let made = GitCheckout::sync_and_checkout(&db.to_string_lossy(), &partial, &GitRef::Rev(commit.clone())).and_then(|_| {
                std::fs::rename(&partial, &checkout).map_err(|e| GitError::CheckoutFailed { path: checkout.clone(), target: commit.clone(), message: e.to_string() })
            });
            if let Err(e) = made {
                let _ = std::fs::remove_dir_all(&partial);
                return Err(CheckoutFault::Git(e));
            }
        }
        let checkout = checkout.canonicalize().map_err(|e| GitError::CheckoutFailed { path: checkout.clone(), target: commit.clone(), message: e.to_string() })?;
        Ok((checkout, commit))
    }

    /// The commit this run uses for `source`, the text of `url` and `reference`: the recorded one, else the one the
    /// reference names now. `home` is the directory of the repository's clone and checkouts.
    fn select_commit(&self, url: &str, reference: &GitRef, source: &str, home: &Path) -> Result<String, CheckoutFault> {
        let db = home.join("db");
        match self.lock.get(source) {
            // Pinned, and checked out already: the repository is not opened.
            Some(recorded) if home.join(recorded).is_dir() => Ok(recorded.clone()),
            // The caller checks it out of `db`, which is local.
            Some(recorded) if self.offline && GitCheckout::holds(&db, recorded) => Ok(recorded.clone()),
            Some(recorded) if self.offline => Err(CheckoutFault::OfflineUncached(recorded.clone())),
            Some(recorded) => Ok(GitCheckout::sync_and_checkout(url, &db, &GitRef::Rev(recorded.clone()))?),
            None if self.locked => Err(CheckoutFault::LockedOut),
            None if self.offline && self.updated.contains(source) => Err(CheckoutFault::OfflineUpdate),
            None if self.offline => Err(CheckoutFault::OfflineUnrecorded),
            None => Ok(GitCheckout::sync_and_checkout(url, &db, reference)?),
        }
    }

    /// Locate one dependency of the package at `dir`.
    fn dependency(&mut self, dir: &Path, dependency: &Dependency) -> Result<CrateId, Errors> {
        let (target, identity, commit) = match &dependency.source {
            ManifestSource::Path(path) => {
                let target = dir.join(path);
                if !target.join(MANIFEST).is_file() {
                    let message = format!("dependency `{}` is not at `{}`: no `{MANIFEST}` there", dependency.name, target.display());
                    return Err(vec![Resolver::fault(dir, dependency.name_span, "E0172", message, "no package at this path", None)]);
                }
                let target = target.canonicalize().map_err(|e| {
                    let message = format!("dependency `{}` is not at `{}`: {e}", dependency.name, target.display());
                    vec![Resolver::fault(dir, dependency.name_span, "E0172", message, "no package at this path", None)]
                })?;
                let identity = Identity::Path(target.clone());
                (target, identity, None)
            }
            ManifestSource::Git { url, reference } => {
                let (target, commit) = self.checkout(url, reference).map_err(|fault| vec![fault.report(dir, dependency)])?;
                if !target.join(MANIFEST).is_file() {
                    let message = format!("dependency `{}` is not at `{url}`: no `{MANIFEST}` at the root of commit {commit}", dependency.name);
                    return Err(vec![Resolver::fault(dir, dependency.name_span, "E0172", message, "no package in this repository", None)]);
                }
                let identity = Identity::Git(GitCheckout::normalize_url(url), commit.clone());
                (target, identity, Some(commit))
            }
        };
        let manifest = ProjectManifest::load(&target)?;
        let wanted = dependency.package.as_deref().unwrap_or(&dependency.name);
        if manifest.package.name != wanted {
            let message = format!("dependency `{}` asks for the package `{wanted}`, but `{}` holds the package `{}`", dependency.name, target.display(), manifest.package.name);
            let help = (dependency.package.is_none()).then(|| format!("name the package with `package = \"{}\"`, or rename the dependency", manifest.package.name));
            return Err(vec![Resolver::fault(dir, dependency.name_span, "E0173", message, "not the package asked for", help)]);
        }
        if let Some(requirement) = dependency.requirement {
            if !requirement.admits(manifest.package.version) {
                let message = format!("dependency `{}` requires version `{requirement}`, but the package `{}` is `{}`", dependency.name, manifest.package.name, manifest.package.version);
                return Err(vec![Resolver::fault(dir, dependency.name_span, "E0173", message, "the version does not satisfy the requirement", None)]);
            }
        }
        if let (ManifestSource::Git { url, reference }, Some(commit)) = (&dependency.source, &commit) {
            let (name, version) = (manifest.package.name.clone(), manifest.package.version);
            self.recorded.insert(LockedPackage { name, version, source: GitCheckout::source_text(&GitCheckout::normalize_url(url), reference), commit: commit.clone() });
        }
        if let Some(at) = self.stack.iter().position(|(on_stack, _)| *on_stack == identity) {
            let mut chain: Vec<&str> = self.stack[at..].iter().map(|(_, name)| name.as_str()).collect();
            chain.push(&self.stack[at].1);
            let message = format!("the dependencies form a cycle: {}", chain.join(" -> "));
            return Err(vec![Resolver::fault(dir, dependency.name_span, "E0174", message, "closes the cycle", None)]);
        }
        if !Resolver::crate_root(&target).is_file() {
            let message = format!("the package `{}` has no crate root `{}`", manifest.package.name, Resolver::crate_root(&target).display());
            return Err(vec![Resolver::fault(dir, dependency.name_span, "E0175", message, "this package has no `src/lib.msl`", None)]);
        }
        match self.ids.get(&identity) {
            Some(id) => Ok(*id),
            None => self.enter(&target, identity, manifest, commit),
        }
    }
}

/// The resolution of a project's dependencies into a crate graph.
pub struct Resolver;

impl Resolver {
    /// The crate root of a package directory.
    fn crate_root(dir: &Path) -> PathBuf {
        dir.join("src").join("lib.msl")
    }

    /// Resolve the package at `dir` and everything it depends on.
    pub fn resolve(dir: &Path, options: ResolverOptions) -> Result<PackageGraph, Vec<PackageError>> {
        Resolver::refuse_locked_update(dir, &options)?;
        Resolver::refuse_unbuilt(dir, &options)?;
        let manifest = ProjectManifest::load(dir)?;
        let root = dir.canonicalize().map_err(|e| {
            let message = format!("cannot read the package directory `{}`: {e}", dir.display());
            vec![Resolver::fault(dir, Span::new(0, 0), "E0170", message, "a package holds a `Piperine.toml`", None)]
        })?;
        let lock = Lockfile::load(&root).map_err(|e| vec![e])?.unwrap_or_default();
        let (updated, kept): (Vec<&LockedPackage>, Vec<&LockedPackage>) = lock.packages.iter().partition(|_| options.update == LockUpdate::All);
        let mut walk = ResolverWalk {
            lock: kept.into_iter().map(|p| (p.source.clone(), p.commit.clone())).collect(),
            locked: options.locked,
            offline: options.offline,
            updated: updated.into_iter().map(|p| p.source.clone()).collect(),
            recorded: BTreeSet::new(), dependencies: root.join("target").join("deps"), graph: CrateGraph::new(), packages: Vec::new(), ids: HashMap::new(), stack: Vec::new(), resolved: HashMap::new() };
        if !Resolver::crate_root(&root).is_file() {
            let message = format!("the package `{}` has no crate root `{}`", manifest.package.name, Resolver::crate_root(&root).display());
            return Err(vec![Resolver::fault(&root, Span::new(0, 0), "E0175", message, "the crate root is `src/lib.msl`", None)]);
        }
        walk.enter(&root, Identity::Path(root.clone()), manifest, None)?;
        let resolved = Lockfile { packages: walk.recorded.into_iter().collect() };
        if options.locked {
            Resolver::require_exact_lockfile(&root, &lock, &resolved)?;
        } else {
            Resolver::write_lockfile(&root, &resolved)?;
        }
        Ok(PackageGraph { graph: walk.graph, packages: walk.packages, lock_changes: Lockfile::changes(&lock, &resolved) })
    }

    /// Refuses `--locked` beside an update: one forbids what the other asks for.
    fn refuse_locked_update(dir: &Path, options: &ResolverOptions) -> Result<(), Errors> {
        let message = match &options.update {
            LockUpdate::All if options.locked => "`--locked` forbids an update".to_string(),
            LockUpdate::Package(name) if options.locked => format!("`--locked` forbids an update of `{name}`"),
            _ => return Ok(()),
        };
        Err(vec![Resolver::lockfile_fault(dir, message, "to be kept as it is")])
    }

    /// Refuses the lockfile of `--locked` that a resolution would write again: `recorded` is the one read, `resolved`
    /// what the walk recorded.
    fn require_exact_lockfile(root: &Path, recorded: &Lockfile, resolved: &Lockfile) -> Result<(), Errors> {
        if Resolver::pending_lockfile(root, resolved).is_none() {
            return Ok(());
        }
        let message = format!("the lockfile is out of date and `--locked` forbids changing it: {}", recorded.staleness(resolved));
        Err(vec![Resolver::lockfile_fault(root, message, "out of date")])
    }

    /// An `E0176` at the start of the lockfile of the package at `dir`.
    fn lockfile_fault(dir: &Path, message: String, label: &str) -> PackageError {
        let file = dir.join(LOCKFILE);
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        Lockfile::error(&file, text, Span::new(0, 0), message, label)
    }

    /// Refuses by name the options the resolver does not act on yet.
    fn refuse_unbuilt(dir: &Path, options: &ResolverOptions) -> Result<(), Errors> {
        let unbuilt = if matches!(options.update, LockUpdate::Package(_)) {
            Some(("E0176", "the update of one package is not built yet (cli-packages T14)"))
        } else {
            None
        };
        match unbuilt {
            Some((code, message)) => Err(vec![Resolver::fault(dir, Span::new(0, 0), code, message.to_string(), "not built yet", None)]),
            None => Ok(()),
        }
    }

    /// A package error in the manifest of the package at `dir`.
    fn fault(dir: &Path, span: Span, code: &'static str, message: String, label: &str, help: Option<String>) -> PackageError {
        let file = dir.join(MANIFEST);
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let mut diagnostic = Diagnostic::new(code, message, span, label);
        diagnostic.help = help;
        PackageError { file, text, diagnostic }
    }

    /// The text `Piperine.lock` must be given to hold `lockfile`; `None` when it holds it already, and for a graph
    /// without a git package that has no lockfile.
    fn pending_lockfile(root: &Path, lockfile: &Lockfile) -> Option<String> {
        let existing = std::fs::read_to_string(root.join(LOCKFILE)).ok();
        if lockfile.packages.is_empty() && existing.is_none() {
            return None;
        }
        Some(lockfile.render()).filter(|text| existing.as_ref() != Some(text))
    }

    /// Write `Piperine.lock` beside the root manifest when its text changes.
    fn write_lockfile(root: &Path, lockfile: &Lockfile) -> Result<(), Errors> {
        let file = root.join(LOCKFILE);
        if let Some(text) = Resolver::pending_lockfile(root, lockfile) {
            std::fs::write(&file, &text).map_err(|e| {
                let message = format!("cannot write the lockfile `{}`: {e}", file.display());
                vec![Lockfile::error(&file, String::new(), Span::new(0, 0), message, "unwritable")]
            })?;
        }
        Ok(())
    }

    /// A rejected graph call, reported where it was made.
    fn graph_fault(dir: &Path, span: Span, error: &GraphError) -> PackageError {
        match error {
            GraphError::Cycle { names } => {
                let chain = names.join(" -> ");
                Resolver::fault(dir, span, "E0174", format!("the dependencies form a cycle: {chain}"), "closes the cycle", None)
            }
            other => Resolver::fault(dir, span, "E0171", format!("the crate graph refused the dependency: {other:?}"), "refused", None),
        }
    }

    /// A URL as a directory name: every character outside `[A-Za-z0-9._-]` becomes `_`.
    fn sanitize(url: &str) -> String {
        url.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' }).collect()
    }
}
