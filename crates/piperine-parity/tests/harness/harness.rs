//! Scope: running the real ngspice binary: batch mode in an empty scratch directory of its
//! own per run, removal on drop, parallel runs, and a failed run or a missing export naming the
//! fixture with ngspice's output. Needs ngspice on `PATH`; it fails, as every parity test does,
//! when it is absent. The compile cache every test target shares is held here too: its generations kept between
//! runs, and two processes building one design into one cache directory leaving one complete entry and no staging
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
use piperine_transpile::{Settings, Transpiler};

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
        let settings = Settings { rustc: None, cache: directory.to_path_buf() };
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
fn two_calls_of_the_shared_cache_give_one_generation_under_the_target_directory() {
    let first = CompileCache::shared();
    let second = CompileCache::shared();
    assert!(std::ptr::eq(first, second));
    assert_eq!(first.path(), second.path());
    let name = first.path().file_name().and_then(|name| name.to_str()).expect("the generation's name");
    assert!(name.strip_prefix("generation-").is_some_and(|number| number.parse::<u64>().is_ok()), "{name}");
    let base = first.path().parent().expect("the base directory");
    assert_eq!(base.file_name().and_then(|name| name.to_str()), Some("piperine-compile-cache"));
    // the base sits at the root of the target directory, whatever package the executable belongs to
    assert!(base.parent().expect("the target directory").join("CACHEDIR.TAG").is_file(), "{}", base.display());
}

/// A base directory of the cache, planted for one test.
struct PlantedCache {
    base: tempfile::TempDir,
}

impl PlantedCache {
    /// An empty base.
    fn empty() -> PlantedCache {
        PlantedCache { base: tempfile::tempdir().expect("a base directory") }
    }

    /// The directory of generation `number`.
    fn generation(&self, number: u64) -> PathBuf {
        self.base.path().join(format!("generation-{number}"))
    }

    /// Plants generation `number` holding one file of `bytes` bytes.
    fn plant(&self, number: u64, bytes: usize) {
        std::fs::create_dir_all(self.generation(number).join("rust")).expect("a planted generation");
        std::fs::write(self.generation(number).join("rust").join("library"), vec![0u8; bytes]).expect("a planted library");
    }

    /// The cache opened on this base with `limit` bytes to a generation.
    fn open(&self, limit: u64) -> CompileCache {
        CompileCache::open(self.base.path(), limit)
    }
}

#[test]
fn a_second_run_finds_the_generation_the_first_left() {
    let planted = PlantedCache::empty();
    let first = planted.open(1024);
    assert_eq!(first.path(), planted.generation(0));
    std::fs::write(first.path().join("kept"), b"built").expect("an entry");
    drop(first);
    let second = planted.open(1024);
    assert_eq!(second.path(), planted.generation(0));
    assert_eq!(std::fs::read(second.path().join("kept")).expect("the entry of the first run"), b"built");
}

#[test]
fn a_generation_over_the_limit_is_left_for_the_next_one_and_removed() {
    let planted = PlantedCache::empty();
    planted.plant(3, 2000);
    let opened = planted.open(1999);
    assert_eq!(opened.path(), planted.generation(4));
    assert!(opened.path().is_dir());
    assert!(!planted.generation(3).exists(), "no process holds generation 3");
}

#[test]
fn a_generation_at_the_limit_is_used() {
    let planted = PlantedCache::empty();
    planted.plant(3, 2000);
    assert_eq!(planted.open(2000).path(), planted.generation(3));
}

#[test]
fn a_generation_a_process_holds_stays_when_another_opens_a_new_one() {
    let planted = PlantedCache::empty();
    let held = planted.open(1024);
    std::fs::write(held.path().join("library"), vec![0u8; 2000]).expect("an entry over the limit");
    let next = planted.open(1024);
    assert_eq!(next.path(), planted.generation(1));
    assert!(planted.generation(0).join("library").is_file(), "generation 0 is held and stays");
    drop(held);
    // a child another test of this process is starting holds a copy of the lock's descriptor between its fork and
    // its exec, so the open that removes generation 0 is the first one made once no such child is left
    for _ in 0..500 {
        assert_eq!(planted.open(1024).path(), planted.generation(1));
        if !planted.generation(0).exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!planted.generation(0).exists(), "nothing holds generation 0 any more");
}

#[test]
fn an_earlier_generation_nothing_holds_is_removed() {
    let planted = PlantedCache::empty();
    planted.plant(1, 10);
    planted.plant(2, 10);
    assert_eq!(planted.open(1024).path(), planted.generation(2));
    assert!(!planted.generation(1).exists());
}

#[test]
fn an_entry_of_the_base_that_is_no_generation_is_removed() {
    let planted = PlantedCache::empty();
    std::fs::create_dir_all(planted.base.path().join("2648787").join("rust")).expect("a folder of the old layout");
    std::fs::write(planted.base.path().join("stray"), b"x").expect("a stray file");
    let opened = planted.open(1024);
    assert!(!planted.base.path().join("2648787").exists());
    assert!(!planted.base.path().join("stray").exists());
    assert!(opened.path().is_dir());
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
    let libraries = names.iter().filter(|name| name.starts_with("abi-")).count();
    assert_eq!((entries, libraries), (1, 1), "one design, one entry and one ABI library: {names:?}");
}
