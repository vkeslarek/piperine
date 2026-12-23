# Host Analyses Design

**Spec**: `.specs/features/host-analyses/spec.md`
**Status**: Draft (2026-12-22), written on the recommendations of Questions A and B
**Read against**: `feature/spec-closure` at `63dd30971`; host design "Piperine Host - AS-IS e TO-BE" v2, B3 and B8.3

File names below are those of `63dd30971`. `spec-closure` phase 10 (T407 names `crates/piperine-api/src/run_keys.rs`) and the sibling's phase 0 (the names without `Api`, `RunSink`) land first and may move a file or rename a type; T1 records the names of the day in `baseline.md` and every later task reads them there. The **signatures** of this document do not move.

---

## Architecture Overview

Nothing new runs below the solver. The solver already computes the S-matrix; a Fourier table is arithmetic over rows the host already has; an operating-point variable is already read. The feature is four thin paths through the host and one small widening of what a step shows (the flow of a branch).

```
run table / flags / RequestOverrides / Python keywords
   │  keys: ports, z0, fourier, harmonics            (piperine-api  request.rs, request/rules.rs)
   ▼
RunSpec { analysis: RequestAnalysis::Sp{..} | .., fourier: Option<FourierRequest> }
   │
   ▼
Session::run ──► analysis dispatch (session.rs)
   ├─ Sp ─────────► session/scattering.rs  ScatteringRunner ─► CircuitInstance::sp ─► Table::scattering
   ├─ Transient ──► session/transient.rs   Recorder (table)  +  FourierWindow (last period of steps)
   ├─ Pss ────────► session/periodic.rs    orbit ─► table of the orbit ─► Fourier::of per signal
   ├─ Ac / Sens ──► frequency.rs / sensitivity.rs   flow terms asked of the solver
   ▼
Table (the run's rows)        RunOutcome { noise, fourier, statistics, timing, fusion }   (Session::outcome)
   │                               │
   ▼                               ▼
piperine-cli  commands/run.rs: table, then one `fourier <signal>` block per FourierTable
piperine-python  Session.run() -> Table;  Session.outcome;  piperine.Fourier.of
```

One general rule per concern, no special case:

- **A Fourier table is `Fourier::of` over a table.** The run key does not own a second algorithm: the transient hands `Fourier::of` the table of its last period of accepted steps, the `pss` hands it the table of its orbit. What a host computes from a table it kept and what the run key prints are the same function on the same kind of value.
- **A flow term is read where every other quantity of a step is read.** `StepView` gains `term_value` beside `unknown`, `net` and `operating_point_variable`; the recorder gets a column kind for it. `ac` and `sens` ask the solver for the term as they ask for a net.
- **What a run gives beside its rows is `RunOutcome`.** No analysis adds a getter to `Session`.

## Owners, crates and arrows

| Step | Owner type | Crate | File |
| ---- | ---------- | ----- | ---- |
| The keys of a run and their rules | `RunSpec`, `Keys`, `Rules` | `piperine-api` | `src/request.rs`, `src/request/{rules,overrides,run_table}.rs` |
| The `sp` run | `ScatteringRunner` (new) | `piperine-api` | `src/session/scattering.rs` (new) |
| The S table | `Table::scattering` | `piperine-api` | `src/table/scattering.rs` (new, an `impl Table`) |
| The Fourier computation | `Fourier` (new) | `piperine-api` | `src/fourier.rs` (new); tests in `tests/analyses/fourier.rs` (the function) and `tests/analyses/fourier_runs.rs` (the runs) |
| The last period of a transient | `FourierWindow` (new) | `piperine-api` | `src/session/fourier_window.rs` (new) |
| The Fourier table as rows | `Table::fourier` | `piperine-api` | `src/table/harmonics.rs` (new, an `impl Table`) |
| The outcome | `RunOutcome` (new) | `piperine-api` | `src/outcome.rs` (new) |
| The list of variables | `Metadata`, `OperatingPointVariableInfo` (new) | `piperine-api` | `src/metadata.rs` |
| A flow term in a step | `TermRead` (new), `StepView` | `piperine-solver` | `src/protocol/step.rs`, `src/protocol/sides.rs` |
| A flow term in `ac`, `sens`, the orbit | `AcSolver`, `SensitivitySolver`, `TransientStep` | `piperine-solver` | `src/analyses/ac.rs`, `src/analyses/finite_difference_sensitivity.rs`, `src/circuit/result.rs` |
| The port at the operating point; the failure of a frequency | `SpSolver` | `piperine-solver` | `src/analyses/sp.rs` |
| The term's value and linearization | `Assembly` (exists: `term_value`, `term_linearization`) | `piperine-analog-solver` | `src/device/assembly.rs` (read only; no change expected) |
| Flags, printing | `Cli`, `RunCommand`, `InfoCommand` | `piperine-cli` | `src/cli.rs`, `src/commands/{run,info}.rs` |
| The Python host | `Session`, `Outcome`, `Fourier`, `Metadata` | `piperine-python` | `src/{request,session,analyses,metadata}.rs`, `python/piperine/*.py` |
| Parity | `ToleranceContract` (read only), `Bench`, `HarmonicTable` | `piperine-parity` | `tests/parity/{sp,fourier}.rs` (new modules of the target `parity`) |

