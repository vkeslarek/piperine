//! Scope: the bytes the host holds after each stage of an open (`front-end-scaling`, `memory.md`), under the
//! counting allocator of `piperine-heap-fixtures`. The allocator is the whole process's and slows every allocation, so
//! this is a target of its own beside `compile_bench`, whose seconds it would move: it times nothing. A case of the
//! compile bench is opened stage by stage, each product held as `Session::open` holds it, then opened whole with the
//! session held; one `MEMORY` line per case. `COMPILE_BENCH_MEMORY=<case,...>` names the cases (none: the test prints
//! `SKIP`); a 100 000 or 1 000 000 case is opened only when named, in a process of its own, inside a memory scope. The
//! holders `memory.md` budgets are each held by a test that runs under any setting, at 10 000 (and `grid100000` for the
//! bind's peak, which a 10 000 case is too small to show).
//!
//! Run it in release, by name (`test = false`, registered in `suite_hygiene.rs`), alone on the machine:
//!
//! ```sh
//! COMPILE_BENCH_MEMORY=flops100000 cargo test --release -p piperine-api --test compile_bench_heap -- --nocapture
//! ```
#![cfg(unix)]

use std::sync::Arc;

use piperine_api::fusion::FusionDecision;
use piperine_api::{ApiProject, RequestOverrides, RunSpec};
use piperine_heap_fixtures::HeapCounter;
use piperine_ir::Ir;
use piperine_language::elaboration::{Elaborator, StructuralOverrides};
use piperine_language::types::Types;
use piperine_parity::digital_cases::{BenchCase, CompileSeries};
use piperine_parity::digital_session::BenchSession;
use piperine_plan::PlanNetlist;
use piperine_transpile::{Settings, Transpiler};

/// The counting allocator of the target: the bytes `StageMemory` reads after each stage.
#[global_allocator]
static HEAP: HeapCounter = HeapCounter::new();

/// One `MEMORY` line per case `COMPILE_BENCH_MEMORY` names, each opened against an empty cache of its own.
#[test]
fn the_memory_of_an_open_stage_by_stage() {
    let _turn = HEAP.alone();
    let names = std::env::var("COMPILE_BENCH_MEMORY").unwrap_or_default();
    if names.is_empty() {
        println!("SKIP: COMPILE_BENCH_MEMORY names no case");
        return;
    }
    for name in names.split(',').filter(|name| !name.is_empty()) {
        let case = CompileSeries::named(name).unwrap_or_else(|| panic!("no case named {name}"));
        let cache = tempfile::tempdir().expect("a temporary cache directory");
        let settings = Settings { rustc: None, cache: cache.path().to_path_buf() };
        println!("{}", StageMemory::measure(&case, &settings, &HEAP).line());
    }
}

/// The load holds one syntax tree per file: its peak is at most 1.15 times the bytes it leaves live, at `flops10000`
/// (`memory.md`, M1: a second tree while the file was lowered made it 1.58).
#[test]
fn the_load_holds_one_syntax_tree_per_file() {
    let _turn = HEAP.alone();
    let request = CaseRequest::of(&CompileSeries::named("flops10000").expect("the case flops10000"));
    let base = HEAP.begin();
    let design = request.project.design(&request.spec).expect("the case loads");
    let peak = HEAP.peak_since(base);
    let live = HEAP.begin().saturating_sub(base);
    drop(design);
    let ratio = peak as f64 / live.max(1) as f64;
    assert!(ratio <= 1.15, "the load peaked at {peak} bytes and left {live} live: {ratio:.2} times, over 1.15");
}

