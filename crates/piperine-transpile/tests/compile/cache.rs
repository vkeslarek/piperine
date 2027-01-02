//! The cache (checks C18, C19, C22): racing
//! builds of one key leave one complete entry and no staging, through `Cache::build` and through
//! `Transpiler::compile` itself; a directory that cannot be used is named; the key changes with
//! any part; a new cache directory is private; the key is known without writing the design, so a design the cache
//! holds is neither derived nor printed; the hash of the table file is in the manifest
//! (C28). Entries here hold stand-in files and no compiler runs, except in the race of `Transpiler::compile` and the
//! tests of the table file, which build the resistor with `rustc`.

use std::path::Path;
use std::sync::{Arc, Barrier};
use std::time::Duration;

use piperine_ir::{Addend, BinaryOp, BodyNode, BodySpec, Branch, BranchKind, Ir, IrBuilder, IrOrigin, NodeRole, Operator, QuantityRole, Statement, Terminal};
use piperine_transpile::print::PrintOptions;
use piperine_transpile::print::fused::FusedUnits;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_solver::prelude::{AnalysisContext, NodeIdentifier};
use piperine_transpile::{AbiSource, Cache, CacheEntry, Compiled, CacheLimit, DesignDigest, TranspileError, Key, Settings, Transpiler};

use piperine_ir_fixtures::devices;
use piperine_plan::GradientReads;

use devices::{Devices, ExpressionBuilder};

/// A staging directory of the cache, filled and listed.
struct CacheStaging;

impl CacheStaging {
    /// Fills a staging directory the way a build does, with `tag` as the library's bytes.
    fn fill(staging: &Path, tag: &str) -> Result<(), TranspileError> {
        let entry = CacheEntry::at(staging);
        for (path, text) in [
            (entry.source(), "// design"),
            (entry.tables(), "PIPT"),
            (entry.runtime(), "// rt"),
            (entry.library(), tag),
            (entry.units(), "[]"),
        ] {
            std::fs::write(&path, text).map_err(|e| TranspileError::Cache { directory: staging.to_path_buf(), cause: e.to_string() })?;
        }
        Ok(())
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> =
            std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }
}

/// The digest `compile` keys a transpiler's design by.
struct KeyedDesign;

impl KeyedDesign {
    /// The digest of the design of `transpiler`, by this code, printed by default.
    fn of(transpiler: &Transpiler) -> DesignDigest {
        DesignDigest::of(DesignDigest::VERSION, transpiler.given_ir(), transpiler.gradient_reads(), PrintOptions::default()).unwrap_or_else(|e| panic!("{e}"))
    }
}

// RS-04 AC 4: two builds at the same time on an empty cache both complete and leave one
// complete entry (here 8, held at a barrier inside `make` so all stage before any renames).
#[test]
fn two_racing_builds_leave_one_entry_and_no_staging() {
    let root = tempfile::tempdir().unwrap();
    let cache = Arc::new(Cache::at(root.path()).unwrap());
    let key = Key::of(&[b"source", b"rt"]);
    let barrier = Arc::new(Barrier::new(8));
    let handles: Vec<_> = (0..8)
        .map(|i| {
            let (cache, key, barrier) = (cache.clone(), key.clone(), barrier.clone());
            std::thread::spawn(move || {
                cache.build(&key, "rustc 1.98.0", &["--edition", "2024"], |staging| {
                    barrier.wait();
                    CacheStaging::fill(staging, &format!("library built by thread {i}"))
                })
            })
        })
        .collect();
    let entries: Vec<CacheEntry> = handles.into_iter().map(|h| h.join().unwrap().expect("every build completes")).collect();
    assert!(entries.windows(2).all(|w| w[0] == w[1]), "all builds return the one entry");

    // The lock file beside the entry is what the cache holds an entry by; it is the only other file.
    let lock = format!("{}.lock", key.as_str());
    assert_eq!(CacheStaging::names(cache.rust_directory()), vec![key.as_str().to_string(), lock], "one entry and its lock file, no staging directory");
    let entry = cache.entry(&key).expect("the entry is complete");
    assert_eq!(CacheStaging::names(entry.directory()).len(), 6, "design.rs, tables.bin, runtime.rs, library, manifest, units");
    // the manifest belongs to the library that stayed (RS-04 AC 5)
    let library = std::fs::read(entry.library()).unwrap();
    let manifest = entry.manifest().unwrap();
    assert_eq!(manifest.library_sha256.len(), 64);
    assert_eq!(manifest.flags, "--edition 2024");
    assert_eq!(manifest.rustc, "rustc 1.98.0");
    assert!(String::from_utf8(library).unwrap().starts_with("library built by thread"));
    assert_eq!(manifest.library_sha256, piperine_transpile::CacheManifest::hash(&std::fs::read(entry.library()).unwrap()));

    // verification F5: the same race through `Transpiler::compile`, eight builds of one design on
    // one empty cache, their starts spread over the build so lookups fall before, during and after
    // another's rename; a build that finds no entry removes nothing, so each one completes and
    // loads, and one complete entry stays
    let root = tempfile::tempdir().unwrap();
    let settings = Settings::new(None, root.path().to_path_buf());
    let mut b = IrBuilder::new();
    let body = Devices::resistor(&mut b);
    let top = Devices::alone(&mut b, body, "R", 1, vec![1000.0]);
    let transpiler = Arc::new(Transpiler::new(Arc::new(b.finish(top))).unwrap_or_else(|e| panic!("{e}")));
    let handles: Vec<_> = (0..8u64)
        .map(|i| {
            let (transpiler, settings) = (transpiler.clone(), settings.clone());
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(150 * i));
                transpiler.compile(&settings).map(|compiled| compiled.report().cache_hit)
            })
        })
        .collect();
    for (i, h) in handles.into_iter().enumerate() {
        h.join().unwrap().unwrap_or_else(|e| panic!("compile {i} of 8 completes and loads: {e}"));
    }
    let rust = Cache::at(root.path()).unwrap();
    let left: Vec<String> = CacheStaging::names(rust.rust_directory()).into_iter().filter(|n| !n.starts_with("abi-") && !n.starts_with("runtime-") && !n.ends_with(".lock")).collect();
    let (aliases, left): (Vec<String>, Vec<String>) = left.into_iter().partition(|name| name.starts_with("alias-"));
    assert_eq!(left.len(), 1, "one design entry (its lock file aside), no staging directory: {left:?}");
    assert_eq!(aliases.len(), 1, "one file names the entry by the design's text: {aliases:?}");
    assert!(CacheStaging::names(rust.rust_directory()).iter().all(|n| !n.starts_with('.')), "no staging directory left");
}

