//! Scope: running the real ngspice binary: batch mode in an empty scratch directory of its
//! own per run, removal on drop, parallel runs, and a failed run or a missing export naming the
//! fixture with ngspice's output. Needs ngspice on `PATH`; it fails, as every parity test does,
//! when it is absent. The compile cache every test target shares is held here too: its directory kept between
//! runs, its bound the one of the user's cache, and two processes building one design into one cache directory leaving one complete entry and no staging
//! directory.

use piperine_parity::panic_message::PanicMessage;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use piperine_ir_fixtures::single_body::Alone;
use piperine_ir_fixtures::devices::Devices;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::golden::Golden;
use piperine_parity::ngspice::{Ngspice, NgspiceReference};
use piperine_transpile::{CacheLimit, Settings, Transpiler};

/// A fixture run by ngspice in batch, read as a golden.
struct GoldenRun;

impl GoldenRun {
    fn run(fixture: &str) -> Golden {
        match Ngspice::from_environment().run(fixture) {
            NgspiceReference::Golden(golden) => golden,
            NgspiceReference::Skipped => panic!("{fixture}: the harness tests need ngspice; PIPERINE_NGSPICE=skip is set"),
        }
    }
}

#[test]
fn ngspice_runs_in_batch_in_an_empty_scratch_directory() {
    let golden = GoldenRun::run("divider");
    assert!(golden.stdout().contains("v(mid) = 7.500000e+00"), "{}", golden.stdout());
    assert!(golden.scratch_path().is_dir());
    assert!(golden.version().contains("ngspice"), "{}", golden.version());
    // divider.cir exports nothing, so the working directory it ran in is still empty.
    assert_eq!(std::fs::read_dir(golden.scratch_path()).expect("read scratch").count(), 0);
}

#[test]
fn each_run_has_its_own_scratch_removed_on_drop() {
    let first = GoldenRun::run("divider");
    let second = GoldenRun::run("divider");
    assert_ne!(first.scratch_path(), second.scratch_path());
    let kept: Vec<PathBuf> = vec![first.scratch_path().to_path_buf(), second.scratch_path().to_path_buf()];
    drop(first);
    drop(second);
    for path in kept {
        assert!(!path.exists(), "{} survived the drop", path.display());
    }
}

#[test]
fn a_failed_run_or_missing_export_names_the_fixture() {
    let message = PanicMessage::of(|| {
        GoldenRun::run("no_such_fixture");
    });
    assert!(message.contains("no_such_fixture"), "{message}");

    let golden = GoldenRun::run("diode_iv");
    let message = PanicMessage::of(std::panic::AssertUnwindSafe(|| {
        golden.export_file("no_such_export");
    }));
    assert!(message.contains("diode_iv"), "{message}");
    assert!(message.contains("no_such_export"), "{message}");
    assert!(message.contains("ngspice stdout"), "carries ngspice's output: {message}");
}

#[test]
fn parallel_runs_do_not_share_a_scratch_directory() {
    let handles: Vec<_> = (0..4).map(|_| std::thread::spawn(|| GoldenRun::run("diode_iv"))).collect();
    let goldens: Vec<Golden> = handles.into_iter().map(|handle| handle.join().expect("a run thread")).collect();
    for (index, golden) in goldens.iter().enumerate() {
        assert!(golden.export_file("diode_iv_sweep").is_file());
        for other in &goldens[index + 1..] {
            assert_ne!(golden.scratch_path(), other.scratch_path());
        }
    }
}

#[test]
fn the_exports_of_the_corpus_parse_to_their_row_counts() {
    let diode = GoldenRun::run("diode_iv");
    let sweep = diode.real("diode_iv_sweep");
    diode.expect_rows("diode_iv_sweep", &sweep, 37);
    assert_eq!(sweep[0], (-1.0, 1.01008091e-12));

    let ac = GoldenRun::run("ac_rc");
    let response = ac.complex("ac_rc_ac");
    ac.expect_rows("ac_rc_ac", &response, 41);
    let corner = response.iter().find(|(frequency, _)| (frequency - 1e5).abs() < 1.0).expect("the 100 kHz point");
    assert!((corner.1.real - 0.5).abs() < 1e-6 && (corner.1.imaginary + 0.5).abs() < 1e-6, "{:?}", corner.1);

    let tran = GoldenRun::run("tran_rc");
    let rows = tran.real("tran_rc_tran");
    tran.expect_rows("tran_rc_tran", &rows, 100);
}

/// The processes that write one design into one cache directory at the same time: the test binary run again
/// with `a_process_that_writes_the_cache` selected and the directory named in its environment.
struct CacheWriters;

impl CacheWriters {
    /// The environment variable that names the directory a writer builds into.
    const DIRECTORY: &'static str = "PIPERINE_CACHE_WRITER_DIRECTORY";

    /// The writer: compiles the resistor design into the directory the environment names.
    fn write(directory: &std::path::Path) {
        let (ir, _) = Alone::design(Devices::resistor);
        let settings = Settings::new(None, directory.to_path_buf());
        Transpiler::new(Arc::new(ir)).unwrap_or_else(|error| panic!("{error}")).compile(&settings).unwrap_or_else(|error| panic!("{error}"));
    }

