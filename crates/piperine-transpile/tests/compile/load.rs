//! Loading a library through `piperine_abi_1` (checks C29, C30, C31, C32, C46): a file that is no library, a library without the symbol, one
//! of a newer minor and one whose `Library.size` is below the host's each fail with an error
//! naming the file; a library whose bytes changed is
//! refused by the hash check before it is opened; and `unsafe` lives in `src/load.rs` only. The
//! test libraries are small sources compiled by `Rustc` into a temp dir.

use std::path::{Path, PathBuf};

use piperine_transpile::{AbiSource, Cache, CacheEntry, TranspileError, Key, Loaded, Rustc, Settings};

/// A compiler, the ABI rlib built from the embedded sources, and a private cache.
struct Workshop {
    directory: tempfile::TempDir,
    rustc: Rustc,
    abi: PathBuf,
    cache: Cache,
}

impl Workshop {
    fn new() -> Workshop {
        let directory = tempfile::tempdir().unwrap();
        let rustc = Rustc::locate(&Settings { rustc: None, cache: directory.path().to_path_buf() }).expect("rustc on PATH");
        let abi_src = directory.path().join("abi-src");
        AbiSource::write_to(&abi_src).unwrap();
        let abi = directory.path().join("libpiperine_abi.rlib");
        rustc.rlib(&abi_src.join("lib.rs"), &abi).expect("the ABI builds");
        let cache = Cache::at(&directory.path().join("cache")).unwrap();
        Workshop { directory, rustc, abi, cache }
    }

    /// An entry whose library is the `cdylib` of `source`; `key` keeps entries apart.
    fn library(&self, key: &str, source: &str) -> CacheEntry {
        self.entry(key, |entry| {
            std::fs::write(entry.source(), source).unwrap();
            self.rustc.cdylib(&entry.source(), &self.abi, &entry.library()).expect("the test library builds");
        })
    }

    /// An entry whose library file holds `bytes`, whatever they are.
    fn file(&self, key: &str, bytes: &[u8]) -> CacheEntry {
        self.entry(key, |entry| std::fs::write(entry.library(), bytes).unwrap())
    }

    fn entry(&self, key: &str, fill: impl FnOnce(&CacheEntry)) -> CacheEntry {
        self.cache
            .build(&Key::of(&[key.as_bytes()]), self.rustc.version_text(), Rustc::FLAGS, |staging| {
                let entry = CacheEntry::at(staging);
                std::fs::write(entry.runtime(), "// no runtime").unwrap();
                std::fs::write(entry.tables(), "no tables").unwrap();
                std::fs::write(entry.source(), "// no source").unwrap();
                fill(&entry);
                Ok(())
            })
            .expect("the entry is built")
    }

    fn root(&self) -> &Path {
        self.directory.path()
    }
}

/// The source of a library with no module, written against the ABI crate.
struct LibrarySource;

impl LibrarySource {
    /// A library of the given minor with no module, written against the ABI crate.
    fn library_source(minor: &str) -> String {
        LibrarySource::library_setting(&format!("library.minor = {minor};"))
    }

    /// A library with no module whose `Library` is changed by `statement` before it is exported.
    fn library_setting(statement: &str) -> String {
        format!(
            r#"use piperine_abi::raw::RawLibrary;
    use std::sync::OnceLock;
    #[unsafe(no_mangle)]
    pub extern "C" fn piperine_abi_1() -> *const RawLibrary {{
        static LIBRARY: OnceLock<RawLibrary> = OnceLock::new();
        LIBRARY.get_or_init(|| {{
            let mut library = RawLibrary::of("test", "load.rs", &[]);
            {statement}
            library
        }})
    }}
    "#
        )
    }
}

/// The `Error::Load` a refused library gives.
struct LoadError;

impl LoadError {
    fn must_name(err: &TranspileError, entry: &CacheEntry, what: &str) {
        match err {
            TranspileError::Load { file, cause } => {
                assert_eq!(file, &entry.library(), "the error names the library file");
                assert!(cause.contains(what), "cause `{cause}` should mention `{what}`");
            }
            other => panic!("expected Error::Load, got {other:?}"),
        }
        assert!(err.to_string().contains(&*entry.library().to_string_lossy()), "Display names the file: {err}");
    }
}

/// The source files of a directory tree.
struct SourceFiles;

