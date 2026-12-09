# Host Improvements Design

**Spec**: `.specs/features/host-improvements/spec.md`
**Status**: Draft. Specified + Designed 2026-12-10; tasks pending (written before execution).

Read against `feature/digital-performance-refine` at `f7aed7c08`. `interpreter-removal` and `front-end-scaling` change the API before this feature runs: every signature here is re-read when the tasks are written. Signatures are the contract of this design; module paths are where the code lives today.

`CLAUDE.md` binds the code: no free functions, no macros, full-word names, doc comments on every item, fail loud, no `unwrap` on user-input paths. Every type below owns its methods.

---

## Architecture Overview

Three layers stay as they are: the library (`piperine-api`), and two shells over it (`piperine-cli`, `piperine-python`). The library changes shape in four places.

1. **Compile is split from run.** `CompiledDesign` holds what a build produces and is shared. `Session` holds one circuit bound on it.
2. **The session is a state machine.** Only `run_until` advances it. Every action is taken while it is stopped.
3. **Observation is a borrowed, read-only sink.** `RunSink` gets rows, records and progress and never the session.
4. **Batches, gradients and live defaults are library types.** A run key or a flag only fills them.

```mermaid
flowchart LR
    P[Project] -->|request| S[RunSpec]
    S -->|CompiledDesign::build, once| C[CompiledDesign<br/>Send + Sync]
    C -->|session, cheap| X[Session<br/>Send]
    C --> B[Sweep / MonteCarlo / Optimize]
    B -->|one session per point, per thread| X
    X -->|run_until| T[Stop]
    X -->|row, record, progress| K[RunSink<br/>read-only]
    X -->|after a run| O[RunOutcome]
    B -->|point| BK[BatchSink]
```

**Where the rules run.** Every rule that changes what a host sees (a state refusal, a wait, a verdict, a yield, a gradient, a tracked default) runs in `piperine-api`, reached by `cargo test -p piperine-api`. The command line formats and the Python facade reshapes; neither decides.

### Approaches considered

| Point | Chosen | Rejected | Why |
| ----- | ------ | -------- | --- |
| Session state | A runtime enum (Q1 (a)) | Typestate `Session<Ready>`; a borrowed `LiveRun<'s>` | Typestate does not cross PyO3; a borrowed run fights the borrowed sink |
| Suspending a transient | The owner keeps the live transient loop in the session and returns from it | Ending the transient at the wait and re-entering it (HYG-04) | A wait fires at `(t, n)`, inside a time point; re-entry starts from a recorded step, which is a time point. Re-entry stays unused by the host |
| Fused nets the host reaches | Named in the request, excluded per member (AFK-1, AFK-6) | Unfusing the whole domain at open; reading the unit's private copy | The first loses the domain's speed; the second cannot serve a write or a change-wait (V22, V23) |
| Event-path gradients | Whole-run finite differences now (Q18 (c)) | Sensitivity lanes in the ABI now | The ABI became a specification of record at 1.0 two days ago |

---

## Code Reuse Analysis

### Existing components to leverage

| Component | Location | How it is used |
| --------- | -------- | -------------- |
| `Session::open` pipeline (elaborate, resolve params before compiling, probes, fusion decision, netlist, compile, bind) | `piperine-api/src/session.rs`, `session/run.rs` | Split at the bind: everything before it becomes `CompiledDesign::build`, the bind becomes `CompiledDesign::session` |
| `Compiled`, `Loaded`, the hash cache | `piperine-transpile/src/{compiled,load,cache}.rs` | Held by `CompiledDesign`; already `&'static` modules and one mapping per distinct design |
| Host actions (`HostAction::{Drive, Set}`, `schedule_write`, `schedule_set`) | `piperine-api/src/session/host.rs`, `session/transient.rs` | The body of `set` and `drive`; `HostValue` and `At` replace the method suffixes |
| `Params`, `Derive`, `DerivePlan`, `Changed` (a `set` recomputes derived params and undoes on a refusal, MD-69) | `piperine-api/src/params.rs`, `piperine-plan/src/derive.rs` | Unchanged for `set`; live defaults add `DeriveBinding`s for tracking defaults |
| The protocol's host waiter (`Waiter`, `HostContext`, `on_event`) | `piperine-solver/src/protocol/transient/host.rs` | The internal trigger of a wait. It stays private to the owner: the library arms one waiter per wait and suspends; no host closure reaches it |
| Crossing location | `piperine-analog-solver/src/crossing.rs` | `Wait::Cross`, located as `cross` is |
| `host_commit` on the digital side | `piperine-solver/src/analyses/adapters.rs:352`, `protocol/sides.rs:430` | Where a `force` overlay enters an instant |
| `FusionExclusion`, `FusionCandidates` | `piperine-plan/src/fusion/exclusion.rs` | A new variant `HostReach(String)`, judged where `UnwrittenCarrier` is |
| `Recorder`, `table_file`, `record_file`, `SinkInterest` | `piperine-api/src/{recorder,table_file,record_file}.rs` | The library sinks behind `RunSink::row` and the two files |
| `Verdict` (today `ApiVerdict`) | `piperine-api/src/verdict.rs` | Implements `RunSink`; judges each draw of a batch |
| The solver's `sp`, `sensitivity`, `adjoint`, `finite_difference_sensitivity`, `pss` | `piperine-solver/src/analyses/` | `sp` reached by the new analysis; `adjoint` and `sensitivity` behind `op`/`dc` gradients; the finite-difference module is the pattern for the event path |
| `KeyParams`, `classify_folded_param_keys`, `default_at` | `piperine-language/src/elaboration/structure/{structural,body}.rs` | Where a default's read stops making a param a key (live defaults) |
| `host_surface.tsv`, `api_cases.tsv` and their tests | `piperine-python/tests/` | The parity gate, extended in every merge |

### Integration points

| System | Integration |
| ------ | ----------- |
| `piperine-solver` owner protocol | A resumable transient loop: `Protocol::transient` returns at a host stop with its loop state kept; a force overlay; a cancel check between accepted steps |
| `piperine-digital-solver` | An override layer on a net's resolved value, with the drives updating underneath |
| `piperine-solver` bind | One switchable potential source per forceable node |
| `piperine-plan` | `FusionExclusion::HostReach`; `DerivePlan` entries for tracking defaults; a `VAR` watch per named `let` of `analog` |
| `piperine-transpile` | Generated derivatives of record fields and event expressions (gradients); the operating-point variable watches |
| `piperine-language` elaboration | Key-param classification without defaults; the default's expression kept in the IR |

The dependency arrows hold: the sub-solvers still depend only on `piperine-abi`; `piperine-api` stays the one crate that knows them all.

---

## Types and signatures

### Names (merge 1)

```rust
pub use project::{Checked, Project};          // was ApiProject
pub use verdict::Verdict;                     // was ApiVerdict
pub use record::{Record, RecordField};        // was ApiRecordField
pub(crate) use held::Held;                    // was ApiHeld; private by Q22
```

