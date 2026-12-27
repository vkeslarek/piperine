//! What one case of the compile bench measures: a cold open against an empty cache that already holds the ABI crate's
//! build, then a warm open of the same design, the time of each stage of the cold one, the sizes of what it
//! generated and the memory it peaked at.

use std::path::{Path, PathBuf};

use piperine_api::{CompileStage, SessionBuilt};
use piperine_parity::digital_cases::BenchCase;
use piperine_parity::digital_session::BenchSession;
use piperine_transpile::Settings;

/// The process's resident memory, whose peak the bench resets before a case and reads after it.
pub struct PeakMemory;

impl PeakMemory {
    /// Restarts the peak (`VmHWM`) from the current resident size; a no-op where the kernel refuses.
    pub fn reset() {
        let _ = std::fs::write("/proc/self/clear_refs", "5");
    }

    /// The peak resident memory in KiB since the last reset (`VmHWM`), 0 when it cannot be read.
    pub fn kibibytes() -> u64 {
        PeakMemory::status_field("VmHWM:")
    }

    /// The resident memory in KiB now (`VmRSS`), 0 when it cannot be read.
    pub fn resident_kibibytes() -> u64 {
        PeakMemory::status_field("VmRSS:")
    }

    /// A field of `/proc/self/status` in KiB.
    fn status_field(name: &str) -> u64 {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        status.lines().find_map(|line| line.strip_prefix(name)).and_then(|value| value.trim().trim_end_matches("kB").trim().parse::<u64>().ok()).unwrap_or(0)
    }
}

/// What one case measured: the line `COMPILE` prints.
#[derive(Clone, Debug, PartialEq)]
pub struct CompileMeasurement {
    /// The case's name.
    pub case: String,
    /// The elements of the case.
    pub size: u64,
    /// Seconds of the cold open (all of it, or up to the stage asked).
    pub cold_seconds: f64,
    /// Seconds of the warm open; 0 when the open stopped at a stage.
    pub warm_seconds: f64,
    /// Seconds of each stage of the cold open, in the order of `CompileStage::ALL`.
    pub stage_seconds: [f64; 8],
    /// Bytes of the generated Rust source; 0 when the open stopped before the build.
    pub source_bytes: u64,
    /// Bytes of the generated tables; 0 until the tables exist.
    pub table_bytes: u64,
    /// Peak resident memory of the process over the cold open, in KiB.
    pub peak_kibibytes: u64,
    /// Resident memory of the process at the end of the cold open, in KiB.
    pub resident_kibibytes: u64,
    /// The last value of the probe after a transient of ten cycles on the warm open; `None` when no transient ran.
    pub probe: Option<i128>,
}

impl CompileMeasurement {
    /// Seconds of `stage` in the cold open.
    pub fn stage(&self, stage: CompileStage) -> f64 {
        self.stage_seconds[stage as usize]
    }
}

/// Opens one case cold and warm.
pub struct CompileRun;

impl CompileRun {
    /// Clock cycles each open of a case asks for; the open does not run them.
    const CYCLES: u64 = 10;

    /// Measures `case`; the open stops after `until` when it is given, and the case then has no warm open.
    pub fn measure(case: &BenchCase, until: Option<CompileStage>, base_cache: &Path) -> CompileMeasurement {
        let cold = ColdCache::beside(base_cache);
        let settings = cold.settings();
        PeakMemory::reset();
        let mut measurement = CompileMeasurement { case: case.name.clone(), size: case.elements, cold_seconds: 0.0, warm_seconds: 0.0, stage_seconds: [0.0; 8], source_bytes: 0, table_bytes: 0, peak_kibibytes: 0, resident_kibibytes: 0, probe: None };
        match until {
            Some(last) => CompileRun::stopped(case, last, &settings, &mut measurement),
            None => CompileRun::whole(case, &settings, &mut measurement),
        }
        measurement.peak_kibibytes = measurement.peak_kibibytes.max(PeakMemory::kibibytes());
        measurement
    }

