# Host III Design

**Spec**: `.specs/features/host-iii/spec.md`
**Status**: Draft, 2026-12-23. Facts are of `plan-host-iii` at `e361d89ba`, and of `origin/hw-solver` (`3a7adf69f`), `origin/hw-core` (`8559ae03c`), `origin/hw-terms` (`7ad6d5c52`) and `origin/sc-join` (`8e9441fc5`) where named; names of types follow the two siblings' phase 0 and 1 (`Project`, `RunSink`, `HostValue`, `CompiledDesign`, `RunOutcome`), which land first.

## Overview

The run is **paused by keeping its parts**, not by a thread, a coroutine or a re-entry.

```
Session (piperine-api)            state, table, recorder, actions
  │ run_until(waits, stop, sink)
  ▼
LiveTransient (piperine-solver)   owns the CircuitInstance and the parts of a run between two calls
  │ advance(until, hands)         rebuilds TransientSolver and Protocol over them by moves, runs, takes them apart
  ▼
Protocol::transient               ends with StopTime, Finish or Paused; a pause may fall inside an instant
  ├─ DigitalSide  engine          host watches and a stop tick (land, then suspend at (t, n+1)); force overlay in the Store
  └─ AnalogSide   TransientSide   host crossings (located as CROSS is); force rows stamped by the Assembly
```

`TransientSolver<'a>` borrows only the circuit; everything else in it is owned. So the parts can leave the borrow and come back: the event queue, the analog history, the Newton rows, the step controller and the jump memory are the same objects before and after a pause. Nothing is copied, encoded or recomputed. `ReentryState` stays what the periodic steady state uses.

**Rejected.** A solver thread that blocks on the host (the shape of `mcu-cosim`): every read would cross a channel, a dropped session would have to unwind a blocked thread, and `Session: Send` would hide a second thread. Re-entry from a checkpoint: a copy of the whole engine per stop, and it exists only between steps, while a wait can fire inside an instant.

## The contract (lands in phase 1)

A lane codes against these lines.

### piperine-api

```rust
// run_control.rs
#[derive(Debug, Clone, Copy, PartialEq)] pub struct Instant { pub time: f64, pub microstep: u32 }
#[derive(Debug, Clone, Copy, PartialEq)] pub enum SessionState { Ready, Suspended(Instant), Finished(Instant), Failed }
#[derive(Debug, Clone, PartialEq)] pub enum Wait {
    Change(String), Rise(String), Fall(String), Equals(String, HostValue),
    Record(String), Time(f64), Cross { probe: String, level: f64, direction: Direction },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Direction { Rising, Falling, Either }
#[derive(Debug, Clone, PartialEq)] pub struct Stop { pub at: Instant, pub reason: StopReason }
#[derive(Debug, Clone, PartialEq)] pub enum StopReason {
    Wait { index: usize, record: Option<Record> }, StopTime, Finished { record: Record }, Cancelled,
}
#[derive(Debug, Clone, Copy, PartialEq)] pub enum At { Start, Now, Time(f64) }
#[derive(Debug, Clone, Copy, PartialEq)] pub struct Progress { pub at: Instant, pub stop: f64, pub steps: u64 }

// run_sink.rs (the sibling's trait gains two methods with an empty default)
pub trait RunSink {
    fn record(&mut self, record: &Record) {}
    fn row(&mut self, row: &[TableCell]) {}
    fn progress(&mut self, progress: &Progress) {}
}

impl Session {
    pub fn state(&self) -> SessionState;
    pub fn run_until(&mut self, waits: &[Wait], stop: Option<f64>, sink: &mut dyn RunSink) -> Result<Stop, Failure>;
    pub fn run(&mut self, sink: &mut dyn RunSink) -> Result<Table, Failure>;
    pub fn read(&self, path: &str) -> Result<TableCell, Failure>;
    pub fn forceable(&mut self, node: &str) -> Result<(), Failure>;
    pub fn force(&mut self, path: &str, value: HostValue, at: At) -> Result<(), Failure>;
    pub fn release(&mut self, path: &str, at: At) -> Result<(), Failure>;
    pub fn set(&mut self, path: &str, value: HostValue, at: At) -> Result<(), Failure>;     // was set_at, set_text
    pub fn drive(&mut self, port: &str, value: HostValue, at: At) -> Result<(), Failure>;   // was drive, drive_pattern, source_at
    pub fn continue_to(&mut self, stop: f64) -> Result<(), Failure>;                        // moves the stop, runs nothing
    pub fn analyze_here(&mut self, analysis: RequestAnalysis, print: &[String], sink: &mut dyn RunSink) -> Result<Table, Failure>; // empty print: the run's entries the analysis can give
    pub fn table(&self) -> &Table;                                                          // the rows so far
}
// removed: set_at, set_text, drive_pattern, source_at; circuit and ir become pub(crate)

// cancel.rs (the sibling's type gains one method)
impl CancelToken { pub fn reset(&self); }                                                       // a cancelled run may go on

// failure.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub struct Code(&'static str);
impl Code { pub fn as_str(self) -> &'static str; }
impl Failure { pub fn code(&self) -> Option<Code>; }

// advanced.rs: what a host that runs an analysis of its own reads
pub struct Advanced;
impl Advanced { pub fn circuit(session: &mut Session) -> Option<&mut CircuitInstance>; pub fn ir(session: &Session) -> &Ir; }
```