impl SourceFiles {
    /// Source files under `dir`, recursively.
    fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
            let path = entry.unwrap().path();
            if path.is_dir() {
                SourceFiles::sources(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
}

// RS-05 AC 3: a library that cannot be opened fails before any analysis, naming the file.
#[test]
fn a_file_that_is_no_library_is_named() {
    let shop = Workshop::new();
    let entry = shop.file("no-library", b"this is text, not a shared object");
    LoadError::must_name(&Loaded::open(&entry).expect_err("not a library"), &entry, "cannot be opened");
}

// RS-05 AC 3: a library without `piperine_abi_1` fails, naming the file and the symbol.
#[test]
fn a_library_without_the_symbol_is_named() {
    let shop = Workshop::new();
    let entry = shop.library("no-symbol", "#[unsafe(no_mangle)]\npub extern \"C\" fn something_else() {}\n");
    LoadError::must_name(&Loaded::open(&entry).expect_err("no symbol"), &entry, "piperine_abi_1");
}

// RS-05 AC 3 / ABI §11: a `Library.minor` newer than the host's is refused, naming the file;
// the same source at the host's minor loads.
#[test]
fn a_library_of_a_newer_minor_is_refused() {
    let shop = Workshop::new();
    let current = shop.library("minor-now", &LibrarySource::library_source("piperine_abi::raw::MINOR"));
    let loaded = Loaded::open(&current).expect("the host's own minor loads");
    assert_eq!(loaded.names(), Vec::<&str>::new());
    assert!(loaded.module("anything").is_none());

    let future = shop.library("minor-next", &LibrarySource::library_source("piperine_abi::raw::MINOR + 1"));
    LoadError::must_name(&Loaded::open(&future).expect_err("a newer minor"), &future, "minor");
}

// RS-05 AC 3 / ABI §11 (verification F7): a `Library.size` smaller than the `Library` this
// host reads is refused, naming the file and the field; the host's own size loads.
#[test]
fn a_library_smaller_than_the_host_reads_is_refused() {
    let shop = Workshop::new();
    let exact = shop.library("size-now", &LibrarySource::library_setting("library.size = std::mem::size_of::<RawLibrary>() as _;"));
    Loaded::open(&exact).expect("the host's own size loads");

    let short = shop.library("size-short", &LibrarySource::library_setting("library.size = (std::mem::size_of::<RawLibrary>() - 1) as _;"));
    LoadError::must_name(&Loaded::open(&short).expect_err("a Library smaller than the host reads"), &short, "Library.size");
}

// ABI-07 AC 16 / ABI §11: a library of a smaller `Library.size` or of a newer `Library.minor` than the host's is refused
// before anything else of it is read, and neither changes `MAJOR`, `MINOR` or the symbol: the host's own values load.
#[test]
fn a_library_of_a_smaller_size_or_a_newer_minor_is_refused() {
    let shop = Workshop::new();
    let own = shop.library("both-now", &LibrarySource::library_setting("library.size = std::mem::size_of::<RawLibrary>() as _; library.minor = piperine_abi::raw::MINOR;"));
    Loaded::open(&own).expect("the host's own size and minor load");
    let cases = [
        ("both-smaller", "library.size = (std::mem::size_of::<RawLibrary>() - 8) as _;", "Library.size"),
        ("both-newer", "library.minor = piperine_abi::raw::MINOR + 1;", "minor"),
        ("both-at-once", "library.size = (std::mem::size_of::<RawLibrary>() - 8) as _; library.minor = piperine_abi::raw::MINOR + 1;", "Library"),
    ];
    for (key, statement, named) in cases {
        let entry = shop.library(key, &LibrarySource::library_setting(statement));
        LoadError::must_name(&Loaded::open(&entry).expect_err("a library the host does not read"), &entry, named);
    }
    assert_eq!((piperine_abi::raw::MAJOR, piperine_abi::raw::MINOR), (1, 0), "the version stays what it was");
}

// RS-04 AC 5: bytes that do not match the recorded hash are not loaded. The changed file is a
// library that would load (trailing bytes do not stop a shared object), so a refusal can only be
// the hash check, made before the open.
#[test]
fn a_library_whose_bytes_changed_is_not_loaded() {
    let shop = Workshop::new();
    let entry = shop.library("changed", &LibrarySource::library_source("piperine_abi::raw::MINOR"));
    let mut bytes = std::fs::read(entry.library()).unwrap();
    bytes.extend_from_slice(b"tampered");
    std::fs::write(entry.library(), &bytes).unwrap();
    let err = Loaded::open(&entry).expect_err("a changed library");
    LoadError::must_name(&err, &entry, "bytes changed");
    assert!(!err.to_string().contains("cannot be opened"), "the hash check came before the open: {err}");
    // the manifest still records the original hash: the entry did not adopt the change
    assert_ne!(entry.manifest().unwrap().library_sha256, piperine_transpile::CacheManifest::hash(&bytes));
    let _ = shop.root();
}

/// The scan of a source text for `unsafe` code.
struct UnsafeScan;

impl UnsafeScan {
    /// The lines of `text` that open an `unsafe` block, fn, impl, trait or extern, or that name an
    /// `unsafe(...)` attribute other than `unsafe(no_mangle)`; comments are not code.
    fn unsafe_lines(text: &str) -> Vec<(usize, &str)> {
        text.lines()
            .enumerate()
            .filter(|(_, line)| !line.trim_start().starts_with("//"))
            .filter(|(_, line)| {
                let mut rest = *line;
                while let Some(at) = rest.find("unsafe") {
                    let before_ok = at == 0 || !rest[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '"');
                    let after = rest[at + "unsafe".len()..].trim_start();
                    let opens = ["{", "fn ", "impl", "trait", "extern"].iter().any(|k| after.starts_with(k));
                    let attribute = after.starts_with('(') && !after.starts_with("(no_mangle)");
                    if before_ok && (opens || attribute) {
                        return true;
                    }
                    rest = &rest[at + "unsafe".len()..];
                }
                false
            })
            .map(|(i, l)| (i + 1, l))
            .collect()
    }
}

// RS-05 AC 4 and C32: every `unsafe` of the feature is in `src/load.rs`, each block under a
// `// SAFETY:` comment citing the ABI specification; no other source and no golden file has one, but the
// goldens each export the symbol with the one allowed attribute `#[unsafe(no_mangle)]`
// (orchestrator ruling 2026-11-15).
#[test]
fn unsafe_lives_in_load_only() {
    // the scan itself: it finds each form, and passes the one allowed attribute and a comment
    assert_eq!(UnsafeScan::unsafe_lines("let x = unsafe { f() };\nunsafe fn g() {}\nunsafe impl Send for T {}\n#[unsafe(export_name = \"x\")]").len(), 4);
    assert_eq!(UnsafeScan::unsafe_lines("#[unsafe(no_mangle)]\n// an unsafe { block } in a comment\nlet s = \"unsafe\";").len(), 0);

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let load = root.join("src/load.rs");
    let mut files = Vec::new();
    SourceFiles::sources(&root.join("src"), &mut files);
    let golden_dir = root.join("tests/golden");
    let mut goldens = Vec::new();
    SourceFiles::sources(&golden_dir, &mut goldens);
    assert_eq!(goldens.len(), 5, "the five M1 goldens");

    for file in files.iter().chain(&goldens).filter(|f| **f != load) {
        let text = std::fs::read_to_string(file).unwrap();
        assert_eq!(UnsafeScan::unsafe_lines(&text), vec![], "{} holds unsafe code outside load.rs", file.display());
    }
    for golden in &goldens {
        let text = std::fs::read_to_string(golden).unwrap();
        let exports = text.lines().filter(|l| l.trim() == "#[unsafe(no_mangle)]").count();
        assert_eq!(exports, 1, "{} exports piperine_abi_1 with the one allowed attribute", golden.display());
    }

    let text = std::fs::read_to_string(&load).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let blocks = UnsafeScan::unsafe_lines(&text);
    assert!(blocks.len() >= 3, "load.rs holds the unsafe of the feature: {blocks:?}");
    for (line, _) in blocks {
        let above: Vec<&str> =
            lines[..line - 1].iter().rev().take_while(|l| l.trim_start().starts_with("//")).copied().collect();
        assert!(above.iter().any(|l| l.contains("SAFETY:")), "load.rs:{line} has no `// SAFETY:` comment");
        assert!(above.iter().any(|l| l.contains("ABI §")), "load.rs:{line}: the SAFETY comment cites the ABI specification");
    }
}
