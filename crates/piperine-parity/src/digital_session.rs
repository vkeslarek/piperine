//! One digital bench case opened and run through the host library: the part the timed bench target and the heap target share.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use piperine_api::{ApiProject, RecordSink, RequestOverrides, Session, Table, TableCell};
use piperine_plan::FusionModeRequest;
use piperine_transpile::Settings;

use crate::digital_cases::BenchCase;

/// A case compiled and bound, ready to run its cycles once.
pub struct BenchSession {
    /// Holds the source file of the case for the life of the session.
    _directory: tempfile::TempDir,
    session: Session,
    table_file: Option<std::path::PathBuf>,
    /// Seconds `Session::open` took: the front end, the compile (or the cache hit) and the bind.
    pub compile_seconds: f64,
    case_name: String,
    probe: &'static str,
}

impl BenchSession {
    /// What the session says of its fusion: the decision, and the plan's domains and left-out instances.
    pub fn fusion_report(&self) -> &piperine_api::fusion::FusionRunReport {
        self.session.fusion_report()
    }

    /// Compiles a case for `cycles` clock cycles as compiled Rust, a digital-only transient that prints its probe once, at the end.
    pub fn open(case: &BenchCase, cycles: u64) -> BenchSession {
        BenchSession::open_naming(case, cycles, false, FusionModeRequest::Chosen)
    }

    /// As `open`, every fused domain in the mode `mode` asks for (`RequestOptions::fusion_mode`).
    pub fn open_in(case: &BenchCase, cycles: u64, mode: FusionModeRequest) -> BenchSession {
        BenchSession::open_naming(case, cycles, false, mode)
    }

    /// As `open`, with a table file and a record file named in the request options, both inside the session's own directory.
    pub fn open_with_files(case: &BenchCase, cycles: u64) -> BenchSession {
        BenchSession::open_naming(case, cycles, true, FusionModeRequest::Chosen)
    }

    /// The text of the table file after a run, which holds the header and the probe's row; `None` when no file was named.
    pub fn table_file_text(&self) -> Option<String> {
        self.table_file.as_ref().map(|path| std::fs::read_to_string(path).expect("the table file"))
    }

    /// As `open`, the compiler settings given: a compile bench opens a case against a cache of its own.
    pub fn open_with(case: &BenchCase, cycles: u64, settings: &Settings) -> BenchSession {
        BenchSession::open_settled(case, cycles, (false, FusionModeRequest::Chosen), settings)
    }

    /// The stages of an open of `case` up to `last` and no further, against `settings`: what a size too large to open
    /// whole is timed by (`Session::open_until`).
    pub fn time_until(case: &BenchCase, cycles: u64, settings: &Settings, last: piperine_api::CompileStage) -> piperine_api::CompileTiming {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("bench.msl");
        std::fs::write(&file, &case.source).expect("the case's source is written");
        let project = ApiProject::file(&file).unwrap_or_else(|failure| panic!("{}: {failure}", case.name));
        let stop = cycles as f64 * 10e-9 + 2.5e-9;
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some(case.top.into()), stop: Some(stop), print_step: Some(stop), print: vec![case.probe.into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{}: {failure}", case.name));
        Session::open_until(&project, &spec, settings, last).unwrap_or_else(|failure| panic!("{}: {failure}", case.name))
    }

    /// The time of each stage of this session's open.
    pub fn compile_timing(&self) -> piperine_api::CompileTiming {
        self.session.compile_timing()
    }

    /// How the case was built: compiled now, or found in the cache, with the path of its generated source.
    pub fn built(&self) -> piperine_api::SessionBuilt {
        self.session.built()
    }

    /// Opens the case, naming the two files when `files` is set, its fused domains in the mode `mode` asks for.
    fn open_naming(case: &BenchCase, cycles: u64, files: bool, mode: FusionModeRequest) -> BenchSession {
        BenchSession::open_settled(case, cycles, (files, mode), &BenchSession::settings())
    }

    /// Opens the case against `settings`: `(files, mode)` says whether the two files are named and the mode of the fused domains.
    fn open_settled(case: &BenchCase, cycles: u64, (files, mode): (bool, FusionModeRequest), settings: &Settings) -> BenchSession {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("bench.msl");
        std::fs::write(&file, &case.source).expect("the case's source is written");
        let project = ApiProject::file(&file).unwrap_or_else(|failure| panic!("{}: {failure}", case.name));
        // the stop is a quarter period past the last rising edge's fall, so `cycles` rising edges land
        let stop = cycles as f64 * 10e-9 + 2.5e-9;
        let overrides = RequestOverrides {
            analysis: Some("transient".into()),
            top: Some(case.top.into()),
            stop: Some(stop),
            print_step: Some(stop),
            print: vec![case.probe.into()],
            table_file: files.then(|| directory.path().join("table.csv")),
            record_file: files.then(|| directory.path().join("records.jsonl")),
            ..RequestOverrides::default()
        };
        let table_file = overrides.table_file.clone();
        let mut spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{}: {failure}", case.name));
        spec.options.fusion_mode = Some(mode);
        let started = Instant::now();
        let session = Session::open(&project, &spec, settings).unwrap_or_else(|failure| panic!("{}: {failure}", case.name));
        let compile_seconds = started.elapsed().as_secs_f64();
        BenchSession { _directory: directory, table_file, session, compile_seconds, case_name: case.name.clone(), probe: case.probe }
    }

    /// The compiler settings: the cache is shared by every run of the bench, so a case compiles once per source.
    pub fn settings() -> Settings {
        let cache = std::env::var_os("PIPERINE_BENCH_CACHE").map(std::path::PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("piperine-digital-bench-cache"));
        std::fs::create_dir_all(&cache).expect("the compile cache");
        Settings { rustc: None, cache }
    }

    /// Runs the transient, every record dropped (the bench times the engine, not the host), returning the table and
    /// how long the run and its phases took.
    pub fn run(&mut self) -> (Table, BenchRunTime) {
        let sink = Rc::new(RefCell::new(DroppedRecords));
        let started = Instant::now();
        let table = self.session.run(sink).unwrap_or_else(|failure| panic!("{}: {failure}", self.case_name));
        let whole = started.elapsed().as_secs_f64();
        let timing = self.session.run_timing().unwrap_or_else(|| panic!("{}: a transient run observes its steps", self.case_name));
        let time = BenchRunTime { whole, setup: timing.setup().as_secs_f64(), steps: timing.steps().as_secs_f64(), teardown: timing.teardown().as_secs_f64() };
        (table, time)
    }

    /// The last value of the probe in a table; the case's name is in the message when it is not an integer.
    pub fn probe_value(&self, table: &Table) -> i128 {
        let last = table.rows.last().expect("a row");
        match &last[1] {
            TableCell::Integer(value) => *value,
            other => panic!("{}: probe `{}` is not an integer: {other:?}", self.case_name, self.probe),
        }
    }
}

/// How long one run of a case took, in seconds: the whole `Session::run`, and its phases (`RunTiming`). The cycles of
/// a case are the steps: the setup (the solver built, the operating point and the instant at the start) and the
/// teardown (the table and the drop of the solver) are paid once per run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BenchRunTime {
    /// The whole run.
    pub whole: f64,
    /// Up to the start's step.
    pub setup: f64,
    /// From the start's step to the last step: the cycle window.
    pub steps: f64,
    /// After the last step.
    pub teardown: f64,
}

/// A sink that drops every record.
struct DroppedRecords;

impl RecordSink for DroppedRecords {
    fn record(&mut self, _: &piperine_api::Record) {}
}