`Held` is internal to the analysis runners (`host_surface.tsv` says so today): it takes the short name and becomes crate-private in the same step (Q21 with Q22).

### `CompiledDesign`

```rust
/// A design checked, elaborated, planned, compiled and loaded once. Shared between sessions and threads.
#[derive(Clone)]
pub struct CompiledDesign { /* Arc<CompiledInner> */ }

impl CompiledDesign {
    pub fn build(project: &Project, spec: &RunSpec, settings: &Settings) -> Result<CompiledDesign, Failure>;
    pub fn build_announced(project: &Project, spec: &RunSpec, settings: &Settings,
                           compiling: &mut dyn FnMut(&str)) -> Result<CompiledDesign, Failure>;
    pub fn session(&self, spec: &RunSpec) -> Result<Session, Failure>;
    pub fn metadata(&self) -> Metadata;
    pub fn top(&self) -> &str;
    pub fn backend(&self) -> Backend;
    pub fn built(&self) -> Built;                // was SessionBuilt
    pub fn structure(&self) -> &StructureKey;    // what `session` compares a spec against
}
```

`CompiledInner` holds the `Arc<Ir>`, the body plans, the `FusionPlan`, the `DerivePlan`, the `Compiled` library (or the interpreter's supplier while it exists), the design for diagnostics, and the `StructureKey`: bench, top, backend, structural param values, `reach`, fusion choice.

`Session::open(project, spec, settings)` stays as `CompiledDesign::build(..)?.session(spec)`. `Session::describe` becomes `CompiledDesign::metadata` on a build that compiles only when a requested param derives children, as `describe` does today.

### `SessionState`, `Instant`

```rust
pub struct Instant { pub time: f64, pub microstep: u32 }
pub enum SessionState { Ready, Running, Suspended(Instant), Finished(Instant), Failed }
```

`Running` is observable only from another thread's point of view and from a Python sink; a Rust host on the session's thread never reads it.

### Actions

```rust
pub enum At { Start, Now, Time(f64) }
pub enum HostValue { Real(f64), Integer(i128), Bool(bool), Text(String), Pattern(String) }

impl Session {
    pub fn state(&self) -> SessionState;
    pub fn set(&mut self, path: &str, value: HostValue, at: At) -> Result<(), Failure>;      // set_at + set_text
    pub fn drive(&mut self, port: &str, value: HostValue, at: At) -> Result<(), Failure>;    // drive + drive_pattern + source_at
    pub fn source(&mut self, port: &str, source: NodeSource) -> Result<(), Failure>;         // unchanged
    pub fn subscribe(&mut self, streams: &[&str]) -> Result<(), Failure>;                    // unchanged; Ready only
    // merge 2
    pub fn forceable(&mut self, node: &str) -> Result<(), Failure>;                          // Ready only
    pub fn force(&mut self, path: &str, value: HostValue, at: At) -> Result<(), Failure>;
    pub fn release(&mut self, path: &str, at: At) -> Result<(), Failure>;
    pub fn read(&self, path: &str) -> Result<TableCell, Failure>;
    // merge 6
    pub fn unset(&mut self, path: &str, at: At) -> Result<(), Failure>;
}
```

`HostValue` replaces `ParamValue` in the public surface. `Text` is an enum variant name, an `Option`'s text, or an exact number written as text (what `ParamText` reads today). `Pattern` is a `Logic<N>` pattern. `ParamText` and `LeafInput` become crate-private: they are how `set` reads a `Text`.

`At::Now` resolves by state: `Ready` to `Start`; `Suspended(t, n)` to `(t, n + 1)`; `Finished` to a commit collected at the last instant (§23.1 rule 11).

### Running, waiting, stopping (merge 1 for `run` and `RunSink`; merge 2 for the rest)

```rust
pub enum Wait {
    Change(String), Rise(String), Fall(String),
    Equals(String, HostValue),
    Record(String),
    Time(f64),
    Cross { probe: String, level: f64, direction: Direction },
}
pub enum Direction { Rising, Falling, Either }

pub struct Stop { pub at: Instant, pub reason: StopReason }
pub enum StopReason {
    Wait { index: usize, record: Option<Record> },   // Suspended
    StopTime,                                        // the stop given to this call; Suspended
    RunEnd,                                          // the run's own stop; Finished
    Finish { record: Record },                       // a `finish` record; Finished, not continuable
    Cancelled,                                       // Suspended, resumable
}

pub trait RunSink {
    fn row(&mut self, _row: &[TableCell]) {}
    fn record(&mut self, _record: &Record) {}
    fn progress(&mut self, _progress: &Progress) {}
    fn interest(&self) -> SinkInterest { SinkInterest::Everything }   // MD-91: a sink states what it reads
}
pub struct Progress { pub at: Instant, pub stop: f64, pub steps: u64 }

#[derive(Clone, Default)]
pub struct CancelToken { /* Arc<AtomicBool> */ }
impl CancelToken { pub fn new() -> CancelToken; pub fn cancel(&self); pub fn reset(&self); pub fn is_cancelled(&self) -> bool; }

impl Session {
    pub fn run(&mut self, sink: &mut dyn RunSink) -> Result<Table, Failure>;
    pub fn run_until(&mut self, waits: &[Wait], stop: Option<f64>, sink: &mut dyn RunSink) -> Result<Stop, Failure>;
    pub fn continue_to(&mut self, stop: f64) -> Result<(), Failure>;
    pub fn analyze_here(&mut self, analysis: RequestAnalysis, sink: &mut dyn RunSink) -> Result<Table, Failure>;
    pub fn table(&self) -> &Table;          // the rows so far
    pub fn outcome(&self) -> &RunOutcome;
    pub fn metadata(&self) -> Metadata;
}
```

`StopReason` splits the document's `StopTime` in two (`StopTime`, `RunEnd`) and names the `finish` end `Finish`, so the next state is readable from the reason. `run` is `run_until(&[], None, sink)` repeated until the session is `Finished`, then a clone of `table()`; a `Cancelled` stop inside `run` returns `Failure::Cancelled` and leaves the session `Suspended`.

`CancelToken` travels in `RequestOptions::cancel` (a host-only field: no key, no flag) and in `BatchOptions::cancel`. `NullSink` is a unit type that implements `RunSink` for a host that observes nothing.

### `RunOutcome`

```rust
pub struct RunOutcome {
    pub noise: Option<NoiseReport>,
    pub statistics: Option<TransientStatistics>,
    pub timing: Option<RunTiming>,
    pub fusion: FusionRunReport,
    pub table_file_rows: Option<u64>,
    pub fourier: Vec<FourierTable>,        // merge 3
    pub gradients: Option<Gradients>,      // merge 5
}
```

`Session::plot` stays a method: a plot is a view of the table, not a result of the run.

### Analyses (merge 3)

```rust
pub enum RequestAnalysis { /* the nine of today */
    Sp { ports: Vec<String>, z0: Vec<f64>, from: f64, to: f64, grid: RequestGrid },
}
pub struct FourierRequest { pub fundamental: f64, pub harmonics: u32 }      // default 9
pub struct Fourier;
impl Fourier { pub fn of(table: &Table, signal: &str, request: &FourierRequest) -> Result<FourierTable, Failure>; }
pub struct FourierTable { pub signal: String, pub harmonics: Vec<Harmonic>,
                          pub thd: Option<f64>, pub hd2: Option<f64>, pub hd3: Option<f64> }
pub struct Harmonic { pub index: u32, pub frequency: f64, pub magnitude: f64, pub phase: f64,
                      pub normalized_magnitude: Option<f64>, pub normalized_phase: Option<f64> }
pub struct OperatingPointVariableInfo { pub path: String, pub value_type: String }
// Metadata gains `operating_point_variables`; RunSpec gains `fourier`; RequestOptions gains `dt_min`, `ttol`.
```

`Option` on the normalized and distortion fields is the absent cell of spec HIM-28 AC 8. An operating-point variable is a probe kind inside the crate (`Probe` is private by Q22); a host names it in `print` and reads it as a column.

### Batches (merge 4)

```rust
pub struct Sweep { pub axes: Vec<SweepAxis> }                    // outermost first
pub enum SweepAxis {
    Linear { param: String, from: f64, to: f64, step: f64 },
    Values { param: String, values: Vec<HostValue> },
    Log { param: String, from: f64, to: f64, points: u32 },
}
pub struct MonteCarlo { pub draws: u32, pub seed: u64, pub vary: Vec<Vary> }
pub struct Vary { pub param: String, pub distribution: Distribution, pub per: DrawScope }
pub enum Distribution { Normal { spread: Spread }, Uniform { lo: f64, hi: f64 }, UniformAround { spread: Spread } }
pub enum Spread { Absolute(f64), Relative(f64) }
pub enum DrawScope { Instance, Global }
pub struct Optimize { pub vary: Vec<String>, pub objectives: Vec<String>, pub constraints: Vec<String>,
                      pub combine: Combine, pub method: Method, pub objective: Objective, pub max_iterations: u32 }
pub enum Combine { WorstMargin, Sum }
pub enum Method { NelderMead, Gradient }
pub enum Objective { Targets, Yield(MonteCarlo) }

pub struct BatchOptions { pub jobs: Option<usize>, pub cancel: Option<CancelToken> }
pub trait BatchSink { fn point(&mut self, _point: &BatchPoint<'_>) {} }
pub struct BatchPoint<'a> { pub index: u32, pub values: &'a [(String, HostValue)], pub outcome: &'a Result<PointResult, Failure> }
pub struct PointResult { pub table: Table, pub targets: Vec<(String, f64)>, pub requires: Vec<(String, CheckVerdict)> }
pub enum CheckVerdict { Pass, Fail }

impl Sweep      { pub fn run(&self, project: &Project, spec: &RunSpec, settings: &Settings, options: &BatchOptions, sink: &mut dyn BatchSink) -> Result<Table, Failure>; }
impl MonteCarlo { pub fn run(&self, project: &Project, spec: &RunSpec, settings: &Settings, options: &BatchOptions, sink: &mut dyn BatchSink) -> Result<MonteCarloReport, Failure>; }
impl Optimize   { pub fn run(&self, project: &Project, spec: &RunSpec, settings: &Settings, options: &BatchOptions, sink: &mut dyn BatchSink) -> Result<OptimizeReport, Failure>; }

pub struct MonteCarloReport { pub draws: Vec<DrawOutcome>, pub yield_share: f64 }
pub struct DrawOutcome { pub index: u32, pub values: Vec<(String, f64)>, pub result: Result<DrawResult, Failure> }
pub struct DrawResult { pub targets: Vec<(String, f64)>, pub requires: Vec<(String, CheckVerdict)> }
pub struct OptimizeReport { pub best: Vec<(String, f64)>, pub margins: Vec<(String, f64)>, pub candidates: u32, pub stopped: OptimizeStop }
pub enum OptimizeStop { Converged, MaxIterations, NoProgress }
```

Two departures from the document's sketch, both forced. `run` takes the `Project` and `Settings`, not one `&CompiledDesign`: Q15 gives a batch one compiled design per distinct structure, so the batch owns the builds (`DesignCache`, below). A batch whose axes are all non-structural builds once. `CheckVerdict` has no `Unknown`: §23.2 rule 3.

### Gradients (merge 5)

```rust
pub enum GradientAvailability { Available, None(NoGradientReason) }
pub enum NoGradientReason { Selects, DiscreteOnly, Structural, NotFloat, Excluded }
// ParamInfo gains `gradient: GradientAvailability`; RunSpec gains `gradients`, `exclude_gradients`.

pub struct Gradients { pub entries: Vec<GradientEntry>, pub signal_columns: Vec<String> }
pub struct GradientEntry { pub stream: String, pub instance: String, pub time: f64,
                           pub field: String, pub param: String, pub value: Result<f64, NoGradient> }
pub enum NoGradient {
    Grazing { cross: String, time: f64 },     // E0807
    EventAppears { event: String },           // E0808
    Absent,                                   // the field has no value in this record
}
impl NoGradient { pub fn code(&self) -> Option<Code>; }
```

### Live defaults (merge 6)

```rust
pub enum ParamBinding { Literal, Tracking { reads: Vec<String> }, Pinned }
// ParamInfo gains `binding: ParamBinding`; Session gains `unset` (above).
```

### Failures and codes (merge 1, extended per merge)

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Code(&'static str);
impl Code { pub const E0801: Code = Code("E0801"); /* one constant per host code */
            pub fn text(&self) -> &'static str; pub fn all() -> &'static [Code]; }

pub enum Failure { /* the eight of today, `Host { code: Code, .. }` */
    Cancelled { finished: u32 },      // merge 2 for a session's no-time analysis; merge 4 for a batch
}
impl Failure { pub fn code(&self) -> Option<Code>; pub fn stage(&self) -> &'static str; }
```

### The key table (merge 1)

```rust
pub struct RequestKey { pub name: &'static str, pub kind: KeyKind, pub analyses: KeyAnalyses,
                        pub flag: Option<&'static str>, pub manifest: bool, pub keyword: Option<&'static str> }
pub enum KeyKind { Real, Integer, Text, Path, Flag, RealList, TextList, Assignments, Table }
impl RequestKey { pub fn all() -> &'static [RequestKey]; pub fn named(name: &str) -> Option<&'static RequestKey>; }
```

One `static` table. `RunSpec::read`, `RunSpec::from_flags`, the `clap` builder of `piperine run` and the extension's exported keyword list all walk it. A key of kind `Table` has no flag by rule, which is why `optimize` has none (AFK-4); `sweeps`, `mc` and `vary` are `Assignments` and get one. The table is data, not a macro.

### `piperine::advanced` (merge 1)

```rust
pub mod advanced {
    pub trait SessionInternals { fn circuit(&mut self) -> Option<&mut CircuitInstance>; fn ir(&self) -> &Ir; }
    impl SessionInternals for Session { .. }
}
```

Documented as unstable. `circuit` returns `None` once a run has started, as today.

---

## The Python mirror

MD-88: Rust is the contract; Python changes only the shape. Each row is a `host_surface.tsv` entry in the same merge as its Rust item.

| Rust | Python | Kind | Merge |
| ---- | ------ | ---- | ----- |
| `Project`, `Verdict`, `RecordField` | `Project`, `Verdict`, native field values | bound (names already match) | 1 |
| `CompiledDesign::build`, `::session` | `Project.build(run=None, **keys) -> CompiledDesign`, `CompiledDesign.session(**keys)` | bound | 1 |
| `Session::open` | `Session(path, run=None, **keys)`, `Project.session(..)` | bound, as today | 1 |
| `SessionState`, `Instant` | `Session.state` (`SessionState` dataclass: `kind`, `at`), `Instant(time, microstep)` | bound | 1 |
| `At` | `At.START`, `At.NOW`, `At.time(t)` | bound | 1 |
| `HostValue` | `bool`, `int`, `float`, `str`; a `str` given to a `Logic<N>` target is a pattern | exception: native values | 1 |
| `Session::set`, `drive` | `set(path, value, at=At.START)`, `drive(port, value, at=At.START)` | bound | 1 |
| `RunSink` | any object with `row`, `record` or `progress`; `Session.records` stays the built-in snapshot | bound as a protocol (`typing.Protocol`) | 1 |
| `Session::run` | `run(sink=None) -> Table` | bound | 1 |
| `RunOutcome` | `Session.outcome` (frozen dataclass) | bound | 1 |
| `Code`, `Failure::code` | `Failure.code` (`str`), `piperine.codes` | bound | 1 |
| `RequestKey::all` | `piperine.REQUEST_KEYS` (read from the extension) | bound | 1 |
| `piperine::advanced` | none | exception: Rust internals | 1 |
| `Wait`, `Direction` | `Wait.change/rise/fall/equals/record/time/cross(.., direction="either")` | bound | 2 |
| `Stop`, `StopReason` | `Stop(at, reason, index, record)`, `reason` a `str` enum | bound | 2 |
| `run_until`, `read`, `forceable`, `force`, `release`, `continue_to`, `analyze_here` | same names; `force`/`release` default `at=At.NOW`; `analyze_here(analysis, **keys)` | bound | 2 |
| none | `Session.iterate(waits, stop=None)` generator | python-layer over `run_until` | 2 |
| `CancelToken` | `KeyboardInterrupt` cancels it; `Session.cancel()` from another thread | bound | 2 |
| `RequestOptions::reach` | keyword `reach=[..]` | bound | 2 |
| `RequestAnalysis::Sp`, `FourierRequest` | keywords `analysis="sp"`, `ports`, `z0`, `fourier`, `harmonics` | exception: a keyword, not a class (as today) | 3 |
| `Fourier::of`, `FourierTable`, `Harmonic` | `piperine.Fourier.of(table, signal, fundamental, harmonics=9)`, dataclasses | bound | 3 |
| `Sweep`, `SweepAxis` | `Project.sweep(run, axes=[Axis.linear/values/log(..)], jobs=None) -> Table` | bound | 4 |
| `MonteCarlo`, `Vary`, `Distribution` | `Project.monte_carlo(run, draws, seed, vary={path: normal(rel=..)/uniform(lo, hi)}, jobs=None)` | bound | 4 |
| `Optimize` | `Project.optimize(run, vary, objectives, constraints, combine="worst", method="nelder-mead")` | bound | 4 |
| `BatchSink` | `on_point=` callable or object with `point` | bound as a protocol | 4 |
| `Gradients`, `GradientEntry`, `NoGradient` | `outcome.gradients` (iterable of entries; `value` a `float` or `piperine.NoGradient`) | bound | 5 |
| `ParamBinding`, `Session::unset` | `ParamInfo.binding`, `unset(path, at=At.NOW)` | bound | 6 |
| none | `run_until_async`, `iterate_async` | python-layer | 7 |

A new kind, `python-layer`, joins `bound` and `exception` in `host_surface.tsv`: a pure-Python member that wraps a bound one and adds no capability. The surface test requires each such row to name the member it wraps. This keeps MD-88's rule (no Python-only capability) checkable.

The Python session keeps its worker thread: the native session lives there, the GIL is released for each native call, and one native operation runs at a time. A sink's methods are called with the GIL re-acquired; while they run the session is marked `Running`, so a call back into the session raises `HostError` (`P0012`), which is the runtime form of Q2's rule where Rust has the type-level form.

---

## The `SessionState` machine

```mermaid
stateDiagram-v2
    [*] --> Ready: CompiledDesign::session
    Ready --> Running: run_until / run
    Suspended --> Running: run_until
    Running --> Suspended: Stop Wait, StopTime, Cancelled
    Running --> Finished: Stop RunEnd, Finish
    Running --> Failed: the analysis fails
    Running --> Ready: no-time analysis cancelled
    Finished --> Suspended: continue_to(t2)
    Finished --> Finished: analyze_here
    Failed --> [*]
    Finished --> [*]
```

| State | Stopped | Accepts | Refuses |
| ----- | ------- | ------- | ------- |
| `Ready` | yes | `set`, `drive`, `force`, `release`, `source`, `forceable`, `subscribe`, `read` (initial values of carriers), `run_until`, `run` | `continue_to`, `analyze_here` (`P0012`); `read` of a node (`P0012`) |
| `Running` | no | nothing from the host; the solver calls the `RunSink` | everything, by type in Rust, by `P0012` in Python |
| `Suspended(t, n)` | yes | `read`, `set`, `drive`, `force`, `release`, `unset` at `At::Now` or a later time, `run_until`, `run` | `subscribe` (`E0805`), `forceable`, `source`, `analyze_here` (`P0012`); `At::Start` (`E0806`) |
| `Finished(t, n)` | yes | `read`, actions collected at the last instant, `continue_to`, `analyze_here`, `table`, `outcome` | `run_until` and `run` without `continue_to` first (`P0012`); `continue_to` after a `Finish` stop (`P0012`) |
| `Failed` | terminal | `state`, `metadata`, `table`, `outcome` | everything that runs or acts (`P0012` naming the kept failure) |

`continue_to` moves a `Finished` session to `Suspended` at the same instant with a later stop; it runs nothing. One guard type, `StateGuard`, owns every refusal: each public method asks it `allows(operation, state)` and gets the `P0012` failure with the operation, the state and the way out. The table above is its data.

What the session holds per state: `Ready` holds the bound circuit and the scheduled actions. From the first `run_until` of a transient it holds a `LiveTransient`: the owner protocol's loop state (time, tick, queue, analog history, step controller), kept across returns. A no-time analysis holds nothing live: it runs whole inside one `run_until`.

**Suspending.** The protocol's transient loop gains a stop condition checked at two places: after an instant's microstep settles (a carrier wait, a record wait: the stop is at `(t, n)`), and between accepted steps (a time wait, the call's stop, the cancel token). On a stop it returns to the session with its loop state intact; the next `run_until` re-enters the same loop. Nothing is re-solved, so HIM-14 AC 3 holds by construction: the instants are the instants of the uninterrupted run. A `Wait::Time` and a `Wait::Cross` each add a time point, which the spec allows (§23.1 rule 2).

**Waits.** Each wait compiles to an owner-side watcher: `Change`, `Rise`, `Fall` and `Equals` watch a net's committed value; `Record` watches a stream; `Time` schedules a time point; `Cross` arms a crossing on a probe with the run's `ttol`. The watchers are data the library builds. No host closure exists in the surface, so no host code enters an instant.

**`analyze_here`.** The session checkpoints the live transient (the engine's checkpoint and the analog state), runs the analysis from the final solution, and restores the checkpoint. `analysis(Static)` stays false for it (G.33). The restore is why a continuation is the same with or without it (G.34).

---

## `RunSink`, `CancelToken` and `Stop`

The sink is borrowed for one call and holds no session. The compiler enforces Q2 for a Rust host: while `run_until` holds `&mut self`, the sink, a different object, cannot reach the session.

Today's `Rc<RefCell<dyn RecordSink>>` exists because the solver keeps the sink for the whole run (`adapters.rs:601`). With a borrowed sink the owner holds an internal `SinkRelay` for the session's lifetime; each `run_until` lends the relay a pointer to the host's sink for the duration of the call, through a scoped guard that clears it on return, panic included. The relay is the only `unsafe`-free seam needed if it stores `Option<&mut dyn RunSink>` behind a lifetime tied to the call: the live transient is parameterised by the call's lifetime at the point of re-entry, not stored with it. The tasks pick the exact form; the constraint is no `Rc`, no `unsafe` outside the three ABI files, and `Session: Send`.

Row streaming reuses the recorder: a row is handed to `RunSink::row` when the recorder closes it, the same moment `table_file` writes it today. `table_file` and `record_file` become two library sinks composed in front of the host's (`TeeSink`). The session keeps collecting the `Table` unless `table_file` is set, as today.

`CancelToken` is an `Arc<AtomicBool>`. The owner reads it between accepted steps, with `Ordering::Relaxed`: one load per step. In a session it yields `StopReason::Cancelled` and `Suspended`; the host resets the token and calls `run_until` to resume. In a no-time analysis the runner reads it between points, restores what the sweep changed, and returns `Failure::Cancelled` with the session back in `Ready` (AFK-7). In a batch each worker's session carries the batch's token; the batch returns `Failure::Cancelled { finished }`.

`Progress` is simulated time and a step count. No fraction: a transient with events and an optimization have no known end (Q11).

---

## `CompiledDesign` sharing

Fact F1 of the spec: the ABI allows calls on different instances on different threads, forbids mutable global state in a library, and the types that hold a loaded library are already `Send + Sync` or made of such parts. The design adds the assertion the code lacks:

```rust
struct ThreadContract;
impl ThreadContract {
    const fn shared<T: Send + Sync>() {}
    const fn moved<T: Send>() {}
    const HOLDS: () = { Self::shared::<CompiledDesign>(); Self::moved::<Session>(); };
}
```

To make `Session: Send`, these `Rc`s go (all named by F1): `Settled`, the sink, the waiters and the observer in `piperine-solver/src/analyses/adapters.rs`; the two override maps of `Tolerances` (`Arc`); `step_stamps` and the recorder's `Tap` in `piperine-api`. None is shared across threads afterwards; `Send` only needs them not to be `Rc`.

A batch never moves a session between threads: each worker thread calls `design.session(spec)` itself. `Session: Send` is for a host that hands a session to another thread, as the Python worker does.

`DesignCache` is the batch's map from `StructureKey` to `CompiledDesign`. A point computes its key from its structural values; a miss builds, under a lock per key so two workers never compile the same structure twice. The transpile cache underneath already keys by hash, so a structure seen in an earlier process costs a load, not a `rustc`.

Unloading: `Loaded` leaks one mapping per distinct design (ABI §2.1), so drop order between sessions and the library cannot dangle. HIM-02 AC 7 keeps the order anyway: the session's circuit field is declared before its `CompiledDesign` handle.

---

## Force, `forceable` and fusion

**Discrete force.** The digital engine gains an overlay per net: `forced: Option<Vec<u8>>`. A read of the net's value gives the overlay when present. The drives keep committing to the underlying value. Applying or removing the overlay is a host commit at its instant and fires `changed()` when the visible value changes. Each `force` and `release` emits a `log` record from the owner. No device takes part, so the ABI is untouched (H19, `device-abi-simplification` decision 7).

**Node force.** `forceable(node)` in `Ready` records the node; the bind (at the first `run_until`) adds one potential source to `gnd` per recorded node, switched off: its branch row is present and inactive, so a design with no forceable node has the matrix of today. Applying or releasing it is a time point and a jump (§15.2). To allow this the bind moves from `CompiledDesign::session` to the first run; `read` of a carrier in `Ready` reads initial values from the plan.

**Fusion.** The fusion plan is fixed at build: the units are printed from it. So the paths the host will reach inside a fused domain are an input of the build:

- `RequestOptions::reach: Vec<String>`, host-only (no key, no flag; a Python keyword).
- `FusionExclusion::HostReach(String)`, judged after step 1 with the net-level exclusions: every instance that owns, defines or commits a net named in `reach` is `InstanceStanding::Left(HostReach(path))`. The grouping then runs on the remaining candidates, as it does for `SharedWriter`.
- At run time, a `force`, `read` or wait resolves its path to a net. If a placed fused unit keeps that net in its private state and `reach` does not name it, the call is refused with `P0016`. A top port and a net no unit owns pass.

`reach` is part of the `StructureKey`: two specs with different `reach` are two builds.

---

## Batches

`Sweep`, `MonteCarlo` and `Optimize` are plain data with one `run` each. Shared machinery, each a type:

- `BatchPlan`: the ordered list of points (index, values). A sweep's is the product of its axes; a Monte Carlo's is drawn; an optimizer produces points as it goes.
- `DrawGenerator`: a counter-based generator. Draw `k` of param `j` is a function of `(seed, k, j)` only, so the values are the same for any `jobs` and any order of execution (HIM-35 AC 8). `piperine-numbers-fixtures` already has a deterministic operand generator to model it on; the generator itself lives in `piperine-api`.
- `BatchRunner`: `jobs` scoped threads (`std::thread::scope`) pulling point indices from an atomic counter. Each builds or fetches its `CompiledDesign`, opens a session, applies the point by `set`, runs with a `Verdict` as sink, and sends `(index, outcome)` back. The calling thread reorders by index and calls `BatchSink::point` in order. No dependency is added.
- A `where` failure is found by `set` before any run: the point is never simulated and its outcome is the `E0802` failure.

`Optimize` with `NelderMead` is bounded Nelder-Mead with constraints by penalty; bounds come from each param's `where` when it is a box (`a <= p && p <= b` forms read from the IR's check expression), and a non-box `where` is evaluated per candidate. `Gradient` (merge 5) is a projected quasi-Newton step over `Gradients`. `Objective::Yield` evaluates a `MonteCarlo` per candidate with the same seed.

The command line is the shell: `[run.x]` keys `sweeps`, `mc`, `vary`, `optimize` are read into these types by the key table; `piperine run` and `piperine test` call `run`. `piperine test` on a Monte Carlo fails when any draw has a failing `require`.

---

## Gradients

Semantics are forward (Q19). Three mechanisms, chosen per record by what it depends on:

| Case | Mechanism | Cost |
| ---- | --------- | ---- |
| `op`, `dc` | The value the forward sensitivity gives. Computed by the existing DC adjoint (`analyses/adjoint.rs`) when more outputs than params make forward dearer, or by `analyses/sensitivity.rs`; both solve the same linear system at the converged point, so the values are identical to rounding of one back-substitution. A test pins adjoint against forward on the twins (AFK-3) | one factored matrix |
| transient, a record that depends on no event | Forward sensitivities of the analog unknowns: one extra right-hand side per param, solved with the step's own factored matrix, with the run's steps and TR-BDF2 stages | proportional to the number of params |
| transient, a record that depends on an event | Whole-run central finite differences: two extra runs per param on sessions of the same `CompiledDesign`, each with the param moved by the oracle's step (Q18 (c)) | two runs per param |

Dependency analysis at elaboration marks gradient params (§21 rule 7) and gives `NoGradientReason`. A request for a param that has none is `E0809` at `open`.

Which records depend on an event is found from the plan: a record's fields are traced through the carriers they read to the reactions that commit them and the events that trigger those. A record with no event upstream takes the forward path.

`E0808` comes from the finite-difference runs: the event lists of the two perturbed runs are compared with the nominal one's; an event present in one and missing in another names itself. `E0807` comes from the nominal run: the crossing locator already has `de/dt` at `t*`; below the grazing threshold it marks the crossing, and every record downstream of it gets `Grazing`. Both are values of the entry (`Result<f64, NoGradient>`), not failures.

The trajectory does not move (HIM-45): the forward right-hand sides are solved after a step is accepted and never feed step control or Newton; the perturbed runs are other sessions. With no `gradients` key none of this is built.

Later, not here: sensitivity lanes on real nets (ABI 1.1) replace the finite-difference path with §23.3's rules 2 to 4 computed exactly. The public types above do not change when that happens.

`ToleranceContract::GRADIENT` is new, with its rationale, as the superseded spec approved. Because the event path is itself a finite difference, its tests use closed forms as the oracle (`cmp_edge`: `1 / v'(inp)(t*)`; the RC sample), not a second finite difference.

---

## Live defaults

Today (F2): `classify_folded_param_keys` makes every param a default reads a key param; `default_at` folds the default to a constant; `set` of the read param is `E0803`.

Design:

1. **Elaboration.** `params_read_by_defaults` leaves `classify_folded_param_keys`. A param stays a key only for the other reasons (a structural condition, an initial value, an array length, a node choice, a placement's key value). `BodyParam` gains `default_expression: Option<ExpressionId>` beside the folded `default`, set when the default reads a param that is not a key. A default that reads only key params folds as today.
2. **Plan.** `DerivePlan::of` adds one `DeriveBinding` per such default, in declaration order, after the placement bindings of the same instance. The generated derive function (`piperine_derive_3`) and the interpreter's `Evaluated` already evaluate an expression over a parent's params; a default is the same with the instance as its own parent.
3. **Host.** `Params` gains a binding state per param: `Literal`, `Tracking`, `Pinned`. `Params::set` of a param pins it, then recomputes the tracking defaults that read it, then the placement-derived children, checks every `where`, and undoes all on a refusal (MD-69's rule, unchanged). `unset` clears the pin and recomputes.
4. **Open.** A param the request or a placement gives a value opens `Pinned`.

The POM is untouched: the default's expression is already authored structure; the elaborator only stops folding it. Risk: a body's bytes change when a default stops being folded in. HIM-48 AC 6 holds the values; the tasks start by measuring which goldens move.

---

## Error-code plan

Existing codes keep their meaning. New codes are implementation codes (AFK-9), listed in the Book's error table as they land. Each is a `Code` constant.

| Code | Raised when | Variant | Merge |
| ---- | ----------- | ------- | ----- |
| `P0012` | An operation the session's state refuses: names the operation, the state and the way out; in `Failed`, the kept failure. Replaces `Failure::Backend("this session has already run")` | `Host` | 1 |
| `P0013` | `release` of a carrier that is not forced | `Host` | 2 |
| `P0014` | `force` of a node not named `forceable` | `Host` | 2 |
| `P0015` | An optimization with no feasible candidate: names the worst constraint | `Host` | 4 |
| `P0016` | A force, read or wait on a net a fused unit keeps private and `reach` does not name | `Host` | 2 |
| `P0010` | As today, plus: a wait on a no-time analysis; `continue_to` or `analyze_here` of an unsupported analysis; `disto`; malformed `ports`, `z0`, `fourier`, axis, `mc`, `vary`; a spec that differs structurally from its `CompiledDesign`; `gradients` on the interpreter | `Request` / `Host` | 1 to 5 |
| `P0001` | `Method::Gradient` before merge 5, with its `GAPS.md` owner | `Host` | 4 |
| `E0801`, `E0802`, `E0803`, `E0805`, `E0806`, `E0503` | As the spec says, at the new call sites named in spec.md | `Host` / `Solver` | 1, 2 |
| `E0804` | As today, plus a `force` of a param | `Host` | 2 |
| `E0807`, `E0808` | Values of a gradient entry (`NoGradient`), first raised here | none: a value | 5 |
| `E0809` | A gradient asked of a param that has none, at `open` | `Host` | 5 |
| none | `Failure::Cancelled` | `Cancelled` | 2, 4 |

`Failure::Backend` keeps only what a backend refuses. The guard over spec codes reads `Code::all()`; `code_owners.tsv` loses `E0807` to `E0809` in merge 5.

---

## Migration from today's API

Merge 1 is one break. No deprecated alias is kept (Q5 (a), Q21): an alias would be a second name for one thing, against the naming rule.

### Rename table

| Today | After merge 1 |
| ----- | ------------- |
| `ApiProject` | `Project` |
| `ApiVerdict` | `Verdict` |
| `ApiRecordField` | `RecordField` |
| `ApiHeld` | `Held` (crate-private) |
| `SessionBuilt` | `Built` |
| `Session::open(project, spec, settings)` | unchanged; also `CompiledDesign::build(..)?.session(spec)` |
| `Session::open_announced(.., compiling)` | `CompiledDesign::build_announced(.., compiling)?.session(spec)` |
| `Session::describe(project, spec, settings)` | `CompiledDesign::build(..)?.metadata()` |
| `Session::run(Rc<RefCell<dyn RecordSink>>)` | `Session::run(&mut dyn RunSink)` |
| `RecordSink::record` | `RunSink::record` |
| `set_at(path, v, t)` | `set(path, HostValue::Real(v), At::Time(t))`; `t = 0.0` is `At::Start` |
| `set_text(path, text)` | `set(path, HostValue::Text(text), At::Start)` |
| `drive(port, ParamValue::Bool(b), t)` | `drive(port, HostValue::Bool(b), At::Time(t))` |
| `drive_pattern(port, pattern, t)` | `drive(port, HostValue::Pattern(pattern), At::Time(t))` |
| `source_at(port, v, t)` | `drive(port, HostValue::Real(v), At::Time(t))` |
| `source`, `subscribe` | unchanged |
| `noise_report()`, `statistics()`, `run_timing()`, `fusion_report()`, `table_file_rows()` | `outcome().noise`, `.statistics`, `.timing`, `.fusion`, `.table_file_rows` |
| `built()`, `top()`, `backend()` | on `CompiledDesign`; `Session` forwards them |
| `circuit()`, `ir()` | `piperine::advanced::SessionInternals` |
| `context()`, `probes()`, `noise_probe()`, `spec()` | crate-private |
| `Params`, `Derive`, `Changed`, `ParamPath`, `ParamTarget`, `Streams`, `ParamText`, `LeafInput`, `Probe`, `Column`, `ParamValue` | crate-private |
| `Failure::Host { code: &'static str, .. }` | `Failure::Host { code: Code, .. }` |
| `Failure::Backend("this session has already run: open another")` | `Failure::Host { code: Code::P0012, .. }` |
| Python `set_at`, `set_text`, `drive_pattern`, `source_at` | `set`, `drive` with `at=` |
| Python `statistics`, `noise_report` | `outcome.statistics`, `outcome.noise` |

Sizes read on the branch: `ApiProject` in 80 files, `ApiRecordField` in 46, `RecordSink` in 33, `set_at` in 24, `noise_report` in 18, `ApiVerdict` in 15. The renames are mechanical and go first, one name per commit; the shape changes (`CompiledDesign`, the sink, the actions, the outcome) follow, each with its call sites.

### How the Book listings move

Every listing is held by a test in `tests/book/` and a row of `tests/book/inventory.tsv`. `docs/book/content.html` names removed items 52 times.

1. The listing's text in `content.html` and its copy under `tests/book/listings/` change in the same commit as the API item they name; the test that compiles or runs the listing is the gate.
2. Chapter 1 "Run it from a program": the Rust listing loses `Rc`, `RefCell` and the `Api` names; its printed output is unchanged, so its expected text does not move.
3. The host chapter (23): each action listing is rewritten with `HostValue` and `At`. Listings that show a capability of a later merge are added in that merge as `runs` rows; none is added early as `refused`.
4. The Python listings follow the facade (`test_book.py`).
5. Each merge that touches the Book ends with the Book artifact republished and the user's review (the project's Book review gate). The spec lists the Book amendments B-1 to B-9.

---

## Test strategy

Tests derive from the spec's criteria and assert spec-defined outcomes. A target lives in the crate it exercises; none is ignored; no tolerance is written outside `ToleranceContract`.

| What | Where | Oracle |
| ---- | ----- | ------ |
| The cut changes no result (HIM-10, HIM-12) | The existing twins, goldens, `tests/book`, the CLI goldens, `pytest` | Bytes before the merge. The first task of merge 1 records them |
| State machine (HIM-03, HIM-17) | `crates/piperine-api/tests/session/` | One test per cell of the state table: the call, the state, the code. The table in this design is the checklist |
| Thread contract (HIM-02, HIM-05) | A compile-time assertion in `piperine-api`; a two-thread run test | The table each session gives alone |
| Suspension is invisible (HIM-14 AC 3) | `crates/piperine-api/tests/host/` | Byte equality of rows and records against the run with no wait, on `ClockGen`, the buck's 50 µs and a mixed twin |
| Waits (HIM-15) | same | The instant `(t, n)` known from the bench: an edge the bench schedules, a record it emits, a crossing with a closed form |
| Force (HIM-18, HIM-19) | same; `piperine-digital-solver` unit tests for the overlay | The held count; the RC recharge against its closed form under `ToleranceContract::TRAN_VOLTAGE`; "no forceable node, same matrix" as byte equality of the twins |
| Fusion and `reach` (HIM-20) | `piperine-plan` `circuit` target for the exclusion; `piperine-api` for the refusal and the equality | Byte equality against `FusionChoice::Members`; the fusion report's text |
| Continuation (HIM-21) | `crates/piperine-api/tests/host/` | The one-go run with `t1` a time point; exact for discrete values, `TRAN_VOLTAGE` for analog |
| `analyze_here` (HIM-22) | same; `piperine-parity` for the ngspice row | ngspice `.ac` at the same operating point; a continuation equal with and without the analysis |
| Cancel (HIM-23) | same | A token cancelled from a `progress` call at a chosen step (deterministic), resumed, equal to the uncancelled run |
| `sp`, Fourier, opvars (merge 3) | `piperine-parity` twins `sp_lpf`, `four_clip`, `dio_op` | ngspice `.sp`, `.four`, `@d1[id]` under the contract's constants |
| Monte Carlo determinism (HIM-35) | `crates/piperine-api/tests/` batch target | Report bytes equal for `jobs` 1 and 8; the divider's standard deviation against its closed form |
| Optimization (HIM-37) | same | The RC sizing closed form within 1 % |
| Gradients (merge 5) | `piperine-parity` (`sens_divider`, `cmp_edge`); `piperine-api` | ngspice `.sens`; closed forms; the finite-difference oracle only for the forward (no-event) path |
| Gradients do not move the run (HIM-45) | `piperine-api` | Byte equality with and without `gradients` on the buck |
| Live defaults (merge 6) | `piperine-language` elaboration tests; `piperine-api` params tests | Values by hand; "nothing set, nothing moves" as byte equality of every golden |
| Python parity, every merge | `test_host_surface.py`, `test_api_matrix.py` | `host_surface.tsv` has no stale and no missing row; each operation has an `api_cases.tsv` test |
| Book | `tests/book/` | Each listing runs and prints its text |
| Guards | `piperine-repository-guards` | No free function, no macro, no `#[ignore]`, codes listed once; allowances do not grow |

Mutation thinking, for the Verifier: each byte-equality test must fail if the mechanism leaks (a suspension that re-solves a step, a gradient solve that feeds step control, a `reach` entry that unfuses a neighbour). The tasks name the mutation each such test is meant to catch.

Gate policy as `CLAUDE.md` says: per task, the touched crates; the full suite with ngspice parity and the buck targets once per merge, at its final verification. Builds use one target directory per worktree and the low-memory wrapper.

---

## Risks & Concerns

| Concern | Location | Impact | Mitigation |
| ------- | -------- | ------ | ---------- |
| `Session` is not `Send`: `Rc<RefCell<..>>` across the owner's adapters and the analog tolerances | `piperine-solver/src/analyses/adapters.rs:57,601-622`; `piperine-analog-solver/src/tolerances.rs:65,69`; `piperine-api/src/session.rs:126`, `recorder.rs:415` | HIM-05 AC 8 fails to compile | A phase-1 task replaces them; the assertion is written first and is red until done |
| A function value is an `Rc<dyn Fn>`; one stored in an instance's state would make the caller's `unsafe impl Send` unsound | `piperine-transpile/src/runtime/real.rs:9`, `print/expression/control.rs:116`; `piperine-abi/src/caller.rs:251` | Undefined behaviour when a session moves threads | The first task of merge 4 reads the printer: if a function value can outlive a call, it becomes `Arc<dyn Fn + Send + Sync>`; the task records the finding |
| The transient runner takes the solver and drops it to finish the table | `piperine-api/src/session/transient.rs:60-90` (`Rc::try_unwrap` on the recorder) | A resumable run cannot be built on it as is | Merge 1 moves the recorder to an owned field read through `table()`; merge 2 makes the loop resumable |
| The bind moves from `open` to the first run (for `forceable`) | `piperine-api/src/session.rs:458` | `open` no longer reports a bind failure; `build` latency shifts | `CompiledDesign::session` validates everything the bind checks that needs no forceable node; a bind failure at the first run is the same `Failure` |
| The fused unit's view of a net differs from the engine's (V22, V23) | `piperine-solver/src/circuit/fused.rs`; `piperine-plan/src/fusion/` | A read or wait on a fused-private net gives a stale value | Refused by name (`P0016`) unless named in `reach`; equality against `Members` is tested |
| Un-keying params read by defaults changes bodies and their hashes | `piperine-language/src/elaboration/structure/structural.rs:383` | Goldens move; cache keys change | Merge 6 starts by measuring; values are held byte for byte; a moved IR golden is re-pinned exactly, with the reason |
| Event-path gradients by finite differences cannot tell a steep crossing from a grazing one by themselves | `piperine-solver/src/analyses/finite_difference_sensitivity.rs` | `E0807` missed | `E0807` is read from the nominal run's crossing slope, not from the differences |
| `interpreter-removal` and `front-end-scaling` land first | `piperine-api/src/backend.rs`, the open pipeline | Signatures here drift | Tasks are written after them; the spec's interpreter criteria are `WHERE`-conditional |
| 37 request keys live in four hand-kept lists | `request/overrides.rs`, the CLI, Python's `KEYS`, the manifest reader | A key added in three of four places | HIM-09 goes early in merge 1, before any merge adds a key |
| Memory: 7.5 GB, no swap; a batch with `jobs = 8` holds eight circuits | the development machine | The suite is killed | Batch tests use small designs; `jobs` in tests is at most 4 except the one determinism test |

---

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Suspension mechanism | Keep the live loop; do not re-enter | A wait fires inside a time point; exact by construction |
| Batch entry point | `run(project, spec, settings, ..)`, the batch owns a `DesignCache` | Q15 needs several builds; the document's `&CompiledDesign` cannot give them |
| `StopReason` | Five variants | The reason alone gives the next state |
| `CheckVerdict` | `Pass`, `Fail` | §23.2 rule 3 |
| Thread pool | `std::thread::scope`, no new dependency | Small, bounded, deterministic reorder |
| `python-layer` row kind | Added to `host_surface.tsv` | Keeps MD-88 checkable for `iterate` and the async layer |
| New refusal codes | `P0012` to `P0016` | `host-iii`'s approved default; `E08xx` is the user's to grant (S-9) |
| No deprecated aliases | Old names are removed in merge 1 | Q5 (a); one name per thing |

A project-level decision entry (`MD-92` or the next free number) is written to `.specs/STATE.md` with merge 1: the cut, Q2, Q19, Q21 and the AFK decisions the user confirmed. It is not written now: this branch holds the spec and the design only, and the decisions await the user's review.

---

## Phase outline

Approximate task counts. The tasks are not written here. Each phase is one merge to `main` with its own final verification; an author never verifies their own work.

| Phase | Merge | Content | Requirements | Tasks (approx.) |
| ----- | ----- | ------- | ------------ | --------------- |
| 1 | The API cut | Baseline bytes; the key table; the four renames; `Code`; `CompiledDesign` and the thread assertions; the state enum and `StateGuard`; `HostValue`/`At` actions; `RunSink` with rows and progress; `RunOutcome`; `piperine::advanced` and the privacy sweep; Python mirror; Book chapters 1 and 23; `STATE.md` entry | HIM-01 to HIM-13 | 28 |
| 2 | Live session | Resumable transient loop; watchers for the six waits; `read`; actions while suspended, typed `set`; the digital force overlay and `log`; `forceable` and the lazy bind; `HostReach` and `reach`; `continue_to`; `analyze_here` with checkpoint and restore; `CancelToken`; buck S1; Python mirror and `KeyboardInterrupt`; spec amendments S-1 to S-4; Book | HIM-14 to HIM-26 | 38 |
| 3 | Analyses | `sp` arm and twin; Fourier, `Fourier::of`, twin; distortion fields and the `disto` refusal; operating-point variable watches through plan and transpile, metadata, twin; H14, H16, H17, `ttol`; keys, flags, Python; Book | HIM-27 to HIM-32 | 24 |
| 4 | Batches | Function-value thread audit; `BatchPlan`, `BatchRunner`, `DesignCache`; `Sweep`; structural axes; `DrawGenerator`, `MonteCarlo`, yield; failures as values, cancel; `Optimize` Nelder-Mead, bounds from `where`; yield objective; keys, flags, `piperine test`; Python; MD-18 amendment; Book | HIM-33 to HIM-40 | 34 |
| 5 | Gradients | Gradient-param analysis and metadata; `E0809`; `op`/`dc` gradients and the adjoint-equals-forward test; forward sensitivities in the transient; event dependence of a record; the finite-difference path; `E0807`, `E0808`; no-move proof; outcome, columns, key, flag, `info`; `Method::Gradient`; twins and `ToleranceContract::GRADIENT`; Python; Book | HIM-41 to HIM-47 | 32 |
| 6 | Live defaults | Measure the goldens; un-key default reads; `default_expression`; `DerivePlan` entries; binding state, pin, `unset`; metadata and `info`; Python; spec amendment S-8; Book | HIM-48 to HIM-50 | 12 |
| 7 | Python async | The async layer, cancellation, the UART sketch as a test, `python-layer` rows, Book | HIM-51 | 4 |
| | | | 51 | about 172 |

Order inside the feature is fixed: 1, then 2; 3 and 4 need only 1 and may swap; 5 needs 4 for `Method::Gradient` and the perturbed-run sessions; 6 needs 1 only and may move earlier if `E0803` on defaults blocks someone; 7 needs 2.