// RS-04 AC 8: a directory that cannot be created or written fails with an error naming it.
#[test]
fn an_unwritable_directory_is_named() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("a-file");
    std::fs::write(&file, "not a directory").unwrap();
    let under_a_file = file.join("cache");
    match Cache::at(&under_a_file) {
        Err(TranspileError::Cache { directory: dir, .. }) => assert_eq!(dir, under_a_file),
        other => panic!("{other:?}"),
    }

    // a directory that exists but cannot be written (a root user can write it anyway: then
    // there is nothing to refuse)
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let locked = root.path().join("locked");
        std::fs::create_dir(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();
        let writable = std::fs::write(locked.join("probe"), "").is_ok();
        let result = Cache::at(&locked);
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
        if !writable {
            match result {
                Err(TranspileError::Cache { directory: dir, .. }) => assert_eq!(dir, locked),
                other => panic!("{other:?}"),
            }
        }
    }
}

// RS-04 AC 2 and 3 (and RS-Q3): the key changes with the source, the runtime, the ABI sources,
// the compiler's version text and the flags - any one part.
#[test]
fn the_key_changes_with_any_part() {
    let base: [&[u8]; 5] = [b"design source", b"rt source", b"abi sources", b"rustc 1.98.0", b"--edition 2024"];
    let key = Key::of(&base);
    assert_eq!(key.as_str().len(), 32);
    assert!(key.as_str().bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(Key::of(&base), key, "the same parts, the same key");
    for i in 0..base.len() {
        let mut changed = base;
        changed[i] = b"changed";
        assert_ne!(Key::of(&changed), key, "part {i} must change the key");
    }
    // the parts are not run together
    assert_ne!(Key::of(&[b"ab", b"c"]), Key::of(&[b"a", b"bc"]));
}

// EU-16 AC 1 (T36): the contract is edited in place and stays major 1, so the cache key holds the
// contract's own source: an entry built against the earlier contract (a `Field` that still had
// `flags` and `known`) is keyed differently, is not found by the current key, and is rebuilt. The
// key is formed by `Transpiler::cache_keys`, the function `compile` calls, and the test finds the
// entry a real `compile` placed by that key: a `compile` that stopped hashing the ABI source would
// place it elsewhere and fail here.
#[test]
fn an_entry_of_the_earlier_contract_is_rebuilt() {
    let root = tempfile::tempdir().unwrap();
    let settings = Settings::new(None, root.path().to_path_buf());
    let mut b = IrBuilder::new();
    let body = Devices::resistor(&mut b);
    let top = Devices::alone(&mut b, body, "R", 1, vec![1000.0]);
    let transpiler = Transpiler::new(Arc::new(b.finish(top))).unwrap_or_else(|e| panic!("{e}"));
    let compiled = transpiler.compile(&settings).unwrap_or_else(|e| panic!("{e}"));
    assert!(!compiled.report().cache_hit, "the first compile builds");

    let digest = KeyedDesign::of(&transpiler);
    let runtime = piperine_transpile::runtime::Runtime::files();
    let version = piperine_transpile::Rustc::locate(&settings).expect("rustc").version_text().to_string();
    let current: Vec<(&str, &str)> = AbiSource::FILES.to_vec();
    let earlier: Vec<(String, String)> = current
        .iter()
        .map(|(name, text)| (name.to_string(), if *name == "raw/shape.rs" { text.replace("pub count: u32,\n}", "pub count: u32,\n    pub flags: u32,\n    pub known: u32,\n}") } else { text.to_string() }))
        .collect();
    let earlier: Vec<(&str, &str)> = earlier.iter().map(|(name, text)| (name.as_str(), text.as_str())).collect();
    assert_ne!(current, earlier, "the earlier contract's `Field` is found in `raw/shape.rs` to be replaced");

    let cache = Cache::at(root.path()).unwrap();
    let (current_key, _) = Transpiler::cache_keys(&digest, &runtime, &version, &current);
    let (earlier_key, _) = Transpiler::cache_keys(&digest, &runtime, &version, &earlier);
    assert_ne!(current_key, earlier_key, "a changed contract is a changed key");
    assert!(cache.entry(&current_key).is_some(), "`compile` placed its entry under the key that holds the ABI source");
    assert!(cache.entry(&earlier_key).is_none(), "an entry of the earlier contract is not there: the library is rebuilt, never loaded");
}

/// The sources of `piperine-abi` as the base tag of the feature holds them, read with `git`.
struct BaseTagAbi;

impl BaseTagAbi {
    /// The tag cut before the layout changed.
    const TAG: &'static str = "device-abi-simplification-base";

    /// The directory of the abi crate's sources in the repository.
    const DIRECTORY: &'static str = "crates/piperine-abi/src/";

    /// The output of `git` run in the repository root; a missing git or tag fails the test by name.
    fn git(arguments: &[&str]) -> String {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let output = piperine_transpile::SpawnGate::output(std::process::Command::new("git").arg("-C").arg(&root).args(arguments)).unwrap_or_else(|e| panic!("git cannot run: {e}"));
        assert!(output.status.success(), "git {arguments:?} failed (is the tag `{}` fetched?): {}", Self::TAG, String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap_or_else(|e| panic!("git {arguments:?} gave bytes that are no text: {e}"))
    }

    /// Every file of the abi crate's sources at the tag, as (path relative to the sources, text), in path order.
    fn files() -> Vec<(String, String)> {
        let listing = Self::git(&["ls-tree", "-r", "--name-only", Self::TAG, "--", Self::DIRECTORY]);
        let mut files: Vec<(String, String)> = listing
            .lines()
            .map(|path| (path.trim_start_matches(Self::DIRECTORY).to_string(), Self::git(&["show", &format!("{}:{path}", Self::TAG)])))
            .collect();
        files.sort();
        files
    }
}

// ABI-07 AC 17: the contract changed in place and stays `MAJOR` 1 and `MINOR` 0, so the key over the ABI sources is what
// keeps a library compiled before the layout changed from being opened. The sources at the base tag are the previous
// layout (`CallModule` and its frames); the key over them is not the present one, for the design and for the ABI alone.
#[test]
fn a_library_compiled_before_the_layout_changed_has_another_key() {
    let root = tempfile::tempdir().unwrap();
    let settings = Settings::new(None, root.path().to_path_buf());
    let mut b = IrBuilder::new();
    let body = Devices::resistor(&mut b);
    let top = Devices::alone(&mut b, body, "R", 1, vec![1000.0]);
    let transpiler = Transpiler::new(Arc::new(b.finish(top))).unwrap_or_else(|e| panic!("{e}"));
    let digest = KeyedDesign::of(&transpiler);
    let runtime = piperine_transpile::runtime::Runtime::files();
    let version = piperine_transpile::Rustc::locate(&settings).expect("rustc").version_text().to_string();

    let base = BaseTagAbi::files();
    assert!(base.iter().any(|(_, text)| text.contains("CallModule")), "the base tag holds the previous layout");
    assert!(AbiSource::FILES.iter().all(|(_, text)| !text.contains("CallModule")), "the present sources hold the layout of the specification");
    let before: Vec<(&str, &str)> = base.iter().map(|(name, text)| (name.as_str(), text.as_str())).collect();
    let (present_key, present_abi_key) = Transpiler::cache_keys(&digest, &runtime, &version, AbiSource::FILES);
    let (before_key, before_abi_key) = Transpiler::cache_keys(&digest, &runtime, &version, &before);
    assert_ne!(before_key, present_key, "a library of the previous layout is keyed apart");
    assert_ne!(before_abi_key, present_abi_key, "and so is the ABI rlib it linked");
    let cache = Cache::at(root.path()).unwrap();
    assert!(cache.entry(&before_key).is_none(), "no entry of the previous layout is found by the present keys");
}

// RS-04 AC 8 / the design: a cache directory is created private, 0700 on Unix.
#[cfg(unix)]
#[test]
fn a_directory_is_created_private() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("piperine");
    let cache = Cache::at(&dir).unwrap();
    for d in [dir.as_path(), cache.rust_directory()] {
        let mode = std::fs::metadata(d).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700, "{}", d.display());
    }
}