/// The `Ir` the elaborator returns holds no spare capacity in its arenas: at most 1.03 times the bytes of its clone
/// (whose lists are exactly as long as their contents), at `flops10000` (`memory.md`, M2: about 1.3 times while the arenas
/// kept the capacity they grew by, 1.021 once they are shrunk; the rest is the lists inside expressions and statements,
/// 18 bytes per element).
#[test]
fn the_elaborated_ir_holds_what_its_clone_holds() {
    let _turn = HEAP.alone();
    let case = CompileSeries::named("flops10000").expect("the case flops10000");
    let request = CaseRequest::of(&case);
    let design = request.project.design(&request.spec).expect("the case loads");
    let overrides = StructuralOverrides::new(&request.spec.params).with_texts(&request.spec.param_texts);
    let ir = Elaborator::new(&design).run_with(case.top, &overrides).expect("the case elaborates");
    drop(design);
    let before_clone = HEAP.begin();
    let copy = ir.clone();
    let clone_bytes = HEAP.begin().saturating_sub(before_clone);
    drop(copy);
    let with_ir = HEAP.begin();
    drop(ir);
    let ir_bytes = with_ir.saturating_sub(HEAP.begin());
    let ratio = ir_bytes as f64 / clone_bytes.max(1) as f64;
    assert!(ratio <= 1.03, "the IR holds {ir_bytes} bytes, its clone {clone_bytes}: {ratio:.3} times, over 1.03");
}

/// A real open does not hold the transpiler's plans while it binds the circuit: its peak is at most 0.9 times the peak
/// of the staged open's bind, which holds the plans, the build and the circuit together, at `grid100000` (`memory.md`,
/// M3: 1.01 times while `Session::bind` kept the transpiler).
#[test]
fn the_open_binds_without_the_plans() {
    let _turn = HEAP.alone();
    let case = CompileSeries::named("grid100000").expect("the case grid100000");
    let cache = tempfile::tempdir().expect("a temporary cache directory");
    let memory = StageMemory::measure(&case, &Settings { rustc: None, cache: cache.path().to_path_buf() }, &HEAP);
    let peak = |stage: &str| memory.rows.iter().find(|row| row.stage == stage).map_or(0, |row| row.peak_bytes);
    let ratio = peak("open") as f64 / peak("bind").max(1) as f64;
    assert!(ratio <= 0.9, "the open peaked at {} bytes, the staged bind at {}: {ratio:.3} times, over 0.9", peak("open"), peak("bind"));
}

/// A `MEMORY` line names every stage with its live bytes, its peak and its bytes per element.
#[test]
fn a_memory_line_names_each_stage_with_its_bytes() {
    let _turn = HEAP.alone();
    let rows = vec![StageBytes { stage: "load", live_bytes: 6_000, peak_bytes: 9_000 }, StageBytes { stage: "open", live_bytes: 3_000, peak_bytes: 4_000 }];
    let line = StageMemory { case: "flops1000".into(), size: 1_000, rows }.line();
    assert_eq!(line, "MEMORY flops1000 n=1000 load_live=6000 load_peak=9000 load_per_element=6 open_live=3000 open_peak=4000 open_per_element=3");
}
/// The bytes the host holds after each stage of an open, read through the counting allocator of the bench: what each
/// stage adds and what a stage drops when it ends. The stages run as `Session::open` runs them, each product held
/// until the next stage has used it; the last row is a real `Session` held whole (a warm open: the staged build has
/// filled the cache), with everything before it dropped.
#[derive(Clone, Debug, PartialEq)]
pub struct StageMemory {
    /// The case's name.
    pub case: String,
    /// The elements of the case.
    pub size: u64,
    /// One row per stage, in the order they ran.
    pub rows: Vec<StageBytes>,
}

/// What the heap held after one stage, and the most it held while the stage ran.
#[derive(Clone, Debug, PartialEq)]
pub struct StageBytes {
    /// The stage, or the moment between two stages (`elaborate_alone`: the IR once the design is dropped).
    pub stage: &'static str,
    /// Live bytes of the heap after the stage.
    pub live_bytes: usize,
    /// The most live bytes while the stage ran.
    pub peak_bytes: usize,
}

/// The project and the request of a case, as the bench opens it: its source written to a file of its own.
struct CaseRequest {
    /// The directory the source is written in, removed when the request is dropped.
    _directory: tempfile::TempDir,
    /// The project of the one file.
    project: ApiProject,
    /// A transient of ten cycles of the case's top, its probe printed.
    spec: RunSpec,
}

impl CaseRequest {
    /// Clock cycles the open asks for, as the bench's `CompileRun` asks; the open does not run them.
    const CYCLES: u64 = 10;

