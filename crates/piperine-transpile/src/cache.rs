//! The cache of built libraries (design "Cache"): an entry per key, built in a
//! staging sibling and renamed into place, so a reader never sees a half-written entry and the
//! loser of a race discards its copy.
//!
//! ```text
//! <cache>/rust/abi-<key>/libpiperine_abi.rlib
//! <cache>/rust/runtime-<key>/libpiperine_runtime.rlib
//! <cache>/rust/<key>/{design.rs, tables.bin, runtime.rs, <dll prefix>design<dll suffix>, manifest, units, warnings}
//! <cache>/rust/external-<sha256>/<sha256>.<ext>
//! ```
//!
//! The cache directory is created private (`0700` on Unix): the library hash the manifest
//! records is checked before a load, and a directory only the user can write is what keeps the
//! file from changing between that check and the load.
//!
//! The cache is bounded ([`CacheLimit`], `PIPERINE_CACHE_LIMIT`): when an entry is stored and the entries hold more bytes than the
//! bound, the least recently used entries are removed until they fit. Each entry has a lock file beside it,
//! `<cache>/rust/<key>.lock`: a load and a store mark the entry used by the lock file's modification time, and hold the lock shared for as
//! long as the [`CacheEntry`] they return lives, so an entry a running process has loaded or is building is never removed. The staging
//! directories are no entries and are not counted; the ABI libraries and the copies of the external libraries an extern module
//! links (`external-<sha256>`, named by the SHA-256 of their bytes) are entries like the designs. This is the one eviction rule of every cache of built
//! designs: the compile cache of the tests is the same cache under another bound.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256};

use piperine_ir::InstanceId;

use crate::error::TranspileError;
use crate::spawn_gate::SpawnGate;

mod staging;

use staging::{ProcessMark, StagingDirectory};

/// 32 hex characters of a SHA-256 over the parts that decide a build.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key(String);

impl Key {
    /// The key of `parts`. Each part is length-prefixed, so `["ab", "c"]` and `["a", "bc"]`
    /// differ.
    pub fn of(parts: &[&[u8]]) -> Key {
        let mut hash = Sha256::new();
        for part in parts {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
        let digest = hash.finalize();
        Key(digest[..16].iter().map(|b| format!("{b:02x}")).collect())
    }

    /// The key `text` writes; `None` for anything but the 32 hexadecimal digits of one.
    fn parse(text: &str) -> Option<Key> {
        (text.len() == 32 && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).then(|| Key(text.to_string()))
    }

    /// The hexadecimal cache key.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// How many bytes the entries of a cache may hold: `PIPERINE_CACHE_LIMIT`, in bytes, with an optional `K`, `M` or `G` suffix (powers of
/// 1024), else [`CacheLimit::DEFAULT`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheLimit(u64);

impl CacheLimit {
    /// The bound when none is set: 8 GiB, about a thousand libraries of 8 MiB.
    pub const DEFAULT: CacheLimit = CacheLimit(8 * 1024 * 1024 * 1024);

    /// The name of the setting.
    pub const SETTING: &'static str = "PIPERINE_CACHE_LIMIT";

    /// A bound of `bytes`.
    pub const fn of(bytes: u64) -> CacheLimit {
        CacheLimit(bytes)
    }

    /// The bound in bytes.
    pub fn bytes(self) -> u64 {
        self.0
    }

    /// The bound `text` gives: a number of bytes with an optional `K`, `M` or `G`. Anything else is a `TranspileError::Setting` naming it.
    pub fn parse(text: &str) -> Result<CacheLimit, TranspileError> {
        let invalid = || TranspileError::Setting { name: Self::SETTING, value: text.to_string(), valid: "a number of bytes, with an optional K, M or G suffix" };
        let (digits, scale) = match text.strip_suffix(['K', 'M', 'G']) {
            Some(digits) => (digits, 1024u64.pow(1 + "KMG".find(text.chars().last().unwrap_or('K')).unwrap_or(0) as u32)),
            None => (text, 1),
        };
        digits.parse::<u64>().ok().and_then(|number| number.checked_mul(scale)).map(CacheLimit).ok_or_else(invalid)
    }
}

/// What an entry records about its library: the library's hash, the hash of the table file it embeds, and the
/// compiler and flags that built it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheManifest {
    /// The SHA-256 of the library's bytes, 64 hex characters.
    pub library_sha256: String,
    /// The SHA-256 of the table file (`tables.bin`) the library was built with, 64 hex characters.
    pub tables_sha256: String,
    /// The flags, joined by single spaces.
    pub flags: String,
    /// The output of `rustc -vV`.
    pub rustc: String,
}

impl CacheManifest {
    /// The SHA-256 of `bytes` as 64 hex characters.
    pub fn hash(bytes: &[u8]) -> String {
        Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Serializes the manifest in the cache's line-oriented format.
    fn render(&self) -> String {
        format!("library-sha256: {}\ntables-sha256: {}\nflags: {}\nrustc:\n{}", self.library_sha256, self.tables_sha256, self.flags, self.rustc)
    }

    /// Parses a manifest, returning `None` if its required headers are missing.
    fn parse(text: &str) -> Option<CacheManifest> {
        let mut lines = text.splitn(5, '\n');
        let library_sha256 = lines.next()?.strip_prefix("library-sha256: ")?.to_string();
        let tables_sha256 = lines.next()?.strip_prefix("tables-sha256: ")?.to_string();
        let flags = lines.next()?.strip_prefix("flags: ")?.to_string();
        if lines.next()? != "rustc:" {
            return None;
        }
        Some(CacheManifest { library_sha256, tables_sha256, flags, rustc: lines.next().unwrap_or("").to_string() })
    }
}

/// One built design: a directory holding its source, its table file, runtime source, library, manifest and the warnings
/// of its build.
#[derive(Clone, Debug)]
pub struct CacheEntry {
    directory: PathBuf,
    /// The lock file of the entry, locked shared while this value (or a copy of it) lives: what keeps the cache from removing the entry.
    /// None for a staging directory.
    held: Option<Arc<File>>,
}

impl PartialEq for CacheEntry {
    fn eq(&self, other: &CacheEntry) -> bool {
        self.directory == other.directory
    }
}

impl Eq for CacheEntry {}

impl CacheEntry {
    /// The entry layout rooted at `dir`: the staging directory a build writes into, or a built
    /// entry.
    pub fn at(dir: &Path) -> CacheEntry {
        CacheEntry { directory: dir.to_path_buf(), held: None }
    }