**What each state takes** (AC 57, 58). `yes` runs; a code refuses and changes nothing.

| Call | Ready | Suspended | Finished | Failed |
| ---- | ----- | --------- | -------- | ------ |
| `state`, `metadata`, `outcome`, `table`, `top`, `spec` | yes | yes | yes | yes |
| `read` | params and carriers (AC 37) | yes | yes | P0012 |
| `subscribe` | yes | E0805 | E0805 | P0012 |
| `source`, `forceable` | yes | P0012 | P0012 | P0012 |
| `set`, `drive`, `force`, `release` | `Start`, `Now` (the same), `Time(t)` | `Now` is `(t, n+1)`; `Time(t)`; `Start` is E0806 | as Suspended; `Now` is the old stop's instant; P0012 after a `finish` | P0012 |
| `run_until` | yes | yes | P0012 naming `continue_to`, unless the stop was moved | P0012 |
| `run` | yes | yes: to the run's stop | as `run_until` | P0012 |
| `continue_to` | P0012 | P0012 | yes; E0806 for a stop not later; P0012 after a `finish` | P0012 |
| `analyze_here` | P0012 | P0012 | yes | P0012 |

An analysis that is no transient goes from `Ready` to `Finished(Instant { time: 0.0, microstep: 0 })`; there `continue_to`, `analyze_here` and the four actions are P0012. Every state refusal is built in one place, `SessionState::refuse(call)`.

| Code | Means |
| ---- | ----- |
| `P0012` | the session's state does not take this call; it names the call, the state and, for `Failed`, the stored failure |
| `P0013` | the node was not named by `forceable` before the run |
| `P0014` | a carrier wait or a carrier force in a run that started fused; it names `RequestOptions::fusion` |

### piperine-solver