    /// The request of `case`.
    fn of(case: &BenchCase) -> CaseRequest {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("bench.msl");
        std::fs::write(&file, &case.source).expect("the case's source is written");
        let project = ApiProject::file(&file).unwrap_or_else(|failure| panic!("{}: {failure}", case.name));
        let stop = CaseRequest::CYCLES as f64 * 10e-9 + 2.5e-9;
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some(case.top.into()), stop: Some(stop), print_step: Some(stop), print: vec![case.probe.into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{}: {failure}", case.name));
        CaseRequest { _directory: directory, project, spec }
    }
}

/// The products of the stages, held as `Session::open` holds them.
struct OpenByStages {
    /// The heap the rows read.
    heap: &'static HeapCounter,
    /// The rows written so far.
    rows: Vec<StageBytes>,
}

impl OpenByStages {
    /// Closes a stage: the live bytes now and the peak since the last close; the peak restarts from what is live.
    fn close(&mut self, stage: &'static str) {
        let peak_bytes = self.heap.peak_since(0);
        let live_bytes = self.heap.begin();
        self.rows.push(StageBytes { stage, live_bytes, peak_bytes });
    }

    /// Load, check and elaborate; the design is dropped once the IR exists, as `Session::open` drops it.
    fn front_end(&mut self, project: &ApiProject, spec: &RunSpec, top: &str) -> Arc<Ir> {
        let design = project.design(spec).unwrap_or_else(|failure| panic!("load: {failure}"));
        self.close("load");
        Types::check_model(&design).unwrap_or_else(|found| panic!("check: {found:?}"));
        drop(Types::check(&design, top).unwrap_or_else(|found| panic!("check: {found:?}")));
        self.close("check");
        let overrides = StructuralOverrides::new(&spec.params).with_texts(&spec.param_texts);
        let ir = Elaborator::new(&design).run_with(top, &overrides).unwrap_or_else(|found| panic!("elaborate: {found:?}"));
        self.close("elaborate");
        drop(design);
        self.close("elaborate_alone");
        Arc::new(ir)
    }

    /// Plan, print, build and the circuit, fused as the session fuses it (`PlanNetlist::with_fusion`); the printed text is dropped before the build prints its own, as `compile` prints it.
    fn back_end(&mut self, ir: Arc<Ir>, spec: &RunSpec, settings: &Settings) {
        let choice = FusionDecision::of(&spec.options, &ir).choice(&spec.options);
        let transpiler = Transpiler::new(ir.clone()).unwrap_or_else(|error| panic!("plan: {error}"));
        self.close("plan");
        let printed = transpiler.printed().unwrap_or_else(|error| panic!("print: {error}"));
        self.close("print");
        drop(printed);
        let compiled = transpiler.compile(settings).unwrap_or_else(|error| panic!("build: {error}"));
        self.close("build");
        let circuit = PlanNetlist::new(&ir).with_fusion(choice).circuit(&compiled).unwrap_or_else(|error| panic!("bind: {error}"));
        self.close("bind");
        drop((transpiler, compiled, circuit, ir));
        self.close("dropped");
    }
}

impl StageMemory {
    /// Opens `case` stage by stage under `heap`, against `settings`, then opens it whole and holds the session.
    pub fn measure(case: &BenchCase, settings: &Settings, heap: &'static HeapCounter) -> StageMemory {
        let request = CaseRequest::of(case);
        let mut stages = OpenByStages { heap, rows: Vec::new() };
        stages.heap.begin();
        let ir = stages.front_end(&request.project, &request.spec, case.top);
        stages.back_end(ir, &request.spec, settings);
        let session = BenchSession::open_with(case, CaseRequest::CYCLES, settings);
        stages.close("open");
        drop(session);
        StageMemory { case: case.name.clone(), size: case.elements, rows: stages.rows }
    }

    /// `MEMORY <case> n=<size>`, then `<stage>_live=` and `<stage>_peak=` in bytes and `<stage>_per_element=` of the live bytes, per row.
    pub fn line(&self) -> String {
        let mut line = format!("MEMORY {} n={}", self.case, self.size);
        for row in &self.rows {
            let per_element = row.live_bytes as f64 / self.size.max(1) as f64;
            line.push_str(&format!(" {}_live={} {}_peak={} {}_per_element={per_element:.0}", row.stage, row.live_bytes, row.stage, row.peak_bytes, row.stage));
        }
        line
    }
}