/// Two threads of one process open the same cache directory at the same instant; both succeed
/// and no probe is left behind (orchestrator extra: the probe name is unique per call).
#[test]
fn concurrent_opens_of_one_directory_both_succeed() {
    let dir = tempfile::tempdir().expect("tmp");
    for _ in 0..200 {
        let barrier = Arc::new(Barrier::new(2));
        let opens: Vec<_> = (0..2)
            .map(|_| {
                let (barrier, path) = (barrier.clone(), dir.path().to_path_buf());
                std::thread::spawn(move || {
                    barrier.wait();
                    Cache::at(&path).map(|_| ())
                })
            })
            .collect();
        for open in opens {
            open.join().expect("thread").expect("a concurrent open succeeds");
        }
    }
    let left: Vec<_> = std::fs::read_dir(dir.path().join("rust")).expect("rust dir").map(|e| e.expect("entry").file_name()).collect();
    assert!(left.is_empty(), "no probe stays behind: {left:?}");
}

/// The resistor alone, compiled into a cache of its own.
struct CachedResistor;

impl CachedResistor {
    /// The transpiler of the resistor alone at 1 kΩ.
    fn transpiler() -> Transpiler {
        let mut b = IrBuilder::new();
        let body = Devices::resistor(&mut b);
        let top = Devices::alone(&mut b, body, "R", 1, vec![1000.0]);
        Transpiler::new(Arc::new(b.finish(top))).unwrap_or_else(|e| panic!("{e}"))
    }

    /// The transpiler of a resistor of a fixed 1 kΩ, `i(p, n) +> v(p, n) / 1000.0`: a body with no param, so no discrete
    /// pin and no row of the table file.
    fn fixed() -> Transpiler {
        let mut b = IrBuilder::new();
        let electrical = Devices::electrical(&mut b);
        let mut e = ExpressionBuilder::new(&mut b, "fixed.msl", 2, 5);
        let voltage = e.probe(Terminal::Node(0), Terminal::Node(1));
        let resistance = e.real(1000.0);
        let value = e.binary(BinaryOp::Div, voltage, resistance);
        let statement = b.statement(Statement::Contribute { branch: 0, quantity: QuantityRole::Flow, addends: vec![Addend { operator: Operator::Direct, negated: false, value }] });
        let at = |column: u32| IrOrigin { file: "fixed.msl".into(), line: 1, column };
        let port = |name: &str, column| BodyNode { name: name.into(), nature: electrical, role: NodeRole::Port, initial_value: None, origin: at(column) };
        let body = b.body(BodySpec {
            name: "fixed".into(),
            origin: at(1),
            params: vec![],
            nodes: vec![port("p", 13), port("n", 28)],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: Some(vec![statement]),
            children: vec![],
        });
        let top = Devices::alone(&mut b, body, "F", 1, vec![]);
        Transpiler::new(Arc::new(b.finish(top))).unwrap_or_else(|e| panic!("{e}"))
    }
}