```rust
// analyses/transient/live.rs
/// A transient a host runs in pieces: it owns the circuit, and between two calls the parts of the run.
pub struct LiveTransient { /* circuit, context, policy, parts: RunParts */ }
pub struct LiveOptions { pub options: TransientAnalysisOptions, pub context: AnalysisContext, pub policy: Policy }
impl LiveTransient {
    pub fn new(circuit: CircuitInstance, options: LiveOptions) -> Result<LiveTransient>;            // solves nothing
    pub fn advance(&mut self, until: &Until, hands: HostHands<'_>) -> Result<LiveStop>;
    pub fn act(&mut self, action: &LiveAction, at: ActAt) -> Result<SetOutcome>;
    pub fn extend(&mut self, stop: f64, max_step: Option<f64>) -> Result<()>;
    pub fn analyze(&mut self, analysis: &InstantAnalysis, hands: HostHands<'_>) -> Result<InstantResult>;  // analyses/last_instant.rs
    pub fn at(&self) -> LiveInstant;
    pub fn view(&self) -> StepView<'_>;                                                             // reads at the pause
    pub fn circuit(&self) -> &CircuitInstance;
    pub fn finish(self) -> Result<TransientAnalysisResult>;
}
pub struct LiveInstant { pub time: f64, pub tick: Tick, pub microstep: u32 }
pub struct Until { pub waits: Vec<HostWait>, pub stop: Option<f64> }                                // None: the run's stop
pub enum HostWait {
    Change(NetPlace), Rise(NetPlace), Fall(NetPlace), Equals(NetPlace, Vec<u8>), Record(Vec<NetId>), Time(f64),
    Cross { plus: Option<usize>, minus: Option<usize>, level: f64, direction: CrossDirection },
}
pub struct NetPlace { pub net: NetId, pub element: Option<u64> }
pub struct LiveStop { pub at: LiveInstant, pub reason: LiveReason }
pub enum LiveReason { Wait { index: usize, record: Option<SideObservation> }, Stop, End, Finish, Cancelled }   // Stop: `until`'s; End: the run's
pub enum LiveAction {
    Write { net: String, value: ParamValue }, Set { path: String, param: String, value: ParamValue },
    Force { place: NetPlace, bytes: Vec<u8> }, Release { place: NetPlace },
    ForceNode { node: String, value: f64 }, ReleaseNode { node: String },
}
pub enum ActAt { Now, Time(f64) }
pub struct HostHands<'h> { pub sink: Box<dyn Sink + 'h>, pub observer: Box<dyn StepObserver + 'h> }
pub enum InstantAnalysis { OperatingPoint, Dc { path: String, param: String, points: Vec<f64> }, Ac(AcSweepOptions), Noise(NoiseAnalysisOptions) }
pub enum InstantResult { OperatingPoint(DcAnalysisResult), Dc(Vec<DcAnalysisResult>), Ac(AcAnalysisResult), Noise(NoiseReportResult) }

// circuit/instance.rs
impl CircuitInstance { pub fn forceable(&mut self, node: &str) -> Result<()>; }                     // re-binds with one row more
```

The result names in `InstantResult` are the ones `ac.rs`, `noise.rs` and `dc.rs` return today; T1 writes them down if a sibling renamed one.

```rust
// protocol/sides.rs: DigitalSide gains
fn watch_host(&mut self, waits: &DigitalWaits);          // replaces the watches of the last call
fn stop_first_microstep(&mut self, tick: Tick);          // the instant `tick` suspends after its microstep 0
fn force(&mut self, place: NetPlace, bytes: &[u8], at: Tick) -> Result<()>;
fn release_force(&mut self, place: NetPlace, at: Tick) -> Result<()>;
// InstantOutcome gains `host_stop: Option<HostStop>`; ObservationKind gains `Force { bytes }` and `Release`
pub struct DigitalWaits { pub watches: Vec<(u32, DigitalWatch)>, pub stop: Option<Tick> }           // u32: the wait's index
pub struct HostStop { pub fired: Vec<u32>, pub microstep: u32 }
// AnalogSide gains
fn watch_crossings(&mut self, watches: &[(u32, HostCrossing)]);
// AcceptedSolution gains `host_crossings: Vec<u32>`; SideLandingCause gains `HostStop` (a time point), beside HostWaiter (none)
// protocol/transient.rs
pub enum Ended { StopTime, Finish(f64), Paused(PausedAt) }
```

### piperine-digital-solver

```rust
// host_watch.rs
pub struct HostWatch { pub place: (DigitalNetId, Option<u64>), pub condition: WatchCondition }
pub enum WatchCondition { Change, Rise, Fall, Equals(Vec<u8>), Record }
impl EngineDigital {
    pub fn watch_host(&mut self, watches: Vec<(u32, HostWatch)>, stop: Option<DigitalTick>);
    pub fn host_force(&mut self, net: DigitalNetId, element: Option<u64>, bytes: &[u8], at: DigitalTick) -> Result<(), DigitalError>;
    pub fn host_release(&mut self, net: DigitalNetId, element: Option<u64>, at: DigitalTick) -> Result<(), DigitalError>;
}
```