    /// A new writer process, running.
    fn start(directory: &std::path::Path) -> std::process::Child {
        Command::new(std::env::current_exe().expect("the test binary"))
            .args(["--exact", "harness::a_process_that_writes_the_cache", "--nocapture", "--test-threads=1"])
            .env(Self::DIRECTORY, directory)
            .spawn()
            .expect("start a writer")
    }
}

#[test]
fn a_process_that_writes_the_cache() {
    // Started by `two_processes_share_one_cache` it builds into the directory the environment names; run on
    // its own it builds into a directory of its own, removed when the test ends. Either way one entry results.
    let own = tempfile::tempdir().expect("a directory of the writer's own");
    let directory = match std::env::var(CacheWriters::DIRECTORY) {
        Ok(directory) => PathBuf::from(directory),
        Err(_) => own.path().to_path_buf(),
    };
    CacheWriters::write(&directory);
    let entries = std::fs::read_dir(directory.join("rust")).expect("the cache's rust directory").count();
    assert!(entries > 0, "the writer left nothing in {}", directory.display());
}

#[test]
fn two_calls_of_the_shared_cache_give_one_directory_under_the_target_directory() {
    let first = CompileCache::shared();
    let second = CompileCache::shared();
    assert!(std::ptr::eq(first, second));
    assert_eq!(first.path(), second.path());
    assert_eq!(first.path().file_name().and_then(|name| name.to_str()), Some("piperine-compile-cache"));
    // the cache sits at the root of the target directory, whatever package the executable belongs to
    assert!(first.path().parent().expect("the target directory").join("CACHEDIR.TAG").is_file(), "{}", first.path().display());
}

#[test]
fn the_cache_of_the_tests_is_bounded_by_the_limit_the_user_cache_reads() {
    // One rule: the settings of the tests carry a `CacheLimit`, which `Transpiler::compile` hands to `Cache::bounded`.
    assert_eq!(CompileCache::shared().settings().limit, CompileCache::limit_of(&|name| std::env::var(name).ok()));
    let given = |text: &'static str| CompileCache::limit_of(&move |name| (name == CacheLimit::SETTING).then(|| text.to_string()));
    assert_eq!(given("4G"), CacheLimit::of(4 * 1024 * 1024 * 1024));
    assert_eq!(given(""), CompileCache::LIMIT);
    assert_eq!(CompileCache::limit_of(&|_| None), CompileCache::LIMIT);
    let base = tempfile::tempdir().expect("a base directory");
    assert_eq!(CompileCache::open(base.path(), CacheLimit::of(4096)).settings().limit, CacheLimit::of(4096));
}

#[test]
fn a_second_run_finds_what_the_first_left() {
    let base = tempfile::tempdir().expect("a base directory");
    let first = CompileCache::open(base.path(), CacheLimit::of(1024));
    std::fs::create_dir_all(first.path().join("rust")).expect("the entries directory");
    std::fs::write(first.path().join("rust").join("kept"), b"built").expect("an entry");
    drop(first);
    let second = CompileCache::open(base.path(), CacheLimit::of(1024));
    assert_eq!(std::fs::read(second.path().join("rust").join("kept")).expect("the entry of the first run"), b"built");
}

#[test]
fn what_the_earlier_layouts_left_beside_the_entries_is_removed() {
    let base = tempfile::tempdir().expect("a base directory");
    std::fs::create_dir_all(base.path().join("generation-3").join("rust")).expect("a generation");
    std::fs::write(base.path().join("generation-3.lock"), b"").expect("its lock file");
    std::fs::create_dir_all(base.path().join("2648787").join("rust")).expect("a folder of the oldest layout");
    std::fs::create_dir_all(base.path().join("rust")).expect("the entries directory");
    // what another process of the run writes while this one opens: its compiler, downloading, is not removed
    std::fs::create_dir_all(base.path().join("toolchain").join("1.0.0-host.download")).expect("a download under way");
    let opened = CompileCache::open(base.path(), CacheLimit::of(1024));
    let mut left: Vec<String> = std::fs::read_dir(opened.path()).expect("the cache").map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned()).collect();
    left.sort();
    assert_eq!(left, vec!["rust".to_string(), "toolchain".to_string()]);
    assert!(opened.path().join("toolchain").join("1.0.0-host.download").is_dir());
}

#[test]
fn two_processes_share_one_cache() {
    let own = tempfile::tempdir().expect("a directory for the two writers");
    let directory = own.path().to_path_buf();
    let mut writers = [CacheWriters::start(&directory), CacheWriters::start(&directory)];
    for writer in &mut writers {
        let status = writer.wait().expect("wait for a writer");
        assert!(status.success(), "a writer failed: {status}");
    }
    let names: Vec<String> = std::fs::read_dir(directory.join("rust")).expect("the cache's rust directory").map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned()).collect();
    assert!(names.iter().all(|name| !name.starts_with(".staging-")), "a staging directory was left: {names:?}");
    let entries = names.iter().filter(|name| name.len() == 32).count();
    let libraries = names.iter().filter(|name| name.starts_with("abi-") && !name.ends_with(".lock")).count();
    assert_eq!((entries, libraries), (1, 1), "one design, one entry and one ABI library: {names:?}");
}
