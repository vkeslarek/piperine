# Sweeps, Monte Carlo and Optimization Design

**Spec**: `.specs/features/sweeps-montecarlo-optimization/spec.md`
**Status**: Draft (2026-12-22), written on the recommendations of U1 to U4
**Shape of record**: the host document "Piperine Host: AS-IS e TO-BE", v2 (artifact `dca6fdff-9681-44a5-aaa2-1f6d8205bf1b`), parts B1, B4, B7. Every signature below is that document's unless "Differences" in spec.md says otherwise.
**Read at**: `feature/spec-closure` `63dd30971`. Paths and line counts are of that commit; `spec-closure` and `spice-models` land before this feature starts, and the first task re-reads each file it names.

---

## Architecture Overview

One rule carries the three loops: **a batch is an ordered list of points; a point is a list of param assignments over one request; the engine runs each point on its own session of a compiled design and hands the outcomes back in index order.** A sweep makes its points from the product of its axes, a Monte Carlo run from its draws, an optimization from the candidates of its search. Nothing else differs between them, so validation, structural params, threads, memory, cancellation and the failure of one point are written once, in the engine.

```mermaid
flowchart TD
    K["[run.x] keys / flags / Python arguments"] --> S[RunSpec with sweep, monte_carlo, optimize, jobs]
    S --> B["Batch::of(spec)"]
    B -->|none| O["Session::run (as today)"]
    B --> P["points: SweepGrid | DrawPoints | search candidates"]
    D[CompiledDesign: built once, Send + Sync] --> C[DesignCache: one design per distinct structure]
    P --> R[BatchRunner: jobs workers, a window of 2 x jobs]
    C --> R
    R -->|"each worker"| W["design.session(spec) -> set each value -> run(&mut Verdict)"]
    W --> Q[PointOutcome, in index order]
    Q --> Y["BatchSink::point (PointResult: table + RunOutcome)"]
    Q --> T["Table | MonteCarloReport | OptimizeReport"]
```

The owner of each step:

| Step | Owner type | Crate | File |
| --- | --- | --- | --- |
| A design compiled once | `CompiledDesign` | `piperine-api` | `src/compiled_design.rs` (new) |
| The sink of one call | `RunSink` | `piperine-api` | `src/run_sink.rs` (new; replaces `RecordSink` of `record.rs`) |
| Stopping | `CancelToken` | `piperine-api` | `src/cancel.rs` (new) |
| A value a host gives | `HostValue` | `piperine-api` | `src/host_value.rs` (new) |
| The batch keys of a request | `BatchKeys` | `piperine-api` | `src/request/batch_keys.rs` (new) |
| Which batch a request asks, and its run | `Batch` | `piperine-api` | `src/batch/request.rs` (new) |
| One point and its run | `BatchPoint` | `piperine-api` | `src/batch/point.rs` (new) |
| One design per structure | `DesignCache` | `piperine-api` | `src/batch/design_cache.rs` (new) |
| Workers, order, window, cancel | `BatchRunner` | `piperine-api` | `src/batch/runner.rs` (new) |
| The points of an axis; the grid | `SweepAxis`, `SweepGrid` | `piperine-api` | `src/batch/axis.rs` (new) |
| A sweep's table | `Sweep` | `piperine-api` | `src/batch/sweep.rs` (new) |
| A deviate from a seed, an index and a path | `DrawGenerator` | `piperine-api` | `src/batch/generator.rs` (new) |
| What a `vary` entry draws, per instance | `VaryTargets` | `piperine-api` | `src/batch/vary.rs` (new) |
| Draws, report, yield | `MonteCarlo` | `piperine-api` | `src/batch/monte_carlo.rs` (new) |
| A param's box | `WhereBox` | `piperine-api` | `src/batch/bounds.rs` (new) |
| The simplex search | `SimplexSearch` | `piperine-api` | `src/batch/search.rs` (new) |
| The directions of its polls | `PollDirections` | `piperine-api` | `src/batch/directions.rs` (new) |
| Candidates, ranks, report | `Optimize` | `piperine-api` | `src/batch/optimize.rs` (new) |
| The command line's batch run and its lines | `BatchCommand`, `BatchLines` | `piperine-cli` | `src/commands/batch.rs`, `src/render/batch.rs` (new) |
| The Python methods | `PyBatch` | `piperine-python` | `src/batch.rs`, `python/piperine/batch.py` (new) |

**Dependency arrows.** Every new type lives in `piperine-api`, `piperine-cli` or `piperine-python`. Two changes go below the api, each inside an arrow that exists: `piperine-solver` gives its sink box a lifetime and its transient a cancel flag (`std::sync::atomic` only; it learns nothing of the api), and `piperine-abi` marks `RawLibrary` and `RawDeviceType` as `Sync` in `raw/` (ABI §12.4 already says a library and a device type are immutable and may be read from any thread). The sub-solvers are not touched. No crate gains a dependency; threads are `std::thread::scope` and `std::sync::mpsc`.

**Where the rules run.** Every rule (which points exist, their order, what a failed point is, the yield, the rank of a candidate) is in `piperine-api` and reached by its tests. The command line and Python only fill the types and print the reports.

---

## Code Reuse Analysis

### Existing Components to Leverage

| Component | Location | How to Use |
| --- | --- | --- |
| `Session::open`'s stages | `crates/piperine-api/src/session.rs:410` (`open_announced`), `:689` (`elaborate_timed`), `:477` (`bind`) | split at `bind`: everything up to the loaded `Compiled` becomes `CompiledDesign::build`; the bound circuit, the param table and the per-run fields become `CompiledDesign::session` |
| `StructuralOverrides` | `session.rs:724` (`Session::elaborated`) | a structural value is already an elaboration input when it is a request param; a structural point is a request with that param |
| `ParamPath::resolve`, `is_structural` | `session.rs:156`, `:172` | resolve every axis, `vary` and `optimize.vary` entry before anything compiles; split a point's assignments into structural and not |
| `Session::set_param`, `set_text`, `set_swept` | `session.rs:524`, `session/host.rs`, `session.rs:332` | the one way a point's value is written: checked against `where` (`E0802`), derived params recomputed (MD-69), `Some` of the value for an `Option` param |
| `Params` | `crates/piperine-api/src/params.rs` | the value of each param after the request's params: the mean of a draw, the start of a search |
| `ApiVerdict` (becomes `Verdict`) | `crates/piperine-api/src/verdict.rs` | the sink of every point: last margin of each target, failed checks, `fatal` |
| `Table`, `TableCell`, `RenderNumber` | `crates/piperine-api/src/{table.rs,render_number.rs}` | the sweep's table and the one text of a number in every printed line |
| `RequestSource::fault_in`, `Keys`, `Rules` | `crates/piperine-api/src/request/{run_table.rs,rules.rs}` | `P0010` at the span of a key; the batch keys are read the same way |
| `Compiled` | `crates/piperine-transpile/src/compiled.rs:47` | already holds `Arc<Ir>` and `&'static` device types; it becomes `Send + Sync` once the two raw types are `Sync` |
| The transpile cache | `crates/piperine-transpile/src/cache.rs`, `Settings::limit` | a structure built in an earlier run is found by the hash of its generated source: no `rustc` |
| `BodyParam::check` | `crates/piperine-ir/src/model/body.rs:150` | the `where` expression the box reader walks |
| `ToleranceContract::{AC_MAGNITUDE, AC_PHASE, STATISTICAL}`, `STATISTICAL_STANDARD_ERRORS` | `crates/piperine-parity/src/contract.rs` | the bounds of the numeric tests |
| `HeapCounter` | `crates/piperine-heap-fixtures` | the memory test of the engine, in the existing `memory` target |
| The Python worker thread and the failure mapping | `crates/piperine-python/src/{session.rs,failure.rs}` | a batch call releases the GIL the same way; each new `Failure` variant gets its exception |

### Integration Points

| System | Integration Method |
| --- | --- |
| `Project::request` and the run table | five keys more in `RUN_KEYS`; `RunSpec` gains `sweep`, `monte_carlo`, `optimize`, `jobs` |
| `piperine run`, `piperine test` | one branch each: `Batch::of(&spec)` is `Some` -> `BatchCommand` |
| `Session::run` | refuses a request that has a batch key (`P0010`: "run it with `Batch::run`"), so a batch key is never silently ignored |
| The Python host | `Project.sweep`, `Project.monte_carlo`, `Project.optimize`; rows in `host_surface.tsv` and `api_cases.tsv` |
| `host-analyses` | builds on phase 0; shares the files of "Files both features touch" |
| `host-iii` | reuses `HostValue`, `RunSink`, `CancelToken`, `CompiledDesign` as they are; adds `row`, `progress`, `run_until`, `Session: Send` |