`EngineDigital::wait` on an event net stays, for a host of the solver.

---

## The solver's part

### 1. A force and the levelized order

**Where.** In `Store::write` and `Store::write_element`. Every writer ends there: a commit (`FunctionRun::write_net` from `apply_due`), a definition or a `resolve` (`land_observed`), a pass of a relaxing cycle (`land_in_pass`, which skips `write_net`). A check any higher misses the last.

**What.** `ForceOverlay` holds, for each forced place, the bytes its writers last gave: the value *under* the force. While a net is forced, a write goes to the value under and answers "no change". A force saves the visible bytes as the value under and writes the forced ones; a second force writes the visible bytes only; a release writes the value under back. Force and release go through `FunctionRun::write_net`, so a change is stamped, observed and dirties the readers.

**The order does not change.** `DirtyOrder` is a dag of functions and nets, built once at bind. A force changes the value of one net, never an edge: the writer keeps its level and still runs when its inputs change, and the readers are woken by the force and by the release alone. So the order of functions, reactions and commits is that of a run in which the net's writers happened to compute the forced value.

Three places read a net's bytes as the base of a write and must read the value under (`Store::written`):

| Place | Why |
| ----- | --- |
| `apply_due`, the value the commits of a microstep settle over | a commit of some bytes of a forced struct would copy forced bytes into the value under |
| `invoke`, the fill of the write buffers | the same, for a function that writes part of a net |
| `RelaxGroup::snapshot` | a cycle through a forced net must relax on what its drives write; on the visible bytes it would stop early, or never move |

**Rewind.** The bytes under a force are journaled as element writes are (`Journal<ForceUndo>`), so a look-ahead that rewinds and a rejected step take back a force made inside them. `Store::clone` (checkpoint, shadow, replay) copies the overlay.

**Timing.** A force is a queue entry beside a commit: `Pending` gains `kind: PendingKind::{Commit, Force, Release}`. It is ordered with the host's commits of its instant by `call`, applied by `apply_due` after the commits of its microstep to that net, and it keeps a microstep alive.

**Cost.** One test of an empty overlay per write. T37 compares `digital_bench` before and after, once, alone on the machine.

### 2. Waits

**Conditions** are evaluated at the end of each microstep, after its functions and its reactions, against what the store saw in the microstep: `Store::changed` with `previous` for an edge, the value for `Equals`, the record commits of the microstep for `Record`.

- A net no reader tracks is `QUIET`: it keeps no change stamp, no previous bytes, and its commits do not keep the instant running. A watch therefore carries its own copy of the net's last bytes, and `live_at` counts a watched net as live. This can add one empty microstep; it changes no value.
- The initial value counts as a change and as no edge.

**Landing.** A look-ahead must stop before an instant that fires a watch: `LandingTest` gains the watches (cause `HostWaiter`: the step lands, the instant is no time point and `settle` does not fire). A `Record` watch is known only after the reactions, so the look-ahead tests it there and rewinds the instant, as it does for `finish`.

`LandingTest::new` puts the `Declared` rule in force when an event net is waited on. A `HostWatch` does not: with it every analog run with a wait would land on more instants than the run without, and AC 19 compares the two.

**A time and a stop tick.** `next_due` counts the stop tick; the look-ahead lands there with cause `HostStop`, a time point. `run_instant` suspends after microstep 0.

**Suspension.** The engine's own: `suspended_for_host((t, n + 1))`. A host commit made then is due at `(t, n + 1)` already (`host_commit`).

### 3. A pause inside an instant

`run_whole_instant` is where a suspension surfaces, and it is called from the rounds of an accepted step, from the retakes of `read_instant` (§15.2 rule 4), from the settle phase and from the operating point. Today their state is in the locals of four methods. It becomes a value:

```rust
/// A step whose attempt was accepted and whose instant is not over.
struct StepInProgress<D, A> { step: StepInstant, end: StepEnd, final_mark: bool, crossings: Vec<EventNetId>, checkpoint: TransientCheckpoint<D, A>, outcome: InstantOutcome, stage: InstantStage }
enum InstantStage { Rounds, Reading { readings: Readings, round: Round }, Settling, Over }
```