    /// The cold open of `case`, then the warm one.
    fn whole(case: &BenchCase, settings: &Settings, measurement: &mut CompileMeasurement) {
        let cold = BenchSession::open_with(case, CompileRun::CYCLES, settings);
        measurement.cold_seconds = cold.compile_seconds;
        let timing = cold.compile_timing();
        for stage in CompileStage::ALL {
            measurement.stage_seconds[stage as usize] = timing.stage(stage).as_secs_f64();
        }
        let source = match cold.built() {
            SessionBuilt::Compiled { source } | SessionBuilt::Cached { source } => source,
        };
        measurement.source_bytes = std::fs::metadata(&source).map(|meta| meta.len()).unwrap_or(0);
        // the table file the library embeds sits beside its source in the cache entry
        measurement.table_bytes = source.parent().and_then(|entry| std::fs::metadata(entry.join("tables.bin")).ok()).map_or(0, |meta| meta.len());
        measurement.resident_kibibytes = PeakMemory::resident_kibibytes();
        measurement.peak_kibibytes = PeakMemory::kibibytes();
        drop(cold);
        let mut warm = BenchSession::open_with(case, CompileRun::CYCLES, settings);
        measurement.warm_seconds = warm.compile_seconds;
        let (table, _) = warm.run();
        measurement.probe = Some(warm.probe_value(&table));
    }

    /// The open of `case` up to `last`.
    fn stopped(case: &BenchCase, last: CompileStage, settings: &Settings, measurement: &mut CompileMeasurement) {
        let timing = BenchSession::time_until(case, CompileRun::CYCLES, settings, last);
        for stage in CompileStage::ALL {
            measurement.stage_seconds[stage as usize] = timing.stage(stage).as_secs_f64();
        }
        measurement.cold_seconds = timing.total().as_secs_f64();
    }
}

/// An empty cache that holds the builds of the ABI and runtime crates alone: the first design compiled in it pays for
/// its own `rustc` and not for theirs.
pub struct ColdCache {
    directory: tempfile::TempDir,
}

impl ColdCache {
    /// A cache beside `base`, which holds the ABI and runtime builds; the entries of designs are not copied.
    pub fn beside(base: &Path) -> ColdCache {
        let directory = tempfile::tempdir().expect("a temporary cache directory");
        let rust = directory.path().join("rust");
        std::fs::create_dir_all(&rust).expect("the cache's rust directory");
        for entry in std::fs::read_dir(base.join("rust")).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("abi-") || name.starts_with("runtime-") {
                ColdCache::copy_directory(&entry.path(), &rust.join(entry.file_name()));
            }
        }
        ColdCache { directory }
    }

    /// The settings that use this cache.
    pub fn settings(&self) -> Settings {
        Settings::new(None, self.directory.path().to_path_buf())
    }

    /// Copies a directory tree.
    fn copy_directory(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).expect("the copied directory");
        for entry in std::fs::read_dir(from).expect("the directory to copy").flatten() {
            let target = to.join(entry.file_name());
            if entry.path().is_dir() {
                ColdCache::copy_directory(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), target).expect("the copied file");
            }
        }
    }
}

/// The cache that holds the ABI build the cold caches copy.
pub struct BaseCache;

impl BaseCache {
    /// The directory: `COMPILE_BENCH_CACHE`, else one in the temporary directory.
    pub fn directory() -> PathBuf {
        std::env::var_os("COMPILE_BENCH_CACHE").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("piperine-compile-bench-cache"))
    }

    /// Seeds the base cache: opens the smallest case of the bench once in it, so the ABI crate's build is there to copy.
    pub fn seed(smallest: &BenchCase) {
        let directory = BaseCache::directory();
        std::fs::create_dir_all(&directory).expect("the base cache");
        BenchSession::open_with(smallest, 1, &Settings::new(None, directory));
    }
}