    /// The directory containing this entry's files.
    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// `design.rs`, the generated source (kept beside the library).
    pub fn source(&self) -> PathBuf {
        self.directory.join("design.rs")
    }

    /// `tables.bin`, the table file `design.rs` brings in by `include_bytes!`: written before the build, kept after it
    /// as the record of what the library embeds.
    pub fn tables(&self) -> PathBuf {
        self.directory.join("tables.bin")
    }

    /// `runtime.rs`, the runtime source `design.rs` declares as `mod runtime`.
    pub fn runtime(&self) -> PathBuf {
        self.directory.join("runtime.rs")
    }

    /// The library, named for the platform (`libdesign.so`, `design.dll`, `libdesign.dylib`).
    pub fn library(&self) -> PathBuf {
        self.directory.join(format!("{}design{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX))
    }

    /// `units`, the members of the design's fused domains that no unit holds, each with the form the printer refused:
    /// what a later load groups the units by without printing one.
    pub fn units(&self) -> PathBuf {
        self.directory.join("units")
    }

    /// Writes [`CacheEntry::units`] from `left`, by instance index and form.
    pub(crate) fn write_left_members(&self, left: &[(InstanceId, String)]) -> Result<(), TranspileError> {
        let rows: Vec<(u32, &str)> = left.iter().map(|(member, form)| (member.0, form.as_str())).collect();
        let fail = |cause: String| TranspileError::Cache { directory: self.directory.clone(), cause };
        let text = serde_json::to_string(&rows).map_err(|error| fail(error.to_string()))?;
        std::fs::write(self.units(), text).map_err(|error| fail(error.to_string()))
    }

    /// [`CacheEntry::units`] as written; `None` when it is missing or is not what was written.
    pub(crate) fn left_members(&self) -> Option<Vec<(u32, String)>> {
        serde_json::from_str(&std::fs::read_to_string(self.units()).ok()?).ok()
    }

    /// The path of the entry's manifest.
    pub fn manifest_path(&self) -> PathBuf {
        self.directory.join("manifest")
    }

    /// The path of the file that keeps the standard error of the compiler that built the library.
    pub fn warnings_path(&self) -> PathBuf {
        self.directory.join("warnings")
    }

    /// The warnings of the build that made this entry: the text of [`CacheEntry::warnings_path`], empty when
    /// the build printed none or the entry was made before the file was kept.
    pub fn warnings(&self) -> String {
        std::fs::read_to_string(self.warnings_path()).unwrap_or_default()
    }

    /// Reads the manifest; a missing or malformed one is `Error::Cache`.
    pub fn manifest(&self) -> Result<CacheManifest, TranspileError> {
        let path = self.manifest_path();
        let fail = |cause: String| TranspileError::Cache { directory: self.directory.clone(), cause };
        let text = std::fs::read_to_string(&path).map_err(|e| fail(format!("{}: {e}", path.display())))?;
        CacheManifest::parse(&text).ok_or_else(|| fail(format!("{} is malformed", path.display())))
    }

    /// Marks the entry used now, by the modification time of its lock file. Two marks of one process are ordered even when the
    /// file system's clock is coarser than their distance.
    fn mark_used(&self) {
        if let Some(lock) = &self.held {
            Self::mark_file_used(lock);
        }
    }

    /// Sets the modification time of `lock` to now, or one nanosecond after the last mark of this process when the clock has not moved.
    fn mark_file_used(lock: &File) {
        static LAST: AtomicU64 = AtomicU64::new(0);
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_nanos() as u64);
        let previous = LAST.try_update(Ordering::SeqCst, Ordering::SeqCst, |last| Some(now.max(last + 1))).unwrap_or(0);
        let mark = now.max(previous + 1);
        // best effort: an entry whose mark could not be written is the next one to go
        let _ = lock.set_modified(SystemTime::UNIX_EPOCH + Duration::from_nanos(mark));
    }

    /// Whether all six files are there.
    fn complete(&self) -> bool {
        [self.source(), self.tables(), self.runtime(), self.library(), self.manifest_path(), self.units()].iter().all(|p| p.is_file())
    }
}

/// A file of the cache held (not removable) for as long as the value lives: the `rlib` of the embedded ABI, or the copy of an
/// external library.
#[derive(Clone, Debug)]
pub struct CachedFile {
    /// The file.
    path: PathBuf,
    /// The lock file of its entry, locked shared.
    held: Arc<File>,
}

impl CachedFile {
    /// The file.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// An entry of the cache as the removal of the least recently used sees it.
struct StoredEntry {
    /// The entry's directory name, its key.
    name: String,
    /// The bytes under it.
    bytes: u64,
    /// When it was last used.
    used: SystemTime,
}

/// The cache directory.
#[derive(Clone, Debug)]
pub struct Cache {
    /// `<dir>/rust`, where entries, ABI libraries and staging directories live.
    rust: PathBuf,
    /// The bytes the entries may hold.
    limit: CacheLimit,
}

/// Distinguishes the staging directories and probes of one process.
static STAGING: AtomicU64 = AtomicU64::new(0);

impl Cache {
    /// The cache at `dir`, created (private on Unix) with its `rust` directory when absent. A
    /// directory that cannot be created or written is `Error::Cache` naming it.
    pub fn at(dir: &Path) -> Result<Cache, TranspileError> {
        Cache::bounded(dir, CacheLimit::DEFAULT)
    }