// Each input of the text is an input of the key: the IR, the reads of a gradient request, how the design is asked to be
// printed, the version of the code that prints it, the runtime, the ABI and the compiler. The tables of a design are
// written from the first three by the fourth, so a changed table is a changed key (FS-P4 AC 5) with no table written.
#[test]
fn each_input_of_the_text_changes_the_key() {
    let design = |resistance: f64| {
        let mut b = IrBuilder::new();
        let body = Devices::resistor(&mut b);
        let top = Devices::alone(&mut b, body, "R", 1, vec![resistance]);
        Arc::new(b.finish(top))
    };
    let ir = design(1000.0);
    let none = GradientReads::default();
    let asked = GradientReads::of(&ir, &[(ir.top().id(), 0)]);
    assert_ne!(asked, none, "the request reads something");
    let plain = PrintOptions::default();
    let split = PrintOptions { block_bound: 1, ..plain };
    let dual = PrintOptions { dual_partials: true, ..plain };
    let digest = |version: &str, ir: &Ir, reads: &GradientReads, options: PrintOptions| DesignDigest::of(version, ir, reads, options).unwrap_or_else(|e| panic!("{e}"));
    let base = digest("v", &ir, &none, plain);
    assert_eq!(base, digest("v", &design(1000.0), &none, plain), "the same design has the same digest");
    for (other, input) in [
        (digest("w", &ir, &none, plain), "the version of the printer"),
        (digest("v", &design(2000.0), &none, plain), "the IR"),
        (digest("v", &ir, &asked, plain), "the gradient reads"),
        (digest("v", &ir, &none, split), "the block bound"),
        (digest("v", &ir, &none, dual), "the oracle's partials"),
    ] {
        assert_ne!(base, other, "{input} changes the digest");
    }
    let files = [("lib.rs", "// abi")];
    let runtime = [("runtime.rs", "// runtime")];
    let (key, abi_key) = Transpiler::cache_keys(&base, &runtime, "rustc 1", &files);
    for (parts, input) in [
        (Transpiler::cache_keys(&digest("w", &ir, &none, plain), &runtime, "rustc 1", &files), "the design"),
        (Transpiler::cache_keys(&base, &[("runtime.rs", "// changed")], "rustc 1", &files), "the runtime"),
        (Transpiler::cache_keys(&base, &runtime, "rustc 2", &files), "the compiler"),
        (Transpiler::cache_keys(&base, &runtime, "rustc 1", &[("lib.rs", "// changed")]), "the ABI"),
    ] {
        assert_ne!(key, parts.0, "{input} changes the key");
        assert_eq!(abi_key == parts.1, input == "the design" || input == "the runtime", "{input} and the ABI library's key");
    }
}

// The key is made without writing the design: a design the cache holds derives no partial and prints nothing.
#[test]
fn a_design_the_cache_holds_is_neither_derived_nor_printed() {
    let root = tempfile::tempdir().unwrap();
    let settings = Settings::new(None, root.path().to_path_buf());
    let first = CachedResistor::transpiler();
    let built = first.compile(&settings).unwrap_or_else(|e| panic!("{e}"));
    assert!(!built.report().cache_hit, "the first compile builds");
    assert_eq!((first.derivation_count(), first.prints()), (1, 1), "a miss derives and prints once");
    let second = CachedResistor::transpiler();
    let found = second.compile(&settings).unwrap_or_else(|e| panic!("{e}"));
    assert!(found.report().cache_hit, "the second compile finds the first one's library");
    assert_eq!((second.derivation_count(), second.prints()), (0, 0), "a hit derives and prints nothing");
    assert_eq!(found.entry(), built.entry());
    assert!(found.circuit().is_ok(), "the library found binds");
    let (key, _) = Transpiler::cache_keys(&KeyedDesign::of(&second), &piperine_transpile::runtime::Runtime::files(), &piperine_transpile::Rustc::locate(&settings).expect("rustc").version_text().to_string(), AbiSource::FILES);
    assert_eq!(found.entry().directory().file_name().and_then(|name| name.to_str()), Some(key.as_str()), "`compile` keys its entry by the design's digest");
}

// The version in the key is the hash of the sources that write the text: every crate of the workspace that the printing
// crates depend on is hashed, is a part of the key by itself (the ABI) or writes no text (the solver, which only the
// files that bind a built design name).
#[test]
fn the_version_of_the_printer_covers_every_crate_that_writes_the_text() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let build = std::fs::read_to_string(crates.join("piperine-transpile/build.rs")).expect("build.rs");
    let hashed: Vec<&str> = build.lines().find(|line| line.contains("const CRATES")).expect("the list of crates").split('"').skip(1).step_by(2).collect();
    for name in ["piperine-transpile", "piperine-plan"] {
        assert!(hashed.contains(&name), "{name} writes the text");
        let manifest = std::fs::read_to_string(crates.join(name).join("Cargo.toml")).expect("a manifest");
        let dependencies = manifest.split("\n[").find(|section| section.starts_with("dependencies]")).expect("dependencies");
        for dependency in dependencies.lines().filter_map(|line| line.split_once("path = \"../").and_then(|(_, rest)| rest.split('"').next())) {
            assert!(hashed.contains(&dependency) || ["piperine-abi", "piperine-solver"].contains(&dependency), "{name} depends on {dependency}, which the version does not hash");
        }
    }
    // the files of the two crates that name the solver bind a built design, and write none of its text
    let binding = ["piperine-plan/src/net_change.rs", "piperine-plan/src/netlist.rs", "piperine-plan/src/placement.rs", "piperine-transpile/src/compiled.rs"];
    let mut open = vec![crates.join("piperine-plan/src"), crates.join("piperine-transpile/src")];
    while let Some(path) = open.pop() {
        if path.is_dir() {
            open.extend(std::fs::read_dir(&path).expect("a directory").map(|entry| entry.expect("an entry").path()));
        } else if std::fs::read_to_string(&path).expect("a source").contains("piperine_solver::") {
            assert!(binding.iter().any(|file| path.ends_with(file)), "{} names the solver: hash the solver in the printer's version or keep its names out of the text", path.display());
        }
    }
}

// FS-P4 AC 5 (C28): the entry holds the table file the library was built with, and its manifest records that file's
// hash beside the library's.
#[test]
fn the_manifest_records_the_hash_of_the_table_file() {
    let root = tempfile::tempdir().unwrap();
    let settings = Settings::new(None, root.path().to_path_buf());
    let transpiler = CachedResistor::transpiler();
    let compiled = transpiler.compile(&settings).unwrap_or_else(|e| panic!("{e}"));
    let entry = compiled.entry();
    let written = std::fs::read(entry.tables()).expect("the entry holds tables.bin");
    assert_eq!(written, transpiler.printed().expect("the design prints").tables, "the entry's file is the printed table");
    let manifest = entry.manifest().unwrap();
    assert_eq!(manifest.tables_sha256, piperine_transpile::CacheManifest::hash(&written));
    assert_eq!(manifest.tables_sha256.len(), 64);
    assert_ne!(manifest.tables_sha256, manifest.library_sha256);
    let text = std::fs::read_to_string(entry.manifest_path()).unwrap();
    assert!(text.lines().any(|line| line == format!("tables-sha256: {}", manifest.tables_sha256)), "{text}");
}

