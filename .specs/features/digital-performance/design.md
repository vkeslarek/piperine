# Digital Performance Design

**Spec**: `.specs/features/digital-performance/spec.md`
**Status**: Draft (waiting for the user's approval, with `tasks.md`)
**Evidence**: `static-analysis.md` (cited as SA §n), `diagnosis.md`

Written 2026-12-07. Nothing here was built or run. It expands the design direction of the same day into
types, owners, data flow, error paths, guards and tests, one section per story. Every decision of
`spec.md` binds it: Q1 to Q5, OQ1 to OQ4, DP-P2 AC 9, the delivery order.

It is written against the tree **as `feature/device-abi-simplification` leaves it** (read at `5bd563c86`):
`RawFunctionFrame`, `RawReactionFrame`, `DeviceHandle`, `DeviceImplementation`, `FunctionFrameLens`,
`ReactionFrameLens`, `FrameLengths`, `InstanceReading`, the trait `DigitalSide` and its adapter
`DigitalSolverAdapter`. T1 re-takes every path and name on the merged `main` and corrects both files
before any code is written. Type names follow the code rules (full words, one purpose, no free function,
a `///` on every item); a task may rename one when the naming guard asks, never merge two.

Decisions of `.specs/STATE.md` this design conforms to: MD-60 (three solver crates, events the only
boundary), MD-61 (`piperine-abi` under the three), MD-62 (the device ABI is the only device contract),
MD-63 (plan and transpile), MD-90 (the ABI is rewritten in place, no version moves). One point touches
MD-62 and is a question for the user (D4 in "Questions for the user"). No confirmed lesson exists in
the lessons store.

---

## 1. Architecture Overview

Two halves. **The event engine gets cheap** (DP-P1 to DP-P4): same algorithm, same order of every
effect, other data structures. **The synchronous logic leaves the event engine** (DP-P5, DP-P6): the
plan groups fusable instances into domains, the transpiler prints each domain as one more device type of
the library, and the netlist places that device instead of its members. The engine still runs every
microstep; a fused unit is one function call and one reaction call where its members were thousands.

```mermaid
flowchart TD
    IR[Ir + BodyPlans] --> FP[FusionPlan  piperine-plan]
    FP --> TP[FusedUnitPrinter  piperine-transpile]
    TP --> LIB[device library: one type per body + one per domain and mode]
    FP --> NL[PlanNetlist::circuit  FusionChoice]
    LIB --> NL
    NL -->|members, or units + FusedDevice side table| CB[CircuitBuilder  piperine-solver]
    CB --> ENG[EngineDigital  piperine-digital-solver]
    ENG -->|ObservedEvent by id, WatchSet| AD[DigitalSolverAdapter]
    AD -->|InstantDelivery per instant| PR[Protocol + SinkDelivery]
    PR -->|SinkInterest| RD[RecordDelivery + Recorder  piperine-api]
```

Dependency arrows are unchanged: `piperine-plan` depends on `piperine-solver`, `piperine-abi` and
`piperine-ir`; the sub-solvers depend on `piperine-abi` alone; generated code links `piperine-abi` and the
embedded runtime. No new crate. No `unsafe` outside `raw.rs`, `thunk.rs`, `caller.rs`.

### Principles

1. **Exact by construction, then proven by the oracle.** DP-P1 to DP-P4 swap data structures and keep
   the order of every effect. DP-P5 and DP-P6 are held byte for byte to the event engine by a
   differential run.
2. **No new ABI entry (Q2(a)).** The raw layout and `piperine_abi_1` do not move.
3. **State stays in the solver's store.** A device keeps no value. Checkpoint, rewind and the journals
   call no device, fused or not.
4. **A gate is a printed line** (non-negotiable 5). A story's bench task makes its line print `PASS`.
5. **Fail loud.** What fusion does not cover stays on the event engine, named with its reason in the
   fusion report and with an owner in `GAPS.md`. A run that cannot be fused whole says why.

### Order of work

Q5(a): step 0 (the bench and the baseline), DP-P1, DP-P2, DP-P3, DP-P4, measured, then DP-P5, DP-P6.

---

## 2. Code Reuse Analysis

| Component | Location | How it is used |
| --------- | -------- | -------------- |
| Bench of 2026-11-22 | `git show 44ec126a7:crates/piperine-api/tests/digital_bench.rs` | The twelve cases and their calls per cycle; rewritten as types (SA §8 N4) |
| Verilator twins, profile scripts | `verilator/gen.py`, `verilator/run.sh`, `profile/*.sh` | Extended with the series sizes and `pipeline100_require`; run as they are |
| `HeapCounter` | `crates/piperine-heap-fixtures/src/lib.rs` | Gains an allocation count; the memory target of `piperine-api` already installs it |
| `Journal`, `Store::mark`, `Queue::mark` | `crates/piperine-digital-solver/src/{journal,store,queue}.rs` | Unchanged: DP-P1 only stops opening the outer mark |
| `Dag::build` | `crates/piperine-digital-solver/src/dag.rs` | Its ordering rule (components, ties by smallest member) is the rule of `FusedOrder` |
| `InstanceReading`, `FrameLengths` | `crates/piperine-digital-solver/src/reading.rs`, `crates/piperine-abi/src/shape/frame_lengths.rs` | The source of every `CallPlan` |
| `DeviceHandle::evaluate_packed` | `crates/piperine-abi/src/caller.rs` | The model of a call that allocates nothing; the analog side keeps it |
| `ExpressionPrinter`, `DigitalPrinter` | `crates/piperine-transpile/src/print/` | A member's statements are printed by the same printer over another read binding (`SlotAccess` beside `FrameAccess`) |
| `runtime::Commits` | `crates/piperine-transpile/src/runtime/commits.rs` | Inline entries (DP-P3); the model of `PassGroups` (DP-P5) |
| `ScriptedDevice` and the `HORIZON` readers | `crates/piperine-device-fixtures/src/{scripted,digital}.rs` | The fixture devices of the solver-level test of DP-P2 AC 9 (T16); the call counters of the DP-P2 tests |
| Parity harness (`Session` runs from source, sinks) | `crates/piperine-parity/src/{source,sinks,host}.rs` | The differential target of DP-P5 |
| `ON_DEMAND_TARGETS`, `target_plan.tsv`, the `--no-run` lines | `crates/piperine-repository-guards/tests/suite/suite_hygiene.rs`, `crates/piperine-repository-guards/data/target_plan.tsv`, `examples/buck/README.md` | Each new `test = false` target is registered in the three, in the task that creates it |

---

## 3. Step 0: the bench of record

**Owner**: `crates/piperine-api/tests/digital_bench.rs` (timed) and
`crates/piperine-api/tests/digital_bench_heap.rs` (counting allocator), both `test = false`. Shared
modules under `crates/piperine-api/tests/digital_bench/`. One `#[test]` per target; it prints.

### Types

| Type | Purpose |
| ---- | ------- |
| `BenchCase` | A name, its MSL source, the top, the cycles, the probe and its expected value, reactions and functions per cycle, the elements it scales with (flops, stages, definitions) |
| `BenchCases` | The table: `counter64`, `fsm` (without `known_or`), `dpwm`, `sparse10000`, `pipeline100_require`, and the series below |
| `BenchSeries` | `flops`, `pipeline`, `chain` at 10 (pipeline, chain), 100, 1 000, 10 000, 100 000 elements; knows which sizes are **heavy** (100 000) |
| `BenchRun` | Compiles a case once through `Session`, runs it, best of three; returns a `BenchMeasurement` |
| `BenchMeasurement` | `compile_s`, `run_s`, the probe's last value; derived `ns/cycle`, `ns/call`, `ns/element` |
| `BenchBudget` | A wall budget per case (`DIGITAL_BENCH_BUDGET_S`, default 600): a one-cycle probe run estimates the case; over budget it is printed `SKIPPED (budget: estimated <n> s)` and never counted as passed |
| `BenchBaseline` | Reads `.specs/features/digital-performance/baseline.tsv` (case, ns/cycle, ns/call): the run before the feature (OQ3) |
| `BenchGate`, `BenchVerdict` | A criterion, a case, a figure, a bound; `PASS`, `FAIL`, `SKIPPED(reason)` |
| `BenchReport` | Prints every line; exits non-zero under `DIGITAL_BENCH_GATE=1` when a gate is `FAIL` |
| `VerilatorTwins` | Finds `verilator` on `PATH`, runs `verilator/run.sh` once per session, parses its table; absent, every line that needs it is `SKIPPED (no verilator)` |
| `BenchTrend` | One series: our ns/cycle and Verilator's per size, the ratio per size, the log-log slope of each by least squares, the trend gate |

### Selection and weight

`DIGITAL_BENCH=<prefix>` selects cases; `DIGITAL_BENCH_CYCLES=<n>` overrides the cycles;
`DIGITAL_BENCH_HEAVY=1` adds the 100 000 cases, which never run otherwise. The machine has 7.5 GB and no
swap: a bench run is always alone, wrapped in `/var/tmp/piperine-lowmem.sh`, and the heavy cases are a
run of their own.

### Lines

- Per case: `CASE <name> cycles=<n> compile_s=<s> run_s=<s> ns/cycle=<x> ns/call=<x> calls/cycle=<n>
  baseline_ns/cycle=<x> factor=<x> verilator_ns/cycle=<x> ratio=<x> probe=<value>`.
- Per gate: `GATE <criterion> <case> <figure> <= <bound> PASS|FAIL|SKIPPED (<reason>)`.
- Printed and not gated: `PRINT <criterion> <case> <figure> (aim <aim>)`; the exit code never reads it.
- Per series: `SERIES <name> slope_ours=<b> slope_verilator=<b>`, then
  `GATE DP-P5.11 <series><N> ratio(N)/ratio(100) <= 1.5` for N = 1 000, 10 000, 100 000.
- Per case after DP-P5: `FUSION <case> domains=<n> closed=<n> fused=<instances> left=<instances>`, then
  one `LEFT <instance> <reason>` per instance left out.

The heap target prints `GATE DP-P1.2`, `GATE DP-P1.3` (peak live bytes of the host process between two
run lengths, from `HeapCounter::peak_since`) and `GATE DP-P3.3` (allocations per device call, from the
new `HeapCounter::allocations_since`). DP-P1 AC 1 is the timed target run under `ulimit -v 2097152`
with `DIGITAL_BENCH=counter64 DIGITAL_BENCH_CYCLES=20000000`, printing `GATE DP-P1.1`.

### The baseline (OQ3: "um run antes")

T10 runs the bench on the engine of the day with the Verilator twins of the same session and writes
`baseline.tsv` and a dated section of `diagnosis.md`. The quadratic paths make the large cases
impractical before DP-P2 (`flops10000` took 1.9 s per cycle on 2026-11-22; `flops100000` is estimated a
hundred times that): `BenchBudget` prints them `SKIPPED (budget)` in the baseline, and their `factor` is
printed `n/a` afterwards (question D6).

**Error paths**: a probe that does not hold its expected value fails the target by assertion, naming
the case. A case that does not compile is a finding reported to the user, never dropped from a series.

---

## 4. DP-P1: bounded memory and streaming

The cause is one protocol step from 0 to the stop under one mark (SA §3). The step stays one step (a
table without a grid has one row per accepted step; `HORIZON` in a look-ahead is the step's end), so the
fix is inside it.

### Types and owners

| Type or method | Crate / file | Purpose |
| -------------- | ------------ | ------- |
| `Checkpoint::discrete: Option<D::Mark>` | `piperine-solver`, `protocol/transient.rs` | The discrete mark exists only while the analog side has unknowns |
| `AdvanceStep` | `piperine-digital-solver`, `engine/advance.rs` | `Ran(DigitalTick)`, `Reached`, `Landing { tick, cause }`, `Final(tick)`: what one instant of a look-ahead did |
| `EngineDigital::advance_instant(to) -> Result<AdvanceStep, DigitalError>` | same | One iteration of today's loop; `advance` becomes the loop over it and stays for its callers |
| `InstantDelivery` | `piperine-solver`, `protocol/sides.rs` | A trait: `instant_finished(&mut self, tick: Tick, drain: &mut dyn FnMut(&mut Vec<SideObservation>))` |
| `DigitalSide::advance(&mut self, to, delivery: &mut dyn InstantDelivery)` | same | The adapter loops over `advance_instant` and calls `delivery` after each `Ran` |
| `SinkDelivery` as `InstantDelivery` | `protocol/sink.rs` | Collects what the adapter drains and flushes up to the instant's time, when the step has no unknown; with unknowns it only collects, as today |
| `PendingChanges` | `piperine-api`, `recorder.rs` | Replaces `Recorder::changes: Vec`: per column the latest change at or before each grid row still to be made; with no grid the latest change per column |

### Data flow

1. `Protocol::transient_loop` asks `self.analog.has_unknowns()` before `self.checkpoint()`. With none,
   the checkpoint holds `discrete: None` and no engine mark opens. Each sub-mark of
   `advance_instant` then closes at depth 0 and `Journal::close` empties the store and queue journals
   (AC 5). `Protocol::restore` is reached only under `unknowns` (SA §3); a `None` there is a defect and
   returns the solver's error, never a silent no-op.
2. `plan_step` calls `self.discrete.advance(tick_c, &mut self.delivery)`. After each instant that ran
   and was kept, the adapter hands its drained observations to the delivery, which flushes them to the
   sink up to that instant's time (AC 4). The horizon cap passed to the microsteps stays `to`.
3. An instant that is a landing or finishes the run is rewound by `advance_instant` and delivered when
   the protocol runs it, as today. The flush is a stable sort by time and instants only increase, so the
   order at the sink is today's.
4. `Recorder::change` writes into `PendingChanges`; a grid row is written as soon as a change arrives
   past it. `settle` reads the same values as today (AC 7).
5. With unknowns the `Some(mark)` path is today's code, untouched (AC 6).

### Error paths

A fault inside an instant returns from `advance` as today; every instant before it has been delivered
(Edge Case "stopped by the host": T1 names the host's stop path; if the host has none, the test stops
the run by a device fault at a later instant). A sink that fails is the sink's own (`RecordDelivery`
keeps the first failure, as today).

### Tests

- solver: the journal lengths after each instant of a digital-only run are zero
  (`EngineDigital::journaled_nets`, `Queue::journal_len`); a mixed run takes and restores its mark as
  today (existing tests, unedited).
- solver: a sink that records, for each observation, how many instants had finished and were not yet
  delivered: at most one. The sequence of a digital-only run equals the sequence captured before the
  change (a pinned list in the test).
- api: `PendingChanges` gives the rows `settle` made before, on a grid and without one, for a net that
  changes many times between rows; it never holds more than one change per column and pending row.
- bench: `GATE DP-P1.1`, `.2`, `.3`.

---

## 5. DP-P2: the quadratic paths

Shared idea, introduced here and used by DP-P4: **the engine works in net ids and positions; names are
for the edge**.

| Path (SA) | Change | Type, file |
| --------- | ------ | ---------- |
| `HORIZON` fixed point (§4.1) | `ReactionReading::reads_horizon`, set at bind from the reaction's reads (`CellSource::Ambient(Aspect::Horizon)`). `cut_horizon` iterates over the reversible jobs that read `HORIZON` only; with none it does not run. The earliest due of "every other job" comes from `EarliestDues`: the two earliest due ticks of the microstep and the job of the earliest, kept while the calls are made | `reading.rs`; `EarliestDues` in `run.rs` |
| Transport (§4.2) | `PendingByTarget`: beside `by_due`, an index from `(net, element)` to the due instants that hold a commit of that target. `push` and `cancel` visit those lists only. `Undo` entries are unchanged, so rewind is. `take_due` moves the due list into its `Undo::Taken` entry and sorts a borrowed order instead of cloning | `queue.rs` |
| Settling due commits (§4.5) | `SettleSlots`: a table indexed by net id, stamped per microstep, gives a due commit to a single-value net its slot in O(1); an array net keeps a small map by element | `engine/instant.rs` |
| Observations named by text (§4.4, §5.4) | `ObservedEvent` is the engine's internal form: `Change { net: DigitalNetId, element: Option<u64>, .. }`, `Fire { net }`, `Commit { instance: u32, .. }`, `Record { stream: DigitalNetId, .. }`. `ObserveObservation` (named) stays the public form and is built at `drain` and `observations()` | `observe.rs` |
| The sort by name | `NameRanks`, computed once at bind: the rank of every net name, instance path and record stream path in the order the sort uses today. `ObservationOrder` is the sort key: `(kind, rank, statement)`; an element change compares by its text (`name[element]`), built for the comparison only, so the order is today's for every name | `plan.rs`, `observe.rs` |
| Crossing test by name (§4.4) | The adapter reads `nets[id].crossing` by the id of the `Fire` | `analyses/adapters.rs` |
| Host write by name (§4.3) | `NetNames` (name to id) and `NetLayouts` (id to layout), built at bind; `net_layout` and `net_bytes` use them | `plan.rs`; `circuit/bind.rs` |

### Why each is exact

- `HORIZON`: a reaction has no memory (ABI R3), so one that does not read `HORIZON` returns the same
  commits on a second call; skipping the call changes nothing. For a reader, `EarliestDues` gives the
  value `earliest_other` gives: the earliest due if another job holds it, else the second.
- Transport: the index changes which commits are visited, never which are removed: `removed_by`
  requires the same net and element. The list a due instant holds, and its C2 order, are unchanged.
- `SettleSlots`: the slot order stays "the order of the first commit of each net".
- Ranks: a rank order is the text order by construction; mixed comparisons fall back to text.

### Error paths

`E0501` names nets through the plan, as today. A commit a reaction is refused is the same fault. No
new error.

### Tests

- engine: with scripted fixtures, a microstep of J reactions of which none reads `HORIZON` makes J
  calls (today 2 J); with one reader, J + its re-calls; the reader reads the caps it reads today
  (existing `HORIZON` tests, unedited).
- queue: a diagnostic counter `Queue::visited_by_last_push` (as `journal_len` is a diagnostic) stays at
  the number of pending commits of the pushed target, whatever the queue holds; the existing transport
  and rewind tests pass unedited.
- engine: K commits to K nets settle with K slot lookups (a counter of the same kind).
- engine: the observation sequence of every existing engine test is unchanged (unedited tests); a new
  test builds names that interleave under text order (`a`, `a[10]`, `a[2]`, `aB`, `a_b`) and compares
  the rank order with the text order.
- bench: `GATE DP-P2.1`, `.2`, `.3`, `.9`.

---

## 6. DP-P3: the call path, with no new ABI entry

### 6.1 `DeviceHandle` (`crates/piperine-abi/src/caller.rs`)

| Type | Purpose |
| ---- | ------- |
| `CallBuffers` | Replaces `EvaluateBuffers`: the pointer lists of reads and writes for functions **and** reactions, and the 256-byte failure message, all reused |
| `FunctionCall<'h, 'b>` | Returned by `DeviceHandle::function_call(&mut self, function)`: `read(position, &'b [u8])`, `write(position, &'b mut [u8])`, `run(self, wanted, partials)`. The buffers outlive the call by the lifetime `'b`; the raw pointers never leave `caller.rs` |
| `ReactionCall<'h, 'b>` | Returned by `DeviceHandle::reaction_call(&mut self, reaction)`: `read(position, &'b [u8])`, `run(self, commit)` |

- `evaluate`, `evaluate_packed` and `react` stay, written over the same buffers, for the analog side
  and the tests.
- **The lock** (AC 5): the buffers sit behind `Arc::get_mut`. A handle nobody shares reaches them
  through `&mut self` with no lock; a shared one (`DeviceHandle::share`) keeps the `Mutex`, taken once
  per instant by the side that holds it for the instant (`DeviceHandle::hold`, a guard the engine keeps
  from the first call of an instant to its end). The analog side keeps `evaluate_packed`.
- The failure message: only `code` and `length` are reset before a call.
- The unwind guard around the commit callback stays (the host's code called from the library).
- `run` checks each buffer's length against `FrameLengths`, as `evaluate` does today: a wrong length is
  the `CallError` of today.

### 6.2 `Thunk` and the lenses (`thunk.rs`, `lens.rs`)

`FrameWindow<'a>` (in `thunk.rs`): the raw frame's pointer lists and the `FrameLengths` row of the
entry. `FunctionFrameLens` and `ReactionFrameLens` hold a `FrameWindow` and cut one slice per access;
`Thunk::cut` and `cut_mut` and the lenses' vectors go. A position past the row is the `Fault` of today.
The unwind guard per entry stays (ABI §15).

### 6.3 The generated runtime (`crates/piperine-transpile/src/runtime/commits.rs`)

`InlineCommit`: a commit's bytes inline up to 16, on the heap beyond. `Commits` holds a fixed inline
run of eight entries and spills to a `Vec` beyond it. "Commits reach the queue after the body" is kept.

### 6.4 The solver side (`piperine-digital-solver`)

| Type | File | Purpose |
| ---- | ---- | ------- |
| `CallPlan` | `call_plan.rs` (new) | Per function and per reaction of an instance, built at bind from `InstanceReading` and the bindings: for each read its `ReadPlace`; for each write its `WritePlace`; for each commit site its target net, layout range, record stream and `LATER` bound |
| `ReadPlace` | same | `Store { net, aspect }` (value or previous bytes, lent by the store), `Scratch { offset, source }` for a `changed` byte, an ambient value, a sample, an element of an array net, `View { window }` for a whole-array read |
| `WritePlace` | same | The net (and element) and the offset of its buffer in the write scratch |
| `CallScratch` | same | One per `EngineDigital`: one byte arena sized at bind for the widest call |
| `CommitBytes` | `commit_bytes.rs` (new) | Inline up to 16 bytes, heap beyond; the bytes of `Planned` and `Pending` |
| `MicrostepScratch` | `run.rs` | The job list, the firing list, the horizons and the latest calls of a microstep, reused |

`FunctionRun::call_function` fills the scratch cells, hands each read to `FunctionCall::read` (a store
read is the store's own slice: the lens copies values out unaligned, SA §5.3), runs, then compares each
written buffer with its net and writes the changed ones through `write_net`. No `Vec<Out>`.
`ReactionRun::call_reaction` borrows the instance's reading and bindings; `CommitCheck` reads its
statements, pin names and element counts from the `CallPlan`, by reference. The stream name of a record
is the plan's, never a `format!` per commit.

**Aliasing**: a function's writes go to scratch and land after the call, so a read of the same net
stays valid for the whole call. The store is borrowed shared for the call and mutably after it; the
borrow checker holds it, no `unsafe`.

### 6.5 Observations (AC 6; OQ2(a))

| Type | Crate | Purpose |
| ---- | ----- | ------- |
| `SinkInterest` | `piperine-solver`, `protocol/sink.rs` | `Everything`, or `Selected { nets: Vec<String>, streams: Vec<String>, traces: bool }` |
| `Sink::interest(&self) -> SinkInterest` | same | Default `Everything`: every existing sink and test is unchanged |
| `WatchSet` | `piperine-digital-solver`, `observe.rs` | One flag per net (watched), one per record net, and `commits`; built from the interest plus what the engine must always see: the analog boundary, the host's waiters and writes |
| `ObservationBytes` | same | One arena per microstep for the bytes of changes and records |

`RecordDelivery::interest` answers with the run's printed nets, the streams it keeps and `traces`.
`Protocol::set_sink` passes the interest to `DigitalSide::watch`. `FunctionRun::write_net`, `fire_net`
and `queue_commit` build an `ObservedEvent` only when the flag is set. A change of the interest during
a run does not exist: the sink is set before the run.

### Error paths

A buffer of the wrong length: `CallError`, as today. A commit refused by `CommitCheck`: the same fault
with the same text. A panic in a device: the thunk's guard, as today.

### Tests

- abi (`tests/thunks`): `FunctionCall` and `ReactionCall` give the results of `evaluate` and `react`
  for every fixture device; a wrong length is refused; an unshared handle takes no lock (a counter in
  the test build of `CallBuffers`), a shared one takes one per `hold`.
- transpile (`tests/call_path.rs`, new, with `HeapCounter` as its allocator): a device type made with
  `DeviceImplementation`, in process, runs a function and a reaction that makes one commit of at most
  16 bytes with zero allocations in the thunk, the lens and `Commits` (AC 7).
- engine: with `SinkInterest::Selected`, a change of an unwatched net builds no observation, and the
  watched sequence is the subsequence of the `Everything` run (AC 6).
- bench: `PRINT DP-P3.1 <case>` and `PRINT DP-P3.2 dpwm` beside the baseline; `GATE DP-P3.3` in the heap
  target.

---

## 7. DP-P4: work proportional to activity

| Walk (SA §6) | Change | Type, file |
| ------------ | ------ | ---------- |
| The whole order per microstep | `DirtyOrder` replaces `DirtySet`: dirty steps as positions in the order, in a min-heap with a membership bit per step and a count. The walk pops in order; a step that dirties a later one pushes it; one that dirties an earlier one leaves it for the next microstep, as the flag walk does | `run.rs` |
| Every instance for the firing reactions | `EventReaders` in `PlanAnalysis`: per event net, the `(instance, reaction)` pairs it triggers. `FiredNets`: the event nets fired in the microstep. The firing list is the readers of the fired nets, sorted by `(instance, reaction)` and deduplicated; computed once per microstep and shared by the landing test and the run | `plan.rs`, `run.rs` |
| Every net for fired and boundary changes | `ChangedNets`: `Store::write` and `Store::fire` append the net (a stamp keeps it unique); `scan_nets` and `settle_phase` read the list and sort it by id | `store.rs`, `engine/instant.rs` |
| The mark's copy of the dirty set; `any()` | `DirtyOrder::is_empty` is O(1); `Mark` saves the heap's content, O(dirty) | `engine.rs` |

**Exactness**: each replacement enumerates in the order of the walk it replaces: the heap pops ascending
positions (the walk's order); the firing list is sorted as `Firing::fired_in` yields it; the change list
is sorted by id as the scan visits. A relax step is one position holding its functions.

**Tests**: the engine's existing order tests pass unedited; new tests compare, on a randomized design
of fixtures with a fixed seed, the sequence of calls and observations with the sequence recorded from
the full walk (kept behind a test-only constructor until the task's last commit, then removed);
`GATE DP-P4.1`.

**Amended 2026-12-08** (the user, after the T29 profile). Two structures join the phase:

- **The indexed queue (T71).** The clock edge and the queue cost 7 % to 13 % after T29: `Queue::push` allocates a
  node of the inner map per new instant, `PendingByTarget` hashes `(net, element)` with SipHash, and the commits sit
  in a `BTreeMap` of `BTreeMap`s. The commits move to a slab of slots with a free list; the pending list of a target
  is a vector indexed by net id (array elements keep an ordered map); the commits due at one instant are slot ids in
  push order, and the pending instants a sorted vector whose emptied lists return to a pool. `take_due_into` fills a
  vector the engine keeps. The order is the one of today (C2 by `(made, statement, call)` then push order; C3 over
  the target's own commits), and `rewind` undoes each operation; a journal entry may allocate, since a mark is open
  only with an analog unknown (T11).
- **Locality (T72).** From 1 000 to 10 000 elements the cost per element jumps (flops 1 207 to 2 827 ns), where the
  state passes this machine's L3 (12 MiB). T72 measures LLC misses per element before it changes anything. If they
  track the jump, the per-instance state a call touches (its frames, its read places and its cells) is laid out in one
  arena in instance order, so the instances of one level are read in address order; if they do not, the cause is
  written down with its evidence and nothing is laid out.
- **The bound call (T73)**, added 2026-12-08 during the AFK run, after T72's profile. After T72, 75 % of
  `call_function`'s L3 misses are in the ABI's `DeviceHandle`: the instance's `Arc<Inner>`, the per-instance
  `FrameLengths` that `check_buffer` reads per call, the lock and the `CallBuffers`. What a call needs of its
  instance is taken once, at bind, into a `BoundFrames` of `piperine-abi`'s caller: per function and reaction, its
  call site (device type, instance, index, digital or not, declared partials) and its buffer lengths in one table,
  in instance order, beside one set of `CallBuffers` every call reuses. A call through a bound frame reads no part of
  its handle but its role. A share has a role: `Caller` (another share may call: each call takes the lock), `Sole`
  (it calls alone, its shares are shape shares: no lock) or `Shape` (it reads the shape and every call through it is
  refused). Bind gives the analog side a shape share of an instance with no analog function, so the digital side
  calls it alone (DP-P3 AC 5: no lock on a call of an instance only the digital side holds). An instance with an
  analog function keeps two calling shares, and a call takes its lock (see the task for why not once per instant).
  The engine's calling shares and the frames live in the engine's call scratch, behind the lock the engine already
  takes per call; the `handle` of `DigitalInstancePlan` becomes a shape share. The per-call guard of a buffer's
  length reads the frames' table, not the handle's `FrameLengths`.
- **No allocation per call (T75)**, added 2026-12-08 during the AFK run, after T37. T37 left 2.43 (counter64) and
  3.92 (dpwm) allocations per call against DP-P3.3's bound of 0.01, and "DP-P3 measured" names every site: the
  engine's per-microstep sets and lists (`Reached`, `analog_values`, `list_firings`, `apply_due`'s `Vec<Settled>` and
  its byte copies), the owner's `Mark` per accepted step (the clones of the dirty order, `passing` and the settle
  commits), `SinkDelivery::flush`'s stream, and the host's decode of each record. Each becomes a buffer its type
  owns and clears without freeing, or a dense set indexed by net or function id as in T71; the mark prefers an undo
  log or a generation stamp to a copy where a rewind can be expressed that way. Nothing a run computes changes.
- **Idle logic (T76)**, added 2026-12-08 during the AFK run, after T37. sparse10000 costs 14.2x counter64 although
  the worklists of T34 to T36 follow the activity. T76 profiles the two cases and removes what still scales with
  the design's size; if what is left is the per-instance bind state touched once per cycle, which only fusion
  removes, it is written down with the evidence and nothing else is changed.
- **The DP-P1.1 judge**, fixed 2026-12-08 during the AFK run, after T37: under `--nocapture` libtest prefixes the
  child's first line with `test digital_throughput ... `, so `BenchCappedRun::judge` finds the `CASE` record anywhere
  on its line; the probe, the bound and the exit-code rule are unchanged.

---

## 8. DP-P5: fused evaluation in a static topological order

### 8.1 What is fused

`FusionPlan::of(&Ir, &[Option<BodyPlan>])` in `crates/piperine-plan/src/fusion/` decides, per placed
instance of the flat instance table, whether it is fused. It reads the IR and the plans only; the POM
and the `Ir` are not written (the unbreakable rule), and the result is a side table.

**Step 1, candidates.** An instance stays on the event engine, with a `FusionExclusion`, when:

| `FusionExclusion` | Meaning | Source |
| ----------------- | ------- | ------ |
| `AnalogPart` | Its body has a node, a branch, an `analog` block, a `cross` event, or digital code that reads a continuous pin | spec AC 5 |
| `DelayedCommit` | A definition with `after`, or a commit whose `after` is not the literal 0 | spec AC 5 (amended 2026-12-09) |
| `ReadsHorizon` | Reads `HORIZON` (no MSL code does today) | spec AC 5 |
| `ResolvedNet` | A resolved carrier, its drive or `others()` | spec AC 5 |
| `Foreign` | No MSL body (it is not in the IR; named for the report of a mixed netlist) | spec AC 6 |
| `TimerOrSettle` | An `at`, `settle` or `start` event | first cut (question D3) |
| `ArrayCarrier` | An array of carriers or an element drive | first cut (D3) |
| `SessionParameter` | Reads a `simparam` | first cut (D3) |
| `SharedWriter(net)` | A carrier it commits is also committed from outside the domain | first cut (D3); C2 order between two writers is by statement index and call order, which a unit does not keep |
| `FalseLoop(net)` | Fusing it would close a loop through an unfused definition | first cut (D3) |
| `JoinsTwoDomains` | A combinational instance between two domains | first cut (D3) |
| `UnprintedForm(text)` | Any form the kernel printer refuses, by name | fail loud |

A reaction that emits a record is **not** a reason (OQ4).

**Step 2, grouping (`DomainGrouping`).** Union-find over the candidates:

1. An instance with reactions is keyed by the nets its event heads watch. A watched net written by a
   candidate joins the two instances ("events the set computes from its own state"); a watched net no
   candidate writes is the domain's outside trigger. Two outside triggers are two domains (spec, Edge
   Cases).
2. A candidate with definitions and no reaction (a combinational instance) joins the domain that
   writes its inputs or reads its outputs; touching two domains it is `JoinsTwoDomains`; touching none
   it forms a combinational domain of its own (a unit with a function and no reaction).
3. `SharedWriter` and `FalseLoop` are then checked on the quotient graph (units and unfused functions);
   an offending instance leaves its domain and the check repeats until it holds. The loop ends: each
   round removes at least one instance.

The buck's DPWM: `Dpwm` and its `Never(clk, hs & ls)` both watch `clk`, which `Osc` (left out:
`DelayedCommit`) writes: one domain.

**Step 3, per domain:** `FusedState`, `FusedBoundary`, `FusedOrder`, `FusedSchedule`, `FusedSites`,
`InputStability`, and the `FusedUnitPlan` (the ABI shape of the unit and its pin bindings).

### 8.2 The unit's shape (`FusedUnitPlan`)

A net has one writer kind (P1), so the state is one layout in **two pins**.

| Pin | Kind | Holds |
| --- | ---- | ----- |
| `registers` | private discrete, initial value | `FusedState::registers`: every internal net a member reaction commits (a slot each, at its alignment), a previous slot for each one a member reads the `PREVIOUS` of, then the **commit mask** (one bit per register slot: the slots the last pass committed) |
| `derived` | private discrete | Every internal net a member definition writes, in `FusedOrder`, and a previous slot for each one a member reads the `PREVIOUS` of (`FusedState::derived_pin_size`). The `changed` bytes and the trigger bytes after them in `FusedState` are the unit's scratch, not the pin's (amended 2026-12-09, §8.8) |
| one per `FusedBoundary` input | bound to the real net | Read with the aspects the members read (`VALUE`, `PREVIOUS`, `CHANGED`); a member's param is one of them |
| one per `FusedBoundary` output | bound to the real net | Written by the function (a definition's net) or committed by the reaction (a register read outside) |
| one per member stream with an `emit` | bound to the member's own record net | Flagged `RECORD`; committed by the reaction |
| `fault` | private discrete, `QUIET`, 4 bytes | The ordinal of the member whose code faulted (§8.6) |
| `trigger` | private event | Fired by the function `events` |

An **internal** net is one whose every reader and writer is a member; any other is a boundary net. The
analog boundary, a port of the design and an unfused instance are outside.

- **Two functions** (amended 2026-12-09, §8.8: a digital function that reads a `CHANGED` writes only
  firings, ABI §7.3 condition 1): `evaluate` reads `registers`, the boundary inputs (`VALUE`, `PREVIOUS`)
  and the ambient values the members read, and writes `derived` and the boundary outputs driven by
  definitions; `events` reads `registers` and `derived` with their three aspects and the boundary inputs
  with theirs, and fires `trigger` when a member reaction is triggered. A domain with no definition has
  no `evaluate`; a combinational one has no `events`.
- **One reaction** `react`, on `trigger`: reads what `events` reads (it finds the triggered member
  reactions itself) and `pass_limit`; its
  statements are: 0 the whole `registers` pin, 1 `fault`, then one per member statement that
  commits a boundary output (`FusedCommitSite`: the queue transports per statement, part IV §12.1.4, so two
  statements of the source never share one of the unit), then one per member `emit`, each with its `FusedSite`.

### 8.3 The generated code (`crates/piperine-transpile/src/print/fused/`)

Code size follows the number of **bodies**, data follows the number of **instances** (question D1):

- `KernelPrinter` prints, once per member body, one kernel per definition, per event head and per
  reaction: the body's own statements, printed by `ExpressionPrinter`, with every read and commit going
  through `SlotAccess` (an offset taken from the member's slot row) instead of `FrameAccess`.
- `SchedulePrinter` prints the `FusedSchedule` as static tables: `ScheduleRun { kernel, rows }` in
  `FusedOrder`, each row the slot offsets of one member (`u32`s). Consecutive members of one body are
  one run: a loop over rows that the compiler inlines the kernel into.
- `FusedUnitPrinter` prints the unit's `DeviceImplementation`: `evaluate` walks the definition runs in
  order, then the trigger runs; `react` walks the reaction runs in `(instance, reaction)` order.

The order is static and the state is one contiguous block; there is no queue, no dirty flag and no
call across the ABI inside a unit. The library holds the unit beside the bodies' own types, so the
choice between them is made at bind.

**`evaluate` and `events`, in order** (amended 2026-12-09, §8.8: steps 1 and 3 move to `events`, which
alone may read a change; `react` repeats them on its snapshot):

1. Each state slot's `changed` byte (scratch): the pin's `CHANGED` and the slot's bytes differ from
   the pin's `PREVIOUS`, for `registers` and `derived` alike. The pin's initial write (`CHANGED` with
   `PREVIOUS` equal to `VALUE`) marks every slot that has an initial value, as each member net is "a
   change whatever it holds" at (0, 0).
2. `evaluate`: the definitions in `FusedOrder`, each writing its slot of `derived`.
3. `events`: a trigger byte per member reaction (scratch), from the `changed` bytes and values above and
   the boundary inputs' own aspects, guards evaluated only where the source fired (as today).
4. `evaluate` writes the boundary outputs driven by definitions; `events` fires `trigger` when any
   trigger byte is set.

**`react`, pass 1 (two-phase, AC 2):** `next` starts as a copy of `registers`. Each member reaction
whose trigger byte is set runs its kernel on the snapshot (`registers`, `derived`, boundary inputs) and
writes its commits into `next`, sets its mask bits, fills its previous slots, and queues its boundary
commits and records in `PassGroups`. Where two member statements commit one slot, they apply in
`(member statement index, instance, reaction)` order, which is the engine's C2 order. The pass's group
is then: the `registers` commit when a mask bit is set (a pass that commits no register commits none,
so the instant stays alive exactly when it does unfused), the boundary commits, the records.

### 8.4 Passes, convergence, the bound (OQ1)

**A pass.** Pass k of a unit called at microstep n is what the event engine does for its members at
microstep n + k - 1. Pass 1 reads the store. Pass k + 1 reads what the engine would hold at n + k:
`next` of pass k, the definitions and event heads run again over it (step 1 to 3 of `evaluate`, with a
boundary input's `CHANGED` false: a stable input changes only at the instant's first microstep), and
the boundary inputs.

**The loop in one call.** After pass 1, while the domain is **closed**, `react` runs the whole order
again over its private copy and appends one group per pass. It stops when

1. no trigger byte is set (converged; a single-clock domain stops after pass 1);
2. the domain is not closed: later passes run at their own microsteps through the engine ("entre
   módulos, pode continuar do jeito que está");
3. the pass faults, or makes a `sim` record that finishes the run: the pass is discarded with its
   records and runs again at its own microstep, as pass 1 of a new call, where the fault or the finish
   is the event engine's;
4. the passes reach the unit's `pass_limit`, a parameter set at create from the session's microstep
   bound (`maxmicro`).

**Closed.** `InputStability` marks a boundary input stable when every writer of the net lands its
changes at an instant's first microstep: a commit with a literal `after` greater than 0 (`LATER`), the
analog boundary, a host write; or it has no writer. Any other writer, and any doubt (a delay that is an
expression, such as the oscillator's `0.5 / f`), is unstable. A domain whose inputs are all stable is
closed. Not closed costs speed on domains that take more than one pass, never exactness.

**Landing at the right microstep (`PassStamps`, `HeldObservations`; `piperine-digital-solver`).**

```mermaid
sequenceDiagram
    participant E as EngineDigital (instant t)
    participant U as fused unit
    E->>U: microstep n: evaluate (trigger fires)
    E->>U: microstep n: react
    U-->>E: group 1, group 2, group 3
    Note over E: group g due at (t, n+g); records of group g held for microstep n+g-1
    E->>U: microstep n+1: group 1 lands; evaluate (trigger fires: covered, react not called)
    E->>U: microstep n+2: group 2 lands; evaluate (covered)
    E->>U: microstep n+3: group 3 lands; evaluate (not covered: react is called if trigger fires)
```

- The engine knows a fused unit from the side table the netlist hands the builder (`FusedUnit`,
  §8.5). It makes group g of a call made at microstep n due at (t, n + g) and observes the group's
  records at microstep n + g - 1, where the member made them. Group 1 is today's rule.
- A call that returned G groups **covers** microsteps n + 1 to n + G - 1: the passes of those
  microsteps already ran, so the unit's reaction is not called there although `trigger` fires. At
  n + G the unit is not covered: if `trigger` fires (stops 2, 3, 4), the reaction is called on the
  store. So every pass runs once.
- `PassStamps` (which microsteps of the instant a unit is covered for) and `HeldObservations` live
  with the queue and its journal: a rewound instant forgets them.
- **Group marker.** Every group opens with a commit through statement 0 (`registers`): the whole block
  when the pass committed a register, a zero-length commit when it committed none. `CommitCheck` counts
  groups by those commits; a zero-length one writes nothing and is never queued, so a pass that commits
  no register keeps no microstep alive. `PassGroups::flush` hands a group's commits over contiguously.

**Why it is exact.**

- What a pass reads has the value it has unfused: pass 1 is the engine's own call on the same
  snapshot; a later in-call pass reads the unit's internal nets, which nothing outside writes, and
  stable inputs.
- What a pass changes lands at the microstep where it lands unfused: every other device, the analog
  boundary and the landing test see each change at the same microstep. The engine walks the same
  microsteps, because a group holds a non-`QUIET` commit exactly when its pass made one.
- `E0501` is the engine's own test at the same microstep. It names the nets due there: for a unit's
  `registers` commit, the member nets of the mask bits set in the due group, by `FusedUnit::slots`.
- The sink sees the tick and the order of delivery (`adapters.rs`, `sink.rs`); both are the engine's.

### 8.5 The solver's view (`FusedUnit`, names, observations, records)

| Type | Crate / file | Purpose |
| ---- | ------------ | ------- |
| `FusionChoice` | `piperine-plan`, `netlist.rs` | `Members` (the oracle), `Units(FusionMode)`; `PlanNetlist::with_fusion` |
| `Modules::fused(domain, mode)` | `piperine-plan` | The unit's device type; default `None` (the interpreter does not fuse) and then the netlist places the members (T49: `fused(domain)`, the mode joins with T62, §8.8) |
| `FusedDevice` | `piperine-solver`, `circuit/builder.rs` | What `CircuitBuilder::fused_device` takes beside the module and ports: the slots (member net name, pin, offset, length, initial value, writer kind), the sites, the member paths |
| `FusedUnit` | `piperine-digital-solver`, `fused.rs` (new) | The engine's table of one unit: its `registers`, `derived`, `fault` and `trigger`, `slots: Vec<NetSlice>`, `sites: Vec<FusedSite>`, `members: Vec<String>` |
| `NetSlice` | same | A member net as a range of a state net: name rank, state net, offset, length, mask bit, has an initial value |
| `SliceWatch` | same | Per state net, the watched slices (from the `WatchSet`) |

- **Names.** `CircuitNet` resolves a member net's name to its slice. A host read (`net`, `net_bytes`,
  a probe) reads the slice. A host write of a register slot is a host commit to `registers` at the
  slot's offset (the queue already carries an offset); of a derived slot it is refused as a write to a
  net a function drives, with today's error.
- **Observations.** On a write of a state net, the engine compares each watched slice before and
  after and observes a `Change` under the member net's own rank; on the pin's initial write, every
  watched slice with an initial value. Unwatched slices cost nothing (AC 10). The watch set is a
  run-time fact: probing another net needs no recompile.
- **Records (OQ4).** A record commit of a unit is observed as `Record` with the stream and the site of
  its `FusedSite` (the member's record net, reaction and statement), so `Streams::decode` finds the
  member's `emit` through `Ir::record_at` unchanged. Order: member reactions run in
  `(instance, reaction)` order with each body's commit order, and the flush is a stable sort by stream
  rank; one stream belongs to one instance, so the sequence is today's. Once: a pass runs once (§8.4).
  Finish: only pass 1 may return `ReactionOutcome::Finish`.
- **Faults.** `runtime::FusedGuard` runs the passes under a cursor that holds the ordinal of the
  member whose kernel is running. On a fault or a panic in pass 1 the unit commits the ordinal through
  the `fault` statement and returns the member's `Fault` unchanged; the engine reports it with
  `members[ordinal]` as the instance path, so the error is the unfused one. In a later pass it is stop
  3.
- **When a run is not fused at all** (`FusionDecision`, `piperine-api`): the run option says off; the
  sink's interest is `Everything` (commit observations cannot be reproduced, OQ2(a)); the time-point
  rule in force is `Declared` (asked by the host, a `settle` pin, or a host waiter: the declared reach
  is a fact of a member reaction, which a unit does not keep); the backend is the interpreter. Each is
  a named line of the fusion report. `EngineDigital::wait` on an engine bound with units is refused by
  name; `Session` binds with `Members` whenever its host registers a waiter, so the refusal guards a
  defect, not a user path.

### 8.6 Run options and the report

- `RequestOptions::fusion: Option<FusionChoice>` and (DP-P6) `fusion_mode`, host fields with no run
  key and no flag, as `time_point_rule` is (question D2). Default: fused, chosen mode.
- `Session::fusion_report() -> &FusionReport`: per domain its members, closed or not and the unstable
  inputs, the mode and its reason; per instance left out its `FusionExclusion`; the `FusionDecision`
  of the run. `FusionReport::text` is what the bench prints.

### 8.7 The oracle

`crates/piperine-parity/tests/fusion/` (target `fusion`): every design of the digital corpus
(`tests/digital`, `tests/events`, `tests/explicit`, `tests/control`, `tests/aggregates` and the new
`tests/fusion/*.msl`), every bench case at its small sizes, run through `Session` with
`FusionChoice::Units` and `FusionChoice::Members` under a sink that states the host's interest;
records, observations read and errors compared byte for byte, in order. New corpus cases: a derived
clock, a ripple counter, an `on q.changed()` chain inside one instant, a closed domain (a literal-delay
clock) and a non-closed one, a pass that faults (pass 1 and a later pass), a finishing `sim` record in
a later pass, a domain that reaches `maxmicro`, two clock domains, a design with no fusable logic, a
monitor inside its logic's reaction, each exclusion of §8.1. The buck: `buck_dpwm` gains the same
comparison; the buck targets, pinned byte for byte today, run fused at final verification. The twin
targets hold fused transpiled code to the interpreter.

### 8.8 Decisions taken in execution (Phase 7, 2026-12-09, AFK run)

Each is the cheapest option consistent with the spec and §8.1 to §8.7; the orchestrator logs it.

- **T38, a placed instance that runs nothing.** An instance whose body has no plan, or a plan with no digital
  function (`drive`, `event`, a delayed drive's event, a re-arming) and no reaction (the top that only declares the
  carriers its children meet on) is `InstanceStanding::Inert`: neither a candidate nor left out, and neither a reader
  nor a writer of any net. Its pins on an internal net are the netlist's business (T55).
- **T38, `ReadsHorizon` and `Foreign`.** `ReadsHorizon` is read off the body's shape (a reaction that reads the
  aspect `HORIZON`); no MSL form writes one (spec R7), so its test asserts its text, as for `Foreign`, which names a
  device the IR does not hold. Every other exclusion of step 1 has its own design in the test.
- **T38, `DelayedCommit` (spec AC 5 amended, for the user's review).** A commit whose `after` is the literal 0 is
  the plain commit (the next microstep, part III §12.1.4) and is fused; the kernel printer (T45) prints it as a plain
  commit. A delay that is no literal counts as nonzero (it cannot be known 0 before the run). A definition with any
  `after`, `after 0` included, stays out: it is a pin, an event and a reaction of its own, which §8.3 does not print.
- **T38, where the tests live.** In the `circuit` target of `piperine-plan` (`target_plan.tsv` holds the crate at two
  targets), on IRs elaborated from source through the dev-dependency `piperine-language-fixtures`.
- **T39, `SharedWriter` has no MSL form.** The elaborator gives a scalar carrier one writer (E0220, part II §5.2.1 and
  §5.2.6), and arrays and resolved nets leave at step 1, so no source reaches the rule; it guards a hand-built or
  future IR, and its test builds one with `TopDesign` (two flip-flops on two clocks committing one net).
- **T39, the rules of step 2 as built.** The nets fusion reads are `NetUsage` (`fusion/nets.rs`): per instance, what
  its digital functions and reactions read, define, commit and watch, a net being a design net or a carrier private to
  its instance. A connected set of combinational instances (joined through the nets one defines and another reads)
  that touches two domains leaves whole, each with `JoinsTwoDomains`. Every offender a round finds leaves at once,
  and the grouping is taken again from the remaining candidates. `FalseLoop` is judged on the quotient graph (a node
  per domain, a node per unfused digital function, Tarjan's components): a member leaves when one of its functions
  reads a net another node of the cycle writes.
- **T40, a net's initial value.** A slot starts with the initial value the bind gives its net: that of the first
  carrier bound to it, in instance and carrier order, that holds one (the first pin with `HAS_INIT` seeds the net), the
  IR net's own when none does. An `out` port's `= 3` under a parent's `signal q` with none is the net's 3.
- **T40, a derived net read through `prev()`.** §8.2 gives previous slots to registers only; a member may read the
  `PREVIOUS` of a net a definition writes, so `derived` holds a previous slot for each such net too, after the
  definition slots. The definitions' order is an input of `FusedState::of` (member and function order until T41 gives
  the static order).
- **T40, the steps read one parameter object.** `FusionInputs` (the IR, the body plans, the `NetUsage`) is what every
  step of the plan takes, so no method passes five arguments.
- **T41, the engine's order without a backend.** The interpreter refuses digital bodies and the compiled backend
  needs `rustc`, so `the_static_order_is_the_order_the_engine_walks` binds the design with a test supplier whose
  modules serve each body plan's shape and run nothing; the bound `Dag` is the engine's own, built at bind.
- **T41, a definition cycle inside a domain.** `FusedOrder` places every definition only if the domain's definitions
  are acyclic. The engine refuses such a cycle at bind (ABI §9.1), and a unit would hide it, so the grouping leaves
  each member of one as `FalseLoop(net)` and the engine refuses it unfused. MSL refuses a combinational loop at
  check, so no source design reaches it; it guards hand-built IR.
- **T41, the record sites.** Statements 0 and 1 are `registers` and `fault`, then one per member statement that commits
  a boundary output (in output, instance, reaction and statement order), then one per member `emit` in `(instance, reaction, statement)` order; a site keeps the
  member's own reaction and statement, so `Ir::record_at` finds the member's record from it.
- **T42, which writer is stable.** A param input is stable (only a host write changes it). A net input is stable when
  every writer outside the domain is a `cross` function (the analog boundary) or commits it only through statements
  with `min_after` (a literal `after` greater than 0), or nothing writes it (a host write). A definition, an
  expression delay, an `after 0` commit and an event-pin writer are unstable: doubt is unstable, which costs passes,
  never exactness.
- **T42, the plan's shape.** `FusionPlan { domains: Vec<FusedDomainPlan>, standings }`; a `FusedDomainPlan` holds every
  table of step 3, the state laid out in `FusedOrder`. `FusionPlan::report(&Ir)` gives `FusionReport` (per domain its
  member paths, `closed`, the unstable inputs; per instance left out its path and exclusion); `text()` prints
  `domain k: <members> (closed | not closed: <inputs>)` and `left out: <path>: <reason>` lines.
- **T43, two functions, not one (design and tasks amended, AFK decision 2026-12-09, for the user's review).**
  ABI §7.3 condition 1: a digital function that reads `DISCRETE_PIN_CHANGED` writes nothing but firings, and the
  validator refuses §8.2's single `evaluate` (V8). The spec asks one device under the ABI (DP-25), not one
  function, so the unit has `evaluate` (the definitions: no change read; writes `derived` and the definition
  outputs) and `events` (the event heads: reads the change of `registers`, `derived` and the inputs; fires
  `trigger`). A slot's change is computed where it is read, from the pin's `CHANGED` and its `PREVIOUS` against
  its value, so no change byte outlives its microstep: the `changed` and trigger bytes of `FusedState` are scratch
  past `derived_pin_size`. `react` reads what `events` reads and finds the triggered members itself. The T43 test
  `a_unit_has_one_function_and_one_reaction` is `a_unit_has_its_definitions_its_event_heads_and_one_reaction`.
  T46 prints `evaluate` and `events` as two functions.
- **T43, the pins.** In order: `registers` (when the domain reacts; initial value `initial_registers`), `derived`
  (when it has definition slots), one port per boundary input, per boundary output and per `FusedSite` record
  (flagged `RECORD`), `fault` (`QUIET`, a `u32`), the event pin `trigger`, the global pins the members read
  (`temperature`, `temperature_given`, `analysis:*`, named and linked as a body's own), and the parameter
  `pass_limit` (`u32`, no default: the netlist sets it from the microstep bound, T49). A port carries the initial
  value its net is seeded with (the bind's rule, T40); a param port carries none (T49 seeds it from the member's
  value). `FusedUnitPlan::ports` names each port's net by position; `FusionPlan` keeps the `NetUsage` so
  `FusionPlan::unit` builds a unit on demand.

### 8.8 (continued) Decisions taken in execution (Phase 8, 2026-12-09, AFK run)

- **T44, the kernel tests run through the unit (AFK decision 2026-12-09, for the user's review).** A kernel is a Rust
  `fn` inside a unit's module; it has no ABI entry of its own (question Q2 (a): no new kernel contract), so a test can
  call it only through the compiled unit. `a_definition_kernel_computes_what_its_function_computes` and
  `an_event_kernel_fires_when_its_function_fires` land with T46 (the unit's `evaluate` and `events` against the members'
  own functions on the same bytes), and `a_reaction_kernel_commits_what_its_reaction_commits` with T47. T44 and T45
  commit the printer and the tests that need no unit.
- **T44, one bind for both backends.** `DigitalPrinter::bind` takes a `ReadAccess`: the frame (`FrameAccess`, the
  body's own functions, text unchanged) or the flat state (`SlotAccess`: `work_` at the offset of column `base + i` of
  the member's row `row_`). A read the flat state does not hold (a resolved drive's presence, a session parameter, a whole
  array) is refused by name; each is a form step 1 already leaves out.
- **T44, the kernel's row.** A definition's and an event head's row holds one column per read of the member's function,
  in the plan's read order, then the place of its one write (`KernelColumns`). Kernels are named after the body's module
  name and body index, so two bodies never print one name.
- **T44, the unit plan keeps its builder and its pins.** `FusedUnitPlan` holds the `ShapeBuilder` its shape froze from
  (the printer prints it again, as a body's) and `FusedUnitPins`, the index of each pin by role.
- **T45, the reaction kernel.** A reaction's row holds the member's ordinal, its trigger byte, one column per read, then
  one column per member statement: the index of a register slot, or `MemberCommits::UNIT | statement` for a statement of
  the unit (a committed boundary output, a record). The kernel hands each commit to `runtime::MemberCommits` (the same
  method names as `runtime::Commits`, so the body's statements print unchanged), which applies them after the pass in
  C2 order, `(member statement, call, order made)`, the queue's own key. A commit `after 0` is the next microstep's
  plain commit; a commit with any other delay reaching `MemberCommits` is a fault by name (step 1 never fuses one).
- **T46, `prev()` of a net a definition of the domain writes (AFK decision 2026-12-09, for the user's review).** T40
  gave such a net a previous slot in `derived`, but `evaluate` writes `derived` and may not read it (a function that
  reads what it writes is a loop, ABI §9.1), so nothing can keep the value the net held before its latest change; the
  engine keeps it per net. The cheapest consistent option: the reader leaves, `UnprintedForm("the previous value of
  `<net>`, which a definition of its domain writes")` (`DomainGrouping::previous_of_definitions`, a rule after the
  definition cycles), so `derived_previous` stays empty and the unit printer refuses a plan that has one. No bench case
  and no design of the corpus reads one (the bench reports are unchanged). `rise()`/`fall()` of such a net are the same
  read and leave the same way.
- **T46, the flat state (`print/fused/layout.rs`).** `WorkLayout`: `registers` (its `VALUE`, `PREVIOUS`, its `CHANGED`
  byte and an initial-write byte), the layout of `derived` (pin and scratch; its `PREVIOUS` and flags), one edge slot per
  boundary input and output (value, `PREVIOUS`, `CHANGED`), eight bytes per ambient aspect, a slot per global pin, one
  fired byte per member event head, `next`, `pass_limit`. Every call loads its frame's cells into it at fixed places,
  so no byte outlives its call; the unit keeps it in a `RefCell` (`DeviceImplementation` is `Send`, not `Sync`) only to
  spare an allocation. `MemberPlaces` resolves each member read, write and statement to a place; a read it cannot place
  is `Unsupported` by name.
- **T46, the start (the initial write).** The engine writes each net that has an initial value at (0, 0), a change
  whatever it holds, and a net a definition drives at its first write. So at `registers`' initial write (its `CHANGED`
  with `PREVIOUS` equal to `VALUE`) each register slot with an initial value is changed, and at `derived`'s each derived
  slot is. Every carrier of a source has an initial value (E0187, §3.3.4: an integer and an `Option` alike), so a
  register slot with none comes only from a hand-built IR; the test asserts what a source gives (both counters of two
  domains marked at the start, neither after a write that moves only another slot) and that the printed rule reads
  `initial: true` for each.
- **T46, the units are printed on request until T49.** `Transpiler::fusing()` keeps the design's `FusionPlan`;
  `LibraryPrinter::design` takes it as an `Option` and prints one module per domain after the bodies' own (`fused<k>_`,
  its struct `FusedUnit`, its device type named `fused:<k>`, which no MSL name can be). `runtime/fused.rs` joins the
  runtime only when the library holds a unit (`RuntimeForms::fused`), so every other design's runtime and cache key are
  what they were. T49 makes fusing the default. Until T47 the unit's `react` is a fault that names itself.
- **T46, the event test.** A unit fires one `trigger` for all its heads, so `an_event_kernel_fires_when_its_function_fires`
  compares it with the or of the members' own event heads over scenarios that each move one input or one register slot
  (each head that fires alone is seen), for the seven bench cases; it asserts each design both fires and keeps quiet.
- **T47, the pass.** `react` loads its frame, runs the event heads again on its own snapshot (`heads_`, shared with
  `events`), copies `registers` to `next` with its mask cleared, runs each triggered member reaction on the snapshot
  (`runtime::MemberCommits`), applies the commits to `next` in C2 order, and keeps the group in `runtime::PassGroups`:
  statement 0 with the whole of `next` when a mask bit is set, zero bytes when none is, then the unit's other
  commits in the order applied. The groups go to the frame only when the call ends, so T48 can drop a pass whole
  (`PassGroups::discard`). `runtime::FusedGuard` runs each member's kernel under `catch_unwind`: a fault or a panic
  commits the member's ordinal (its position among the domain's members) through statement 1 and returns the fault
  unchanged (resumes the panic, which the thunk turns into the same fault the member's own call gives). The test
  `a_reaction_kernel_commits_what_its_reaction_commits` takes the members' own reactions, called on the same bytes, as
  the oracle of the whole group for the seven bench cases.
- **T48, a later pass.** In a closed domain `react` goes on after pass 1 (unless it finished): `FlatState::advance`
  moves the flat state to what the engine holds at the next microstep (`registers` takes `next` when the last group
  committed it, a change exactly when its bytes move, mask included, as the store's write is; each input's `CHANGED`
  clear; each committed output takes the last group's commit), the definitions run again, `FlatState::settle` gives
  `derived` and the outputs their change (bytes moved) and `PREVIOUS`, then the heads and one pass as in pass 1 with no
  frame: `FusedGuard::run(None, ..)` commits no ordinal, and `FusedGuard::later` turns a fault, a panic or a finish
  into `LaterPass::Dropped`, whose group (records included) `PassGroups::discard` drops. The passes stop when none is
  triggered (`Converged`), at a discarded pass, or at `pass_limit` passes, pass 1 counted.
- **T48, an event on a derived net never sits in a domain.** The grouping keys a domain by the nets its heads watch and
  joins a watched net's writer only when a reaction commits it; a definition between a register and a watcher is left
  out as `JoinsTwoDomains` (seen while writing the T48 tests). So `derived`'s `changed` bytes and `settle`'s change of
  `derived` serve no head today; a later pass's definitions matter through the values the reactions read, which
  `a_later_pass_reads_the_definitions_of_its_own_microstep` proves. **Corrected by the review (T74, R9):** that holds
  for a definition of another instance only. One instance that defines a net and reacts to its change
  (`d = q / 2; on d.changed()`) is a candidate with reactions, so its head on its own definition sits in its domain,
  and `derived`'s `changed` bytes and `settle`'s change of `derived` serve it: the corpus design
  `event_on_a_defined_net` runs it, identical fused and unfused in the three modes.
- **T48, test names (AFK decision 2026-12-09, for the user's review).** The naming guard has no word "discarded",
  so the two tests of tasks.md named `..._is_discarded...` are `a_later_pass_that_faults_is_dropped_with_its_records`
  and `a_later_pass_that_finishes_is_dropped`, and the end of such a pass is `LaterPass::Dropped`; the cheapest
  option, as adding a word to the dictionary is a guard change outside the task.
- **T49, the units in every library.** `Transpiler::new` prints the units once (`print::fused::FusedUnits`: the
  fusion plan, each unit's `FusedUnitPlan` and module, the paths they import); `LibraryPrinter::design` takes them as
  an `Option` and adds each module after the bodies' own; `Compiled::bind` binds `fused:<k>` and checks its default
  shape against its plan as it checks a body's; `Modules::fused(domain)` supplies it, and its default answers `None`.
  The cache key is the hash of the source, which now holds the units, so it covers them unchanged. `fusing()` is gone:
  fusing is the default. No golden moves: the five transpile goldens are analog designs and have no domain.
- **T49, a refused unit (AFK decision 2026-12-09, for the user's review).** §8.3 asks that a form the kernels do not
  print be `UnprintedForm` for every instance of its body. The printer's refusal names a unit, not a body, so the
  cheapest consistent option leaves out every member of the domain whose unit is refused, with the refusal's text,
  and groups the domains again (`FusionPlan::leaving`); each refusal leaves at least one candidate out, so it ends.
  The members run on the engine as their own devices, as before; the report names each. No design of the corpus or
  the bench meets a refusal today.
- **T49, `Modules::fused(domain)` without its mode (AFK decision 2026-12-09, for the user's review).** §8.5 writes
  `Modules::fused(domain, mode)`; the mode (`FusionMode`) arrives with DP-P6 (T62), so T49 gives the method the
  domain alone, and T62 adds the mode. The `pass_limit` value and the seeding of a param port are the netlist's,
  which places a unit with its bindings (T51); T49 prints and binds the units, and places none.
- **T49, the interpreter.** The interpreter runs the analog subset and refuses every design with a carrier, so it
  never meets a domain: `the_interpreter_has_no_unit` asserts that it refuses the bench cases that have domains and that
  over a design it runs `Modules::fused` keeps its default.

### 8.8 (continued) Decisions taken in execution (Phase 9, 2026-12-09, AFK run)

- **T50, the table goes in beside the instances, not in them (AFK decision 2026-12-09, for the user's review).** T50
  writes `DigitalInstancePlan::fused`; eleven sites, tests among them, build `DigitalInstancePlan` field by field, and a
  new field would edit tests that name no renamed item. The cheapest consistent option is a bind argument:
  `DigitalPlan::bind_fused(nets, instances, resolution, units)` with `units` the instance's position and its
  `FusedUnit`; `bind` calls it with none. The plan keeps the tables in a `FusedTable` (by instance, and the slice of each
  member net) and answers `fused_unit(instance)`, `slice(net)` and `holds_units()`.
- **T50, a member net stays a net of the plan (AFK decision 2026-12-09, for the user's review).** Each slot stands for a
  net the plan declares and binds to no pin, of the slot's length: its name, its rank and its id are the ones the
  observations, the probes (by position in `plan().nets`) and a host read go by. Bind refuses a slot whose net a pin
  is bound to, a slot past its state net, a state net that is not a private pin's of the right kind, a mask bit past
  the commit mask, a site past the unit's statements, and a unit with no member, with `DigitalError::Bind { rule:
  "fused" }` naming the unit.
- **T50, the waiter refusal is deferred to the next instant (AFK decision 2026-12-09, for the user's review).**
  `EngineDigital::wait` returns `()`, and four tests call it with no result; changing its signature edits them. On a
  plan that holds a unit, the next `run_instant` returns `DigitalError::Bind { rule: "wait" }` naming the waited net
  and the units, before any microstep runs.
- **T50, `FusedRecordSite`.** The naming guard refuses a second `FusedSite` (the plan's is in `piperine-plan`); the
  engine's is `FusedRecordSite`.
- **T51, a host write of a derived slot (AFK decision 2026-12-09, for the user's review).** §8.5 says the write is
  refused "with today's error"; the engine has none: unfused, a host write of a net a function writes lands and holds
  until the function runs again. Fused, the unit's `evaluate` writes the whole `derived` pin whenever any input of the
  unit changes, so the write would be overwritten at a time the unfused run would not; the cheapest option that is
  never silently different refuses it, with `DigitalError::HostWrite` naming the member net ("a function of its fused
  unit writes it"), in `shadow` (so `write_net` and a scheduled write fail at once) and in `host_commit`. The per-instance
  run takes the write, so this is a difference a user can meet: the refusal's text names the way out, the host's
  unfused choice (`RequestOptions::fusion` set to members, T56), and T60 adds its `GAPS.md` row with an owner.
- **T51, a host write of a register slot whose `PREVIOUS` the unit keeps (AFK decision 2026-12-09, for the user's
  review).** A host commit to `registers` at the slot's offset moves the slot's bytes and not its previous slot, so a
  member that reads the net's `PREVIOUS` would read a stale value. Such a write is refused by name ("its fused unit keeps
  its PREVIOUS"); a register slot with no previous slot takes the write, and its mask bit is left as it was.
- **T51, `FusedMemberNet`, the params and `pass_limit`.** The naming guard refuses a second `FusedSlot` (the plan's);
  the builder's slot is `FusedMemberNet`, with its layout owned (`SliceLayout`), which `BindBound::net_bytes` encodes a
  host value in (no pin is bound to a member net, so the plan has no layout for it). `FusedDevice::params` names, per
  member param, the net of the unit's port: bind marks it a param net, seeds it and files it under `(member, param)`,
  so `set` of a member's param finds it. `CircuitBuilder::build` gives a unit's `pass_limit` param the builder's
  microstep bound when no value is given (T55 then needs no value of its own).
- **T53, a later group's commits are observed at their pass's microstep too (AFK decision 2026-12-09, for the user's
  review).** §8.4 holds a later group's records for microstep n + g - 1; the commit observations of the group are held
  the same way (`HeldObservation::Commit`, made at n + g - 1 and due at n + g), so that a run whose sink watches commits
  sees each at the microstep the member made it. With it the test chain's every observation, commits included, is the
  per-instance run's.
- **T53, where the per-instant state lives.** `ReactionRun` is built field by field in four tests, so the covered
  microsteps and the held observations (`FusedPasses`) are the plan's, beside the microstep scratch, and `Mark` and
  `EngineCheckpoint` save them; a new instant starts them empty.
- **T53, refusals of a broken unit.** A unit's commit before its first statement-0 commit, a second pass in the settle
  phase (whose passes have no microsteps of their own), and a group or held observation still waiting when the instant
  goes quiet are refused by name as a `Fault` of the unit; none can come from a unit the printer makes (§8.4: a later
  group exists only when the pass before it changed a register).
- **T54, the name of a unit's record stream.** A unit's `RECORD` port is bound to the record net of its member's
  stream, named `{member}.{stream}` as the member's own record pin names it; the engine names the stream by that net
  (`ObservationNames::with_streams`), so a sink, a watch set and the order inside a microstep see the member's stream.
  The record's reaction and statement are the member's (`FusedRecordSite`).
- **T54, the fault commit opens no group (AFK decision 2026-12-09, for the user's review).** A fault in pass 1 commits
  the member's ordinal through `fault` before any `registers` commit; T53's refusal of a commit before the first group
  exempts statement 1, which is made at the call's own microstep.
- **T55, `FusionChoice` without its mode (AFK decision 2026-12-09, for the user's review).** §8.5 writes
  `Units(FusionMode)`; `FusionMode` arrives with DP-P6 (T62), as T49's `Modules::fused(domain)` did, so T55 gives
  `FusionChoice::Units` no payload and T62 adds it. The supplier hands the netlist the fusion plan its units were made
  from and each unit's plan (`Modules::fusion_plan`, `Modules::fused_unit`, both `None` by default).
- **T55, where a unit stands.** A unit is placed at `fused:<domain>`, the name of its module, which no instance path
  takes, in the place of its first member in instance order; its port nets are the nets its members are bound to
  unfused, by name (`{member}.{param}` for a param, `{member}.{stream}` for a record stream).
- **T55, a port of an instance outside the domain on one of its internal nets (AFK decision 2026-12-09, for the
  user's review).** An inert instance (a body that only declares the carriers its children meet on, such as the top)
  binds every carrier it declares, internal nets included; §8.1 counts it as no reader, so the net stays internal and
  its name belongs to the unit's slot. The netlist binds such a port to a net of its own, `fused:<domain>.<net>`,
  which nothing reads or writes; the slot already starts at the value that instance's carrier seeds (the first seed of
  §8.2). The alternatives (refusing the domain, or dropping inert instances, which would lose the seeds of nets outside
  every domain) were dearer or changed a run.
- **T56, the reasons a session can meet (AFK decision 2026-12-09, for the user's review).** §8.5 names four reasons
  a run is not fused. A session meets three of them, and one more that the session's own options carry:
  - the host asked for no fusion (`RequestOptions::fusion` set to `FusionChoice::Members`);
  - the host asked for the `Declared` time-point rule;
  - a `settle` event in the design;
  - the interpreter runs the design.

  Two of §8.5's reasons a session cannot meet. Its sink always states a `Selected` interest (`RecordDelivery`), and it
  has no API that registers a waiter. So `FusionOff` has no variant for either.

  Two guards stay for a host that runs the circuit itself (`Session::circuit`):
  - `EngineDigital::wait` refuses a waiter on an engine bound with units (T50);
  - a sink of `Everything` interest is a gap for T60's `GAPS.md` row.

  `FusionDecision`, `FusionOff` and `FusionRunReport` live in `piperine_api::fusion` and are not re-exported at the
  root. The host surface therefore gains one row, `Session::fusion_report`, an exception. The coordinator accepted it,
  together with the two `Streams` rows an earlier phase had left out.
- **T56, a host's param write to a fused member.** `CircuitInstance::set` keeps the value as the seed of the unit's
  param port (`FusedParam::seed`), so a re-bind places it.
- **T56, a member with a `where` param is left out (AFK decision 2026-12-09, for the user's review).** A param's
  `where` is a check function of the member's shape. A host write runs it on the shadow (E0317), and a unit does not
  hold it, so a fused run would accept a write the event engine refuses. `FusionExclusion::ParamCondition` ("a param
  with a `where`") leaves the member out, after `SessionParameter` in step 1 of §8.1. Carrying the check into the unit
  is the dearer alternative; it is left to DP-P6.
- **T56, a record stream's net is never a design net.** A unit's `RECORD` port is bound by the name of its member's
  stream (`{member}.{stream}`). A member's own record pin makes a private net of that name. A design net of the same
  name exists when a stream is named like a signal of its instance (`Top.q`). The bind therefore files a `RECORD`
  port's named net under the stream namespace (`record:`), and the units of one stream share it.
- **T56, lookup by name.** Of two nets of one name, the engine's index (`NetNames`) prefers the design net over a
  record net. The api's probes now resolve through that index, not a scan for the first net of the name. This keeps a
  fused run's probe of `Top.q` on the signal wherever the stream's net was bound.
- **T56, a member bound to an array net is left out.** A carrier on an element or a window of an array net would make
  the unit's port the whole array (the netlist binds a port by net name), so such an instance stands
  `Left(ArrayCarrier)`, the exclusion its body would have if the carrier were the array: step 1 of §8.1 read per
  placement as well as per body.
- **T53, test words.** The task's test names need `g` (a glossary row: the group number of §8.4), `alive`, `forget`
  and `forgets` (dictionary words).

---

## 9. DP-P6: the mode of a domain

`FusionMode`: `Full` (the order straight) or `Tracked` (each schedule run of definitions guarded by
`ChangeFlags`: one byte per slot, set when the slot changed in this pass; a run is evaluated when an
input slot of one of its rows is flagged). `ModeRule` (Q4(a)) is static: the share of the domain's
register slots that some member reaction commits unconditionally on every trigger; at or above the
threshold the domain is `Full`, below it `Tracked`. The threshold is one constant of `ModeRule`, set
once from the bench (`fsm`, `pipeline100`, `flops1000` in both forced modes) in the task that measures
it, and printed with the choice and the share in the `FusionReport`. The library holds one unit type
per domain and mode; `RequestOptions::fusion_mode` (`Chosen`, `Full`, `Tracked`) picks at bind.

Tests: the three-mode differential over the corpus of §8.7; `GATE DP-P6.4 <case>`.

---

## 10. Guards, worklists and tracking

| What | Change | Task |
| ---- | ------ | ---- |
| `ON_DEMAND_TARGETS`, `target_plan.tsv`, the `--no-run` lines of `examples/buck/README.md` | Gain `digital_bench` and `digital_bench_heap` | the task that creates each |
| The census pin of `.specs/features/code-clarity/suite-report.md` | Re-pinned exactly by every task that adds a guard test or lines | each such task |
| `data/glossary.tsv`, `data/dictionary.txt`, `data/owners.tsv` | A new type's words and owner, where the naming and ownership guards ask | the task that adds the type |
| `allowances/` | **No row added.** A long function is split, never listed; `too_many_arguments` is a parameter object | every task |
| `boundaries` | A guard that `.specs/STATE.md` records this feature's decision (T2); the dependency arrows are unchanged and stay guarded | T2 |
| `AbiSource::FILES` and the embedded runtime | Follow every file added to `piperine-abi/src` or `runtime/` | the task that adds it |
| `GAPS.md` | One L-row per `FusionExclusion` of the first cut, the non-closed in-call loop, the unfused run conditions, each with an owner | T60 |
| `ROADMAP.md`, `ARCHITECTURE.md`, `CLAUDE.md` | The row of this feature; the fused unit in the pipeline; the two new on-demand targets | T68 |
| The Book | No listing changes. If T1 finds a sentence fusion makes false, it is reported to the user (the Book gate) | T1 |

---

## 11. Error Handling Strategy

| Scenario | Handling | What the user sees |
| -------- | -------- | ------------------ |
| A fused domain still changes at `maxmicro` | The engine's own bound test at the same microstep | `E0501`, same tick, same nets (member names) |
| A member faults in pass 1 | `fault` statement carries the member's ordinal | The unfused fault: same code, text, tick, instance path |
| A member faults or finishes in a later in-call pass | The pass is discarded and runs at its microstep | As unfused |
| A form the kernel printer does not print | The instance is left out, `UnprintedForm` | A `LEFT` line; the run is exact |
| A unit's shape differs from its plan | `shape_check` at load, as for a body | The transpiler's error naming the unit |
| A host waiter on an engine bound with units | Refused by name (a defect guard; `Session` binds members) | A solver error naming the waiter and the unit |
| Verilator missing | `SKIPPED (no verilator)`, never passed | The bench lines |
| A bench case over budget or not compiling | `SKIPPED (budget)`; a compile failure is a finding | The bench lines; the report to the user |
| A probe of a bench case is wrong | Assertion naming the case | The target fails |

---

## 12. Risks & Concerns

| # | Concern | Where | Impact | Mitigation and its test |
| - | ------- | ----- | ------ | ----------------------- |
| R1 | The sort by rank differs from the sort by name for some name | `observe.rs:60-68` | Observation order changes | Mixed comparisons fall back to text; the interleaving test of §5; every existing order test unedited (T20) |
| R2 | A worklist enumerates in another order than its walk | `run.rs:379-404`, `:563-574`, `instant.rs:271-288` | Call and observation order changes | The recorded-sequence test on a seeded design (T34 to T36) |
| R3 | Per-slot `CHANGED`, `PREVIOUS` and the first write are emulated by the unit | §8.3 | A member trigger fires at another microstep | The corpus cases of §8.7 on initial values, `changed()` chains and derived clocks; the differential target (T57, T58) |
| R4 | The commit mask and "a pass commits no register" decide whether the instant stays alive | §8.3, §8.4 | Microstep counts and `E0501` differ | The `maxmicro` case and a pass of records only in the corpus; the microstep count is compared in the differential (T58) |
| R5 | The in-call loop runs only for closed domains, and the oscillator of every bench case is unstable by the static rule | §8.4 | Multi-pass domains behind an expression-delay clock gain nothing from the loop | Exact as it is; the report names them; the extension (a stability test per pass, or proving a delay positive) has a `GAPS.md` owner (T60) |
| R6 | Verilator packs the `flops` twin's `qs` into words; our unit updates one flop per row | `verilator/gen.py` | The trend gate holds, the constant factor on `flops` stays far from 2x to 3x | Printed, not gated (OQ3); question D5 |
| R7 | The trend gate compares ratios whose small end is dominated by fixed costs (the oscillator's four calls per cycle stay on the engine) | spec DP-P5 AC 11 | A gate may pass or fail on a constant, not on a slope | The `SERIES` line prints both slopes beside the gate; a failing gate with equal slopes is reported to the user, never retuned |
| R8 | 100 000 instances: the front end, `Dag::build` (recursive components on a chain 100 000 deep) and the tables of a unit | `dag.rs:38`, the elaborator | A heavy case does not compile or overflows a stack | `BenchBudget`; a failure is a finding to the user, never a dropped case; T10 measures it first |
| R9 | The state pin is journaled whole under a mark | `store.rs:214-222` | One copy of the block per edge in a mixed run | Measured by the bench's mixed case of the buck; if large, the look-ahead takes no sub-mark for an instant it proves is no landing (a follow-up with an owner) |
| R10 | Many boundary inputs (one per member param) are handed per call | §8.2 | O(inputs) pointer writes per call | Linear, so no trend moves; printed by the bench; if large, params fold into the state (a follow-up with an owner) |
| R11 | `&mut self` call objects reach every caller of `evaluate` | `caller.rs:314-395` | A wide diff across the solver crates | The slice forms stay; only the digital hot path moves (T23, T28, T29) |
| R12 | 7.5 GB, no swap | the machine | A release build plus a generated library plus Verilator | One heavy job at a time, `/var/tmp/piperine-lowmem.sh 2500M`, `CARGO_TARGET_DIR` on `/var/tmp`; the heavy cases are their own run |
| R13 | The ABI branch may still move before it merges | `feature/device-abi-simplification` | Paths and names here drift | T1 re-takes them and corrects both files first |
| R14 | Test gap: no existing test holds the microstep at which a record is observed, only the order | `sink.rs`, `adapters.rs` | A held record observed one microstep off would pass | The engine test of T53 asserts the `(tick, microstep)` of each `Record` against the unfused run |

---

## 13. Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| The fused state | Two pins, `registers` and `derived` | P1: a net has one writer kind |
| Who suppresses an already-run pass | The engine (`PassStamps`), not a flag in the state | A flag would need a commit in a pass that commits nothing, which would keep the instant alive |
| The form of generated code | Kernels per body, schedule tables per instance | 100 000 inlined members cannot be compiled on this machine; the order stays static |
| Where the member of a fault is carried | A commit through a private `QUIET` pin | No ABI change, no state in the device |
| The run option | Host fields of `RequestOptions`, as `time_point_rule` | No run key means no spec amendment |
| A run under the `Declared` rule | Not fused | The declared reach is per member reaction |
| The allocation-free call | `FunctionCall` and `ReactionCall` in `caller.rs` | Safe for the solver; `unsafe` stays in the three files |

**Project-level decision** (T2 appends it to `.specs/STATE.md` as the next `MD-n`, with the user's
words of OQ1 to OQ4): a fused unit is a device under the ABI; the engine lands its pass groups by a
side table of the plan; a sink states what it reads; fusion never changes a result and is off by name
where it cannot hold that.

---

## 14. Questions for the user

**Answered by the user on 2026-12-07:** D2 (a), D3 (a), D4 (a: `ARCHITECTURE.md` and `.specs/STATE.md` only, no annex of `docs/abi`), D5 (a), D6 (a: 600 s per case, `SKIPPED (budget)`), D7 (neither option: no `CircuitExtension` and no temporary seam; `flops10000_horizon` and `GATE DP-P2.9` move to `device-plugins`, T8 and T9 removed, AC 9's optimization kept as T16 with a solver-level test of fixture devices). **D1 is closed** (option (a), kernels plus schedule tables; user: "aceito a recomendação dado que nosso target não é a velocidade 100% e sim fator constante do verilator"). Possible follow-up for DP-P6, only if the constant factor calls for it: a hybrid where small domains are inlined and large ones use kernel and table.

None blocks the design; each has a recommendation the files are written to. An answer other than the
recommendation changes the tasks named.

| # | Question | Options | Recommendation |
| - | -------- | ------- | -------------- |
| D1 | The spec says "straight-line code". 100 000 member bodies inlined in one Rust unit cannot be compiled here (rustc memory and time grow with instances). Is one kernel per member body, applied in the static order from tables, the form you want? | (a) kernels + schedule tables: code grows with bodies, data with instances; (b) fully inlined code per instance, and the 100 000 series may not compile | **(a)** (T44 to T49) |
| D2 | How is "fusion off" (and the forced mode of DP-P6) given? | (a) host fields of `RequestOptions`, no run key, no flag, as `time_point_rule`, plus `Session::fusion_report()`; (b) a run key and a CLI flag, which is a spec amendment (Appendix C.2) and a row of the Python host surface | **(a)** (T56, T64) |
| D3 | The first cut leaves out more than OQ4 listed: timers and `settle`, arrays of carriers, `simparam`, a carrier with a writer outside the domain, a false loop, a combinational instance between two domains; and a whole run is unfused under the `Declared` rule (a `settle` pin, a host waiter) and on the interpreter. Each is exact, named in the report and gets a `GAPS.md` owner. Accept? | (a) accept; (b) name the ones that must be fused in this feature | **(a)** (T38, T39, T60) |
| D4 | The engine lands the pass groups of a fused unit by a side table of the plan (group g due at microstep n + g). The raw ABI does not change and a foreign device never sees it, but `docs/abi` does not describe it and MD-62 says the ABI is the only device contract. Where is the rule written? | (a) `.specs/STATE.md` (a new MD) and `ARCHITECTURE.md`; (b) also an informative annex of `docs/abi` (republished) | **(a)** (T2, T68) |
| D5 | Verilator packs the `flops` twin into words, so the constant factor on `flops` will be far from 2x to 3x while the trend holds. Keep the twin? | (a) keep it, print the factor, not gated (the spec as written); (b) add a second `flops` twin Verilator cannot pack, printed beside it | **(a)** |
| D6 | The baseline of the 10 000 and 100 000 cases on today's engine would take hours (quadratic paths). | (a) a 600 s budget per case; over it the baseline prints `SKIPPED (budget)` and the after-run prints the factor as `n/a`; (b) run them however long they take | **(a)** (T5, T10) |
| D7 | `flops10000_horizon` adds a hand-written device to an MSL design, which no host can do today. | (a) a small seam in `piperine-plan` (`CircuitExtension`), which `device-plugins` will own later; (b) build both cases of AC 9 from hand-written fixtures only, which is not the MSL `flops10000` the criterion names | **(a)** (T8, T9) |

### 8.9 Decisions taken in execution (Phase 10, 2026-12-09, AFK run)

AFK decision 2026-12-09, for the user's review:

- **A unit hands its records over in call order.** `MemberCommits::apply` sorts register commits by (member statement, call, made); records follow, ordered by (call, made), because the engine observes a record when its reaction makes it. The finding is the corpus design `digital/records/ThreeBench` (a, b, c fused as a, c, b).
- **New exclusion `UnwrittenCarrier`.** The unit keeps a slot only for a net a member writes, so a carrier no member writes (an `out` with an initial value) lost its net, its name and its seed in a fused run. The instance that owns it stays on the engine. Corpus design `exclusion_unwritten_carrier`.
- **A unit keeps the nets an analog function reads** as design nets (`InstanceNets::analog_reads`): the analog side read an empty `fused:0` net (NaN, E0507) in `rejected_step`.
- **`FalseLoop`, `Foreign`, `ReadsHorizon` and `SharedWriter`** have no MSL source that states them (a delayed copy is an input of the reader, a carrier has one writer by E0220); the plan's own tests over hand-built IR hold them, and the report test says so. **Corrected by the review (T74, R4):** `FalseLoop` has an MSL source, the plan's own test `fusing_never_closes_a_loop_through_an_unfused_definition` (an instance left out as an array between two definitions of a domain). A net only a member reaction reads closes no loop: the unit's `evaluate` reads what the members' definitions read, so the corpus design `loop_through_a_reaction_read` is fused and runs.
- **Added by the review's fixes (T74, 2026-12-09).** A unit with definitions has one more private `QUIET` pin, `evaluate_fault`, after `fault` and `trigger`: `evaluate` writes one more than the position in the static order (`FusedOrder`) of the definition that faulted into it, and the engine reads the failed call's write to name the definition's member (R10). `FusedDevice::definitions` (the engine's `FusedUnit::definitions`) lists each definition in that order with its member and the nets it reads and writes, by name, resolved at bind; when a unit's `evaluate` fails, the engine builds the order the functions run in unfused (`UnfusedOrder`: the `Dag` of every function outside the units and every definition, each member where its `FusedMemberPlace` puts it), replays the evaluation from the state before the call in that order, on a copy of the store (`UnfusedReplay`): every dirty step still ahead of the walk and every definition of the failed unit, each definition run alone, each function seeing what it sees unfused; the first failure of the replay is the run's (R11, AFK decision 2026-12-10, for the user's review; the two cases R11 first left, `GAPS.md` V27, closed by the replay, 2026-12-10). A definition runs alone through a third private pin of a unit with definitions, `replay`, the last read of `evaluate`: zero in every call of a run; on the copy the engine sets its `asked` word and marks the definition and those of its unit that stand before it unfused, and `evaluate` then runs the marked ones, in the static order, over a cleared flat state, so the call is pure in what it reads (ABI §8.4; no amendment: a private pin that nothing writes in a run, read by a digital function, and a call on a copy of the store). Only the definition's own writes to a port's net land on the copy. Nothing of the replay is built or read on a call that does not fail; a successful call pays one read of the first four bytes of `replay`. `FusedDevice` and the engine's `FusedUnit` carry where each member stands among the devices unfused (`FusedMemberPlace`), read only when a member's reaction fails, to report the fault the per-instance run reports first (R5). `FusedDevice::least_delay` is the shortest literal delay a closed domain's stability rests on; the bind gives the unit `pass_limit` 1 when it is no tick of the session (R3).
- **`DigitalNets::by_name`** prefers a design net over a record stream's net of the same name.
- **A sink that reads everything on a fused circuit is refused by name** (GAPS V23), the alternative being a silently different stream.
- **Owner of the new GAPS rows** is a feature `fusion-widening`, after v1, named here because the design names none.
- **`GATE DP-P5.14`** is two lines: `dpwm` (the `Top.pwm` instance and its `Never` monitor fused, 2 members) and `pipeline100_require` (100 `Top.st*` stages fused, 100/100), read from `Session::fusion_report()` of the measured session.

### 8.9 (continued) Decisions taken in execution (Phase 11, 2026-12-10, AFK run)

- **T62, "unconditionally on every trigger" is a top-level commit (AFK decision 2026-12-10, for the user's review).**
  §9 does not say how the rule reads a reaction. `ModeRule` counts the register slots committed by a `commit`
  statement at the top level of a member reaction's statements; a commit under an `if`, a `match` or a loop does not
  count. A domain with no register has share 0 and is `Tracked`. The share, the counts and the threshold are on the
  domain's line of the `FusionReport`.
- **T63, the change flags are kept against a memo of the bytes, not set by the writers (AFK decision 2026-12-10, for the
  user's review).** §9 writes flags "set when the slot changed in this pass". `evaluate` may not read `CHANGED`
  (ABI §7.3), and the flat state is reloaded from the frame on every call, so a flag set in one call is gone at the next.
  `ChangeMemo` keeps, per unit, the bytes of every tracked range as the last call left them. A call first restores the
  ranges the definitions write from the memo, then flags each range whose bytes differ from it. A definition runs
  when a range it reads is flagged, and its write is flagged when its bytes moved. At the end the memo takes the ranges.
  The definitions are pure functions of the bytes they read, so this gives the bytes of the full order whatever the host
  or a rejected step did between two calls. The first call of a unit runs every definition, those that read nothing
  included (a constant `valid = true` found it: `metadata::a_bundle_field_is_named_by_its_dotted_path`).
- **T63, one module, two device types (AFK decision 2026-12-10, for the user's review).** The library registers
  `fused:{k}` (`FusedUnit<false>`) and `fused:{k}:tracked` (`FusedUnit<true>`) over the same kernels and tables, so a
  forced mode costs no second compile. `Modules::fused(domain, mode)` and `FusionChoice::Units(FusionModeRequest)`
  carry the mode the T49 and T55 decisions left out.
- **T63, how many definitions ran cannot be seen across the ABI.** The count test drives `ChangeMemo` directly over a
  hand-written table. The compiled tracked unit is held to the full one value by value under forward, reversed and
  rewound scenarios.
- **T64, the modes a run uses are on its `FusionRunReport`** (`modes`, one per domain, and a `runs:` line). They come
  from `FusionPlan::modes(request)`, the same call the netlist makes.
- **T66, the bench measures the forced modes as cases of their own (AFK decision 2026-12-10, for the user's review).**
  The three cases of `DP-P6.4` also run as `<case>@full` and `<case>@tracked` in the same process.
  `DIGITAL_BENCH_MODES=1` does the same for every selected case, and was used for the report on `counter64`, `dpwm`
  and `sparse10000`. A `MODE` line prints how many domains ran in each mode and the rule's reading of the first one.
  The gate `GateRule::NotYet` lost its last use and was removed.
- **T66, the threshold stays 0.5 (AFK decision 2026-12-10, for the user's review).** `Full` was the faster mode on every
  case measured, and every case's share is 0.67 or more, so any threshold up to 0.67 passes. The bench has no case
  below 0.67, so the value is not moved without evidence.
