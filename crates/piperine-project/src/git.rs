//! Git checkouts of dependency packages: clone or fetch a repository and check a target out.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::manifest::GitRef;

/// Why a repository could not be fetched or checked out; each carries git's own message.
#[derive(Debug)]
pub enum GitError {
    /// A repository could not be cloned.
    CloneFailed {
        /// The requested repository URL.
        url: String,
        /// Git's error message.
        message: String,
    },
    /// An existing repository could not be opened or fetched.
    FetchFailed {
        /// The local repository path.
        path: PathBuf,
        /// Git's error message.
        message: String,
    },
    /// A reference could not be checked out.
    CheckoutFailed {
        /// The local checkout path.
        path: PathBuf,
        /// The requested reference or commit.
        target: String,
        /// The underlying error message.
        message: String,
    },
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GitError::CloneFailed { url, message: msg } => write!(f, "Failed to clone repository {url}: {msg}"),
            GitError::FetchFailed { path, message: msg } => write!(f, "Failed to fetch repository at {}: {msg}", path.display()),
            GitError::CheckoutFailed { path, target, message: msg } => write!(f, "Failed to checkout {target} in {}: {msg}", path.display()),
        }
    }
}

impl std::error::Error for GitError {}

/// The git operations of a dependency: naming a repository, and checking out the commit a reference names.
pub struct GitCheckout;

impl GitCheckout {
    /// A repository URL as identity: without a trailing `/`, and for a remote URL without a trailing `.git`, so that one
    /// repository spelled two ways is one.
    pub fn normalize_url(url: &str) -> String {
        let url = url.trim_end_matches('/');
        if !GitCheckout::is_remote(url) {
            return url.to_string();
        }
        url.strip_suffix(".git").unwrap_or(url).trim_end_matches('/').to_string()
    }

    /// A remote URL: scheme `https://`, `http://`, `ssh://`, `git://`, or scp-like `user@host:path`.
    /// Only there does a trailing `.git` name the same repository; a local path (or `file://`) with
    /// and without it are two repositories.
    fn is_remote(url: &str) -> bool {
        if ["https://", "http://", "ssh://", "git://"].iter().any(|scheme| url.starts_with(scheme)) {
            return true;
        }
        // scp-like: `user@host:path`, with no `/` before the `:` and no scheme.
        match (url.find('@'), url.find(':'), url.find('/')) {
            (Some(at), Some(colon), slash) => at > 0 && at < colon && slash.is_none_or(|slash| colon < slash) && !url.contains("://"),
            _ => false,
        }
    }

    /// The directory name of the repository at `url` in the cache: the normalized URL, every character outside
    /// `[A-Za-z0-9._-]` as `_` and cut at 100, then a hash of the whole normalized URL, so that two repositories never
    /// share one.
    pub fn cache_name(url: &str) -> Result<String, GitError> {
        let url = GitCheckout::normalize_url(url);
        let hash = git2::Oid::hash_object(git2::ObjectType::Blob, url.as_bytes()).map_err(|e| GitError::CloneFailed { url: url.clone(), message: e.to_string() })?;
        let readable: String = url.chars().take(100).map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' }).collect();
        Ok(format!("{readable}-{hash}"))
    }

    /// The text of a dependency's source: `git+<url>`, then `?branch=<b>`, `?tag=<t>` or `?rev=<r>`
    /// when one was given.
    pub fn source_text(url: &str, reference: &GitRef) -> String {
        match reference {
            GitRef::DefaultBranch => format!("git+{url}"),
            GitRef::Branch(b) => format!("git+{url}?branch={b}"),
            GitRef::Tag(t) => format!("git+{url}?tag={t}"),
            GitRef::Rev(r) => format!("git+{url}?rev={r}"),
        }
    }

    /// A source text as identity: its URL normalized, its reference as it is. The lockfile holds the URL as the
    /// manifest writes it, so two texts of one identity are one source, and a lockfile that holds the normalized URL
    /// reads as before.
    pub fn source_identity(source: &str) -> String {
        let Some(rest) = source.strip_prefix("git+") else { return source.to_string() };
        let reference = ["?branch=", "?tag=", "?rev="].iter().filter_map(|mark| rest.rfind(mark)).max().unwrap_or(rest.len());
        let (url, reference) = rest.split_at(reference);
        format!("git+{}{reference}", GitCheckout::normalize_url(url))
    }