// FS-24 (T24): a design with no discrete pin writes a table file that holds the rows of its shape and no pin section; its
// source brings the file in by `include_bytes!` and opens it once, and the library built from both loads and binds.
#[test]
fn a_design_without_discrete_pins_loads_with_its_shape_rows_alone() {
    let root = tempfile::tempdir().unwrap();
    let settings = Settings::new(None, root.path().to_path_buf());
    let transpiler = CachedResistor::fixed();
    let printed = transpiler.printed().expect("the design prints");
    let tables = piperine_transpile::runtime::tables::LibraryTables::open(&printed.tables).unwrap_or_else(|f| panic!("{}", f.message));
    let shape = piperine_transpile::runtime::tables::TableSection::new(0, piperine_transpile::runtime::tables::TableSection::SHAPE);
    assert_eq!(tables.sections(), [shape], "the shape and no pin section");
    assert_eq!(&printed.tables[..4], b"PIPT");
    assert!(printed.source.contains("include_bytes!(\"tables.bin\")"), "the source brings the file in");
    assert_eq!(printed.source.matches("runtime::LibraryTables::open(").count(), 1, "the source opens the file once");
    let compiled = transpiler.compile(&settings).unwrap_or_else(|e| panic!("{e}"));
    assert!(compiled.circuit().is_ok(), "the library built with the table loads and binds");
}

// FS-P7 AC 13 (T46): a cold open prints the design once: a text already printed is the one `rustc` builds, and the
// compile prints nothing again; the text the build wrote is the text the first print gave
#[test]
fn a_cold_open_prints_the_design_once() {
    let root = tempfile::tempdir().unwrap();
    let settings = Settings::new(None, root.path().to_path_buf());
    let mut b = IrBuilder::new();
    let body = Devices::resistor(&mut b);
    let top = Devices::alone(&mut b, body, "R", 1, vec![1000.0]);
    let transpiler = Transpiler::new(Arc::new(b.finish(top))).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(transpiler.prints(), 0, "planning prints nothing");
    let source = transpiler.source().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(transpiler.prints(), 1, "the print of an open");
    let compiled = transpiler.compile(&settings).unwrap_or_else(|e| panic!("{e}"));
    assert!(!compiled.report().cache_hit, "a cold open builds");
    assert_eq!(transpiler.prints(), 1, "the build takes the text the open printed");
    assert_eq!(std::fs::read_to_string(compiled.source_path()).unwrap(), source, "rustc built the printed text");
    // a transpiler whose first act is the compile of a design the cache has not prints once too
    let empty = tempfile::tempdir().unwrap();
    let fresh = Transpiler::new(Arc::new(transpiler.given_ir().clone())).unwrap_or_else(|e| panic!("{e}"));
    fresh.compile(&Settings::new(None, empty.path().to_path_buf())).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(fresh.prints(), 1, "the compile's own print");
}

// Refused domains leave the fused units in one round, however many there are, also with an instance on their nets that
// a rule of the grouping holds back (one whose `never` is written by nothing): a round each made the planning of a
// design grow with the square of its refused domains.
#[test]
fn refused_domains_leave_in_the_same_round() {
    let rounds = |buses: usize| {
        let declared: String = (0..buses).map(|i| format!("signal bus{i}: [Wire; 2]; let a{i} = Drive(bus{i}, high); let b{i} = Drive(bus{i}, high);\n")).collect();
        let source = format!(
            "use std::nets::{{Driven, Tribuf}};
pub nature Wire;
impl Discrete<Driven> for Wire {{}}
impl Resolve<Driven> for Wire {{
    fn resolve<const N: usize>(drives: [Driven; N]) -> Driven {{ Driven::strongest(drives) }}
}}
module Drive(y: [Wire; 2], in a: Bit) {{ for k in 0..2 {{ y[k] = Driven::strong(a); }} }}
module Idle(in a: Bit, out q: Bit = false, out never: Bit = true) {{}}
digital for Idle {{ on a.rise() {{ q <- a; }} }}
pub module Top() {{ signal high: Bit = true; signal q: Bit; signal never: Bit; let idle = Idle(high, q, never); {declared} }}"
        );
        let transpiler = Transpiler::new(Arc::new(SourceElaboration::ir(&source, "Top"))).unwrap_or_else(|e| panic!("{e}"));
        FusedUnits::of(transpiler.ir(), transpiler.plans()).rounds
    };
    let one = rounds(1);
    assert!(one > 1, "a unit of one bus is refused and its domain left: {one}");
    assert_eq!(rounds(6), one);
}

/// A cache of stand-in entries bounded by a number of bytes.
struct BoundedCache {
    root: tempfile::TempDir,
    cache: Cache,
}

impl BoundedCache {
    /// The bytes of a library of a stand-in entry; with the other files and the manifest an entry holds a little more.
    const LIBRARY_BYTES: usize = 1000;

    /// An empty cache bounded by `limit` bytes.
    fn of(limit: u64) -> BoundedCache {
        let root = tempfile::tempdir().unwrap();
        let cache = Cache::bounded(root.path(), CacheLimit::of(limit)).unwrap();
        BoundedCache { root, cache }
    }

    /// The key of the stand-in entry `number`.
    fn key(number: u8) -> Key {
        Key::of(&[&[number]])
    }

    /// Stores the entry `number`, which a caller holds for as long as it keeps the result.
    fn store(&self, number: u8) -> CacheEntry {
        let tag = "x".repeat(Self::LIBRARY_BYTES);
        self.cache.build(&Self::key(number), "rustc 1.98.0", &["--edition", "2024"], |staging| CacheStaging::fill(staging, &tag)).unwrap()
    }

    /// Whether the entry `number` is on disk.
    fn present(&self, number: u8) -> bool {
        self.root.path().join("rust").join(Self::key(number).as_str()).is_dir()
    }
}

