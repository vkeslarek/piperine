//! The designs of the target: where each lives, its top, and how long it runs.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use piperine_ir::Ir;
use piperine_parity::digital_cases::{BenchCase, BenchCases};
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::project::ParityProject;

/// Where a design's text comes from.
#[derive(Clone, Debug)]
pub enum CaseSource {
    /// A model file of the crate's `tests/` and the top module it places.
    File(PathBuf),
    /// The text of a bench case, written to a file of the scratch directory when the design is built.
    Text(String),
}

/// One design: a top module and how long its transient runs.
#[derive(Clone, Debug)]
pub struct Case {
    /// The name the report and the failures use: the file and the top.
    pub name: String,
    /// The model.
    pub source: CaseSource,
    /// The top module.
    pub top: String,
    /// The stop of the transient, in seconds.
    pub stop: f64,
    /// The largest step of the transient, in seconds.
    pub step: f64,
}

/// A design that elaborated, or the reason it did not.
pub enum Elaboration {
    /// The design, compiled and ready to run.
    Built(Box<BuiltDesign>),
    /// The front end refused the design standing alone: the stage and what it said.
    Refused(String),
}

impl Case {
    /// The design of this case, elaborated and compiled; `scratch` holds the file of a case given as text.
    pub fn elaborate(&self, scratch: &Path) -> Elaboration {
        let root = match &self.source {
            CaseSource::File(path) => path.clone(),
            CaseSource::Text(text) => {
                let path = scratch.join(format!("{}.msl", self.name.replace('/', "_")));
                std::fs::write(&path, text).expect("the case's source is written");
                path
            }
        };
        let buck = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/buck/src/lib.msl");
        let project = ParityProject::new(&root).dependency("buck", &buck);
        match project.elaborate(&self.top) {
            Ok(ir) => Elaboration::Built(Box::new(Case::compile(ir))),
            Err(refusal) => Elaboration::Refused(refusal.to_string()),
        }
    }

    /// `ir` compiled into the cache the tests share.
    fn compile(ir: Ir) -> BuiltDesign {
        BuiltDesign::new(ir)
    }
}

/// The designs of the target, by where they come from.
pub struct FusionCases;

impl FusionCases {
    /// The directory of this target's own designs.
    pub fn directory() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fusion")
    }

    /// The default stop and step of a design that names none.
    const STOP: f64 = 5e-6;
    const STEP: f64 = 5e-8;

    /// A design of this directory, its top `Top`, run for `stop` seconds.
    pub fn written(file: &str, stop: f64) -> Case {
        Case { name: format!("fusion/{file}"), source: CaseSource::File(FusionCases::directory().join(format!("{file}.msl"))), top: "Top".into(), stop, step: FusionCases::STEP }
    }

    /// The designs written for fusion: one file each, as many as the directory holds.
    pub fn own() -> Vec<Case> {
        let mut names: Vec<String> = std::fs::read_dir(FusionCases::directory())
            .expect("the directory of the target")
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|path| path.extension().is_some_and(|extension| extension == "msl"))
            .filter_map(|path| path.file_stem().map(|stem| stem.to_string_lossy().into_owned()))
            .collect();
        names.sort();
        names.dedup();
        names.iter().map(|name| FusionCases::written(name, 2e-7)).collect()
    }

    /// The directories of the corpus the digital tests read.
    const CORPUS: [&'static str; 5] = ["digital", "events", "explicit", "control", "aggregates"];

    /// Every top of the corpus: a module with no port at the head of a line, of each file of the corpus directories.
    pub fn corpus() -> Vec<Case> {
        let mut cases = Vec::new();
        for directory in FusionCases::CORPUS {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(directory);
            let mut files: Vec<PathBuf> = std::fs::read_dir(&path).expect("a corpus directory").filter_map(|entry| entry.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|e| e == "msl")).collect();
            files.sort();
            for file in files {
                let text = std::fs::read_to_string(&file).expect("a corpus file");
                for top in FusionCases::tops_of(&text) {
                    let stem = file.file_stem().expect("a stem").to_string_lossy().into_owned();
                    cases.push(Case { name: format!("{directory}/{stem}/{top}"), source: CaseSource::File(file.clone()), top, stop: FusionCases::STOP, step: FusionCases::STEP });
                }
            }
        }
        cases
    }

    /// The modules of `text` declared with no port and no generic: `module Name()` at the head of a line.
    fn tops_of(text: &str) -> Vec<String> {
        text.lines().filter_map(|line| line.strip_prefix("module ")?.split_once("()").map(|(name, _)| name.trim().to_string())).filter(|name| !name.is_empty()).collect()
    }

    /// The bench's cases at their small sizes: every case of a table and the series at 10 and 100 elements.
    pub fn bench() -> Vec<Case> {
        BenchCases::all().into_iter().filter(FusionCases::is_small).map(FusionCases::bench_case).collect()
    }

    /// Whether a bench case is small enough to compile in the oracle.
    fn is_small(case: &BenchCase) -> bool {
        !case.heavy && case.elements <= 100 && case.name != "sparse10000"
    }

    /// The case that runs a bench design for twenty clock cycles.
    fn bench_case(case: BenchCase) -> Case {
        Case { name: format!("bench/{}", case.name), source: CaseSource::Text(case.source), top: case.top.into(), stop: 20.0 * 10e-9 + 2.5e-9, step: 10e-9 }
    }

    /// Every design of the target; the variable `FUSION_CASES` keeps the designs whose name contains its text.
    pub fn all() -> Vec<Case> {
        let mut cases = FusionCases::own();
        cases.extend(FusionCases::corpus());
        cases.extend(FusionCases::bench());
        match std::env::var("FUSION_CASES") {
            Ok(part) => cases.retain(|case| case.name.contains(&part)),
            Err(_) => {}
        }
        cases
    }
}

/// The designs of a corpus run on as many threads as the machine offers: each design is elaborated, compiled and
/// run on one thread, and what each gave comes back in the order of the cases, so a report reads as the report of
/// one thread would.
pub struct ParallelCorpus;

impl ParallelCorpus {
    /// What `work` gives for each of `cases`, in their order.
    pub fn each<T: Send>(cases: &[Case], work: impl Fn(&Case) -> T + Sync) -> Vec<T> {
        let next = AtomicUsize::new(0);
        let given: Vec<Mutex<Option<T>>> = cases.iter().map(|_| Mutex::new(None)).collect();
        let threads = std::thread::available_parallelism().map_or(1, |count| count.get()).min(cases.len().max(1));
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| {
                    loop {
                        let index = next.fetch_add(1, Ordering::SeqCst);
                        let Some(case) = cases.get(index) else { break };
                        let result = work(case);
                        *given[index].lock().expect("the place of a case's result") = Some(result);
                    }
                });
            }
        });
        given.into_iter().zip(cases).map(|(place, case)| place.into_inner().expect("the place of a case's result").unwrap_or_else(|| panic!("{}: the case did not run", case.name))).collect()
    }
}