`Protocol` holds `Option<StepInProgress>`, `rejections`, `forced` and `JumpRetake` as fields. `transient_loop` first finishes the step in progress, then goes on. Each stage runs until the instant is quiet, reports a host stop, or moves to the next stage. The order of calls to the two sides is the order of today; `protocol_*` tests hold it with their scripted sides.

- A pause comes only after the attempt was accepted, so no step the host saw is rejected. A *retake at the same time* may still follow (a crossing that changes what `analog` reads): then the node voltages at `t` are solved again after the host read them. The spec's `read` is "at `(t, n)`", and that is what it gave.
- Observations up to the pause are flushed at the pause, so a record is with the sink before `run_until` returns. The row of `t` is made when its instant ends.
- **Operating point** (R5): the watches of time 0 are collected through its rounds and reported once, after it settled; the instant is then reopened at the next microstep (`DigitalSide::reopen`), which is where a host action at `Now` lands.
- **The stop of `run_until`**: the whole instant runs, settle phase included, then the pause. Going on reopens it only if the host acted.

### 4. Re-entry: what stays between two calls

| Part | Holder today | While paused |
| ---- | ------------ | ------------ |
| digital engine | taken out of `circuit.abi` into `DigitalSolverAdapter` | the adapter, in `RunParts` |
| Newton rows, plan, policy, `phase`, `prev_time_step`, `last_read_jump`, `uic_clamps`, `uic_hold` | `TransientSolver`, `TransientSystem` | moved out field by field |
| `DeviceRun` (time loop, located crossing, cap, retake memory, `op`) | `TransientSide` | moved |
| device assembly (term histories, limits, slots) | `circuit.abi.analog` | stays in the circuit, which `LiveTransient` owns |
| `now`, `now_tick`, `epoch`, `samples`, `delivery`, `finished`, `settle_delivered`, `statistics`, the step in progress | `Protocol` | `ProtocolParts` |
| `terms_evaluated` (`hw-terms`): whether the assembly's terms hold the last accepted solution | `TransientSolver` | moved: a solver made anew has `false`, and the first step after a pause would read `None` for every flow |
| sink and observer | boxes lent for one call (`'s`) | none |

`TransientSolver::from_parts` and `into_parts` are the only two places that list the fields, each by exhaustive destructuring, so a field added later does not compile until it is placed.

`TransientSolver::solve` becomes `begin`, `advance` and `finish` over the same code: the periodic steady state, the solver's tests and the interactive run share one path.

### 5. Continuing

`extend(stop)` rounds the new stop to its tick (T2), refuses one not after the last, sets `TimeLoop::stop`, `stop_instant`, `TransientSystem::tfinal` and the option, and recomputes the default largest step (R4). The old stop's tick was the end of a step, so it is a time point.

`Protocol::transient` drops the settle commits held at the stop today. It keeps them; `finish` and `analyze` decide. `land_settle_commits` at the first time point after the stop then gives AC 41 with no new rule.

**The first row.** A run re-entered from a captured step reads `None` for a term's flow at its first step, and a `DDT` term has no companion current there (`hw-terms` patches both for the periodic steady state, `evaluate_recorded_terms` and `close_terms`). A continuation has neither problem because it makes no such step: the row of the old stop was made with the stage that led to it, the recorder keeps it as the left end of the next grid interval, and the first new step is an ordinary one. Two things could still bring it back, and each has a test: `terms_evaluated` not moved with the parts, and an analysis at the last instant, which evaluates every term elsewhere (section 7).

The epoch (runs past 2^52 ticks) is told the new stop at the next `rebase`; `extend` past an epoch passes `self.offset(stop_tick)`, not seconds from zero.

### 6. A node force

`CircuitInstance::forceable(node)` records the node in the recipe and re-binds, as a structural `set` does. The bind then adds, per node, last in the netlist so no index moves:

- a branch unknown `force(<node>)`;
- a discrete net `$force:<node>` with the layout `{ value: f64, on: u8 }`, read by the analog side, zero at the start.