#[test]
fn a_cache_over_its_bound_drops_the_least_recently_used_entries() {
    // An entry holds a little over 1000 bytes, so three fit 4000 and a fourth does not.
    let bounded = BoundedCache::of(4000);
    for number in 1..=3 {
        drop(bounded.store(number));
    }
    assert!((1..=3).all(|number| bounded.present(number)), "three entries fit the bound");
    // entry 1 is the oldest; a load marks it used, so entry 2 is now the one used longest ago
    drop(bounded.cache.entry(&BoundedCache::key(1)).expect("entry 1 is complete"));
    drop(bounded.store(4));
    assert!(!bounded.present(2), "the entry used longest ago is removed");
    assert!([1, 3, 4].iter().all(|number| bounded.present(*number)), "the others stay");
}

#[test]
fn an_entry_a_process_holds_is_never_dropped() {
    // The bound holds no entry at all, so every entry nothing holds goes as soon as another is stored.
    let bounded = BoundedCache::of(1);
    let held = bounded.store(1);
    drop(bounded.store(2));
    let third = bounded.store(3);
    assert!(bounded.present(1), "the entry a value holds stays, the oldest as it is");
    assert!(!bounded.present(2), "the entry nothing holds goes");
    assert!(bounded.present(3), "the entry just stored is held by its result");
    assert!(held.library().is_file() && third.library().is_file());
    drop(held);
    drop(third);
    drop(bounded.store(4));
    assert!(!bounded.present(1) && !bounded.present(3), "released, they go at the next store");
    assert!(bounded.present(4));
    assert!(!CacheStaging::names(&bounded.root.path().join("rust")).iter().any(|name| name.starts_with(".staging-")), "no staging directory is left");
}

#[test]
fn a_cache_limit_that_does_not_parse_is_named() {
    let resolve = |limit: Option<&str>| {
        Settings::resolve(&|name| match name {
            "HOME" => Some("/home/u".to_string()),
            "PIPERINE_CACHE_LIMIT" => limit.map(str::to_string),
            _ => None,
        })
    };
    assert_eq!(resolve(None).unwrap().limit, CacheLimit::DEFAULT);
    assert_eq!(resolve(Some("")).unwrap().limit, CacheLimit::DEFAULT);
    assert_eq!(resolve(Some("4096")).unwrap().limit.bytes(), 4096);
    assert_eq!(resolve(Some("2K")).unwrap().limit.bytes(), 2048);
    assert_eq!(resolve(Some("3M")).unwrap().limit.bytes(), 3 * 1024 * 1024);
    assert_eq!(resolve(Some("1G")).unwrap().limit.bytes(), 1024 * 1024 * 1024);
    for bad in ["many", "-1", "1.5G", "G", "12T", "99999999999999999999G"] {
        match resolve(Some(bad)) {
            Err(TranspileError::Setting { name: "PIPERINE_CACHE_LIMIT", value, .. }) => assert_eq!(value, bad),
            other => panic!("{bad}: {other:?}"),
        }
    }
}

impl BoundedCache {
    /// The key of the stand-in ABI library `number`.
    fn abi_key(number: u8) -> Key {
        Key::of(&[b"abi", &[number]])
    }

    /// Stores the stand-in ABI library `number`, held for as long as the caller keeps the result.
    fn store_abi(&self, number: u8) -> piperine_transpile::CachedFile {
        let bytes = vec![b'x'; Self::LIBRARY_BYTES];
        self.cache.abi(&Self::abi_key(number), |staging| std::fs::write(staging.join("libpiperine_abi.rlib"), &bytes).map_err(|e| TranspileError::Cache { directory: staging.to_path_buf(), cause: e.to_string() })).unwrap()
    }

    /// Whether the stand-in ABI library `number` is on disk.
    fn abi_present(&self, number: u8) -> bool {
        self.root.path().join("rust").join(format!("abi-{}", Self::abi_key(number).as_str())).is_dir()
    }

    /// The names in the cache's entries directory.
    fn names(&self) -> Vec<String> {
        CacheStaging::names(&self.root.path().join("rust"))
    }
}

#[test]
fn no_lock_file_is_left_by_an_absent_entry_or_a_failed_build() {
    let bounded = BoundedCache::of(1 << 30);
    assert!(bounded.cache.entry(&BoundedCache::key(1)).is_none());
    let failed = bounded.cache.build(&BoundedCache::key(2), "rustc 1.98.0", &[], |_| Err(TranspileError::Cache { directory: bounded.root.path().to_path_buf(), cause: "no compiler".into() }));
    assert!(failed.is_err());
    let unplaced = bounded.cache.build(&BoundedCache::key(3), "rustc 1.98.0", &[], |staging| std::fs::write(staging.join("note"), "no library").map_err(|e| TranspileError::Cache { directory: staging.to_path_buf(), cause: e.to_string() }));
    assert!(unplaced.is_err());
    drop(bounded.store(4));
    bounded.cache.remove(&BoundedCache::key(4)).unwrap();
    let locks: Vec<String> = bounded.names().into_iter().filter(|name| name.ends_with(".lock")).collect();
    assert!(locks.is_empty(), "no lock file stays: {locks:?}");
}

#[test]
fn an_abi_library_is_an_entry_of_the_bound_and_a_held_one_stays() {
    // Each stand-in library holds 1000 bytes: three fit 3500, a fourth does not.
    let bounded = BoundedCache::of(3500);
    for number in 1..=3 {
        drop(bounded.store_abi(number));
    }
    drop(bounded.store_abi(4));
    assert!(!bounded.abi_present(1), "the library used longest ago is removed");
    assert!((2..=4).all(|number| bounded.abi_present(number)));
    let held = bounded.store_abi(5);
    drop(bounded.store_abi(6));
    let tight = BoundedCache::of(1);
    let kept = tight.store_abi(1);
    drop(tight.store_abi(2));
    drop(tight.store_abi(3));
    assert!(tight.abi_present(1) && kept.path().is_file(), "a library a value holds stays, over the bound");
    assert!(!tight.abi_present(2), "one nothing holds goes");
    assert!(held.path().is_file(), "a library held while others were stored stays");
    assert!(!bounded.names().iter().any(|name| name.ends_with(".lock") && !name.starts_with("abi-")), "locks belong to libraries");
}