    /// [`Cache::at`] with the entries bounded by `limit`.
    pub fn bounded(dir: &Path, limit: CacheLimit) -> Result<Cache, TranspileError> {
        let rust = dir.join("rust");
        let fail = |e: std::io::Error| TranspileError::Cache { directory: dir.to_path_buf(), cause: e.to_string() };
        Cache::create_private(&rust).map_err(fail)?;
        // Created is not writable: prove the entries can be staged.
        let probe = rust.join(format!(".probe-{}-{}", ProcessMark::current().render(), STAGING.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir(&probe).map_err(fail)?;
        // a process that cannot see this one may sweep the probe first: it was made, which is what it proves
        match std::fs::remove_dir_all(&probe) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(fail(error)),
            _ => {}
        }
        let cache = Cache { rust, limit };
        cache.sweep();
        Ok(cache)
    }

    /// Creates the directory and its parents, private to the user on Unix.
    pub(crate) fn create_private(dir: &Path) -> std::io::Result<()> {
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(dir)
    }

    /// The prefix of the file by which one key names the entry stored under another: `alias-<key>`.
    const ALIAS: &'static str = "alias-";

    /// The entry `key` names: its own, else the one [`Cache::point`] gave it.
    pub fn found(&self, key: &Key) -> Option<CacheEntry> {
        self.entry(key).or_else(|| self.entry(&self.target(key)?))
    }

    /// The key `key` was pointed at.
    fn target(&self, key: &Key) -> Option<Key> {
        Key::parse(&std::fs::read_to_string(self.alias_path(key)).ok()?)
    }

    /// The file that names the entry of `key` when it is stored under another.
    fn alias_path(&self, key: &Key) -> PathBuf {
        self.rust.join(format!("{}{}", Self::ALIAS, key.as_str()))
    }

    /// Makes `key` name the entry `entry`: the library is stored, and counted by the bound, once. The file is written aside
    /// and renamed into place, so a reader sees all of it or none.
    pub fn point(&self, key: &Key, entry: &CacheEntry) -> Result<(), TranspileError> {
        let Some(target) = entry.directory().file_name().and_then(|name| name.to_str()) else { return Ok(()) };
        if target == key.as_str() {
            return Ok(());
        }
        let aside = self.stage(key.as_str());
        let fail = |e: std::io::Error| TranspileError::Cache { directory: self.rust.clone(), cause: e.to_string() };
        std::fs::write(&aside, target).map_err(fail)?;
        std::fs::rename(&aside, self.alias_path(key)).map_err(fail)
    }

    /// Whether `name`, an entry of `<cache>/rust`, is one this layout writes: an entry `<key>`, its lock file `<key>.lock`,
    /// the file `alias-<key>` that names the entry of another key, an ABI library `abi-<key>`, a runtime library `runtime-<key>`, or the staging directory or probe of a build. A host that
    /// clears the cache removes these and nothing else.
    pub fn owns(name: &str) -> bool {
        let key = |k: &str| k.len() == 32 && k.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        let entry = |k: &str| {
            key(k) || k.strip_prefix("abi-").is_some_and(key) || k.strip_prefix(Self::RUNTIME).is_some_and(key) || k.strip_prefix(Self::EXTERNAL).is_some_and(Self::is_content_hash)
        };
        entry(name) || name.strip_prefix(Self::ALIAS).is_some_and(key) || name.strip_suffix(Self::LOCK).is_some_and(entry) || name.starts_with(".staging-") || name.starts_with(".probe-")
    }

    /// The prefix of the entry of an external library's copy: `external-<sha256>`.
    const EXTERNAL: &'static str = "external-";

    /// Whether `text` is a SHA-256 as the cache writes it: 64 lowercase hexadecimal digits.
    fn is_content_hash(text: &str) -> bool {
        text.len() == 64 && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }

    /// The copy of an external library's `bytes` (Part III §8.5.9), an entry `external-<sha256>` holding `<sha256>.<extension>`,
    /// kept as [`Cache::kept_file`] keeps a file. The copies count toward the bound like every entry.
    pub fn external(&self, bytes: &[u8], extension: &str) -> Result<CachedFile, TranspileError> {
        let hash = CacheManifest::hash(bytes);
        let file_name = format!("{hash}.{extension}");
        self.kept_file(&format!("{}{hash}", Self::EXTERNAL), &file_name, |staging| {
            std::fs::write(staging.join(&file_name), bytes).map_err(|e| {
                // no error names a file of a copy: nothing of it stays
                let _ = std::fs::remove_dir_all(staging);
                TranspileError::Cache { directory: staging.to_path_buf(), cause: e.to_string() }
            })
        })
    }

    /// The file `file_name` of the entry `name`, written by `make` when absent: into a staging directory, locked while it is
    /// written and renamed into place, so a reader never sees a part of it and no sweep removes it under its builder. The file
    /// is marked used and held for as long as the returned value lives. When `make` fails, its staging directory stays on
    /// disk, for the error's source path to name.
    fn kept_file(&self, name: &str, file_name: &str, make: impl FnOnce(&Path) -> Result<(), TranspileError>) -> Result<CachedFile, TranspileError> {
        let final_dir = self.rust.join(name);
        let path = final_dir.join(file_name);
        let held = self.hold(name)?;
        if !path.is_file() {
            let built = StagingDirectory::create(self.stage(name))
                .map_err(|e| TranspileError::Cache { directory: self.rust.clone(), cause: e.to_string() })
                .and_then(|mut staging| {
                    make(staging.path())?;
                    staging.release_to_rename();
                    if let Err(error) = self.place(staging.path(), &final_dir, |d| d.join(file_name).is_file()) {
                        // best effort: the error names the entry, so nothing of the staging directory is read
                        let _ = std::fs::remove_dir_all(staging.path());
                        return Err(error);
                    }
                    staging.placed_at(&final_dir);
                    Ok(())
                });
            if let Err(error) = built {
                drop(held);
                self.discard_lock(name);
                return Err(error);
            }
        }
        let kept = CachedFile { path, held };
        CacheEntry::mark_file_used(&kept.held);
        self.fit_the_bound();
        Ok(kept)
    }

    /// The directory the entries live in.
    pub fn rust_directory(&self) -> &Path {
        &self.rust
    }

    /// The entry of `key`, when it is present and complete: marked used, and held (not removable) for as long as the value lives. A
    /// look that finds nothing leaves no lock file.
    pub fn entry(&self, key: &Key) -> Option<CacheEntry> {
        if !CacheEntry::at(&self.rust.join(key.as_str())).complete() {
            return None;
        }
        let held = self.hold(key.as_str()).ok()?;
        let entry = CacheEntry { directory: self.rust.join(key.as_str()), held: Some(held) };
        if !entry.complete() {
            drop(entry);
            self.discard_lock(key.as_str());
            return None;
        }
        entry.mark_used();
        Some(entry)
    }

    /// Builds the entry of `key`: `make` fills a staging directory (laid out by [`CacheEntry::at`])
    /// with `design.rs`, `tables.bin`, `runtime.rs` and the library; the manifest is written here from the
    /// hashes of the library and of the table file, `rustc` (the output of `-vV`) and `flags`; the staging directory is
    /// renamed into place. When another build of the key finishes first, this one's copy is
    /// removed and the winner's entry is returned. When `make` fails, the staging directory
    /// stays on disk, for the error's source path to name.
    pub fn build(
        &self,
        key: &Key,
        rustc: &str,
        flags: &[&str],
        make: impl FnOnce(&Path) -> Result<(), TranspileError>,
    ) -> Result<CacheEntry, TranspileError> {
        let fail = |e: std::io::Error| TranspileError::Cache { directory: self.rust.clone(), cause: e.to_string() };
        let mut held = StagingDirectory::create(self.stage(key.as_str())).map_err(fail)?;
        let staging = held.path().to_path_buf();
        let aside = CacheEntry::at(&staging);
        make(&staging)?;
        let library = std::fs::read(aside.library())
            .map_err(|e| TranspileError::Cache { directory: staging.clone(), cause: format!("no library was built: {e}") })?;
        let tables = std::fs::read(aside.tables())
            .map_err(|e| TranspileError::Cache { directory: staging.clone(), cause: format!("no table file was written: {e}") })?;
        let manifest = CacheManifest { library_sha256: CacheManifest::hash(&library), tables_sha256: CacheManifest::hash(&tables), flags: flags.join(" "), rustc: rustc.into() };
        std::fs::write(aside.manifest_path(), manifest.render()).map_err(fail)?;
        let entry = CacheEntry { directory: self.rust.join(key.as_str()), held: Some(self.hold(key.as_str())?) };
        held.release_to_rename();
        if let Err(error) = self.place(&staging, entry.directory(), |d| CacheEntry::at(d).complete()) {
            drop(entry);
            self.discard_lock(key.as_str());
            return Err(error);
        }
        held.placed_at(entry.directory());
        entry.mark_used();
        self.fit_the_bound();
        Ok(entry)
    }

    /// The `rlib` of the embedded ABI under `key`, built by `make` when absent. `make` writes
    /// `libpiperine_abi.rlib` into the staging directory it is given. The library is an entry of the cache like a design, kept
    /// as [`Cache::kept_file`] keeps a file.
    pub fn abi(&self, key: &Key, make: impl FnOnce(&Path) -> Result<(), TranspileError>) -> Result<CachedFile, TranspileError> {
        self.kept_file(&format!("abi-{}", key.as_str()), "libpiperine_abi.rlib", make)
    }

    /// The `rlib` of the runtime under `key`, built by `make` when absent, which writes `libpiperine_runtime.rlib` into the
    /// staging directory it is given; kept as [`Cache::abi`] keeps the ABI's.
    pub fn runtime(&self, key: &Key, make: impl FnOnce(&Path) -> Result<(), TranspileError>) -> Result<CachedFile, TranspileError> {
        self.kept_file(&format!("{}{}", Self::RUNTIME, key.as_str()), "libpiperine_runtime.rlib", make)
    }

    /// The prefix of the entry of a runtime library: `runtime-<key>`.
    const RUNTIME: &'static str = "runtime-";

    /// Removes the entry of `key` (a library that failed its hash check is rebuilt).
    pub fn remove(&self, key: &Key) -> Result<(), TranspileError> {
        let dir = self.rust.join(key.as_str());
        match std::fs::remove_dir_all(&dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(TranspileError::Cache { directory: dir, cause: e.to_string() }),
            _ => {
                self.discard_lock(key.as_str());
                Ok(())
            }
        }
    }

    /// [`Cache::remove`] for the entry a directory's name states.
    pub(crate) fn remove_named(&self, name: &str) -> Result<(), TranspileError> {
        match Key::parse(name) {
            Some(key) => self.remove(&key),
            None => Ok(()),
        }
    }

    /// Removes every entry; the cache stays usable.
    pub fn clear(&self) -> Result<(), TranspileError> {
        let fail = |e: std::io::Error| TranspileError::Cache { directory: self.rust.clone(), cause: e.to_string() };
        std::fs::remove_dir_all(&self.rust).map_err(fail)?;
        Cache::create_private(&self.rust).map_err(fail)
    }

    /// The lock file of the entry of `key`, locked shared: the entry is not removed while the returned file lives. The lock is taken
    /// again on the file the path names now when another process removed the file between the open and the lock, so the lock held is
    /// always the one a removal tries.
    fn hold(&self, name: &str) -> Result<Arc<File>, TranspileError> {
        let path = self.lock_path(name);
        let fail = |e: std::io::Error| TranspileError::Cache { directory: path.clone(), cause: e.to_string() };
        loop {
            let file = Self::open_lock(&path).map_err(fail)?;
            file.lock_shared().map_err(fail)?;
            let opened = file.metadata().ok().and_then(|metadata| Self::identity(&metadata));
            let named = std::fs::metadata(&path).ok().and_then(|metadata| Self::identity(&metadata));
            if opened.is_some() && opened == named {
                return Ok(Arc::new(file));
            }
        }
    }

    /// What names the file `metadata` describes, so a lock taken on a file that was removed and made again is seen to be on another.
    #[cfg(unix)]
    fn identity(metadata: &std::fs::Metadata) -> Option<u64> {
        Some(std::os::unix::fs::MetadataExt::ino(metadata))
    }

    /// Without inodes the lock is taken once.
    #[cfg(not(unix))]
    fn identity(_metadata: &std::fs::Metadata) -> Option<u64> {
        Some(0)
    }

    /// The lock file of the entry named `name`.
    fn lock_path(&self, name: &str) -> PathBuf {
        self.rust.join(format!("{name}{}", Self::LOCK))
    }

    /// The suffix of an entry's lock file.
    const LOCK: &'static str = ".lock";

    /// The lock file at `path`, created when absent.
    fn open_lock(path: &Path) -> std::io::Result<File> {
        File::options().create(true).truncate(false).write(true).open(path)
    }

    /// Whether `name` is the directory name of an entry: a design's key, an ABI or runtime library's, or an external library's
    /// copy `external-<sha256>`.
    fn is_entry_name(name: &str) -> bool {
        Cache::owns(name) && !name.starts_with('.') && !name.ends_with(Self::LOCK)
    }

    /// The entries of the cache, designs and ABI libraries, with the bytes each holds and when it was last used (its lock file's
    /// modification time, else its own).
    fn stored(&self) -> Vec<StoredEntry> {
        let Ok(names) = std::fs::read_dir(&self.rust) else { return Vec::new() };
        let mut stored = Vec::new();
        for name in names.flatten().map(|found| found.file_name().to_string_lossy().into_owned()) {
            let path = self.rust.join(&name);
            if !Self::is_entry_name(&name) || !path.is_dir() {
                continue;
            }
            let modified = |path: &Path| std::fs::metadata(path).and_then(|metadata| metadata.modified()).ok();
            let used = modified(&self.lock_path(&name)).or_else(|| modified(&path)).unwrap_or(SystemTime::UNIX_EPOCH);
            stored.push(StoredEntry { name, bytes: Self::bytes_under(&path), used });
        }
        stored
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

    /// Removes the least recently used entries no process holds until the entries fit the bound. An entry a process holds stays, so a
    /// cache whose held entries alone exceed the bound is over it until they are released; a removal that fails leaves the entry for
    /// the next store.
    fn fit_the_bound(&self) {
        self.sweep();
        let mut stored = self.stored();
        let mut total: u64 = stored.iter().map(|entry| entry.bytes).sum();
        stored.sort_by_key(|entry| entry.used);
        for entry in stored {
            if total <= self.limit.bytes() {
                return;
            }
            if self.remove_unless_held(&entry.name) {
                total -= entry.bytes;
            }
        }
    }

    /// Removes what no running process can use: the staging directories and probes of processes that are gone (a build that failed
    /// leaves its staging directory for the error to name, until its process ends), the lock files of entries that are not there
    /// and the aliases of such entries.
    fn sweep(&self) {
        let Ok(names) = std::fs::read_dir(&self.rust) else { return };
        for name in names.flatten().map(|found| found.file_name().to_string_lossy().into_owned()) {
            if let Some(key) = name.strip_prefix(Self::ALIAS).and_then(Key::parse) {
                if !self.target(&key).is_some_and(|target| self.rust.join(target.as_str()).exists()) {
                    let _ = std::fs::remove_file(self.alias_path(&key));
                }
            } else if let Some(stem) = name.strip_suffix(Self::LOCK) {
                if !self.rust.join(stem).exists() {
                    self.discard_lock(stem);
                }
            } else if ProcessMark::of_directory(&name).is_some_and(|mark| mark.ended()) {
                StagingDirectory::remove_unless_held(&self.rust.join(&name));
            }
        }
    }

    /// Removes the lock file of `name` when no process holds it and nothing is stored under the name.
    fn discard_lock(&self, name: &str) {
        self.discard_lock_looking(name, Path::exists);
    }

    /// Removes the lock file of the entry named `name` when no process holds it and `stored` says nothing is under the
    /// entry's directory. The lock is taken first and the look is made while it is held: a build holds the lock before it
    /// places its entry, so none is placed between the look and the removal. The look is the caller's so that a test can
    /// act at the moment of it.
    pub fn discard_lock_looking(&self, name: &str, stored: impl FnOnce(&Path) -> bool) {
        let path = self.lock_path(name);
        let Some(_held) = Self::lock_alone(&path) else { return };
        if !stored(&self.rust.join(name)) {
            let _ = std::fs::remove_file(&path);
        }
    }

    /// The lock file at `path`, locked exclusive; `None` when another process holds it, or removed the file between the open
    /// and the lock, so that what `path` names now is another's.
    fn lock_alone(path: &Path) -> Option<File> {
        let lock = Self::open_lock(path).ok()?;
        // a starting child of this process would keep a copy of a released lock: the check waits for it to run its program
        SpawnGate::settled(|| lock.try_lock()).ok()?;
        let opened = lock.metadata().ok().and_then(|metadata| Self::identity(&metadata));
        let named = std::fs::metadata(path).ok().and_then(|metadata| Self::identity(&metadata));
        (opened.is_some() && opened == named).then_some(lock)
    }

    /// Removes the entry `name` and its lock file when no process holds the lock; whether it did.
    fn remove_unless_held(&self, name: &str) -> bool {
        let lock_path = self.lock_path(name);
        let Some(_held) = Self::lock_alone(&lock_path) else { return false };
        if std::fs::remove_dir_all(self.rust.join(name)).is_err() {
            return false;
        }
        let _ = std::fs::remove_file(&lock_path);
        true
    }

    /// Chooses a staging path unique to this process and build.
    fn stage(&self, name: &str) -> PathBuf {
        let n = STAGING.fetch_add(1, Ordering::SeqCst);
        self.rust.join(format!(".staging-{name}-{}-{n}", ProcessMark::current().render()))
    }

    /// Renames `staging` to `target`. If that fails and `done(target)` says another build got
    /// there first, `staging` is removed and that build's result stands; otherwise the failure
    /// is the error.
    fn place(&self, staging: &Path, target: &Path, done: impl Fn(&Path) -> bool) -> Result<(), TranspileError> {
        match std::fs::rename(staging, target) {
            Ok(()) => Ok(()),
            Err(_) if done(target) => {
                // best effort: a leftover staging directory is harmless and never loaded
                let _ = std::fs::remove_dir_all(staging);
                Ok(())
            }
            Err(e) => Err(TranspileError::Cache { directory: target.to_path_buf(), cause: e.to_string() }),
        }
    }
}