The `Assembly` stamps one row pair per forced node in every analysis: `+i` in the node's equation, and `v(node) = value` when `on`, else `i = 0`. A force is a force of the net by the host, as of any carrier, and a release its release: each action is recorded on its own, and a release is judged against the forces given for before it. The net is on no pin of an instance, so it is forced beside a fused unit too. The rest is what a commit of a net `analog` reads already does: it is a landing and a time point, it is delivered with `Restart::Integrator` (the step that reads it reads a jump), a rejected step takes it back. In the small-signal system the row is `v = 0` or `i = 0`.

Two potential sources on one node make the matrix singular: `E0503` names `force(<node>)` through `NameMap::describe`. `i(...)`, `print` defaults, `piperine info` and a sink never list the net or the branch (names starting `$force:`).

### 7. An analysis at the last instant

`LiveTransient::analyze` (`analyses/last_instant.rs`):

1. sets aside the engine (`EngineDigital::set_aside`: the originals leave, with their journals, and the analysis works on copies), the whole assembly (`Assembly::set_aside`: what `AssemblySnapshot` holds, the slots, and what a term's flow is read from, the last evaluation of each function and the `stage`), `host_writes`, `host_changes`, `sweep_solution`, and the recipe's values a sweep writes. The Newton rows stay in the run's parts, which an analysis never touches: it builds solvers of its own;
2. lends the engine to the circuit and runs `DcSolver::at_instant(circuit, context, InstantPoint { time, tick, solution, linkage })`: the discrete side continues (`continue_sweep`, `continuing`), the protocol starts at `tick`, and each solved point is a fresh instant from microstep 0 of that tick, as every round of an operating point and every sweep point is. Newton starts from `solution`, the transient's final one; a sweep point after the first starts from the point before (Part V §16.1 rule 5) and, when Newton does not converge from there, from `solution`. The homotopies come only after that fails;
3. for `Ac` and `Noise`, builds the small-signal solver on that point (`AcSolver::at_point`, `NoiseSolver::at_point`) instead of solving one; `now()` in the sweep is the instant (§16.2 rule 3);
4. puts everything back, also after a failure or a cancel.

**`is_static()` is false while the solve is an equilibrium.** `SolveEnvironment::is_static` means two things today: what a device reads and that the solve is an equilibrium (`Assembly::accept` hands it to the convolution history). It splits into `is_static` (read by devices) and `equilibrium` (used by the solver). `InstantMode::is_static` is the reactions' side of the first.

What this means for a model, to be written in Part V: an `idt` with `ic` is not held, so in an equilibrium outside a feedback loop it is singular (`E0503`), as one with no `ic` is; `transition` and `inertial` hold their value instead of following their input; `zi_nd` does not rewrite its history.

### 8. Crossings a host arms

`DeviceRun` gains the armed watches: the value before (`v(plus) - v(minus) - level`, negated for falling), beside the `CROSS` watches of the devices. `device_locate` takes the earliest over both lists with one estimator and one `ttol`. `run.locates` is true while one is armed, so steps end on the tick grid from then on, as for any design with a `cross`. The accepted step reports the index; the protocol calls `stop_first_microstep(tick)`.

---

## The API's part

- **One run object.** `Session` holds `run: RunStage` (`Ready { circuit, given }`, `Live { transient, recorder, .. }`, `Over`, `Failed`). `run` of a transient is `run_until(&[], None, sink)` and a clone of the table; the other analyses keep their runners.
- **Fusion** (AC 66, 67). The session is bound fused at open, as today. When the first `run_until` has a wait or a stop, or a carrier force was given, it re-binds the same compiled library with `FusionChoice::Members` (the library holds both forms: `Compiled` prints members and units, `PlanNetlist::with_fusion` chooses) and gives the recorded `Ready` actions again; `FusionOff::Interactive` is the reason in the report. No `rustc` runs.
- **Actions.** `HostAction` gains `Force`, `Release`, `ForceNode`, `ReleaseNode`. A `set` made while suspended recomputes the derived params of the schedule after it, through the same `timed_changes`, started from the values of now.
- **Reads.** `Probe::resolve` then `Column` over `LiveTransient::view()`: the reader a printed column has, so a read and a cell are the same value. A `let` that the run does not print has no operating-point variable (it is compiled in only when asked for): `E0801` says to add it to `print`.
- **Force records** (`spec-closure` T383, C270). The solver's `Force` and `Release` observations become a `Record` of the stream `sim`, on the path the warning record of T366 takes: `kind` (`"force"` or `"release"`), `target` (the path) and, for a force, `value` (its text, `HostValue::shown`), all `str`. Like a warning it is delivered whether or not the run's `streams` names `sim`, and appears in `record_file`. It has no `finish` field, so it ends nothing.
- **Recorder.** It is owned by the session and lent to a call. It keeps its rows as a `Table`, so `table()` borrows; `extend_stop` moves the grid's last multiple; `finish` becomes `close`, which runs the checks of the end each time a run reaches its stop and leaves the recorder open. `row` is called where a row is written to the table file today: when no late change can reach it.
- **Cancel.** The flag is read after each accepted step and, in the look-ahead of a design with no analog unknown (one step for the whole run), before each instant. The solver ends the call as `LiveReason::Cancelled`; `Protocol::refuse_cancelled` pauses instead of failing when the run is live. `run` in a batch still answers `Failure::Cancelled`. A cancel during the operating point of time 0 ends it before its next Newton attempt, inside gmin and source stepping too: `LiveTransient` never began, the session binds the design again (`Session::never_ran`), gives it everything the host said and is `Ready`. One seen once it settled pauses at time 0. In `analyze_here` and in the analyses that are no transient there is nothing to pause: `Failure::Cancelled`, and after `analyze_here` the session is `Finished` as before, its state restored. `hw-core` keeps a token cancelled for good, so `CancelToken::reset` lets the host go on; `run_until` with a token still cancelled stops after one step.
- **`Session: Send`.** The two `Rc` tables of `Tolerances` and the `Rc` of `Settled` become `Arc` (`Arc<Mutex>` for the second); `HostHooks` lives only inside a call. A compile-time assertion holds it.

## The Python host

| Rust | Python |
| ---- | ------ |
| `SessionState`, `Instant`, `Stop`, `StopReason`, `Progress` | frozen dataclasses; `Stop.reason` is `"wait"`, `"stop"`, `"finish"` or `"cancelled"`, with `index` and `record` |
| `Wait::*` | `Wait.change(path)`, `rise`, `fall`, `equals(path, value)`, `record(stream)`, `time(t)`, `cross(probe, level, direction="either")` |
| `At` | `piperine.START`, `piperine.NOW`, or a number of seconds |
| `run_until(&waits, stop, sink)` | `run_until(waits=(), stop=None, sink=None)`; one `Wait` is taken as a list of one |
| `read`, `forceable`, `force`, `release`, `set`, `drive`, `continue_to`, `analyze_here`, `state`, `table` | the same names; `set` and `drive` default to `START`, `force` and `release` to `NOW` |
| `RunSink` | any object with one or more of `row`, `record`, `progress` |
| `CancelToken` and an interrupt | the waiting thread checks signals every 50 ms, cancels a token of the session's own (`CancelToken::nested`: the caller's is never touched), waits for the `Stop`, takes its cancel back, then raises `KeyboardInterrupt` |
| `Advanced` | reviewed exception: infrastructure |

