//! The one compile cache of the tests: every test of every target of every package built into one target
//! directory compiles its generated libraries into the same directory under it, and the directory outlives the
//! run, so a design is compiled once and found again by the next `cargo test`. An entry is found by the hash of
//! its generated source, the runtime, the ABI sources, the compiler's version and the flags
//! (`Transpiler::cache_keys`), so what is found is what `rustc` would build again.
//!
//! The cache is bounded by the rule of the user's compile cache and no other: its [`Settings`] carry a
//! [`CacheLimit`], and when a design is stored and the entries hold more than it the least recently used entries no
//! running process holds are removed (`piperine_transpile::Cache`). The bound is `PIPERINE_CACHE_LIMIT`, read as the
//! command line reads it, and [`CompileCache::LIMIT`] where it is unset. Removing the directory by hand gives the next
//! run an empty cache.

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

    /// The bytes the entries may hold where `PIPERINE_CACHE_LIMIT` is unset: 16 GiB. One full run of the suite and the buck stage builds about a
    /// thousand libraries of 8 MiB, so the cache holds the designs of two states of the generated code.
    pub const LIMIT: CacheLimit = CacheLimit::of(16 * 1024 * 1024 * 1024);

    /// The file cargo writes at the root of a target directory.
    const TARGET_TAG: &'static str = "CACHEDIR.TAG";

    /// What a cache directory holds: the cache entries (`piperine_transpile::Cache`), the stand-ins of the compiler's
    /// own linker (`piperine_transpile::StandIns`), which another test process may be linking with, and the compiler a
    /// process with none downloads (`piperine_transpile::Toolchain`), which may be downloading now.
    const ENTRIES: [&'static str; 3] = ["rust", "linker", "toolchain"];

    /// The cache of the tests of this target directory, opened on first use.
    pub fn shared() -> &'static CompileCache {
        static SHARED: OnceLock<CompileCache> = OnceLock::new();
        SHARED.get_or_init(|| CompileCache::open(&Self::target_directory().join(Self::DIRECTORY), Self::limit_of(&|name| std::env::var(name).ok())))
    }

    /// The bound `lookup` gives: its `PIPERINE_CACHE_LIMIT` as `CacheLimit::parse` reads it, [`CompileCache::LIMIT`] where
    /// that is unset or empty. A value that does not parse fails the test that opens the cache.
    pub fn limit_of(lookup: &dyn Fn(&str) -> Option<String>) -> CacheLimit {
        match lookup(CacheLimit::SETTING).filter(|text| !text.is_empty()) {
            Some(text) => CacheLimit::parse(&text).unwrap_or_else(|error| panic!("{error}")),
            None => Self::LIMIT,
        }
    }

    /// Opens the cache at `path`, bounded by `limit`. Everything in it that is not the cache's own (the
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

    /// The variable that names the target directory to cargo.
    const TARGET_SETTING: &'static str = "CARGO_TARGET_DIR";

    /// The target directory of the running test binary ([`CompileCache::target_of`]).
    pub fn target_directory() -> PathBuf {
        let executable = std::env::current_exe().expect("the path of the running test binary");
        Self::target_of(&executable, &|name| std::env::var(name).ok())
    }

    /// The target directory the test binary `executable` was built into: the nearest directory above it that holds
    /// cargo's `CACHEDIR.TAG`, wherever cargo's layout puts the binary. Cargo writes the tag only in a directory it
    /// creates, so without one it is the directory that holds the nearest `debug` or `release` above the binary, else
    /// what `lookup` gives for `CARGO_TARGET_DIR`; none of the three is a panic.
    pub fn target_of(executable: &Path, lookup: &dyn Fn(&str) -> Option<String>) -> PathBuf {
        let tagged = executable.ancestors().find(|directory| directory.join(Self::TARGET_TAG).is_file());
        let profiled = || executable.ancestors().find(|directory| directory.ends_with("debug") || directory.ends_with("release")).and_then(Path::parent);
        tagged.or_else(profiled).map(Path::to_path_buf).or_else(|| lookup(Self::TARGET_SETTING).filter(|text| !text.is_empty()).map(PathBuf::from)).unwrap_or_else(|| {
            panic!("{} is not inside a target directory: no {} and no `debug` or `release` above it, and {} is unset", executable.display(), Self::TARGET_TAG, Self::TARGET_SETTING)
        })
    }

    /// Removes every entry of `path` but the cache's own; a failure leaves the entry for the next run.
    fn remove_what_is_not_the_cache(path: &Path) {
        let Ok(entries) = std::fs::read_dir(path) else { return };
        for entry in entries.flatten().filter(|entry| !Self::ENTRIES.iter().any(|kept| entry.file_name() == *kept)) {
            let _ = if entry.path().is_dir() { std::fs::remove_dir_all(entry.path()) } else { std::fs::remove_file(entry.path()) };
        }
    }
}

/// A cache directory of one test's own that holds no design, for a test that must see its design built (the
/// compiler's warnings of a fresh build, a first build that is not a hit). It starts with the ABI libraries the
/// shared cache holds, so the test pays for its design and not for the ABI crate again, and it gives the shared
/// cache the ABI library it had to build when the shared cache had none. The directory is removed when dropped.
pub struct FreshCache {
    directory: tempfile::TempDir,
}

impl FreshCache {
    /// The prefix of an ABI library's directory in a cache (`Cache::owns`).
    const ABI: &'static str = "abi-";

    /// A cache of its own holding the ABI libraries of the shared one and no design.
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

    /// Copies every ABI library directory of `from` that `to` lacks. Each is copied beside its place and renamed
    /// into it, so a reader never sees half of one; a copy that loses the race to another is removed.
    fn copy_libraries(from: &Path, to: &Path) {
        /// The copies this process began: the number that keeps two threads' staging directories apart.
        static COPIES: AtomicU64 = AtomicU64::new(0);
        let Ok(entries) = std::fs::read_dir(from) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let target = to.join(&name);
            if !name.starts_with(Self::ABI) || target.exists() {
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
    /// Gives the shared cache the ABI libraries this one built and the shared one lacks.
    fn drop(&mut self) {
        Self::copy_libraries(&self.path().join("rust"), &CompileCache::shared().path().join("rust"));
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::CompileCache;

    #[test]
    fn a_test_program_finds_its_target_directory() {
        let root = tempfile::tempdir().expect("a directory");
        std::fs::write(root.path().join("CACHEDIR.TAG"), "").expect("a tag");
        let set = |_: &str| Some("/set".to_string());
        assert_eq!(CompileCache::target_of(&root.path().join("x/release/deps/t"), &set), root.path());
        assert_eq!(CompileCache::target_of(Path::new("/nowhere/out/debug/deps/t"), &set), PathBuf::from("/nowhere/out"));
        assert_eq!(CompileCache::target_of(Path::new("/nowhere/t"), &set), PathBuf::from("/set"));
    }
}