#[test]
fn the_staging_of_a_process_that_is_gone_is_removed_and_a_live_one_stays() {
    let bounded = BoundedCache::of(1 << 30);
    let gone = piperine_transpile::SpawnGate::spawn(&mut std::process::Command::new("true")).and_then(|mut child| child.wait().map(|_| child.id())).expect("a process that has ended");
    let rust = bounded.root.path().join("rust");
    let own = std::process::id();
    for name in [format!(".staging-abc-{gone}-1"), format!(".probe-{gone}-2"), format!(".staging-abc-{own}-77777"), format!(".probe-{own}-77778")] {
        std::fs::create_dir(rust.join(name)).unwrap();
    }
    drop(bounded.store(1));
    let left: Vec<String> = bounded.names().into_iter().filter(|name| name.starts_with('.')).collect();
    assert_eq!(left, [format!(".probe-{own}-77778"), format!(".staging-abc-{own}-77777")], "only the directories of this live process stay");
}

// A process id is used again: the staging of the process that had it before is told by its start time and removed when the
// cache opens. The staging of this process, left by a build that failed, stays.
#[cfg(target_os = "linux")]
#[test]
fn a_staging_of_a_reused_process_id_is_removed() {
    let bounded = BoundedCache::of(1 << 30);
    let failed = bounded.cache.build(&BoundedCache::key(1), "rustc 1.98.0", &[], |_| Err(TranspileError::Cache { directory: bounded.root.path().to_path_buf(), cause: "no compiler".into() }));
    assert!(failed.is_err());
    let running = bounded.names();
    assert_eq!(running.len(), 1, "the failed build leaves its staging: {running:?}");
    let rust = bounded.root.path().join("rust");
    let own = std::process::id();
    // no process that runs this test started in the first tick after boot
    for name in [format!(".staging-abc-{own}.1-1"), format!(".probe-{own}.1-2")] {
        std::fs::create_dir(rust.join(name)).unwrap();
    }
    Cache::at(bounded.root.path()).unwrap();
    assert_eq!(bounded.names(), running, "only the staging of the running process stays");
}

// A process in another PID namespace, or behind `/proc` mounted `hidepid`, is not seen by the one that sweeps: the lock its
// build holds in the staging directory keeps it. The process of this name is one that has ended, so that only the lock can.
#[cfg(target_os = "linux")]
#[test]
fn a_staging_whose_lock_is_held_stays() {
    let bounded = BoundedCache::of(1 << 30);
    let gone = piperine_transpile::SpawnGate::spawn(&mut std::process::Command::new("true")).and_then(|mut child| child.wait().map(|_| child.id())).expect("a process that has ended");
    let staging = bounded.root.path().join("rust").join(format!(".staging-abc-{gone}-1"));
    std::fs::create_dir(&staging).unwrap();
    let held = std::fs::File::create(staging.join("lock")).unwrap();
    held.lock().unwrap();
    Cache::at(bounded.root.path()).unwrap();
    assert!(staging.is_dir(), "a held staging stays");
    drop(held);
    Cache::at(bounded.root.path()).unwrap();
    assert!(!staging.exists(), "released, it is removed");
}

// The lock of an absent entry is removed only while the lock is held and the entry is still not there: a build holds it
// before it places its entry, so one placed at the moment of the look keeps its lock file.
#[test]
fn removing_a_lock_never_takes_the_lock_of_a_placed_entry() {
    let bounded = BoundedCache::of(1 << 30);
    let rust = bounded.root.path().join("rust");
    let name = BoundedCache::key(1);
    let lock = rust.join(format!("{}.lock", name.as_str()));
    bounded.cache.discard_lock_looking(name.as_str(), |entry| {
        let builder = std::fs::File::options().write(true).open(&lock).unwrap();
        assert!(builder.try_lock_shared().is_err(), "the look is made while the lock is held, so no build places the entry after it");
        std::fs::create_dir(entry).unwrap();
        entry.exists()
    });
    assert!(lock.is_file(), "a placed entry keeps its lock file");
    std::fs::remove_dir(rust.join(name.as_str())).unwrap();
    bounded.cache.discard_lock_looking(name.as_str(), Path::exists);
    assert!(!lock.exists(), "an absent entry's lock file is removed");
}

impl BoundedCache {
    /// Copies the stand-in external library `number` into the cache, held for as long as the caller keeps the result.
    fn store_external(&self, number: u8) -> piperine_transpile::CachedFile {
        let mut bytes = vec![b'x'; Self::LIBRARY_BYTES];
        bytes[0] = number;
        self.cache.external(&bytes, "so").unwrap()
    }

    /// Whether the copy of the stand-in external library `number` is on disk.
    fn external_present(&self, number: u8) -> bool {
        let mut bytes = vec![b'x'; Self::LIBRARY_BYTES];
        bytes[0] = number;
        self.root.path().join("rust").join(format!("external-{}", piperine_transpile::CacheManifest::hash(&bytes))).is_dir()
    }
}

#[test]
fn an_external_copy_is_an_entry_of_the_bound_and_its_stale_staging_is_swept() {
    // Each stand-in copy holds 1000 bytes: three fit 3500, a fourth does not; a held one stays over the bound.
    let bounded = BoundedCache::of(3500);
    for number in 1..=3 {
        drop(bounded.store_external(number));
    }
    let held = bounded.store_external(4);
    assert!(!bounded.external_present(1), "the copy used longest ago is removed");
    assert!((2..=4).all(|number| bounded.external_present(number)));
    let tight = BoundedCache::of(1);
    let kept = tight.store_external(1);
    drop(tight.store_external(2));
    drop(tight.store_external(3));
    assert!(kept.path().is_file() && !tight.external_present(2), "a held copy stays, over the bound; one nothing holds goes");
    assert!(held.path().is_file(), "the copy held while the others were stored stays");
    // the cache owns the copies and their locks; the staging of a copy whose process is gone is swept at the next store
    let name = bounded.names().into_iter().find(|name| name.starts_with("external-") && !name.ends_with(".lock")).expect("a copy");
    assert!(Cache::owns(&name) && Cache::owns(&format!("{name}.lock")), "`piperine clean` removes the copies: {name}");
    let gone = piperine_transpile::SpawnGate::spawn(&mut std::process::Command::new("true")).and_then(|mut child| child.wait().map(|_| child.id())).expect("a process that has ended");
    let stale = format!(".staging-{name}-{gone}-1");
    std::fs::create_dir(bounded.root.path().join("rust").join(&stale)).unwrap();
    std::fs::write(bounded.root.path().join("rust").join(&stale).join("partial.so"), b"half").unwrap();
    drop(bounded.store_external(5));
    assert!(!bounded.names().contains(&stale), "the staging a failed copy left is swept");
}