The session keeps its worker thread. A sink call takes the GIL, which the waiting thread has released. A call back into the session finds it busy: `HostError` names the rule. An exception raised in a sink cancels the run and is raised by the call.

---

## Files

Lanes own disjoint files (`tasks.md`). New files: `piperine-digital-solver/src/{host_watch,force_overlay}.rs`; `piperine-solver/src/analyses/transient/{live,host_crossing}.rs`, `analyses/last_instant.rs`, `protocol/transient/instant_stage.rs`; `piperine-analog-solver/src/device/{force,analysis_mark}.rs`; `piperine-api/src/{run_control,advanced}.rs`, `session/{live,force,waits,read,last_instant}.rs`; `piperine-python/src/{control,sink}.rs`, `python/piperine/control.py`.

## Oracles

Every number is a closed form or ngspice. No tolerance is added.

| Claim | Oracle |
| ----- | ------ |
| node force on an RC (1 kΩ, 1 µF, 1 V), forced to 0 V over 1 to 2 ms | `v = 1 - exp(-t/1ms)` before, 0 during, `1 - exp(-(t-2ms)/1ms)` after; `TRAN_VOLTAGE` |
| crossing of 0.5 V rising on that RC | `t = 1 ms · ln 2 = 693.147 180 56 µs`, late by at most `ttol` plus one tick, plus the step's own error under `TRAN_VOLTAGE` (0.5 V slope 500 V/s) |
| carrier force | a counter of a 100 ns clock whose enable is low over 1 to 2 µs: 20 counts at 3 µs, exact |
| continuation, `ClockGen` | edges at the multiples of the half period, exact ticks |
| continuation, `tran_rc` | `1 - exp(-t/RC)` and the run in one go, `TRAN_VOLTAGE` |
| settle commit at the old stop | the instant of the first time point after it, exact |
| `ac` at the last instant of `tran_rc` | `1/sqrt(1 + (ωRC)²)`, `-atan(ωRC)`; ngspice `.ac`, `AC_MAGNITUDE`, `AC_PHASE` |
| `ac` at the last instant of a ramped diode | the conductance at the final bias `(Id + Is)/(n·Vt)` in the divider, `AC_MAGNITUDE`; ngspice's `.ac` at that bias |
| `noise` at the last instant of a resistor divider | `4kT·(R1‖R2)`, `NOISE_CLOSED_FORM` |
| restore after an analysis | the bytes of the continuation without it |
| buck S1 | the limits of `examples/buck/SPEC.md` §10 |