Dependency arrows: unchanged. `piperine-api` already depends on `piperine-solver`; the sub-solvers gain nothing that names the owner or each other (`TermRead` is the owner's trait, implemented over the analog side as `StepVariables` is). No new crate, no new test target (`target_plan.tsv` is not edited): every test is a module of an existing target. No macro, no free function: each new function is a method of the owner type in the table.

---

## The contract (lands in phase 1, before any lane opens)

Exact. A lane codes against these lines and nothing else.

### piperine-api

```rust
// request.rs
pub enum RequestAnalysis {
    // the nine of today, unchanged, then:
    /// `sp`: the scattering matrix between `ports` over a frequency sweep.
    Sp { ports: Vec<String>, z0: Vec<f64>, from: f64, to: f64, grid: RequestGrid },
}
impl RequestAnalysis { pub const NAMES: [&'static str; 10]; }   // "sp" appended last

/// The `fourier` and `harmonics` keys of a run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FourierRequest { pub fundamental: f64, pub harmonics: u32 }
impl FourierRequest {
    pub const DEFAULT_HARMONICS: u32 = 9;
    pub const MOST_HARMONICS: u32 = 99;
    pub fn new(fundamental: f64) -> FourierRequest;             // DEFAULT_HARMONICS
}
pub struct RunSpec { /* .. */ pub fourier: Option<FourierRequest> }

// request/overrides.rs
pub struct RequestOverrides { /* .. */ pub ports: Option<Vec<String>>, pub z0: Option<Vec<f64>>, pub fourier: Option<f64>, pub harmonics: Option<u32> }
```

`z0` in `RequestAnalysis::Sp` always has one entry per port: the reader expands one value, and 50 when the key is absent.

```rust
// fourier.rs
pub struct Fourier;
impl Fourier {
    /// The points of the grid over one period.
    pub const GRID: usize = 200;
    /// A fundamental at or under this fraction of the largest sample has no magnitude to normalize by.
    pub const ROUNDING_FLOOR: f64 = 1e-12;
    pub fn of(table: &Table, signal: &str, request: &FourierRequest) -> Result<FourierTable, Failure>;
}
#[derive(Debug, Clone, PartialEq)]
pub struct FourierTable { pub signal: String, pub harmonics: Vec<Harmonic>, pub thd: f64, pub hd2: f64, pub hd3: f64 }
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Harmonic { pub index: u32, pub frequency: f64, pub magnitude: f64, pub phase: f64, pub normalized_magnitude: f64, pub normalized_phase: f64 }

// outcome.rs
#[derive(Debug, Clone, Default)]
pub struct RunOutcome {
    pub noise: Option<NoiseReport>,
    pub fourier: Vec<FourierTable>,
    pub statistics: Option<TransientStatistics>,
    pub timing: Option<RunTiming>,
    pub fusion: FusionRunReport,
}
impl RunOutcome { pub fn fourier_of(&self, signal: &str) -> Option<&FourierTable>; }
impl Session { pub fn outcome(&self) -> &RunOutcome; }
// removed: Session::noise_report, Session::statistics, Session::run_timing, Session::fusion_report

// metadata.rs
pub struct Metadata { /* .. */ pub operating_point_variables: Vec<OperatingPointVariableInfo> }
#[derive(Debug, Clone, PartialEq)]
pub struct OperatingPointVariableInfo { pub path: String, pub value_type: String }

// table/scattering.rs, table/harmonics.rs
impl Table {
    pub fn scattering(result: &SpResult) -> Table;
    pub fn fourier(table: &FourierTable) -> Table;
    pub fn distortion(table: &FourierTable) -> Vec<(String, f64)>;   // [("thd", ..), ("hd2", ..), ("hd3", ..)]
}

// probe.rs: Probe::Variable is renamed Probe::OperatingPointVariable; its fields are unchanged
```

`Session` keeps one field `outcome: RunOutcome` in place of `noise_report`, `statistics`, `run_timing` and `fusion`; the runners write `session.outcome.noise`, `.statistics`, `.fourier`. If `FusionRunReport` has no `Default`, `RunOutcome` drops the derive and is built by `RunOutcome::opened(fusion)`.

### piperine-solver

```rust
// protocol/step.rs
/// The flow of an instance's term at one accepted step.
pub trait TermRead { fn term_value(&self, instance: &str, term: &str) -> Option<f64>; }
impl StepView<'_> { pub fn term_value(&self, instance: &str, term: &str) -> Option<f64>; }
// protocol/sides.rs
pub trait AnalogSide { /* .. */ fn term_value(&self, instance: &str, term: &str) -> Option<f64> { None } }

// circuit/result.rs
/// A flow term a host asks an analysis for: the instance path and the term's name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FlowTerm { pub instance: String, pub term: String }
impl FlowTerm { pub fn label(&self) -> String; }                 // "i(<instance>)"
impl TransientStep { pub fn term_value(&self, term: &FlowTerm) -> Option<f64>; }
impl AcAnalysisStep { pub fn term_phasor(&self, term: &FlowTerm) -> Option<Complex64>; }

// analyses/transient/options.rs
pub struct TransientAnalysisOptions { /* .. */ pub record_terms: Vec<FlowTerm> }   // empty by default
// analyses/ac.rs
impl AcSolver<'_> { pub fn with_terms(self, terms: Vec<FlowTerm>) -> Self; }
// analyses/finite_difference_sensitivity.rs
impl SensitivityAnalysisOptions { pub fn with_terms(self, terms: Vec<FlowTerm>) -> Self; }
// SensitivityResult::get(&term.label(), instance, param) reads a term's sensitivity

// analyses/sp.rs: SolverError gains (or SpSolver maps to) a variant that carries the frequency and the driven port:
//   Display: "sp at {frequency:e} Hz, port {number}: {cause}"
```

### Run keys, flags, Python keywords

| Key | Type | Read by | Flag | Python keyword | Default |
| --- | ---- | ------- | ---- | -------------- | ------- |
| `analysis = "sp"` | text | - | `--analysis sp` | `analysis="sp"` | - |
| `ports` | list of text | `sp` | `--ports in,out` (repeatable; each value split at `,`) | `ports=["in", "out"]` | required |
| `z0` | number or list of numbers | `sp` | `--z0 50` or `--z0 50,75` | `z0=50` or `z0=[50, 75]` | 50 |
| `fourier` | number (hertz) | `transient`, `pss` | `--fourier 1e3` | `fourier=1e3` | absent: no table |
| `harmonics` | whole number, 1 to 99 | `transient`, `pss` (with `fourier`) | `--harmonics 9` | `harmonics=9` | 9 |

`sp` also reads `from`, `to`, `per_decade`, `points` (as `ac`) and `print`. The four keys join `RUN_KEYS`; `ports` and `z0` join `ANALYSIS_KEYS`. `fourier` and `harmonics` are checked where the options are checked (`Rules::check_options`), because two analyses read them. Each key is added to the four lists (`Keys`, `RequestOverrides`, the flag rows, the Python `KEYS`), as the sibling's question U4 recommends; if the `RequestKey` table (host design Q24) exists by then, each key is one row of it instead.

`analysis = "disto"` is not an analysis: `Rules::reads` answers it with its own sentence before the list of analyses: `` `disto` is not an analysis: distortion is the `fourier` key on a `pss` or a `transient` run (hd2, hd3, thd) ``.

---

## Components

### S-parameters (`ScatteringRunner`, `SpSolver`, `Table::scattering`)

- **Ports.** Each `ports` entry is resolved as a `print` entry is (`Probe::resolve` on the top): a `Probe::Node` whose node is not ground is a port; anything else is refused (table of failures below). Two entries are the same port when their resolved `NodeIdentifier`s are equal, so two paths to one node are caught by the same test. The port's number is its position, from 1.
- **Solve.** `SpOptions { ports, sweep }` with `sweep` built as `FrequencyRunner::sweep` builds it (that method moves to `RequestGrid::sweep(from, to)` in phase 1, so two runners share it without one calling the other), then `circuit.sp(options, context)` and `solve_sweep()`.
- **Operating point (Question A, (b)).** `SpSolver::new` solves the operating point with a conductance `1 / z0` from each port node to ground stamped as a linear termination, the same stamp `solve_sweep` uses for the undriven ports. Today it stamps nothing.
- **Table.** `freq`, then for `i` in ports, `j` in ports: `mag(S<i><j>)`, `phase(S<i><j>)` (`S<i>_<j>` when the port count exceeds 9), magnitude `|S|`, phase `arg(S)` in degrees, as `Table::frequency` writes its pairs. `print` entries, all operating-point variables, follow through `Table::with_operating_point_variables` (exists).
- **Failure.** The solver's error names the frequency and the driven port; the host wraps it with `Failure::from_fault("sp", ..)` as `tf` does.

### Fourier (`Fourier`, `FourierWindow`)

`Fourier::of(table, signal, request)`, with `f = request.fundamental`, `n = request.harmonics`, `N = Fourier::GRID`:

1. The first column is the time; `signal` names a column (else `E0801`); every cell of it is a real number (else `P0010`).
2. `end` is the last time, `t0 = end - 1/f`. The table must reach back to `t0`: `first <= t0 + 1e-9 / f` (else `P0010` naming the span). The slack is the rounding of `stop - 1/f`, not a tolerance on a result.
3. `v[i]`, `i` in `0..N`, is the column interpolated linearly at `t0 + i / (N f)`; a time before the first row (inside the slack) takes the first row.
4. `mean = Σ v[i] / N`; for `k` in `1..=n`: `s = (2/N) Σ v[i] sin(2π k i / N)`, `c = (2/N) Σ v[i] cos(2π k i / N)`, `magnitude = hypot(s, c)`, `phase = atan2(c, s)` in degrees. Row 0 is `(0, 0, mean, 0, 0, 0)`.
5. With `m1` the magnitude of row 1 and `peak = max |v[i]|`: if `m1 <= ROUNDING_FLOOR * peak` (or `peak == 0`), every normalized value from row 1 up, `thd`, `hd2` and `hd3` are `NaN`. Otherwise `normalized_magnitude = magnitude / m1`, `normalized_phase = phase - phase[1]` wrapped to `(-180, 180]`, `thd = 100 sqrt(Σ_{k>=2} normalized_magnitude²)`, `hd2 = 100 * normalized_magnitude[2]`, `hd3 = 100 * normalized_magnitude[3]` (`NaN` when the row does not exist).

This is ngspice's `fourier` (`src/frontend/fourier.c`, `CKTfour`) with its defaults: the same grid, the same interpolation degree, the same sums, the same phase convention (a sine has phase 0). ngspice does not wrap the normalized phase; the wrap is applied on both sides of a comparison.

`FourierWindow` is a `StepObserver` beside the run's recorder. It holds, for the printed signals that are analog (a node, a flow, an `f64` operating-point variable), the accepted steps whose time is at or after `latest - 1/f`, and the one before them: a deque trimmed at each step, so its size is the steps of one period whatever the run's length, `print_step`, `from` and table file are. It reads a step through the same `Column`s the recorder resolved. At the end of the run (the stop, or the instant a `finish` ended it) it gives its rows as a `Table` and the runner calls `Fourier::of` once per signal; the results go to `session.outcome.fourier` in print order. A window that does not span a period (a `finish` too early) is the `P0010` of AC 16.

`pss`: the runner already builds the table of the raw orbit (`Table::transient_with`) before it resamples; `Fourier::of` runs on that table, per analog signal.

A discrete carrier and a param get no table: the window does not hold them and the `pss` path skips them by the probe's kind, one rule in one method (`Probe::is_analog_signal`).

### The outcome (`RunOutcome`)

The four fields of `Session` become one. Callers move mechanically: `session.noise_report()` to `session.outcome().noise.as_ref()`, `statistics()` to `outcome().statistics.as_ref()`, `run_timing()` to `outcome().timing`, `fusion_report()` to `&outcome().fusion`. About 60 call sites in `piperine-cli`, `piperine-python`, `piperine-parity`, the tests of `piperine-api`, `tests/scenarios.rs` and `tests/book/support/followed.rs`; T2 lists them with `grep` and the compiler finds any it missed.

### The metadata (`OperatingPointVariableInfo`)

`Metadata::of` walks the instances of the `Ir` in the order it lists params and, per body, its `observables` that are listed for a host (`Observable::observed` after `Ir::with_observed`; the same set `ObservablePath::resolve` accepts). The path is the host path T731 defines: `<instance>.<name>`, or `<instance>.analog.<name>` for an analog `let` whose name the module also gives to a param, a port, a signal or a body `let`. `value_type` is the type as written. HAN-10 AC 4 is held by one test that prints every listed path.

### Flow terms (H14)

| Analysis | How |
| -------- | --- |
| `transient` | `Probe::column_with` gives `Column::Term { instance, term }` for a `Probe::Term`; the recorder reads `view.term_value(instance, term)` at each accepted step and interpolates it on a print grid as it does an unknown. `StepView::term_value` goes to `AnalogSide::term_value`, which is `Assembly::term_value` on the analog solver's side |
| `pss` | the runner sets `record_terms` from the printed terms; `Table::transient_with` reads `TransientStep::term_value` where it refuses today |
| `ac` | `AcSolver::with_terms`; at each frequency the phasor is `Σ coefficient · unknown` over `Assembly::term_linearization(..).unknowns`, the sum the noise analysis already forms for a flow output; `Table::frequency` writes the pair `mag(i(<instance>))`, `phase(i(<instance>))` |
| `sens` | `SensitivityAnalysisOptions::with_terms`; `SensitivitySolver::solve` reads `term_value` after each of the two perturbed operating points it already solves and differences them; `Table::sensitivities` reads `SensitivityResult::get(&term.label(), ..)` |

`noise`, `tf` and `pz` keep their refusals of a `print` entry.

### The command line

- `--ports`, `--z0`, `--fourier`, `--harmonics`: four `ArgumentRow`s and their mapping to `RequestOverrides` (phase 1).
- `piperine run`: after the table (or the `wrote <file>` line), for each `FourierTable` of the outcome: a blank line, `fourier <signal>`, the `TextTable` of `Table::fourier` (columns `harmonic`, `freq`, `mag`, `phase`, `norm_mag`, `norm_phase`), then `TextTable::write_summary` of `Table::distortion`, the form the noise totals already have. A `NaN` prints as the renderer prints an unknown number today.
- `piperine info`: a fifth pair `("opvars", table)` in the loop of tables, after `aliases`.
- The lone-file message that lists the analyses gains `sp`.

### The Python host

| Rust | Python |
| ---- | ------ |
| `RunSpec` keys `ports`, `z0`, `fourier`, `harmonics` | keywords of `Session(...)` of the same names; `z0` takes a number or a sequence |
| `Session::outcome` | `Session.outcome` (property) -> `Outcome` with `noise`, `fourier`, `statistics` (`timing` and `fusion` stay reviewed exceptions, as `run_timing` and `fusion_report` are today) |
| `RunOutcome.fourier`, `fourier_of` | `Outcome.fourier`: a mapping from signal to `FourierTable`, in print order |
| `FourierTable`, `Harmonic` | frozen dataclasses of the same fields |
| `Fourier::of` | `piperine.Fourier.of(table, signal, fundamental, harmonics=9)` |
| `Metadata.operating_point_variables`, `OperatingPointVariableInfo` | the same names |
| removed `Session::noise_report`, `Session::statistics` | `Session.noise_report` and `Session.statistics` are removed with them; `test_statistics.py` and the noise tests read `session.outcome` |

Each row is a row of `host_surface.tsv`; each bound operation a row of `api_cases.tsv` naming its pytest.

---

## Failures

| When | Code | The message names |
| ---- | ---- | ----------------- |
| `sp` without `ports`, or `ports = []` | `P0010` | `ports`, `sp` |
| a `ports` entry names nothing | `E0801` | the entry |
| a `ports` entry is a pair, a flow, a discrete net, a param, or `gnd` | `P0010` | the entry; "a port is a node to `gnd`" |
| two entries, one node | `P0010` | both entries |
| `z0 <= 0`, or a list of the wrong length | `P0010` | `z0`, the count of ports |
| a key `sp` does not read | `P0010` | the key, `sp` (the existing `refuse_foreign_keys`) |
| `print` of an `sp` run is no operating-point variable | `E0801` | the entry |
| the solve fails at a frequency | `Failure::from_fault("sp", ..)` | `sp`, the frequency, the port |
| `fourier <= 0`; `harmonics` not in 1 to 99 | `P0010` | the key |
| `harmonics` without `fourier` | `P0010` | both keys |
| `fourier` on another analysis | `P0010` | `fourier`, the analysis |
| `stop - from < 1/fourier`; `1/fourier > period` | `P0010` | `fourier` and `stop` or `period` |
| a `finish` ends the run inside the first period | `P0010` | `fourier`, the end time |
| `Fourier::of`: no such column | `E0801` | the signal |
| `Fourier::of`: a cell that is not real; a table shorter than a period | `P0010` | the column, or the span and the period |
| `analysis = "disto"` | `P0010` | `disto`, `fourier`, `pss` |

All are refused before a step is taken except the two that only a run can know (the solve, the `finish`).

---

## Oracles

No tolerance is written outside `ToleranceContract`, and none is added.

| Result | Oracle | Contract class |
| ------ | ------ | -------------- |
| `S<i><j>` of `sp_lpf` | closed form (spec, S-parameters AC 17). At 1 kHz, 1 MHz, 10 MHz, 1 GHz: `|S11|` 0.4999999922893719, 0.4926407656645468, 0.363744654111076, 0.33333708588104843; `arg S11` -0.004499999824197678, -4.331126037158192, -9.484628918739222, -0.12158195285417629; `|S21| = |S12|` 0.49999998612086943, 0.486673261223782, 0.19534152684438427, 0.0021220467961297223; `arg S21` -0.013499999750175644, -13.258180906118122, -67.00299232820947, -89.75683061929342; `|S22|` 0.5000000416373895, 0.5380031695347393, 0.9410234129235651, 0.9999932453532799; `arg S22` -0.040499997751581016, -38.48981810698595, -145.02217876052327, -179.6352453814285 (degrees) | `AC_MAGNITUDE`, `AC_PHASE` |
| `S<i><j>` of `sp_lpf` | ngspice `sp dec 1 1e3 1e9` on `sp_lpf.cir` (ports as `V1 in 0 dc 0 ac 1 portnum 1 z0 50`), vectors `S_i_j` by `wrdata` | `AC_MAGNITUDE`, `AC_PHASE` where `phase_applies` |
| `Fourier::of`, the algorithm | exact synthesized tables (below) | exact to `1e-12` absolute through `ToleranceContract::FUNCTION_GRID` |
| `Fourier::of` on ngspice's samples (`four_grid.cir`) | ngspice's printed `.four` table of the same run (`HarmonicTable::printed`) | `AC_MAGNITUDE`, `AC_PHASE` |
| harmonics 1 to 5 and THD of `four_diode` | ngspice `.four` of `four_diode.cir` | `AC_MAGNITUDE` |
| harmonics of the `pss_rc` orbit | the sums over the analytic orbit: rows 1, 3, 5 = 0.3419115728818938, 0.044083342010661386, 0.016114668102945873; row 0 = 0.5 | `AC_MAGNITUDE` |
| `i(r1)` in transient and `ac` | `(v(p) - v(n)) / r` of the same row | `FUNCTION_GRID` |
| `d i(r2) / d p` | closed form of the divider: `-V/(R1+R2)²` = -6.25e-7, `1/(R1+R2)` = 2.5e-4 | `SENSITIVITY` |

Synthesized tables for `Fourier::of` (201 rows at `t = i / (200 f)`, `f = 1e3`, so no interpolation happens):

| Signal | Expected |
| ------ | -------- |
| `0.5 + sin(ωt) + 0.3 sin(2ωt + 30°) + 0.1 cos(3ωt)` | row 0 magnitude 0.5; rows 1 to 3 magnitudes 1, 0.3, 0.1 and phases 0, 30, 90; normalized phases 0, 30, 90; rows 4 to 9 magnitude under 1e-12; `thd` 31.622776601683793, `hd2` 30, `hd3` 10 |
| `(sin(3ωt) + sin(4ωt))²` | magnitudes: rows 0, 1, 7 = 1; rows 6, 8 = 0.5; rows 2 to 5 and 9 under 1e-12; phases of rows 1, 6, 7, 8 = 90, -90, -90, -90 |
| the constant 2.5 | row 0 = 2.5; `thd`, `hd2`, `hd3` and every normalized value from row 1 `NaN` |
| the first table sampled at 1000 uneven times (a fixed list in the test) | the same values under `AC_MAGNITUDE` (interpolation now acts) |

`four_grid.cir` is a new fixture: a 1 kHz sine through a diode clipper, `tran 5u 3m` with `.options interp` off, `wrdata` of `v(out)` and `fourier 1k v(out)` printed. Its golden holds both the samples and the table, so the comparison does not depend on this simulator's steps.

---

## Documents

| Document | Change | Lane |
| -------- | ------ | ---- |
| `docs/spec/appendix_c_implementation.md` (and any list of run keys T1 finds) | the keys `ports`, `z0`, `fourier`, `harmonics`; `sp` among the host's analyses | docs |
| `docs/spec/part_v_execution.md` §16.3 | no change of rule; its row "S-parameters" names the run keys | docs |
| `GAPS.md` | H2 loses S-parameters, Fourier, distortion; H14 leaves; H4 loses its H14 clause; the §7 sentence "four analyses" is corrected; the `sp` operating-point rule of Question A is stated in §4.9 beside `portnum` | docs |
| `ROADMAP.md` | item 9 marked delivered | docs |
| `docs/book/content.html`, "The command line" | one `sp` run, one `fourier` run, the `opvars` table | Book |
| `docs/book/content.html`, "The host library" | `outcome()` in Rust and Python; the old getters leave the text | Book |
| `tests/book/inventory.tsv`, `tests/book/{cli,host}.rs`, `tests/book/listings/` | a row and a test per listing | Book |
| `.specs/STATE.md` | one decision row for the feature at close (the orchestrator's; not written by the plan) | close |

The Book is rebuilt by `docs/book/build.py`, its artifact republished, and the user reviews the Book before the merge (the standing Book gate).

---

## Shared with the sibling (`sweeps-montecarlo-optimization`)

Read against its `spec.md` and its `design.md` of 2026-12-22 ("Files both features touch"). Its phase 0, "the host core" (SMO-17 to SMO-20), renames the `Api` types, gives `Session::run` a `&mut dyn RunSink` (and the solver's sink a lifetime, through `Protocol<'s, ..>`), and builds `CompiledDesign` and `CancelToken`. Its phase 1 is its own contract: the batch keys in the request module, its flag rows, its `mod` lines (its T13 to T18). It names `RunOutcome` as this feature's.

**Order.** As the sibling's design writes it: its phase 0 and its phase 1 land first; this feature's phase 1 is cut from that head. The three contract phases all edit `session.rs`, the request module, `cli.rs` and the `main.rs` of the test targets, so they run one after the other and never at once. The reverse order of the last two (this feature's phase 1 before the sibling's phase 1) works as well, since both are additive; what matters is that it is decided once by the orchestrator. After the contract phases, the two features run side by side on the file ownership below.

**Two points the two designs do not yet agree on** (recorded for the orchestrator; neither blocks this plan):

1. A point of a batch keeps `PointRun { table, verdict }` and hands its sink `Result<Table, Failure>`: the `RunOutcome` of a point (its Fourier tables, its noise report) is dropped. A sweep with `fourier` then computes the tables and loses them. `RunOutcome` is `Clone` and owned, so `PointRun` can carry it; that edit is the sibling's.
2. The sibling lists `docs/spec/part_viii_host.md` as the place of the run keys; this design names Appendix C. T1 finds every list and T29 edits each.

**What can start without the sibling's phase 0**: T1 (census, partly), the solver lane but T9 (T7, T8, T10, T11; T9 edits `protocol/step.rs` and `sides.rs`, which phase 0 gives a lifetime), `Fourier::of` and its tests (T14, on the phase 1 types only), the fixtures (T25, T27), the `docs/spec` text (T29). Everything else names `Session`, `Project` or `RunSink` and waits.

| File | Both touch it for | Owner |
| ---- | ----------------- | ----- |
| `crates/piperine-api/src/request.rs`, `request/{rules,overrides,run_table}.rs` (or `run_keys.rs`) | new keys | each feature in its own first phase, serially; afterwards neither edits it (this feature: phase 1 only) |
| `crates/piperine-cli/src/cli.rs` | flag rows | the same rule: this feature in phase 1 only |
| `crates/piperine-python/src/request.rs` | keyword list | the same rule |
| `crates/piperine-api/src/session.rs` | `outcome` field here; `CompiledDesign` split there | sibling's phase 0, then this feature's T2 and T4; no lane of phase 2 edits it |
| `crates/piperine-api/src/lib.rs` | exports | each first phase |
| `crates/piperine-cli/src/commands/run.rs` | Fourier blocks here; batch output there | disjoint methods; whichever merges second rebases. This feature's lane: CLI (T21) |
| `crates/piperine-python/tests/host_surface.tsv`, `api_cases.tsv` | rows | append-only rows sorted as the file is; this feature's lane: Python (T23, T24). A conflict is two added rows and is resolved by keeping both |
| `crates/piperine-python/python/piperine/session.py`, `__init__.py`, `_piperine.pyi` | members | this feature's lane: Python |
| `docs/book/content.html`, `tests/book/inventory.tsv` | sections of two chapters | this feature's Book lane (phase 4); the second to merge rebases and rebuilds |
| `GAPS.md`, `ROADMAP.md` | their own rows | each its rows |
| `crates/piperine-parity/src/contract.rs` | the sibling adds `OPTIMUM` (its U3) | the sibling alone; this feature does not edit it |

If the sibling keeps its sweeps' Fourier per point, it reads `RunOutcome.fourier` of each point's session; nothing here blocks that. If its batch API wants an outcome per point, `RunOutcome` is `Clone` for that reason.

---

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Distortion | Fourier of the steady state, `disto` refused | approved Q2 (b); `docs/spec` §16.3 and `GAPS.md` §4.9 already state it; the ABI has first partials only |
| Tolerances | existing classes only | spec R6 |
| Fourier of a run | the library function over a table of the last period | one rule; the run key and a host's own call cannot disagree |
| Window source | accepted steps, not the print grid | ngspice transforms solved points; a print grid would alias |
| Zero fundamental | `NaN`, not an error and not 0 | a run that printed a quiet signal beside a live one must still complete; `NaN` cannot be read as a measured 0 |
| `sp` operating point | ports terminate at DC | Question A (b) |
| Getters of `Session` | removed in the same task that adds `outcome()` | host design B8.3; no second way to read a value |
| `Probe` rename | in phase 1 | host design B3; `Probe` is internal (Q22), so the rename has no host cost |
| Scaffolds of phase 1 | each new runner and `Fourier::of` first refuse with `P0001` naming the task that fills them; T31 fails if one is left | the branch builds after phase 1 and nothing silent exists at any commit |

## Risks

| Risk | Where | Answer |
| ---- | ----- | ------ |
| `spec-closure` phase 10 or the sibling's phase 0 moves the request module or the session's run signature | phase 1 | T1 records the names; the contract is signatures, not files; phase 1 is cut from the head that has both |
| T423 did not write the `four_diode` twin (its text allows it to stop and report) | T28 | T1 checks; if absent, T28 writes `four_diode.msl` from `four_diode.cir` (a `Vsource` sine, `Resistor`, `Diode` of `std::spice`) and says so in its commit |
| `four_diode` harmonics 4 and 5 miss `AC_MAGNITUDE` because the two simulators step differently | T28 | not a tolerance to tune: the task stops and reports the measured deviations; the answer is Question B (c), a finer fixture |
| The port termination at DC moves an existing solver test of `sp.rs` that relied on a floating port node | T8 | every existing test of `sp.rs` has a DC path or blocks DC; a number that moves is reported with its closed form before it is re-pinned |
| `Assembly::term_value` is stale at an accepted step (it reads the last evaluation, which may be a rejected trial) | T9 | T9's test compares with `(v(p) - v(n)) / r` at every accepted step; if stale, T9 re-evaluates the term at the accepted solution and reports the cost |
| ngspice's `S_i_j` vector names or `wrdata` layout differ from the probe of 2026-12-22 | T26 | the golden is written by the harness from the installed ngspice 47; the probe printed `s_1_1`, `s_2_1`, `s_1_2`, `s_2_2` |
| Removing `Session.statistics` and `Session.noise_report` in Python breaks a user's script | T3 | pre-1.0; the host design decided one place; the Book and `api_cases.tsv` move in the same feature |
| The Book chapters are also edited by the sibling | phase 4 | the Book lane runs last, on the head of the day |
| `host_surface.tsv` is checked only by the wheel run, which no lane runs | T32 | the merge lane builds the wheel and runs pytest once; the Python lane's rows are reviewed by the Opus verifier against `git grep "pub "` of the new items |
