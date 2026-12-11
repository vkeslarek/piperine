//! The cache of built libraries (design "Cache"): an entry per key, built in a
//! staging sibling and renamed into place, so a reader never sees a half-written entry and the
//! loser of a race discards its copy.
//!
//! ```text
//! <cache>/rust/abi-<key>/libpiperine_abi.rlib
//! <cache>/rust/<key>/{design.rs, tables.bin, runtime.rs, <dll prefix>design<dll suffix>, manifest, warnings}
//! ```
//!
//! The cache directory is created private (`0700` on Unix): the library hash the manifest
//! records is checked before a load, and a directory only the user can write is what keeps the
//! file from changing between that check and the load. There is no eviction.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use sha2::{Digest, Sha256};

use crate::error::TranspileError;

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

    /// The hexadecimal cache key.
    pub fn as_str(&self) -> &str {
        &self.0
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheEntry {
    directory: PathBuf,
}

impl CacheEntry {
    /// The entry layout rooted at `dir`: the staging directory a build writes into, or a built
    /// entry.
    pub fn at(dir: &Path) -> CacheEntry {
        CacheEntry { directory: dir.to_path_buf() }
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

    /// Whether all five files are there.
    fn complete(&self) -> bool {
        [self.source(), self.tables(), self.runtime(), self.library(), self.manifest_path()].iter().all(|p| p.is_file())
    }
}

/// The cache directory.
#[derive(Clone, Debug)]
pub struct Cache {
    /// `<dir>/rust`, where entries, ABI libraries and staging directories live.
    rust: PathBuf,
}

/// Distinguishes the staging directories and probes of one process.
static STAGING: AtomicU64 = AtomicU64::new(0);

impl Cache {
    /// The cache at `dir`, created (private on Unix) with its `rust` directory when absent. A
    /// directory that cannot be created or written is `Error::Cache` naming it.
    pub fn at(dir: &Path) -> Result<Cache, TranspileError> {
        let rust = dir.join("rust");
        let fail = |e: std::io::Error| TranspileError::Cache { directory: dir.to_path_buf(), cause: e.to_string() };
        Cache::create_private(&rust).map_err(fail)?;
        // Created is not writable: prove the entries can be staged.
        let probe = rust.join(format!(".probe-{}-{}", std::process::id(), STAGING.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir(&probe).map_err(fail)?;
        std::fs::remove_dir(&probe).map_err(fail)?;
        Ok(Cache { rust })
    }

    /// Creates the directory and its parents, private to the user on Unix.
    fn create_private(dir: &Path) -> std::io::Result<()> {
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(dir)
    }

    /// Whether `name`, an entry of `<cache>/rust`, is one this layout writes: an entry `<key>`,
    /// an ABI library `abi-<key>`, or the staging directory or probe of a build. A host that
    /// clears the cache removes these and nothing else.
    pub fn owns(name: &str) -> bool {
        let key = |k: &str| k.len() == 32 && k.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        key(name) || name.strip_prefix("abi-").is_some_and(key) || name.starts_with(".staging-") || name.starts_with(".probe-")
    }

    /// The directory the entries live in.
    pub fn rust_directory(&self) -> &Path {
        &self.rust
    }

    /// The entry of `key`, when it is present and complete.
    pub fn entry(&self, key: &Key) -> Option<CacheEntry> {
        let entry = CacheEntry::at(&self.rust.join(key.as_str()));
        entry.complete().then_some(entry)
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
        let staging = self.stage(key.as_str());
        let aside = CacheEntry::at(&staging);
        let fail = |e: std::io::Error| TranspileError::Cache { directory: self.rust.clone(), cause: e.to_string() };
        std::fs::create_dir(&staging).map_err(fail)?;
        make(&staging)?;
        let library = std::fs::read(aside.library())
            .map_err(|e| TranspileError::Cache { directory: staging.clone(), cause: format!("no library was built: {e}") })?;
        let tables = std::fs::read(aside.tables())
            .map_err(|e| TranspileError::Cache { directory: staging.clone(), cause: format!("no table file was written: {e}") })?;
        let manifest = CacheManifest { library_sha256: CacheManifest::hash(&library), tables_sha256: CacheManifest::hash(&tables), flags: flags.join(" "), rustc: rustc.into() };
        std::fs::write(aside.manifest_path(), manifest.render()).map_err(fail)?;
        let entry = CacheEntry::at(&self.rust.join(key.as_str()));
        self.place(&staging, entry.directory(), |d| CacheEntry::at(d).complete())?;
        Ok(entry)
    }

    /// The `rlib` of the embedded ABI under `key`, built by `make` when absent. `make` writes
    /// `libpiperine_abi.rlib` into the staging directory it is given.
    pub fn abi(&self, key: &Key, make: impl FnOnce(&Path) -> Result<(), TranspileError>) -> Result<PathBuf, TranspileError> {
        let final_dir = self.rust.join(format!("abi-{}", key.as_str()));
        let rlib = final_dir.join("libpiperine_abi.rlib");
        if rlib.is_file() {
            return Ok(rlib);
        }
        let staging = self.stage(&format!("abi-{}", key.as_str()));
        std::fs::create_dir(&staging).map_err(|e| TranspileError::Cache { directory: self.rust.clone(), cause: e.to_string() })?;
        make(&staging)?;
        self.place(&staging, &final_dir, |d| d.join("libpiperine_abi.rlib").is_file())?;
        Ok(rlib)
    }

    /// Removes the entry of `key` (a library that failed its hash check is rebuilt).
    pub fn remove(&self, key: &Key) -> Result<(), TranspileError> {
        let dir = self.rust.join(key.as_str());
        match std::fs::remove_dir_all(&dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(TranspileError::Cache { directory: dir, cause: e.to_string() })
            }
            _ => Ok(()),
        }
    }

    /// Removes every entry; the cache stays usable.
    pub fn clear(&self) -> Result<(), TranspileError> {
        let fail = |e: std::io::Error| TranspileError::Cache { directory: self.rust.clone(), cause: e.to_string() };
        std::fs::remove_dir_all(&self.rust).map_err(fail)?;
        Cache::create_private(&self.rust).map_err(fail)
    }

    /// Chooses a staging path unique to this process and build.
    fn stage(&self, name: &str) -> PathBuf {
        let n = STAGING.fetch_add(1, Ordering::SeqCst);
        self.rust.join(format!(".staging-{name}-{}-{n}", std::process::id()))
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