    /// Whether the repository at `repository` exists and holds the commit `commit`, read without any remote.
    pub fn holds(repository: &Path, commit: &str) -> bool {
        // Shorter text would be read as an id that ends in zeros.
        commit.len() == 40 && git2::Repository::open(repository).and_then(|db| db.find_commit(git2::Oid::from_str(commit)?).map(|_| ())).is_ok()
    }

    /// Clones or fetches a repository, then checks out the commit `reference` names.
    /// If `dest` does not exist, it clones `url` to `dest`; the heads and the tags are then fetched.
    /// A branch, a tag and the default branch (the repository's `HEAD`) are what the repository has at this fetch, a
    /// revision is read as given.
    /// Returns the commit hash checked out.
    pub fn sync_and_checkout(url: &str, dest: &Path, reference: &GitRef) -> Result<String, GitError> {
        use git2::Repository;
        use git2::build::RepoBuilder;

        let target = match reference {
            GitRef::DefaultBranch => "the default branch".to_string(),
            GitRef::Branch(b) => format!("branch {b}"),
            GitRef::Tag(t) => format!("tag {t}"),
            GitRef::Rev(r) => format!("revision {r}"),
        };
        let checkout_failed = |msg: String| GitError::CheckoutFailed { path: dest.to_path_buf(), target: target.clone(), message: msg };
        let fetch_failed = |msg: String| GitError::FetchFailed { path: dest.to_path_buf(), message: msg };

        let repo = if !dest.exists() {
            RepoBuilder::new().clone(url, dest).map_err(|e| {
                // A failed clone may leave a directory that would read as a repository next time.
                let _ = std::fs::remove_dir_all(dest);
                GitError::CloneFailed { url: url.to_string(), message: e.to_string() }
            })?
        } else {
            Repository::open(dest).map_err(|e| fetch_failed(e.to_string()))?
        };

        let asked = match reference {
            GitRef::DefaultBranch => Some("HEAD".to_string()),
            GitRef::Branch(b) => Some(format!("refs/heads/{b}")),
            GitRef::Tag(t) => Some(format!("refs/tags/{t}")),
            GitRef::Rev(_) => None,
        };
        GitCheckout::fetch(&repo, url, asked.as_deref()).map_err(|e| fetch_failed(e.to_string()))?;
        let object = match (reference, &asked) {
            (GitRef::Rev(r), _) => repo.revparse_single(r),
            (_, name) => repo.revparse_single(GitCheckout::ASKED).map_err(|_| git2::Error::from_str(&format!("the repository has no `{}`", name.as_deref().unwrap_or("HEAD")))),
        }
        .map_err(|e| checkout_failed(e.to_string()))?;
        let commit = object.peel_to_commit().map_err(|e| checkout_failed(e.to_string()))?;

        let mut checkout_builder = git2::build::CheckoutBuilder::new();
        checkout_builder.force();
        repo.checkout_tree(commit.as_object(), Some(&mut checkout_builder)).map_err(|e| checkout_failed(e.to_string()))?;
        repo.set_head_detached(commit.id()).map_err(|e| checkout_failed(e.to_string()))?;
        Ok(commit.id().to_string())
    }

    /// The reference of a cached repository that holds what the last fetch was asked for.
    const ASKED: &'static str = "refs/piperine/asked";

    /// Fetches the heads and the tags of `origin` into `repo`, and the reference `asked` into `ASKED`, which is left
    /// absent when the repository has no such reference. The other references of `repo` do not tell what the repository
    /// has now: a fetch keeps a branch that is gone and does not follow a new default branch.
    fn fetch(repo: &git2::Repository, url: &str, asked: Option<&str>) -> Result<(), git2::Error> {
        if let Ok(mut last) = repo.find_reference(GitCheckout::ASKED) {
            last.delete()?;
        }
        let mut refspecs = vec!["+refs/heads/*:refs/remotes/origin/*".to_string(), "+refs/tags/*:refs/tags/*".to_string()];
        refspecs.extend(asked.map(|name| format!("+{name}:{}", GitCheckout::ASKED)));
        // The automatic mode would pass over the refspecs for every tag, and move none that `repo` has.
        let mut options = git2::FetchOptions::new();
        options.download_tags(git2::AutotagOption::None);
        repo.find_remote("origin").or_else(|_| repo.remote("origin", url))?.fetch(&refspecs, Some(&mut options), None)
    }
}