---

## Components

### The host core (phase 0)

#### Names (SMO-20)

`ApiProject` -> `Project`, `ApiVerdict` -> `Verdict`, `ApiRecordField` -> `RecordField`, `ApiHeld` -> `Held`, in every crate, test, Book listing and row of `host_surface.tsv`. The files keep their names (`project.rs`, `verdict.rs`, `record.rs`, `held.rs`). Nothing else is renamed.

#### `RunSink` (SMO-18)

- **Location**: `crates/piperine-api/src/run_sink.rs`
- **Interfaces**:

```rust
/// What a host lends a run to observe it: read only, and it never holds the session.
pub trait RunSink {
    /// One decoded record, as the solver delivers it.
    fn record(&mut self, record: &Record) {}
}
/// A sink that observes nothing.
pub struct Unobserved;
impl RunSink for Unobserved {}
impl RunSink for Verdict { fn record(&mut self, record: &Record); }

impl Session {
    pub fn run(&mut self, sink: &mut dyn RunSink) -> Result<Table, Failure>;
}
```

- `RecordSink` is removed; `Rc<RefCell<dyn RecordSink>>` leaves every signature. `RecordDelivery<'s>` holds `&'s mut dyn RunSink`; `RecordFile<'s>` wraps one.
- **The solver's part.** `Solver::with_sink` takes `Box<dyn Sink>`, which is `'static`, so a borrowed sink cannot reach it. The box gains a lifetime: `Solver<'s>`, `Protocol<'s, D, A>`, `SinkDelivery<'s>`, `HostHooks<'s>`, `with_sink(self, sink: Box<dyn Sink + 's>)`. `Protocol<` is written 15 times in 9 files and `HostHooks` in 6; no behaviour changes. The step observer keeps its `'static` box.
- `row` and `progress` are `host-iii`'s: methods with an empty default added to this trait.

#### `CancelToken` (SMO-19)

- **Location**: `crates/piperine-api/src/cancel.rs`

```rust
/// The one object another thread may touch: asks a run or a batch to stop.
#[derive(Debug, Clone, Default)]
pub struct CancelToken { flag: Arc<AtomicBool> }
impl CancelToken {
    pub fn new() -> CancelToken;
    pub fn cancel(&self);
    pub fn is_cancelled(&self) -> bool;
    pub(crate) fn flag(&self) -> Arc<AtomicBool>;
}
impl PartialEq for CancelToken { /* the same flag: Arc::ptr_eq */ }

pub struct RequestOptions { /* ... */ pub cancel: Option<CancelToken> }   // a host field: no run key, no flag
pub enum Failure { /* ... */ Cancelled, Structure { values: String, cause: Arc<Failure> }, Infeasible { constraint: String, margin: f64, values: Vec<(String, f64)> } }
```

- The solver: `TransientAnalysisOptions::with_cancel(self, flag: Arc<AtomicBool>) -> Self`; the transient reads the flag after each accepted step and ends with a new variant `Cancelled` of the error `Solver::tran().solve()` returns. `Failure::from_fault` maps it to `Failure::Cancelled`. Only a transient is long between two points of a batch; every other analysis is stopped between points.
- `Failure::Cancelled` has no code and the stage `cancelled`. `Failure::Structure` is the failure of every point whose structure did not build: `values` names the structural values, `stage()` and `report()` are the cause's. `Failure::Infeasible` is the end of an optimization with no feasible candidate (SMO-12). `Failure` must be `Send`, held by a compile-time assertion.

#### `HostValue`

- **Location**: `crates/piperine-api/src/host_value.rs`

```rust
/// A value a host gives a param or a port (host document B2.1).
#[derive(Debug, Clone, PartialEq)]
pub enum HostValue { Real(f64), Integer(i128), Bool(bool), Text(String), Pattern(String) }
impl HostValue {
    /// The text a host would write for it: `1000`, `-3`, `true`, `Fast`, `10xz`.
    pub fn shown(&self) -> String;
    /// The cell of a table that shows it.
    pub fn cell(&self) -> TableCell;
}
impl Session {
    /// Writes `value` to the param `path` before the run: a real as `set_at(path, v, 0.0)` does, any other as `set_text` does.
    pub(crate) fn set_value(&mut self, path: &str, value: &HostValue) -> Result<(), Failure>;
}
```

`host-iii` makes `set(path, HostValue, At)` public over the same method.

#### `CompiledDesign` (SMO-17)

- **Location**: `crates/piperine-api/src/compiled_design.rs`

```rust
/// A design elaborated, compiled and loaded once. `Send + Sync`; a clone is another handle on the same design.
#[derive(Clone)]
pub struct CompiledDesign { parts: Arc<DesignParts> }

impl CompiledDesign {
    pub fn build(project: &Project, spec: &RunSpec, settings: &Settings) -> Result<CompiledDesign, Failure>;
    pub fn build_announced(project: &Project, spec: &RunSpec, settings: &Settings, compiling: &mut dyn FnMut(&str)) -> Result<CompiledDesign, Failure>;
    /// A session of `spec` bound to its own circuit: no elaboration, no print, no `rustc`.
    pub fn session(&self, spec: &RunSpec) -> Result<Session, Failure>;
    /// The design of the same project and settings for `spec`: this one when `spec` has this design's structure, a new build when it has not.
    pub fn variant(&self, spec: &RunSpec) -> Result<CompiledDesign, Failure>;
    pub fn top(&self) -> &str;
    pub fn built(&self) -> SessionBuilt;
    pub fn compile_timing(&self) -> CompileTiming;
    pub(crate) fn ir(&self) -> &Arc<Ir>;
    pub(crate) fn compiled(&self) -> &Compiled;
    pub(crate) fn structure(&self) -> &DesignStructure;
}

/// What a request fixes at the build: a difference in any of them is another design.
pub(crate) struct DesignStructure { bench: Option<PathBuf>, top: Option<String>, print: Vec<String>, structural: Vec<(String, String)> }
impl DesignStructure {
    /// Of `spec` on `ir`: each param the request binds that `ir` marks structural, by full path, with its value as text, sorted by path.
    pub(crate) fn of(ir: &Ir, spec: &RunSpec) -> Result<DesignStructure, Failure>;
    /// The first key that differs: `bench`, `top`, `print` or `params`.
    pub(crate) fn differs(&self, other: &DesignStructure) -> Option<&'static str>;
}
```

- `DesignParts` holds the `Arc<Ir>` (with the run's observed probes), the `Compiled`, the top, the declared aliases, the front-end timing, the `DesignStructure`, and an `Arc<DesignOrigin { project: Project, settings: Settings }>` that `variant` builds from. `Project` derives `Clone`.
- `print` is part of the structure because `Session::with_observed` marks the printed signals in the IR before it is compiled.
- `Session` keeps `design: CompiledDesign` where it kept `compiled: Compiled` and `ir: Arc<Ir>`. `Session::open(project, spec, settings)` is `CompiledDesign::build(..)?.session(spec)`, and `open_announced` the same over `build_announced`.
- `Session` is not `Send` (its `AnalysisContext` holds `Rc` tables, `crates/piperine-analog-solver/src/tolerances.rs:65`), and need not be: a worker makes its session, runs it and drops it on its own thread. `Session: Send` is `host-iii`'s.
- **Threads.** ABI §12.2: calls on different instances may run on different threads, and a library has no mutable global state; the generated library keeps its tables behind `OnceLock` (`crates/piperine-transpile/src/print/library.rs:180`). `unsafe impl Sync` for `RawLibrary` and `RawDeviceType` goes in `crates/piperine-abi/src/raw/`, the place `unsafe` is allowed, citing §12.4. `Compiled`, `CompiledDesign`, `Project`, `RunSpec`, `Table`, `Record`, `Failure` are held `Send` (the first four also `Sync`) by compile-time assertions in a test, written as methods of a type (no free function).

### The batch types (phase 1, the contract)

- **Location**: `crates/piperine-api/src/batch.rs`: the types and nothing else. Each `impl` with behaviour is in the lane file named in the table above, so a lane edits only its own files.

```rust
pub struct Sweep { pub axes: Vec<SweepAxis> }                       // outermost first
pub enum SweepAxis {
    Linear { param: String, from: f64, to: f64, step: f64 },
    Values { param: String, values: Vec<HostValue> },
    Log { param: String, from: f64, to: f64, points: u32 },
}
pub struct MonteCarlo { pub draws: u32, pub seed: u64, pub vary: Vec<Vary>, pub constraints: Vec<String> }
pub struct Vary { pub param: String, pub distribution: Distribution, pub per: DrawScope }   // `Module::param` or a path
pub enum Distribution { Normal { spread: Spread }, Uniform { lo: f64, hi: f64 }, UniformAround { spread: Spread } }
pub enum Spread { Absolute(f64), Relative(f64) }
pub enum DrawScope { Instance, Global }
pub struct Optimize { pub vary: Vec<String>, pub objectives: Vec<String>, pub constraints: Vec<String>,
                      pub combine: Combine, pub method: Method, pub objective: Objective, pub max_iterations: u32 }
pub enum Combine { WorstMargin, Sum }
pub enum Method { NelderMead, Gradient }
pub enum Objective { Targets, Yield }

pub struct BatchOptions { pub jobs: Option<usize>, pub cancel: Option<CancelToken> }
/// What one point of a batch gives: its rows and what its run gives beside them.
pub struct PointResult { pub table: Table, pub outcome: RunOutcome }       // `outcome` arrives with T22; see below
pub trait BatchSink { fn point(&mut self, index: u32, values: &[(String, HostValue)], result: &Result<PointResult, Failure>) {} }
pub struct Unwatched;                                               // a BatchSink that observes nothing
impl BatchSink for Unwatched {}

impl Sweep      { pub fn run(&self, design: &CompiledDesign, spec: &RunSpec, options: &BatchOptions, sink: &mut dyn BatchSink) -> Result<Table, Failure>; }
impl MonteCarlo { pub fn run(&self, design: &CompiledDesign, spec: &RunSpec, options: &BatchOptions, sink: &mut dyn BatchSink) -> Result<MonteCarloReport, Failure>; }
impl Optimize   { pub fn run(&self, design: &CompiledDesign, spec: &RunSpec, options: &BatchOptions, sink: &mut dyn BatchSink) -> Result<OptimizeReport, Failure>; }

pub struct MonteCarloReport { pub draws: Vec<DrawOutcome>, pub yield_share: f64 }
pub struct DrawOutcome { pub index: u32, pub values: Vec<(String, f64)>, pub result: Result<DrawResult, Failure> }
pub struct DrawResult { pub targets: Vec<(String, f64)>, pub requires: Vec<(String, CheckVerdict)>, pub fatal: bool }
pub enum CheckVerdict { Pass, Fail }
impl DrawOutcome { pub fn passed(&self, constraints: &[String]) -> bool; }
impl MonteCarloReport {
    pub fn table(&self) -> Table;      // `draw`, each varied param, each target, each require (a flag); an absent cell where a draw failed
    pub fn passed(&self) -> bool;      // every draw ran, with no failing require and no fatal (SMO-08 AC 16)
}
pub struct OptimizeReport { pub best: Vec<(String, f64)>, pub margins: Vec<(String, f64)>, pub at_bounds: Vec<String>, pub candidates: u32, pub failed: u32, pub not_simulated: u32, pub iterations: u32, pub stopped: OptimizeStop }
impl Optimize {
    /// The bound on a search of `params` params whose request gives none, 200 for each: the one place the default is written.
    pub fn default_iterations(params: usize) -> u32;
    /// The candidate with the largest yield of `monte_carlo`; a Monte Carlo run for each candidate, all with its seed.
    pub fn run_yield(&self, monte_carlo: &MonteCarlo, design: &CompiledDesign, spec: &RunSpec, options: &BatchOptions, sink: &mut dyn BatchSink) -> Result<OptimizeReport, Failure>;
}
pub enum OptimizeStop { Converged, Flat, MaxIterations }

pub enum Batch {
    Sweep(Sweep),
    MonteCarlo(MonteCarlo),
    SweptMonteCarlo { sweep: Sweep, monte_carlo: MonteCarlo },
    Optimize(Optimize),
    YieldOptimize { optimize: Optimize, monte_carlo: MonteCarlo },
}
pub enum BatchReport { Sweep(Table), MonteCarlo(MonteCarloReport), SweptMonteCarlo(Vec<SweptReport>), Optimize(OptimizeReport) }
pub struct SweptReport { pub values: Vec<(String, HostValue)>, pub report: Result<MonteCarloReport, Failure> }   // a point that fails does not stop the sweep
impl SweptReport { pub fn passed(&self) -> bool; }   // the point has a report and it passed; a swept run passes when every point does
impl Batch {
    /// The batch `spec` asks, `None` for a request with no batch key; `P0010` for keys that do not go together.
    pub fn of(spec: &RunSpec) -> Result<Option<Batch>, Failure>;
    pub fn run(&self, design: &CompiledDesign, spec: &RunSpec, options: &BatchOptions, sink: &mut dyn BatchSink) -> Result<BatchReport, Failure>;
}

pub struct RunSpec { /* ... */ pub sweep: Option<Sweep>, pub monte_carlo: Option<MonteCarlo>, pub optimize: Option<Optimize>, pub jobs: Option<usize> }
impl RunSpec {
    /// This request with `values` added to its params (a real as a number, any other as its text), validated again. `design` says which param each path names: a value takes the place of all the request gave the same param, however it wrote the path; a leaf of a composite param is written after its whole.
    pub fn with_values(&self, design: &CompiledDesign, values: &[(String, HostValue)]) -> Result<RunSpec, Failure>;
    /// This request without its batch keys: what one point runs.
    pub fn point(&self) -> RunSpec;
}
pub struct RequestOverrides { /* ... */ pub sweeps: Vec<String>, pub mc: Option<String>, pub vary: Vec<String>, pub jobs: Option<usize> }
impl Verdict { /// The verdict of each `require` by name, in the order of its first record: false once any record of the name fails.
               pub fn requires(&self) -> &[(String, bool)]; }
```

**A point keeps its `RunOutcome`.** `RunOutcome` (noise report, Fourier tables, statistics, timing) is `host-analyses`'s type and is created by its phase 1, after this feature's phase 1. So that no signature is written twice, the sink is handed a `PointResult`: phase 1 declares it with `table` alone, and T22, which opens after `host-analyses` phase 1, adds `outcome` and fills it with a clone of `Session::outcome()`. A sweep, a draw or a candidate with `fourier` therefore loses nothing: the tables reach the caller through `BatchSink::point`. The reports stay small on purpose (`Sweep::run` returns the rows, a `DrawOutcome` keeps margins and verdicts); a caller that wants every point's Fourier tables keeps them in its sink.

### The engine (lane A)

```rust
// batch/point.rs
pub(crate) struct BatchPoint { pub index: u32, pub values: Vec<(String, HostValue)> }   // by full param path, in the order given
pub(crate) struct PointRun { pub result: PointResult, pub verdict: Verdict }
pub(crate) struct PointOutcome { pub index: u32, pub values: Vec<(String, HostValue)>, pub result: Result<PointRun, Failure> }
impl BatchPoint {
    /// Opens a session of `design`, writes each value the design does not hold as structure, and runs the request.
    pub(crate) fn run(self, design: &CompiledDesign, spec: &RunSpec, cancel: Option<&CancelToken>) -> PointOutcome;
}
impl PointOutcome { pub(crate) fn shown(&self) -> Result<PointResult, Failure>; /* what the BatchSink is handed */ }

// batch/design_cache.rs
pub(crate) struct DesignCache { base: CompiledDesign, built: Vec<(Vec<(String, String)>, Result<CompiledDesign, Arc<Failure>>)> }
impl DesignCache {
    pub(crate) fn new(base: &CompiledDesign) -> DesignCache;
    /// The design of `point`: the base when the point sets no structural param to another value, else the one built for those values, built now when it is the first point to have them.
    pub(crate) fn design(&mut self, spec: &RunSpec, point: &BatchPoint) -> Result<CompiledDesign, Failure>;
    pub(crate) fn builds(&self) -> usize;
}

// batch/runner.rs
pub(crate) struct BatchRunner<'a> { design: &'a CompiledDesign, spec: &'a RunSpec, options: &'a BatchOptions }
impl<'a> BatchRunner<'a> {
    pub(crate) fn new(design: &'a CompiledDesign, spec: &'a RunSpec, options: &'a BatchOptions) -> BatchRunner<'a>;
    /// `options.jobs`; else 1 when `design.shares_state_between_sessions()`; else the machine's `available_parallelism`, else 1.
    pub(crate) fn jobs(&self) -> usize;
    /// Runs every point and hands each outcome to `deliver` in index order; `Failure::Cancelled` when the token is cancelled.
    pub(crate) fn run(&self, points: &mut dyn Iterator<Item = BatchPoint>, deliver: &mut dyn FnMut(PointOutcome)) -> Result<(), Failure>;
}
```

**How a batch runs.**

1. The calling thread is the coordinator. It takes points from the iterator one at a time (the iterator is never collected), asks the `DesignCache` for the point's design, and sends `(BatchPoint, CompiledDesign)` to the workers. A design is built on the coordinator, so **builds never overlap**: one `rustc` at a time, whatever `jobs` is.
2. `jobs` workers (`std::thread::scope`) each take a job, call `BatchPoint::run` and send the `PointOutcome` back. A session is made, run and dropped on its worker.
3. The coordinator keeps the outcomes that arrived ahead of their turn and calls `deliver` in index order. It sends point `k` only while `k < delivered + 2 * jobs`: **at most `2 * jobs` finished points wait**, and at most `jobs` sessions exist.
4. Between two sends the coordinator reads the token. When it is cancelled it sends no more, waits for the running points, delivers what is in order, and returns `Failure::Cancelled`. The token is also in each point's `RequestOptions`, so a transient inside a point stops at its next accepted step, and that point is not delivered.
5. With `jobs == 1` no thread is started: the coordinator runs each point itself.

**A design with a firmware runs one point at a time (ruling of the orchestrator, 2026-12-23; for the user's review).** The mutable `static`s of a firmware an `extern "cosim"` device runs are shared by every session of the process, so two points at once would read and write each other's state. A batch over a design that places such a device therefore runs on one thread unless the request names a thread count (`jobs`): a count given is used as it is, and the host that names it answers for the firmware. The design says it: `CompiledDesign::shares_state_between_sessions()`. The structures of one batch may differ in this, so the count is read from the base design and every variant the cache builds: when a variant places such a device and `jobs` was not given, its points run one at a time too. One thread alone does not reset the `static`s between two points: a firmware that needs a fresh start sets them in its entry.

**What a point is, exactly.** `BatchPoint::run` calls `design.session(&point_spec)`, where the point's request is `spec.point()` with the point's structural values added by `with_values`; then `Session::set_value` for every other value, in order; then `Session::run(&mut verdict)`. A value its param's `where` refuses stops there with `E0802`: the point is **not simulated**. This is the only place a value of a batch is written, so SMO-02 AC 8, SMO-07 AC 12 and SMO-10 AC 4 are one rule.

### What each kind of param costs

| A point changes | Front end (load, check, elaborate) | Plan and print | `rustc` | Library load | Bind a circuit | `set` | Run |
| --- | --- | --- | --- | --- | --- | --- | --- |
| nothing but non-structural params | once per batch | once | once, or never when the cache holds it | once | per point | per point | per point |
| a structural param, a value seen before in this batch | none | none | none | none | per point | per point | per point |
| a structural param, a new value | once per distinct value | once per distinct value | once per distinct value, unless the generated source hashes to a cache entry (two values that give the same structure, or a value an earlier batch built) | once per distinct value | per point | per point | per point |

- Which params are structural is read from the base design's IR (`BodyParam::structural`). A value given as text (a variant name, a whole number) is structural or not by the same flag.
- Binding costs about 50 ms per 10 000 instances (GAPS V25) and is paid per point: a session runs once. Reusing one circuit across points, as the `dc` sweep does inside a session, is left out: it holds only for analyses with no state, and the `dc` axis already has it.
- Every design a batch built stays loaded until the batch ends (a loaded library is `&'static`). A batch over `S` distinct structures holds `S` libraries; the command line prints `S` before the first build.
- A Monte Carlo or a search over a **real** structural param builds one design per point. It is allowed (Q2 (b)) and said: the command line prints the number of builds as it goes.

### Memory of a batch

`memory = one design per structure + jobs x (one bound circuit + the table of its run) + at most 2 x jobs waiting outcomes + the report`

- The report of a Monte Carlo run keeps, per draw, the values, the margins and the verdicts: no table. A sweep's table is the result itself; a caller that cannot hold it reads the points from `BatchSink::point` and drops the return value.
- An optimization keeps the simplex (`n + 1` candidates of `n` numbers) and the best margins.
- The points are an iterator: 1 000 000 draws are never a list.
- Held by `memory::batch` under `HeapCounter`: the peak of 400 draws less the peak of 100 draws is at most `300 * 1024` bytes with `jobs = 4`.

### Sweeps (lane B)

```rust
// batch/axis.rs
impl SweepAxis {
    pub(crate) fn param(&self) -> &str;
    /// The values, in order: `from + k * step` while not past `to` (the `dc` rule, with its 1e-9 tolerance on `k`);
    /// the list as given; `from * (to / from).powf(k / (points - 1))`, the last exactly `to`. `P0010` for an axis with no point.
    pub(crate) fn values(&self) -> Result<Vec<HostValue>, Failure>;
}
pub(crate) struct SweepGrid { labels: Vec<String>, values: Vec<Vec<HostValue>>, next: usize }
impl SweepGrid {
    /// The axes resolved on `ir` (`E0801`), each param named once (`P0010`).
    pub(crate) fn of(sweep: &Sweep, ir: &Ir, top: &str) -> Result<SweepGrid, Failure>;
    pub(crate) fn labels(&self) -> &[String];
    pub(crate) fn len(&self) -> usize;
}
impl Iterator for SweepGrid { type Item = BatchPoint; }   // the last axis moves fastest
```

`Sweep::run` makes the grid, runs it, and builds the table: the columns are the axes' full paths then the columns of the first point that ran; each row of a point is the point's values (`HostValue::cell`) then the row. A point that failed adds no row. A point whose columns differ fails with `P0010` naming both lists. Every point reaches the sink. A `dc` request keeps its own sweep inside each point, so its swept param is the first of the analysis's columns.

### The generator (lane C)

One function of three inputs, with no state:

```rust
// batch/generator.rs
pub(crate) struct DrawGenerator { seed: u64 }
impl DrawGenerator {
    pub(crate) fn new(seed: u64) -> DrawGenerator;
    /// SplitMix64's finalizer: z ^= z >> 30; z *= 0xBF58476D1CE4E5B9; z ^= z >> 27; z *= 0x94D049BB133111EB; z ^ (z >> 31), wrapping.
    pub(crate) fn mix(z: u64) -> u64;
    /// FNV-1a over the UTF-8 bytes: offset 0xCBF29CE484222325, prime 0x100000001B3.
    pub(crate) fn hash(label: &str) -> u64;
    /// mix(mix(mix(seed + 0x9E3779B97F4A7C15) ^ draw) ^ hash(label))
    pub(crate) fn word(&self, draw: u32, label: &str) -> u64;
    /// ((word >> 11) + 0.5) * 2^-53, the smaller of it and the largest f64 below 1 (the last middle rounds to 1): in (0, 1), never 0 and never 1.
    pub(crate) fn unit(&self, draw: u32, label: &str) -> f64;
    /// The standard normal deviate of `unit`: Wichura's AS241 (PPND16), coefficients and order of operations as `reference/draws.py`.
    pub(crate) fn deviate(&self, draw: u32, label: &str) -> f64;
}
```

- **Why a draw is reproducible.** The value of param `p` in draw `k` depends on `seed`, `k` and `p`'s own label. It does not depend on the thread that ran the draw, on the draws before it, on the order of `vary`, nor on which other params are varied. There is no generator state to share, so there is nothing to lock.
- **The label.** For a path entry and for each instance of a `per = "instance"` entry: the full param path (`Top.r1.r`). For a `per = "global"` entry: the entry as written (`Resistor::r`), so every instance reads the same word.
- **The value.** `Normal`: `mean + sigma * deviate`, `sigma` the absolute spread or `rel * |mean|`. `Uniform { lo, hi }`: `lo + (hi - lo) * unit`. `UniformAround`: `mean + d * (2 * unit - 1)`. A global entry shares the deviate, not the value: each instance gets `its mean + its sigma * deviate`.
- **The mean** is the param's value on the base design after the request's `params` (and, under a sweep, the sweep point's values): read from the `Params` table of a session of the point's request that is opened and never run.
- **Sweep and yield.** Every sweep point and every candidate uses the same seed, so the same deviates: two points differ by their params, not by their luck.
- **Across machines.** Inside `|unit - 0.5| <= 0.425` (85 % of draws) the deviate uses `+ - * /` only and is the same on every IEEE machine. The tails call `f64::ln`, which is the platform's `libm`: bit-for-bit reproducibility is promised for one build on one platform, which is what SMO-06 asks.
- **The oracle** is `reference/draws.py`: it prints the words, units and deviates the tests pin, checks SplitMix64 and FNV-1a against their published vectors and the deviate against Python's `statistics.NormalDist.inv_cdf`, and runs the divider's statistics.

```rust
// batch/vary.rs
pub(crate) struct DrawTarget { pub label: String, pub key: String, pub mean: f64, pub distribution: Distribution }
impl DrawTarget { /// The value of this target in draw `draw`: `key` is what the generator reads, `label` the column.
                  pub(crate) fn value(&self, generator: &DrawGenerator, draw: u32) -> f64; }
pub(crate) struct VaryTargets { targets: Vec<DrawTarget> }
impl VaryTargets {
    /// Each entry resolved on `ir`: a path to its one param; `Module::param` to that param of every instance whose body is `Module`,
    /// in the order of the instance table. `E0801` for no param or no instance; `P0010` for a param named twice, a `per` on a path,
    /// a negative spread, `lo > hi`, a param that is not an `f64`.
    pub(crate) fn of(vary: &[Vary], ir: &Ir, top: &str, params: &Params) -> Result<VaryTargets, Failure>;
    /// The values of draw `draw`, one per target, in order.
    pub(crate) fn draw(&self, generator: &DrawGenerator, draw: u32) -> Vec<(String, f64)>;
}
```

`MonteCarlo::run` makes the targets, runs `draws` points, and folds each `PointOutcome` into a `DrawOutcome` (the table is handed to the sink and dropped). A draw **passes** when it ran, every `require` passed, no `fatal` was called and every name of `constraints` has a last margin at or above zero. `yield_share` is the draws that passed over `draws`. A name of `constraints` the first draw that ran does not write is `E0801`.

### The search (lane D)

```rust
// batch/bounds.rs
pub(crate) struct WhereBox { pub lo: Option<f64>, pub hi: Option<f64> }
impl WhereBox {
    /// From the param's `where`: each conjunct that compares the param with a constant (`<`, `<=`, `>`, `>=`, either side) gives a bound;
    /// any other conjunct gives none and is left to the `set`.
    pub(crate) fn of(ir: &Ir, path: &ParamPath) -> WhereBox;
}

// batch/search.rs
#[derive(PartialEq, PartialOrd)]
pub(crate) struct CandidateRank { pub class: u8, pub score: f64 }     // compared by class, then score; larger is better
pub(crate) struct SearchEnd { pub best: Vec<f64>, pub rank: CandidateRank, pub stopped: OptimizeStop }
pub(crate) struct SimplexSearch { pub limits: Vec<WhereBox>, pub max_iterations: u32 }
impl SimplexSearch {
    /// From `start`, in normalized coordinates; `judge` ranks a list of candidates, in order.
    pub(crate) fn run(&self, start: &[f64], judge: &mut dyn FnMut(&[Vec<f64>]) -> Result<Vec<CandidateRank>, Failure>) -> Result<SearchEnd, Failure>;
}
```

- **The order of candidates** (the approved "constraint handling by penalty", made free of a weight): class 0, not simulated or its run failed; class 1, simulated and infeasible, scored by minus the sum of the constraint shortfalls plus one per failing `require` and one for a `fatal`; class 2, feasible, scored by the objectives combined (the smallest, or the sum). Any feasible candidate beats any infeasible one. Nelder-Mead only compares, so the order is all it needs.
- **Coordinates.** A param with both bounds: `(x - lo) / (hi - lo)`, clipped to `[0, 1]` before it is judged. Otherwise `x / |x0|` (`x` itself when `x0` is 0), clipped at its one bound when it has one.
- **The search**: reflection 1, expansion 2, contraction 0.5, shrink 0.5; the first simplex is the start and one vertex per coordinate moved by 0.05 (inward when that leaves the box). It stops when every vertex is within `1e-6` of the best in every coordinate, or at `max_iterations` iterations in all. A simplex that came together is not believed: a poll of the best, then a new simplex from it, must both find nothing better.
- **The poll** (the idea of mesh adaptive direct search): at five falling sizes, a quarter of the box (a quarter of the first step, 0.0125, where there is no box) and then each a quarter of the last, the best is moved up and down along the axes, then up and down along an orthogonal basis turned a new way: the axes reflected through the next point of the Halton sequence, which one search never takes twice. Candidates are clipped to the bounds, and each ring is one list. At the first ring with a better candidate a simplex of that size opens from the best of them, and the poll starts over. A poll that finds nothing costs at most 20 candidates for each varied param (10 for a single one, which has its axis alone). `max_iterations` bounds the whole search: the iterations of every simplex and one for each candidate of a poll; one it cuts short is `MaxIterations`, and `Converged` is said only when the poll and the new simplex both ran whole.
- **Why the poll turns.** The optimum of a sizing lies on the edge of a constraint, and there a step along one param alone breaks the constraint or loses margin while a step along the edge gains. `size_rc` from 5 by 5 starts, log-spaced over the box, 400 iterations each (within 1 % of the best `bw_margin`, 0.2566):

  | Search | From the defaults | From `r = 1e5`, `c = 2e-10` | Starts that reach it | `Converged` elsewhere | Candidates, mean / most |
  | --- | --- | --- | --- | --- | --- |
  | simplex, restarted | 0.2566, 266 | -0.9975, 263 | 18 of 25 | 7 | 302 / 426 |
  | and a poll along the axes | 0.2566, 286 | -0.9975, 278 | 18 of 25 | 7 | 321 / 446 |
  | turned poll, no new simplex | 0.2566, 189 | 0.2566, 323 | 25 of 25 | 0 | 254 / 323 |
  | **turned poll, then a new simplex** | 0.2566, 306 | 0.2566, 440 | 25 of 25 | 0 | 372 / 440 |
  | penalty of weight 10 first | 0.2566, 405 | 0.2566, 406 | 25 of 25 | 0 | 439 / 554 |

  The third is the cheapest here, and is not taken: over 720 random problems of 2 to 4 params (a product under a budget, a ball, a half-space, a curved valley) it said `Converged` away from the optimum 36 times, 15 of them in 60 on the ball in 3 params, and the one taken 3 times. The penalty needs a weight in the unit of the author's margins: on the 360 of those problems it was tried on it reached 353 optima, and 336 or 330 with the same margins scaled by 1e-3 or 1e3.
- **A local optimum stays possible.** The search compares candidates and sees no slope, and its directions are dense only in the limit, so `Converged` is strong evidence and no proof. `OptimizeReport::at_bounds` names each param whose best value lies on a bound of its `where`, so a reader sees that the bound decides the answer; another start is the check.
- **The oracle** is `reference/nelder_mead.py`, the same search in Python on the two problems the tests run: `size_rc` ends at `r = 10000.40`, `c = 9.9996e-10` (4e-5 from the optimum) after 306 candidates; the yield search ends with a yield of 0.8575 against a closed form of 0.8664 (0.5 standard errors).
- `Optimize::run` checks the request (`P0010`: `method = "gradient"` first, by name; no `vary`, no objective, a param twice, a param that is not `f64`), reads the boxes and the start from the base design, and gives the search a `judge` that turns each candidate into a `BatchPoint` and runs the list through `BatchRunner` (the first simplex and a shrink run in parallel). A name of `objectives` or `constraints` that no `target` site of the design has (`DeclaredTargets`) is `E0801` before any candidate; one the first candidate that ran does not write is `E0801` then (**PARA REVISAO**). With `Objective::Yield`, the rank of a candidate is `(2, yield_share)` of `MonteCarlo::run` on `spec.with_values(candidate)`.
- With no feasible candidate at the end: `Failure::Infeasible`, naming the constraint with the most negative margin at the best candidate.

### Request keys (lane E)

```toml
[run.family]
analysis = "ac"
from = 1e3
to = 1e7
per_decade = 10
sweeps = [{ param = "r1.r", values = [1e3, 2e3, 4e3] }, { param = "c1.c", from = 1e-9, to = 1e-7, points = 3, scale = "log" }]

[run.yield]
analysis = "transient"
stop = 2e-6
mc = { draws = 1000, seed = 7, constraints = ["vout_margin"] }
vary = [{ param = "Resistor::r", dist = "normal", rel = 0.01, per = "instance" }]
jobs = 4

[run.size_rc]
analysis = "transient"
stop = 2e-6
optimize = { vary = ["r", "c"], objectives = ["bw_margin"], constraints = ["area_margin"], combine = "worst", method = "nelder-mead", max_iterations = 400 }
```

| Key | Type | Default | Flag |
| --- | --- | --- | --- |
| `sweeps` | array of tables: `param` and (`from`, `to`, `step`) or `values` or (`from`, `to`, `points`, `scale = "log"`) | none | `--sweeps <path>=<from>:<to>:<step>` or `--sweeps <path>=<v1>,<v2>,..`, repeatable; a flag list replaces the key |
| `mc` | table: `draws` (whole, at least 1), `seed` (whole, default 0), `constraints` (array of strings, default none) | none | `--mc draws=<n>,seed=<s>`: sets the entries it names, keeping the table's others |
| `vary` | array of tables: `param`, `dist` (`normal` or `uniform`), one of `rel`, `sigma`, or `lo` with `hi`; `per` (`instance` or `global`, only with `Module::param`, default `instance`) | none | `--vary <param>=<dist>,<key>=<value>,..`, repeatable; a flag list replaces the key |
| `optimize` | table: `vary`, `objectives`, `constraints`, `combine` (`worst` or `sum`), `method` (`nelder-mead` or `gradient`), `objective` (`targets` or `yield`), `max_iterations` (default 200 per varied param) | none | none (U2) |
| `jobs` | whole, at least 1 | one per core (U1); 1 for a design that places an `extern "cosim"` device | `--jobs <n>` |

- **One rule for a table flag**: the entries of the table as `key=value`, separated by commas. `--sweeps` keeps the spelling the spec approved.
- **A flag replaces its key**, except for a table-valued key with named entries (`mc`): there the flag sets the entries it names and keeps the table's others, `constraints` among them, so that no flag changes a yield in silence. A flag list (`sweeps`, `vary`) replaces the key.
- `mc` without `vary` is judged after the flags are merged, so `--vary` can complete a table's `mc`.
- `BatchKeys` (`src/request/batch_keys.rs`) reads the five keys from the run table (with spans) and from the flag texts (without), and types them into `Sweep`, `MonteCarlo`, `Optimize`. Every fault is a `P0010` at the key, as the other keys'.
- The five keys are read for every analysis (they are not in `ANALYSIS_KEYS`).
- `Batch::of` refuses the combinations: `optimize` with `sweeps`; `optimize` with `mc` unless `objective = "yield"`; `objective = "yield"` without `mc`; `mc` without `vary` and `vary` without `mc`; a `plot`, a `csv` or a `records` file with `mc` or `optimize` (they have no single table of the analysis: refused by name, not dropped). A sweep's table takes `csv` and `plot` as any table does.

### The command line (lane F)

`piperine run` and `piperine test` build the request as today, then ask `Batch::of`. For a batch they call `BatchCommand`, which builds the `CompiledDesign` (announcing `rustc` as today), runs the batch with a sink that prints, and prints the report. Numbers are `RenderNumber`'s text.

```text
$ piperine run family
run family: ac, top Rc, 3 points, 4 at once
Top.r1.r  freq   mag(Top.out)  phase(Top.out)
1000      1000   0.99999       -0.36
...
$ piperine run yield
run yield: transient, top Divider, 1000 draws, seed 7, 4 at once
draw  Top.r1.r  Top.r2.r  vout_margin  vout_window
0     1012.04   997.36    0.0073       pass
...
yield: 86.3 % (863 of 1000 draws)
$ piperine run size_rc
run size_rc: transient, top SizeRc, optimize 2 params
candidate 0: SizeRc.r = 2000, SizeRc.c = 2e-10 | bw_margin = -9.497345e-1, area_margin = 8.000000e-1 | feasible
...
best: SizeRc.r = 10000.4, SizeRc.c = 9.9996e-10 | bw_margin = 2.566371e-1, area_margin = 3.600000e-11
stopped: converged after 306 candidates
```

- A point that did not run prints one line where its rows would be: `point 2 (Top.r1.r = 4000): E0802: ...`.
- A candidate whose run wrote a margin that is not finite (`NaN` or an infinity) for an objective or a constraint failed (`Failure::MarginNotFinite`): `failed: the margin of `room` is NaN`; `test` of a search that has no other ends `FAIL <run> (the margin of `room` is NaN)` (**PARA REVISAO**).
- A candidate whose run failed says one line of the error the run alone gives: with a code, its first line, `failed: the transient analysis failed: Newton: E0505: ...`; with none, its innermost cause, `failed: Transient: exceeded the 150 step budget ...`.
- The last line counts every candidate tried, then those with no run: `stopped: max_iterations (8 iterations) after 18 candidates, 5 failed`, with `, <n> not simulated` for those a `where` refused. A search its iterations ended names them, since one iteration asks one candidate or more (**PARA REVISAO**).
- A search that would be `converged` is `flat` when every feasible candidate it tried, two or more, has the combined objective of the best as a margin is written: `stopped: flat (no feasible candidate changed the objective) after 110 candidates`. Margins a solver computed differ in their last bits where nothing changed, so they are compared as written (**PARA REVISAO**).
- Exit codes: 0 done; 1 when a point of a sweep failed in its analysis, when a Monte Carlo `test` has a draw with a failing `require`, a `fatal` or a failure, or when the batch returned a failure (`Infeasible`, `Cancelled`); 2 for a wrong command line. A point skipped by a `where` does not fail a sweep (SMO-02 AC 8).
- `piperine test` prints `PASS` or `FAIL` and the yield line for a Monte Carlo run; for a sweep it judges every point's verdict; for an optimization it judges the best candidate's.
- Ctrl-C is not handled here: the process ends as today. `CancelToken` is for a library host and for Python.

### Python (lane G)

```python
project = piperine.Project.open(".")
table = project.sweep("family", axes=[piperine.Axis.values("r1.r", [1e3, 2e3, 4e3])], jobs=4)   # Table
report = project.monte_carlo("yield", draws=1000, seed=7, vary={"Resistor::r": piperine.normal(rel=0.01, per="instance")}, jobs=4)
report.yield_share; report.draws[0].values; report.draws[0].targets; report.table()            # MonteCarloReport, Draw, Table
best = project.optimize("size_rc", vary=["r", "c"], objectives=["bw_margin"], constraints=["area_margin"])
best.best; best.margins; best.candidates; best.stopped                                            # OptimizeReport
```

- Each method takes the run's name, the batch arguments (each `None` leaves the run table's key), `jobs`, `on_point` (a callable `(index, values, outcome)`, the `BatchSink`) and the request keywords of `Session`.
- `piperine.Axis.linear`, `.values`, `.log`; `piperine.normal(rel=, sigma=, per=)`, `piperine.uniform(lo=, hi=, rel=, sigma=, per=)`.
- The call releases the GIL; `on_point` is called with it, on the calling thread, in index order. `KeyboardInterrupt` cancels the batch's token; when the native call returns `Failure::Cancelled` the facade raises `KeyboardInterrupt`. A token the caller cancels itself (`piperine.CancelToken`, passed as `cancel=`) raises `CancelledError`.
- New exceptions under `Failure`: `CancelledError`, `StructureError`, `InfeasibleError`.
- `host_surface.tsv`: every type of "The batch types" and of phase 0 bound to its Python member; `BatchSink`, `RunSink`, `BatchOptions`, `Unobserved`, `Unwatched`, `DesignStructure` are exceptions with their reason (a callable, keywords, internal).

### Fixtures (phase 1, T19)

All under `crates/piperine-api/tests/fixtures/`, each a bench with its sources, read by the api, the cli, the parity and the Python tests. A `target` and a `require` are written in a reaction `on at(1u)` of a `transient` to `2u` (`spec-closure` T402).

| File | Top | Params | What it writes |
| --- | --- | --- | --- |
| `batch_family.msl` | `Rc` | `r1.r = 1e3`, `c1.c = 1e-9`; a 1 V AC source | nothing; an `ac` run prints `out` |
| `batch_divider.msl` | `Divider` | two `Resistor` instances `r1`, `r2` of `r = 1e3 where r > 0.0`, a 1 V source | `target("vout_margin", 0.005 - abs(vout - 0.5))`, `require("vout_window", abs(vout - 0.5) < 0.005)`, with `vout` the node `out` read at `1u` |
| `batch_size_rc.msl` | `SizeRc` | `r: f64 = 2e3 where r >= 100.0 && r <= 1e5`, `c: f64 = 2e-10 where c >= 1e-12 && c <= 1e-8`, passed to an RC it places | `target("bw_margin", 2e4 * TAU * r * c - 1.0)`, `target("area_margin", 1.0 - (r / 2e4 + c / 2e-9))` |
| `batch_centre.msl` | `Centre` | `vth: f64 = 0.49 where vth >= 0.0 && vth <= 1.0`; an instance `cmp` with `offset: f64 = 0.0` | `require("trip_window", abs(vth + cmp.offset - 0.5) < 0.015)` |
| `batch_ladder.msl` | `Ladder` | `sections`, a structural param (the number of RC sections generated), `r: f64 = 1e3` | nothing; an `op` run prints `out` |

Two more, for the failure paths: `batch_stall.msl` (top `Stall`, `gain: f64 = -1.0`, `drive: f64 = 1.0`, one node with `I(out) <+ drive + gain * V(out) * V(out)`, `target("push", gain)`: the equation has a real root only for `gain < 0`, so a run at `gain >= 0` fails in the solver) and `batch_gap.msl` (top `Gap`, `x: f64 = 0.2 where x <= 0.4 || x >= 0.6`, `target("peak", 1.0 - (x - 0.7) * (x - 0.7))`: a `where` that is no box). `batch_size_rc.msl` also writes `target("spare_margin", -1.0)`. The fixtures land in phase 1 (T19), which builds and runs each alone, so the lanes write their tests against sources that are known to run.

`size_rc` in closed form: the search maximizes `r * c` under `r / 2e4 + c / 2e-9 <= 1`; the product of two terms with a fixed sum is largest when they are equal, so `r = 1e4`, `c = 1e-9`, `bw_margin = 2e4 * 2 pi * 1e-5 - 1 = 0.2566`.

---

## Oracles

| Result | Oracle | Tolerance |
| --- | --- | --- |
| A swept family | the rows of the same request run alone with `params` set to the point | none: bit for bit |
| `batch_family` at each `r1.r` | closed form `1 / sqrt(1 + (2 pi f r c)^2)`, `-atan(2 pi f r c)` | `ToleranceContract::AC_MAGNITUDE`, `AC_PHASE` |
| `ac_rc` at its own values | ngspice, by the existing twin (`parity::ac`); the family test adds no ngspice run | as today |
| Words, units, deviates | `reference/draws.py`, itself held to the published vectors of SplitMix64 and FNV-1a and to `statistics.NormalDist` | none: bit for bit, pinned as `f64::from_bits` |
| The divider's standard deviation and mean | closed form `sqrt(2) * 0.01 / 4` and `0.5`, with standard errors `sd / sqrt(2 (N - 1))` and `sd / sqrt(N)` | `ToleranceContract::STATISTICAL`: `STATISTICAL_STANDARD_ERRORS` of them |
| The divider's yield | closed form `erf(1 / sqrt(2) * 0.005 / 0.0035355)` = 0.8427, standard error `sqrt(p (1 - p) / N)` | the same |
| One thread against eight | the report with `jobs = 1` | none: equal |
| The optimum of `size_rc` | closed form `r = 1e4`, `c = 1e-9` | `ToleranceContract::OPTIMUM` (new, relative 1e-2; U3) |
| The yield search | the yield at the start (it must not be lower) and the closed form `erf(1.5 / sqrt(2))` = 0.8664 | `ToleranceContract::STATISTICAL` |
| The search itself | a quadratic bowl and a constrained bowl, in `search.rs`'s unit tests | exact convergence criterion: every coordinate within 1e-6 |
| Memory | `HeapCounter` | `300 * 1024` bytes for 300 more draws |

No ngspice run is added: ngspice has no Monte Carlo of its own comparable to a seeded host loop, and its `.step`-free reruns of `ac_rc` are the closed form. `ToleranceContract` gains one constant and loses none.

---

## Files both features touch

`host-analyses` is planned beside this feature; its design (`origin/plan-host-analyses`, `c166d138c`, "Shared with the sibling") was read on 2026-12-22 and the two agree on what follows. Each shared file has one owner task here; each edit is additive (a field, an arm, a row).

**Order** (agreed): this feature's phase 0, this feature's phase 1, `host-analyses` phase 1, then every lane of both at once. The three contract phases edit `session.rs`, the request module, `cli.rs` and the `main.rs` of the test targets, so they run one after the other. This feature's phase 2 lanes branch from the head that has all three.

**Where the two plans differ from that rule, and why it is safe.** `host-analyses` edits the request module, `cli.rs` and the Python key list in its phase 1 only. This feature edits them again in phase 2 (lane E: `RUN_KEYS` and the reader's hooks; lane F: the flag rows; lane G: `KEYS`), because a key that is listed before its reader exists would be accepted and ignored. No lane of `host-analyses` edits those files, so the two never meet there; the merge that comes second re-pins the count of `RUN_KEYS` (two tests) and of the Python `KEYS`.

**`RunOutcome`** is `host-analyses`'s (`src/outcome.rs`, its phase 1). This feature reads it in T22 only ("A point keeps its `RunOutcome`", above).

**Run keys in `docs/spec`**: one place, Appendix C's list of run keys (`docs/spec/appendix_c_implementation.md`, where the run keys are named today and where `host-analyses` adds `ports`, `z0`, `fourier`, `harmonics`). Part VIII says what the loops mean and cites that list; it does not repeat the names.

**`ToleranceContract`**: this feature alone edits `contract.rs` (T20).

| File | This feature's edit | Owner here | The sibling's likely edit |
| --- | --- | --- | --- |
| every file that names `ApiProject`, `ApiVerdict`, `ApiRecordField`, `ApiHeld`, `RecordSink` (about 110) | the rename, the borrowed sink | phase 0 | none: it starts on phase 0's result (its T9 edits `protocol/step.rs` after the lifetime lands) |
| `crates/piperine-api/src/request.rs` | four fields of `RunSpec` (T14); five names in `RUN_KEYS`, `Keys`, the pins of `RUN_KEYS.len()` (T35) | T14, T35 | keys of `sp`, `fourier`, `harmonics`; `RequestAnalysis::Sp`; the same pins |
| `crates/piperine-api/src/request/{run_table.rs,overrides.rs,rules.rs}` | four fields of `RequestOverrides` (T16); one match arm, one call in `spec()` (T35) | T16, T35 | arms, fields and a reader for its keys |
| `crates/piperine-api/src/session.rs` | the refusal of a batch request in `run` | T17 | `Session::outcome` |
| `crates/piperine-api/src/failure.rs` | three variants | phase 0 | none known |
| `crates/piperine-api/src/lib.rs` | `pub mod batch` and the re-exports | T13 | its re-exports |
| `crates/piperine-cli/src/cli.rs` | four `ArgumentRow`s and their overrides | T38 | its flags |
| `crates/piperine-cli/src/commands/{run.rs,test.rs}` | one branch each | T41 | printing of Fourier tables and operating-point variables |
| `crates/piperine-python/src/lib.rs`, `python/piperine/{__init__.py,project.py,_piperine.pyi,errors.py}`, `src/failure.rs` | registration, three methods, three exceptions | T11, T42, T43 | its names |
| `crates/piperine-python/tests/{host_surface.tsv,api_cases.tsv}` | rows appended | T11, T44 | rows appended |
| `tests/book/{host.rs,inventory.tsv}`, `docs/book/content.html` | one section, its rows | T49 | its sections |
| `docs/spec/part_viii_host.md`, `GAPS.md`, `ROADMAP.md`, `.specs/STATE.md` | the rows and texts of T47 and T48 | T47, T48 | its rows |
| `crates/piperine-api/tests/host/main.rs` and the other `main.rs` of test targets | `mod` lines | T18 | its `mod` lines |

---

## Changes to `docs/spec` and the Book

| Document | Change |
| --- | --- |
| `docs/spec/appendix_c_implementation.md`, the list of run keys | `sweeps`, `mc`, `vary`, `optimize`, `jobs`, one row each: the one place their names are written |
| `docs/spec/part_viii_host.md` §23, the table of session options | the last row names the loops and cites Appendix C's list |
| §23.1 rule 5 | "sets the values before elaboration" stays; a sentence says a value of a non-structural param is a `set` before the run, which rule 4 makes the same thing |
| §23.1, the sketch under the rules | `sim.mc({...})` becomes `project.monte_carlo(...)` |
| §23.2, the sketch | `pp.Optimize(sim, ...)` becomes `project.optimize(...)`; the comment "gradient-based" becomes "derivative-free; `method = "gradient"` with `gradients`" |
| §23.2 rule 5 | unchanged: the box and the `set` are how a host reads it |
| `.specs/STATE.md` MD-18 | amended: a simulation never recompiles for a value of a non-structural param; each distinct structure compiles once (Q2 (b)); a new MD records the batch engine's one rule and the generator |
| `GAPS.md` | H7 and L61 leave; H2 loses "more than one sweep axis"; a new row: `method = "gradient"` refused with `P0010`, owner `gradients` |
| `ROADMAP.md` | the row of this feature |
| Book, the host chapter (the section "A sweep you write yourself", `content.html` near line 5460) | after the hand-written sweep: the same sweep as a `sweeps` key with a second axis, a Monte Carlo run of the divider with its yield, the sizing of `size_rc`; each in Rust, Python and the command line, each a listing with a row of `inventory.tsv` |

No grammar changes and no error code is added: the feature raises `E0801`, `E0802` and `P0010`, and stops raising `E0803` for a swept structural param.

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| --- | --- | --- |
| A malformed batch key or flag | `P0010` at the key's span (none for a flag), before anything compiles | the fault, as for every key |
| An axis, a `vary` or an `optimize.vary` entry names no param | `E0801`, before any point runs | the path named |
| A point's value fails a `where` | the point is not simulated; `E0802` is the point's outcome | one line; the batch goes on |
| A point's analysis fails | the failure is the point's outcome | one line; the batch goes on; exit 1 for a sweep |
| A structure does not build | `Failure::Structure` for every point that has it | one line per point, the cause printed once |
| The columns of a point differ | `P0010` for that point | one line |
| A constraint or an objective is no target of the run | `E0801`, before any point where the design says its targets, else at the first point that ran | the batch ends |
| `method = "gradient"` | `P0010`, naming `gradients` | the batch does not start |
| No feasible candidate | `Failure::Infeasible` | the worst constraint and its margin |
| The token is cancelled | `Failure::Cancelled`, after the finished points were delivered | Python: `KeyboardInterrupt` or `CancelledError` |
| A worker panics | the panic is caught at the thread's join and becomes `Failure::Backend` naming the point | the batch ends |
| `Session::run` on a request with a batch key | `P0010`: "run it with `Batch::run`" | a batch key is never ignored |

---

## Risks & Concerns

| Concern | Location (file:line) | Impact | Mitigation |
| --- | --- | --- | --- |
| The solver's sink box is `'static`; a borrowed sink needs a lifetime through `Solver`, `Protocol`, `SinkDelivery`, `HostHooks` | `crates/piperine-solver/src/protocol/sink.rs:54`, `analyses/adapters.rs:608`, `protocol/transient.rs:187` | a wide but mechanical edit of the solver by a host feature; `spec-closure` phase 10 edits the same crate before | T2, alone in its lane, first; no behaviour change, so every solver target is its test. If it proves deeper than a lifetime, stop and ask: the fallback (keep `Rc<RefCell<..>>` inside and lend through a queue) would deliver records late and is not taken silently |
| `Compiled` may hold a type that is not `Sync` beyond the two raw types | `crates/piperine-transpile/src/compiled.rs:47` (`FusionPlan`, `DerivePlan`, `CacheEntry`, `DeriveExport`) | `CompiledDesign: Send + Sync` does not compile | T4 and T5 find it at once (a compile-time assertion); `Arc` for `Rc`, never a second `unsafe impl` outside `raw/` |
| `Failure` may not be `Send` (`Diagnostics` holds a `Box<Design>`; the POM has `Rc` in `pom/resolve/context.rs`) | `crates/piperine-api/src/failure.rs`, `crates/piperine-language/src/pom/resolve/context.rs` | a `PointOutcome` cannot cross a channel | T9 asserts it; builds happen on the coordinator, so a `Diagnostics` failure never needs to cross, and if `Design` is not `Send` the worker's channel carries a `Send` point failure (`Host`, `Backend`, `Solver`, `Cancelled`) and the assertion is on that type |
| Process-wide state in the solver ("initializes the process globals once", MD-06) | `crates/piperine-solver/src/analyses/solver.rs:3`, `context.rs:5` | two sessions on two threads disturb each other; results differ with `jobs` | T10 runs eight sessions at once and compares each bit for bit with the run alone; a global found is made per-instance in that task |
| `thread_local!` counters and `OnceLock` text caches | `crates/piperine-plan/src/derive.rs:14`, `crates/piperine-transpile/src/print/text.rs:43` | none for correctness (per thread, or immutable once set); a bench that reads the counter across threads would misread | named so a reviewer does not chase it |
| Each structure's library stays loaded for the life of the process | `crates/piperine-transpile/src/load.rs:39` (`&'static RawLibrary`) | a sweep over thousands of structures grows the process and the cache directory (`~/.cache/piperine`, bounded by `PIPERINE_CACHE_LIMIT`) | the count is printed before the first build; the tests set `PIPERINE_CACHE_DIR` under `/var/tmp` |
| `BodyParam::check`'s form changes in `spec-closure` phase 8b | `crates/piperine-ir/src/model/body.rs:150` | `WhereBox` reads no bound and a bounded search becomes unbounded | T31 is written against the tree of the day; a `where` it cannot read gives no bound, and the `set` still refuses every bad candidate, so a wrong box costs candidates, never a wrong result |
| `Module::param` matches instances by body name; a generic or aliased module has a derived body name | `VaryTargets::of` | an entry matches no instance, or too few | T28 matches the module's declared name through the IR's own reading of an instance's module, tests a generic and an alias, and refuses (`E0801`) an entry that matches nothing |
| Nelder-Mead stalls on a constraint boundary | `SimplexSearch` | a wrong optimum reported as converged | the poll along turned directions, then a new simplex; `reference/nelder_mead.py` shows 4e-5 on `size_rc` from its defaults, held to 1 % by SMO-14, and the optimum from each of 25 starts |
| `rustc` runs of several structures and `jobs` simulations at once | `DesignCache`, `BatchRunner` | memory of a build on top of `jobs` sessions (the laptop has 24 GB) | builds are serial and on the coordinator; while a build runs, the workers only finish what they hold |
| Tests written without a compiler in the parallel batch | every lane of phase 2 | names that do not match across lanes | the contract of phase 1 lands first with every signature of this file; the build lane (T50) owns the fixes |
| The fixtures are MSL written before the lanes | T19 | a fixture that does not elaborate blocks five lanes' tests | the fixtures land in phase 1, a build lane: T19 runs each alone and pins its values before any lane opens |
| The Book is written by Sonnet and reviewed by Opus | T49 | the user's rule is that Fable writes the Book | flagged for the user; the task is small (one section) and the user's Book review is the last gate before the merge |
| `RUN_KEYS.len()` is pinned in two tests and both features and `spec-closure` T407 change it | `crates/piperine-api/src/request.rs:430`, `:443` | a merge that compiles and fails | T35 re-pins to the count of the day plus five and says so |

---

## Tech Decisions (only non-obvious ones)

| Decision | Choice | Rationale |
| --- | --- | --- |
| One engine | sweeps, draws and candidates are all points of `BatchRunner` | one rule over three special cases; structural params, threads, memory and cancel are written once |
| Builds on the coordinator, runs on workers | serial builds, parallel runs | one `rustc` at a time bounds memory; a build failure never crosses a thread |
| The draw's key is the param's path | `word(seed, draw, path)` | a draw is independent of threads, of the order of `vary` and of the other params; no shared state |
| One word per value, by inverse CDF | AS241, not Box-Muller | one word gives one value for both distributions; the deviate is monotone in the word, so a wider spread moves each draw outward and never reshuffles them |
| Feasibility as an order, not a penalty weight | classes 0, 1, 2 | Nelder-Mead compares; a weight would need tuning per design |
| A session per point | no circuit reused across points | holds for every analysis; a session runs once (host document A3) until `host-iii` |
| `Session` stays not `Send` | workers own their sessions | the `Rc` tables of `AnalysisContext` are the solver's; changing them is `host-iii`'s need, not a batch's |
| `row` and `progress` are not in `RunSink` yet | added by `host-iii` | a method nothing calls would be a silent no-op (code rule 2) |
| Three failure variants, no new code | `Cancelled`, `Structure`, `Infeasible` | the Python host maps a failure by its variant (MD-88), never by its text |
| The oracle scripts are in the feature folder | `reference/draws.py`, `reference/nelder_mead.py` | the pinned numbers have a source a reviewer can run; nothing in the build reads them |

A project-level decision to record when the feature closes (the next free MD): **a host loop is a list of points over one request; a point's value is written only by a `set` before the run or by a build of its structure; a random value is a function of the seed, the point's index and the param's path.**
