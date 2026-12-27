//! The one compile cache of the tests: every test of every target of every package built into one target
//! directory compiles its generated libraries into the same directory under it, and the directory outlives the
//! run, so a design is compiled once and found again by the next `cargo test`. An entry is found by the hash of
//! its generated source, the runtime, the ABI sources, the compiler's version and the flags
//! (`Transpiler::cache_keys`), so what is found is what `rustc` would build again.
//!
//! The cache is bounded by the rule of the user's compile cache and no other: its [`Settings`] carry a
//! [`CacheLimit`] (`PIPERINE_CACHE_LIMIT`, else [`CompileCache::LIMIT`]), and when a design is stored and the entries hold
//! more bytes than it the least recently used entries no running process holds are removed (`piperine_transpile::Cache`). Removing
//! the directory by hand gives the next run an empty cache.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use piperine_transpile::{CacheLimit, Settings};

/// The compile cache of the tests of one target directory.
pub struct CompileCache {
    path: PathBuf,
    limit: CacheLimit,
}

impl CompileCache {
    /// The name of the directory, under the target directory, that holds the cache.
    pub const DIRECTORY: &'static str = "piperine-compile-cache";

    /// The bytes the entries may hold: 16 GiB. One full run of the suite and the buck stage builds about a
    /// thousand libraries of 8 MiB, so the cache holds the designs of two states of the generated code.
    pub const LIMIT: CacheLimit = CacheLimit::of(16 * 1024 * 1024 * 1024);

    /// The file cargo writes at the root of a target directory.
    const TARGET_TAG: &'static str = "CACHEDIR.TAG";

    /// The directory of the cache entries inside a cache directory (`piperine_transpile::Cache`).
    const ENTRIES: &'static str = "rust";

    /// The cache of the tests of this target directory, opened on first use.
    pub fn shared() -> &'static CompileCache {
        static SHARED: OnceLock<CompileCache> = OnceLock::new();
        SHARED.get_or_init(|| {
            let limit = Self::limit_of(std::env::var(CacheLimit::SETTING).ok());
            CompileCache::open(&Self::target_directory().join(Self::DIRECTORY), limit)
        })
    }

    /// The bound of the shared cache: what `PIPERINE_CACHE_LIMIT` says when it has a value, read as the compiler's own
    /// cache reads it, else [`CompileCache::LIMIT`]. A value that does not parse is a panic naming it.
    pub fn limit_of(setting: Option<String>) -> CacheLimit {
        match setting.filter(|text| !text.is_empty()) {
            Some(text) => CacheLimit::parse(&text).unwrap_or_else(|error| panic!("{error}")),
            None => Self::LIMIT,
        }
    }

    /// Opens the cache at `path`, bounded by `limit`. Everything in it that is not the cache's own directory (the
    /// generations of the layout before the cache was bounded by its least recently used entries) is removed.
    pub fn open(path: &Path, limit: CacheLimit) -> CompileCache {
        std::fs::create_dir_all(path).unwrap_or_else(|error| panic!("the compile cache {}: {error}", path.display()));
        Self::remove_what_is_not_the_cache(path);
        CompileCache { path: path.to_path_buf(), limit }
    }

    /// The cache directory.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The compiler settings of a run that builds into this cache with the `rustc` on `PATH`.
    pub fn settings(&self) -> Settings {
        Settings { limit: self.limit, ..Settings::new(None, self.path.clone()) }
    }

    /// The target directory the running test binary was built into: the nearest directory above it that holds
    /// cargo's `CACHEDIR.TAG`, wherever cargo's layout puts the binary.
    fn target_directory() -> PathBuf {
        let executable = std::env::current_exe().expect("the path of the running test binary");
        executable
            .ancestors()
            .find(|directory| directory.join(Self::TARGET_TAG).is_file())
            .unwrap_or_else(|| panic!("{} is not inside a target directory", executable.display()))
            .to_path_buf()
    }

    /// Removes every entry of `path` but the cache's own directory; a failure leaves the entry for the next run.
    fn remove_what_is_not_the_cache(path: &Path) {
        let Ok(entries) = std::fs::read_dir(path) else { return };
        for entry in entries.flatten().filter(|entry| entry.file_name() != Self::ENTRIES) {
            let _ = if entry.path().is_dir() { std::fs::remove_dir_all(entry.path()) } else { std::fs::remove_file(entry.path()) };
        }
    }
}

/// A cache directory of one test's own that holds no design, for a test that must see its design built (the
/// compiler's warnings of a fresh build, a first build that is not a hit). It starts with the ABI and runtime
/// libraries the shared cache holds, so the test pays for its design and not for those crates again, and it gives the
/// shared cache what it had to build when the shared cache had none. The directory is removed when dropped.
pub struct FreshCache {
    directory: tempfile::TempDir,
}

impl FreshCache {
    /// The prefixes of the directories of the libraries every design links, the ABI's and the runtime's (`Cache::owns`).
    const LINKED: [&'static str; 2] = ["abi-", "runtime-"];

    /// A cache of its own holding the ABI and runtime libraries of the shared one and no design.
    pub fn seeded() -> FreshCache {
        let directory = tempfile::Builder::new().prefix("piperine-fresh-cache-").tempdir().unwrap_or_else(|error| panic!("a fresh cache directory: {error}"));
        let fresh = FreshCache { directory };
        Self::copy_libraries(&CompileCache::shared().path().join("rust"), &fresh.path().join("rust"));
        fresh
    }

    /// The cache directory.
    pub fn path(&self) -> &Path {
        self.directory.path()
    }

    /// The compiler settings of a build into this cache with the `rustc` on `PATH`.
    pub fn settings(&self) -> Settings {
        Settings::new(None, self.path().to_path_buf())
    }

    /// Copies every ABI or runtime library directory of `from` that `to` lacks. Each is copied beside its place and renamed
    /// into it, so a reader never sees half of one; a copy that loses the race to another is removed.
    fn copy_libraries(from: &Path, to: &Path) {
        /// The copies this process began: the number that keeps two threads' staging directories apart.
        static COPIES: AtomicU64 = AtomicU64::new(0);
        let Ok(entries) = std::fs::read_dir(from) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let target = to.join(&name);
            if !Self::LINKED.iter().any(|prefix| name.starts_with(prefix)) || target.exists() {
                continue;
            }
            let staging = to.join(format!(".staging-seed-{name}-{}-{}", std::process::id(), COPIES.fetch_add(1, Ordering::Relaxed)));
            if Self::copy_tree(&entry.path(), &staging).is_err() || std::fs::rename(&staging, &target).is_err() {
                let _ = std::fs::remove_dir_all(&staging);
            }
        }
    }

    /// Copies the directory `from` and everything under it to `to`.
    fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            let target = to.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                Self::copy_tree(&entry.path(), &target)?;
            } else {
                std::fs::copy(entry.path(), &target)?;
            }
        }
        Ok(())
    }
}

impl Drop for FreshCache {
    /// Gives the shared cache the libraries this one built and the shared one lacks.
    fn drop(&mut self) {
        Self::copy_libraries(&self.path().join("rust"), &CompileCache::shared().path().join("rust"));
    }
}
