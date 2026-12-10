//! The one compile cache of the tests: every test of every target of every package built into one target
//! directory compiles its generated libraries into the same directory under it, and the directory outlives the
//! run, so a design is compiled once and found again by the next `cargo test`. An entry is found by the hash of
//! its generated source, the runtime, the ABI sources, the compiler's version and the flags
//! (`Transpiler::cache_keys`), so what is found is what `rustc` would build again.
//!
//! The cache is kept in generations, `<target>/piperine-compile-cache/generation-<n>`. A process uses the
//! newest one and holds its lock file for as long as it lives. When the newest holds more than
//! [`CompileCache::LIMIT`] bytes the next process opens generation `n + 1`, and every generation that no
//! running process holds is removed, so the cache is bounded by about two generations. Removing the base
//! directory by hand gives the next run an empty cache.

use std::fs::File;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use piperine_transpile::Settings;

/// A generation of the cache, held by this process until the value is dropped.
pub struct CompileCache {
    path: PathBuf,
    /// The lock file of the generation, locked shared: what tells another process the generation is in use.
    held: File,
}

impl CompileCache {
    /// The name of the directory, under the target directory, that holds the generations.
    pub const DIRECTORY: &'static str = "piperine-compile-cache";

    /// The bytes a generation may hold before the next process opens a new one: 16 GiB. One full run of the suite
    /// and the buck stage builds about a thousand libraries of 8 MiB, so a generation holds the designs of two
    /// states of the generated code before it is left.
    pub const LIMIT: u64 = 16 * 1024 * 1024 * 1024;

    /// The prefix of a generation's directory and of its lock file.
    const GENERATION: &'static str = "generation-";

    /// The suffix of a generation's lock file.
    const LOCK: &'static str = ".lock";

    /// The file cargo writes at the root of a target directory.
    const TARGET_TAG: &'static str = "CACHEDIR.TAG";

    /// The cache of the tests of this target directory, opened on first use and held until the process ends.
    pub fn shared() -> &'static CompileCache {
        static SHARED: OnceLock<CompileCache> = OnceLock::new();
        SHARED.get_or_init(|| CompileCache::open(&Self::target_directory().join(Self::DIRECTORY), Self::LIMIT))
    }

    /// Opens the cache under `base`: the newest generation, or the one after it when the newest holds more
    /// than `limit` bytes. Every other generation that no process holds is removed, and so is every entry of
    /// `base` that is neither a generation nor a generation's lock file.
    pub fn open(base: &Path, limit: u64) -> CompileCache {
        std::fs::create_dir_all(base).unwrap_or_else(|error| panic!("the compile cache {}: {error}", base.display()));
        let number = match Self::generations(base).into_iter().max() {
            Some(newest) if Self::bytes_under(&Self::generation_path(base, newest)) > limit => newest + 1,
            Some(newest) => newest,
            None => 0,
        };
        let held = Self::hold(base, number);
        let path = Self::generation_path(base, number);
        std::fs::create_dir_all(&path).unwrap_or_else(|error| panic!("the compile cache {}: {error}", path.display()));
        Self::remove_what_no_process_holds(base, number);
        CompileCache { path, held }
    }

    /// The cache directory: the generation this process holds.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The compiler settings of a run that builds into this cache with the `rustc` on `PATH`.
    pub fn settings(&self) -> Settings {
        Settings { rustc: None, cache: self.path.clone() }
    }

    /// The lock file this process holds on its generation.
    pub fn lock(&self) -> &File {
        &self.held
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

    /// The directory of generation `number` of `base`.
    fn generation_path(base: &Path, number: u64) -> PathBuf {
        base.join(format!("{}{number}", Self::GENERATION))
    }

    /// The path of the lock file of generation `number` of `base`.
    fn lock_path(base: &Path, number: u64) -> PathBuf {
        base.join(format!("{}{number}{}", Self::GENERATION, Self::LOCK))
    }

    /// The lock file of generation `number` of `base`, created when absent.
    fn lock_file(base: &Path, number: u64) -> File {
        let path = Self::lock_path(base, number);
        File::options().create(true).truncate(false).write(true).open(&path).unwrap_or_else(|error| panic!("the lock file {}: {error}", path.display()))
    }

    /// The lock file of generation `number` of `base`, locked shared. A process that removed the generation
    /// between the open and the lock unlinked the file this one opened; the lock is then taken again on the
    /// file the path names now, so the lock held is always the one a later process tries.
    fn hold(base: &Path, number: u64) -> File {
        loop {
            let file = Self::lock_file(base, number);
            file.lock_shared().unwrap_or_else(|error| panic!("the lock of generation {number} of {}: {error}", base.display()));
            let opened = file.metadata().map(|metadata| metadata.ino()).ok();
            let named = std::fs::metadata(Self::lock_path(base, number)).map(|metadata| metadata.ino()).ok();
            if opened.is_some() && opened == named {
                return file;
            }
        }
    }

    /// The number of the generation `name` names: `generation-<n>`.
    fn generation_number(name: &str) -> Option<u64> {
        name.strip_prefix(Self::GENERATION)?.parse().ok()
    }

    /// The numbers of the generations `base` holds a directory for.
    fn generations(base: &Path) -> Vec<u64> {
        let Ok(entries) = std::fs::read_dir(base) else { return Vec::new() };
        entries.flatten().filter(|entry| entry.path().is_dir()).filter_map(|entry| Self::generation_number(&entry.file_name().to_string_lossy())).collect()
    }

    /// The bytes of every file under `directory`.
    fn bytes_under(directory: &Path) -> u64 {
        let Ok(entries) = std::fs::read_dir(directory) else { return 0 };
        entries
            .flatten()
            .map(|entry| match entry.metadata() {
                Ok(metadata) if metadata.is_dir() => Self::bytes_under(&entry.path()),
                Ok(metadata) => metadata.len(),
                Err(_) => 0,
            })
            .sum()
    }

    /// Removes from `base` every generation but `kept` whose lock no process holds, with its lock file, and
    /// every entry that is neither a generation nor a lock file (the per-process folders of the old layout).
    fn remove_what_no_process_holds(base: &Path, kept: u64) {
        let Ok(entries) = std::fs::read_dir(base) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_lock = name.ends_with(Self::LOCK);
            match Self::generation_number(name.strip_suffix(Self::LOCK).unwrap_or(&name)) {
                None => Self::remove_entry(&entry.path()),
                Some(number) if number != kept && !is_lock => Self::remove_generation_unless_held(base, number),
                Some(_) => {}
            }
        }
    }

    /// Removes generation `number` of `base` and its lock file when no process holds the lock.
    fn remove_generation_unless_held(base: &Path, number: u64) {
        let lock = Self::lock_file(base, number);
        if lock.try_lock().is_ok() {
            Self::remove_entry(&Self::generation_path(base, number));
            Self::remove_entry(&Self::lock_path(base, number));
        }
    }

    /// Removes the file or directory at `path`; a failure leaves it for the next run.
    fn remove_entry(path: &Path) {
        let _ = if path.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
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
        Settings { rustc: None, cache: self.path().to_path_buf() }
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
            let staging = to.join(format!(".staging-{name}-{}-{}-seed", std::process::id(), COPIES.fetch_add(1, Ordering::Relaxed)));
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