/// A divider of 10 V whose lower resistor is the one value in which two of its designs differ.
struct Divider {
    /// The file it is written in.
    file: &'static str,
    /// What the author wrote above the top.
    above: &'static str,
    /// The top's name.
    top: &'static str,
    /// The lower resistance.
    resistance: f64,
}

impl Divider {
    /// The lower resistance of the design one process of two compiles, and the cache both share.
    const PROCESS: (&'static str, &'static str) = ("PIPERINE_TEST_DIVIDER_OHMS", "PIPERINE_TEST_DIVIDER_CACHE");

    /// The divider as `Top` of `top.msl`.
    fn of(resistance: f64) -> Divider {
        Divider { file: "top.msl", above: "", top: "Top", resistance }
    }

    /// The elaborated divider.
    fn ir(&self) -> Ir {
        let Divider { file, above, top, resistance } = self;
        let source = format!("use std::spice::passive::Resistor;\nuse std::spice::source::VoltageSource;\n{above}module {top}() {{ signal vin: Electrical; signal mid: Electrical; let v1 = VoltageSource {{ dc: Some(10.0) }}(vin, gnd); let r1 = Resistor {{ r: 1000.0 }}(vin, mid); let r2 = Resistor {{ r: {resistance:?} }}(mid, gnd); }}\n");
        SourceElaboration::ir_of(file, &source, top)
    }

    /// Compiles the divider into the cache at `root`, holds its operating point to its own resistance, and returns it.
    fn held(&self, root: &Path) -> Compiled {
        let (ir, resistance) = (self.ir(), self.resistance);
        let mid = NodeIdentifier::Anonymous(ir.node_at(&format!("{}.mid", self.top)).expect("mid").id().index());
        let compiled = Transpiler::new(Arc::new(ir)).unwrap_or_else(|e| panic!("{e}")).compile(&Settings::new(None, root.to_path_buf())).unwrap_or_else(|e| panic!("{e}"));
        let mut circuit = compiled.circuit().unwrap_or_else(|e| panic!("{e}"));
        let voltage = circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("solve").get_node(&mid).expect("v(mid)");
        let wanted = 10.0 * resistance / (1000.0 + resistance);
        assert!((voltage - wanted).abs() < 1e-6, "v(mid) of {resistance} ohm is {voltage}, not {wanted}");
        compiled
    }
}

// A comment line above the top, another value, another file name and another top name change no code of a design whose
// top declares no body that runs: one library, built once, each design bound with its own value and names while the
// others are loaded.
#[test]
fn a_comment_a_value_and_the_names_of_the_file_and_the_top_build_nothing() {
    let root = tempfile::tempdir().unwrap();
    let built = Divider::of(1000.0).held(root.path());
    assert!(!built.report().cache_hit);
    let edited = [
        Divider { above: "// the lower resistor is heavier now\n", ..Divider::of(2000.0) },
        Divider { file: "other.msl", top: "Bench", ..Divider::of(3000.0) },
    ];
    let held: Vec<Compiled> = edited.iter().map(|divider| divider.held(root.path())).collect();
    for found in &held {
        assert!(found.report().cache_hit && found.report().rustc_invocations == 0, "{:?}", found.report());
        assert_eq!(found.entry(), built.entry(), "one library");
    }
    assert!(built.ir().instance_at("Top.r2").is_some() && held[1].ir().instance_at("Bench.r2").is_some(), "each keeps its own names");
}

// Two designs that differ in one value print one text: they are one library, built once, whichever comes first, and
// each is bound with its own value.
#[test]
fn designs_of_one_text_are_one_library_bound_with_their_own_values() {
    for [first, second] in [[1000.0, 3000.0], [3000.0, 1000.0]] {
        let root = tempfile::tempdir().unwrap();
        let built = Divider::of(first).held(root.path());
        assert!(!built.report().cache_hit, "the first of the two builds");
        let found = Divider::of(second).held(root.path());
        assert!(found.report().cache_hit, "the second finds the first one's library");
        assert_eq!(found.report().rustc_invocations, 0, "and invokes no compiler");
        assert_eq!(found.entry(), built.entry(), "one library");
        let again = Divider::of(second).held(root.path());
        assert!(again.report().cache_hit && again.report().transpile.is_zero(), "the digest's key now names the library: nothing is printed");
        let entries = CacheStaging::names(Cache::at(root.path()).unwrap().rust_directory()).into_iter().filter(|name| name.len() == 32).count();
        assert_eq!(entries, 1, "one library is stored, and counted by the bound once");
    }
}

// The same two designs compiled at the same time by two processes: each is bound with its own value.
#[test]
fn designs_of_one_text_compiled_by_two_processes_at_once_keep_their_own_values() {
    let (ohms, cache) = Divider::PROCESS;
    if let (Ok(value), Ok(root)) = (std::env::var(ohms), std::env::var(cache)) {
        Divider::of(value.parse().expect("a resistance")).held(Path::new(&root));
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let executable = std::env::current_exe().expect("the test program");
    let children: Vec<_> = ["1000", "3000"]
        .map(|value| {
            std::process::Command::new(&executable)
                .args(["--exact", "cache::designs_of_one_text_compiled_by_two_processes_at_once_keep_their_own_values"])
                .env(ohms, value)
                .env(cache, root.path())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .expect("a child")
        })
        .into_iter()
        .collect();
    for child in children {
        let output = child.wait_with_output().expect("the child ends");
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success() && text.contains("1 passed"), "{text}");
    }
    let found = Divider::of(2000.0).held(root.path());
    assert!(found.report().cache_hit, "a third value finds the library the two left");
}