## Risks

| Risk | What bounds it |
| ---- | -------------- |
| **The pause inside an instant** (T9) rewrites the core loop of every transient. A reordered call would move results far from the host. | The scripted-side tests of `protocol_*` pin the call order; the twins print their old bytes; Opus writes it and another Opus verifies it before the API is judged |
| A part forgotten in `into_parts` gives a run that is right until the second pause | exhaustive destructuring; a test pauses at every accepted step of `tran_rc` and of a mixed design and compares discrete state bit for bit |
| A stop moves analog step positions (R1), so a chaotic or marginal design may differ visibly after a stop | stated in the spec and the Book; `Record`, `Change` and edge waits add only the landing itself |
| A force on a net inside a relaxing cycle or of an array element goes through the paths that skip `write_net` | the overlay is in the `Store`; three tests name those paths |
| `AssemblySnapshot` holds no slots: a `Dc` at the last instant would leave its values in the analog copy | step 1 of section 7; AC 54 is a byte comparison |
| Splitting `is_static` touches every `SolveEnvironment` built (12 places) | the compiler finds them; twins unchanged |
| The engine's journal stays open while a step is paused | it grows with what the host writes at the pause only |
| A host loop with many stops: each re-assembles the solver | moves only; T12 measures 10 000 stops and reports the cost per stop |
| Lanes write without a compiler against a contract no compiler saw | phase 1 is read against the code by a second agent (T4) before the lanes open; the merge lane has the first build |
| The siblings change `session.rs`, `recorder.rs` and the Python session first | this feature starts after their merge; T1 re-reads the files and corrects the contract before any lane |

## Changes to `docs/spec` and the Book

Part VI §19 rule 15, the sentence of T383 held back in `amendment/part_vi_io.md` of `spec-closure` (rules 2 and 4 landed on `origin/sc-join`), with the field `value`; Part V §16.4 (the three answers, what `idt`, `transition` and `zi_nd` do), §16.1 rule 3, §15 Resolution of S6; Appendix G G.33 to G.35 closed; Part VIII §23.1 rule 2 (what a host waits on; what a stop may move), the states, the codes `P0012` to `P0014`, a synchronous sketch in place of the `await` one; Appendix C cites none (no run key is added). ABI Annex D already names the host waiter; one sentence says a host watch does the same on a discrete net. The Book's host chapter gains one section and changes five rows of its table of calls.
