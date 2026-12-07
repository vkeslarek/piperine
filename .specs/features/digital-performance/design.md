# Digital Performance - Design Direction

Written 2026-12-07 from `static-analysis.md` (cited as SA §n). **A direction, not tasks**: it fixes the
approach, the types and the order of work per story; the user's answers to OQ1 to OQ4 of `spec.md`
(2026-12-07) are applied, and the task breakdown follows from it. Nothing here was built or run. Type names are proposals under the code rules
(full words, one purpose, no free function); a task may rename one, never merge two.

It is written against the device ABI **as it will be after `device-abi-simplification` merges**
(`feature/device-abi-simplification` at `0d894a025`): `RawFunctionFrame`, `RawReactionFrame`,
`RawCommitQueue`, `DeviceHandle`, `DeviceImplementation`, `FunctionFrameLens`, `ReactionFrameLens`,
`FrameLengths`, and the solver's `InstanceReading`.

## 1. Principles

1. **Exact by construction, then proven by the oracle.** Each change is either a data-structure swap
   that keeps the order of every effect (DP-P1 to DP-P4), or a compiled form held byte-for-byte to the
   event engine by a differential run (DP-P5, DP-P6).
2. **No new ABI entry (Q2(a)).** Every change is behind the boundary on one side or the other: in the
   solver and `DeviceHandle` (caller side), or in `Thunk`, the lenses and the generated runtime (device
   side). The raw layout and `piperine_abi_1` do not move.
3. **State stays in the solver's store.** A device keeps no value of its own today (SA §5.3), which is
   why checkpoint, rewind and the journals call no device. Fusion keeps that.
4. **A gate is a printed line** (non-negotiable 5). Each story's first act is to make the bench print
   its line, failing; its last is the same line passing.

## 2. Order of work

Q5(a) is kept: DP-P1 to DP-P4, measured, then DP-P5 and DP-P6.

| Step | Work | Why here |
| ---- | ---- | -------- |
| 0 | Verilator and gdb installed; the bench of record rewritten; the baseline run ("um run antes", OQ3) | Nothing can be gated before it prints (SA §8 N4 to N7) |
| 1 | DP-P1 bounded memory and streaming | A defect; the long cases of every later story need it |
| 2 | DP-P2 quadratic paths | `flops10000` takes 1.9 s per cycle (measured 2026-11-22, to re-measure): no large case is usable before it |
| 3 | DP-P3 the call path | The largest constant factor; needs ids for observations, which DP-P2 brings |
| 4 | DP-P4 work proportional to activity | Visible only once DP-P2 and DP-P3 removed what hides it |
| 5 | DP-P5 fusion | Its oracle is the engine of steps 1 to 4 |
| 6 | DP-P6 per-domain mode | Needs fused domains |

Steps 2 and 4 touch the same three files (`run.rs`, `engine/instant.rs`, `queue.rs`) and one shared
idea, **the engine works in net ids and positions; names are for the edge**. Step 2 introduces it.

## 3. Step 0 - the bench of record

`crates/piperine-api/tests/digital_bench.rs`, `test = false`, one `#[test]` that prints. Registered in `ON_DEMAND_TARGETS` and on a `--no-run` line of
`examples/buck/README.md` (SA §8 N5).

- `BenchCase` (a name, its MSL source, cycles, the probe and its expected value, calls per cycle),
  `BenchCases` (the table: the twelve cases of 2026-11-22 with the FSM rewritten without `known_or`,
  plus `sparse10000`, `flops10000_horizon`, `pipeline100_require`, and the three series `flops`,
  `pipeline`, `chain` at 100, 1 000, 10 000 and 100 000 elements), `BenchRun` (compile once, run, best of three), `BenchGate`
  (figure, bound, `PASS` / `FAIL` / `SKIPPED`), `BenchReport` (prints; exits non-zero under
  `DIGITAL_BENCH_GATE=1`), `VerilatorTwins` (runs `verilator/run.sh`, parses its table; `gen.py` gains the series sizes up to
  100 000 and `pipeline100_require`, whose `require` becomes an assertion-free flag as the DPWM's
  `Never` does), `BenchTrend` (one series: our ns/cycle and Verilator's per size, the ratio per size,
  the log-log slope of each by least squares, and the trend gate).
- The allocation line needs a **count**: `HeapCounter` gains an allocation counter beside its byte
  counters (SA §8 N6). It is installed only in a second on-demand target, `digital_bench_allocations`,
  so the timed target runs on the system allocator.
- Printed per case, one line:
  `case cycles compile_s run_s ns/cycle ns/call calls/cycle peak_MiB baseline_ns/cycle factor
  verilator_ns/cycle ratio probe=value`, then one line per gate:
  `GATE <criterion> <case> <figure> <= <bound> PASS|FAIL|SKIPPED (<reason>)`. A figure that is printed
  and not gated (ns per call, the constant factor against Verilator and its aim of 2x to 3x) has a
  `PRINT <criterion> <case> <figure> (aim <aim>)` line, which the exit code never reads.
- Per series, after its cases: `SERIES <name> slope_ours=<b> slope_verilator=<b>` and
  `GATE DP-P5.11 <series> ratio(N)/ratio(100) <= 1.5` for N = 1 000, 10 000, 100 000 (the trend of
  OQ3), `SKIPPED (no verilator)` without it.
- First output of the feature: the baseline run, Verilator included, on the machine of the day,
  committed into `diagnosis.md` as a dated section (OQ3: "um run antes"). The after-run, at final
  verification, is the run of record; both tables stay side by side.
- Compile time: a series case of 100 000 elements (`chain100000` most of all) is a large unit. Its
  compile time is printed; one that does not compile in reasonable time is reported to the user as a
  finding, never dropped from the series silently.

## 4. DP-P1 - bounded memory and streaming

The cause is one protocol step from 0 to the stop under one mark (SA §3). The step must stay one step:
a table without a print grid has one row per accepted step, and `HORIZON` in a look-ahead is the step's
end (spec, Edge Cases). So the fix is inside the step.

1. **No outer mark without an unknown.** `Protocol::transient_loop` takes its checkpoint only when the
   analog side has unknowns: nothing can restore it otherwise (SA §3). A `DiscreteMark` becomes an
   `Option` in the protocol's `Checkpoint`. The journals then reach depth 0 at the end of every instant
   of `advance` and empty themselves (`Journal::close`). The store journal and the queue journal need
   no change.
2. **Deliver per instant.** `EngineDigital::advance` gains a caller: `DiscreteSide::advance` takes an
   `InstantDelivery` (a trait object the protocol implements over `SinkDelivery`) and calls it after
   each instant it finished and kept. The delivery drains the engine's `ObservationBuffer` and flushes
   up to that instant's time. The horizon cap passed to `microsteps` stays `to`. Order at the sink is
   unchanged: the flush is a stable sort by time and instants only increase. An instant that is a
   landing is rewound and delivered when the protocol runs it, as today.
3. **The recorder folds.** `Recorder::change` keeps, per column, the latest change at or before each
   grid row still to be made, and writes a grid row as soon as a change arrives past it; with no grid
   it keeps the latest change per column. A type `PendingChanges` replaces the `Vec`. The rows are the
   ones `settle` makes today (SA §3 N1).
4. **Mixed runs untouched** (AC 6): the `Some(mark)` path is today's code.

Measured: `counter64` at 2 M and 20 M cycles, line
`GATE DP-P1.2 counter64 peak_MiB(20M) - peak_MiB(2M) <= 16`, and for `flops1000` at 1 000 and 10 000
cycles `GATE DP-P1.3 flops1000 peak_MiB(10k) - peak_MiB(1k) <= 16`; AC 1 is the 20 M run under
`ulimit -v` of 2 GiB printing its probe. AC 4, 5 and 7 are tests, not bench lines: a sink that counts
the instants still undelivered when a record arrives (at most one), the journal lengths after an
instant (zero), the recorder's held changes (at most one per column and grid row).

Risk: a host `Sink` that assumed one delivery per step. The `Sink` contract is per observation, and
order is kept; `RecordDelivery` and the parity sinks read nothing else.

## 5. DP-P2 - the quadratic paths

| Path (SA) | Change | Type |
| --------- | ------ | ---- |
| `HORIZON` fixed point (§4.1) | `ReactionReading` records at bind whether the reaction reads the `HORIZON` cell. `cut_horizon` runs only over those; with none (every MSL design) it does not run. For the ones that do, the earliest due of "every other job" comes from the two earliest dues of the microstep, kept while planning: O(J) per pass | `ReactionReading::reads_horizon`, `EarliestDues` |
| Transport in the queue (§4.2) | Pending commits are also indexed by their target `(net, element)`; a push visits the pending commits of its own target only. The journal's `Undo` entries are unchanged, so rewind is too. `take_due` moves the due list into the journal entry instead of cloning it | `PendingByTarget` inside `Queue` |
| Settling due commits (§4.5) | A scratch table indexed by net id, stamped per microstep, gives each due commit its slot in O(1) | `SettleSlots` |
| Crossing test by name (§4.4) | `ObserveObservation` carries a `NetId` (and an instance position, a statement index). The name is attached at `DigitalSide::drain`, from the plan. The crossing flag is read by id | `ObserveObservation` fields |
| The per-microstep sort by name (§4.4) | The plan computes once the rank of every net name, instance path and record stream path (`{instance path}.{pin}`) in the order the sort uses today; the flush sorts by `(kind, rank, statement)` (a record keeps statement 0 in its key, as today, so records of one stream keep their push order). Same order, integer keys | `NameRanks` in `DigitalPlan` |
| Host write by name (§4.3) | A name index and a layout per net, built at bind | `NetNames`, `DigitalPlan::layouts` |

Measured: `flops100`, `flops1000`, `flops10000`, `flops100000`, `pipeline100`, `pipeline1000`; lines
`GATE DP-P2.1 flops10000 ns/flop <= 1.5 * flops100`, likewise `.2` and `.3`. For AC 9, a case `flops10000_horizon` adds one hand-written fixture device that reads `HORIZON` (a run-ahead counter, the stand-in for an MCU emulator of `arduino-simulator`/`esp32-simulator`): `GATE DP-P2.9 flops10000_horizon ns/flop <= 1.2 * flops10000`.

Risk: the order of same-due commits. `take_due` sorts by `(made, statement, call)`; the index changes
which commits are visited, not the list a due instant holds.

## 6. DP-P3 - the call path, with no new ABI entry

The frame of the new ABI is one pointer per read and per write. The lens copies values out unaligned
(SA §5.3). So the solver can point a read **at the store's own bytes**.

### 6.1 Solver side

- `CallPlan`, built at bind per function and per reaction of an instance from `InstanceReading`: for
  each read, where its bytes are (`ReadPlace::Store { net, aspect }`, `ReadPlace::Scratch { offset }`
  for a `changed` flag, an ambient value or an array view); for each write, its net and its offset in
  the instance's write scratch; for each commit site, its target net and layout.
- `CallScratch`, one per `EngineDigital`: the pointer lists and one byte arena, sized at bind for the
  widest call, reused by every call.
- `FunctionRun::call_function` fills the scratch cells, points the store reads, calls, then compares
  each written buffer with the net and writes the changed ones (`Store::write` already compares). No
  `Vec<Out>`.
- `ReactionRun::call_reaction` borrows the instance's reading instead of cloning its path, pins,
  statements and pin names (SA §5.1). A requested commit is checked and planned from the `CallPlan`.
- `Planned` and `Pending` hold their bytes in `CommitBytes`: inline up to 16 bytes, on the heap beyond.
- `Store` lends a read pointer per net and aspect; the borrow ends with the call. This is the only new
  `unsafe`-adjacent surface, and it stays inside `DeviceHandle` (`caller.rs` is one of the three files
  allowed `unsafe`): the solver passes `&[u8]` slices as today.

### 6.2 `DeviceHandle` (caller side of `piperine-abi`)

- `react` reuses a pointer list as `evaluate` does (`EvaluateBuffers` becomes `CallBuffers`).
- **The lock**: the buffers move behind an `Arc::get_mut` fast path. A handle nobody shares (every
  digital-only instance) reaches its buffers through `&mut self` with no lock; a shared one keeps the
  `Mutex`. `evaluate` on the digital side takes `&mut self` for that. (AC 5 as refined.)
- The 256-byte failure message is kept in `CallBuffers` and only its `code` and `length` (8 bytes) are
  reset before a call; the text is meaningful only up to `length`.
- The unwind guard around the commit callback stays: it is the host's code called from the library.

### 6.3 Device side (`Thunk`, lenses, generated runtime)

- The lenses stop owning vectors. `FunctionFrameLens` and `ReactionFrameLens` hold a `FrameWindow`
  (defined in `thunk.rs`: the raw frame and the `FrameLengths` row of the entry) and cut one slice per
  access. `cut` and `cut_mut` go.
- `runtime::Commits` holds its entries inline: `CommitEntry` with `CommitBytes` (the same inline form,
  as embedded source), a fixed inline run of entries and a heap spill beyond it. "Commits reach the
  queue after the body" is kept: a body that faults commits nothing.
- The unwind guard per entry stays (ABI §15).

### 6.4 Observations

- `WatchSet`, built at bind: one flag per net (printed, a kept record stream, on the analog boundary,
  awaited or written by the host), and one for "commits are observed". `FunctionRun::write_net` and
  `queue_commit` build an observation only when the flag is set.
- Who sets it: `Sink::interest() -> SinkInterest`, default `SinkInterest::Everything` (then every flag
  is set and nothing is filtered: every existing solver test is unchanged). `RecordDelivery` answers
  with the run's probes and streams. This is OQ2(a), the user's answer.
- Observation bytes go into one arena per microstep (`ObservationBytes`), not one `Vec` per change.

Measured: every case, `PRINT DP-P3.1 <case> ns/call` and ns/cycle beside the baseline and the factor
(OQ3: printed, not gated; `dpwm` with its commits per edge, AC 2); the allocation target prints `GATE DP-P3.3 counter64 allocations/call < 0.01`; AC 7 is a unit test of
`piperine-abi` and of the runtime under `HeapCounter` in process, no library load.

Risks: (1) aliasing, when a function reads a net it also writes: writes go to scratch and land after
the call, so the read stays valid; an array read lends a view as today. (2) With the ns gates gone
(OQ3), the allocation gate and the trend gates of DP-P5 are what hold this step; a regression of the
constant factor shows in the printed factor against the baseline. (3) The `&mut self` on `evaluate` reaches the analog side's call sites; they keep
`evaluate_packed`.

## 7. DP-P4 - work proportional to activity

| Walk (SA §6) | Change | Type |
| ------------ | ------ | ---- |
| The whole order per microstep | Dirty steps are kept as positions in the order, in a min-heap with a membership bit per step. The walk pops in order; a step that dirties a later one pushes it. Same visiting order as the full walk | `DirtyOrder` replaces `DirtySet` |
| Every instance for the firing reactions | The plan lists, per event net, the reactions triggered by it. The engine keeps the nets that fired in the microstep; the firing list is their reactions, sorted by `(instance, reaction)`, which is today's order. Computed once per microstep and shared by the landing test and the run | `EventReaders` in `PlanAnalysis`, `FiredNets` |
| Every net for fired and boundary changes | `Store::write` and `fire` append the net to the microstep's change list (a stamp keeps it unique); `scan_nets` and `settle_phase` read the list | `ChangedNets` |
| The mark's copy of the dirty set; `any()` | `DirtyOrder` knows its count, and a mark saves its (usually empty) content, O(dirty) | `Mark` |

Measured: `GATE DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64`.

Risk: order. Each replacement must enumerate in exactly the order of the walk it replaces; the
engine's existing tests on observation order are the check, plus the differential run of §8.5 used
backwards (old engine binary against new, on the corpus, during the task).

## 8. DP-P5 - fused evaluation in a static topological order

### 8.1 What a fused domain is

A **domain** is the set of placed instances of MSL bodies, in one compiled design, whose reactions are
triggered by one event net from outside the set (one clock edge), or by events the set computes from
its own state, together with the undelayed drives (definitions) of those instances. An instance joins
whole or not at all in the first cut. It stays out, with its reason in the fusion report, when any of
its reactions or definitions reads `HORIZON`, commits with a nonzero `after`, or touches a resolved
net, or when it has an analog part or is foreign (OQ4: "O restante estamos ok em deixar separado").
**A reaction that emits a record joins** (OQ4, §8.5). Two clock edges are two domains.

Inside a domain the definitions are acyclic: every combinational cycle that does not pass through a
`RELAX` net is refused at bind (`dag.rs:61-68`), and `RELAX` nets are the drives of resolved nets
(`piperine-plan/src/digital/carriers.rs:180`), which stay out. So one straight run of the order
settles the definitions, and a second pass comes only from a register of the domain that triggers
another member in the same instant (a derived clock, an `on q.changed()` chain, a ripple counter).

The buck's DPWM is one domain: `Dpwm` (no `after`, no `HORIZON`, no analog part; `run`, `duty`, `oc`,
`sink_oc` are boundary inputs) and its monitor `Never(clk, hs & ls)` (`std/monitor.msl:19-25`) both
react to `clk.rise()`. Its oscillator `Osc` commits with `after` and stays out.

### 8.2 Where the order is computed

At compile time, in `piperine-plan`, from the `Ir` (which has the flat instance table and every body's
plan): `FusionPlan::of(&Ir, &PlanNetlist)` yields `FusedDomain`s, each with

- `FusedState`: the layout of one flat byte block holding every net of the domain (name, offset,
  length), registers first, then derived values in evaluation order, then the domain's pass flags
  (the member triggers and `ahead`, §8.4);
- `FusedOrder`: the domain's definitions in topological order, by the same rule `Dag::build` uses at
  bind (strongly connected components, ties by smallest member), so the static order **is** the order
  the event engine would walk;
- `FusedBoundary`: the nets that something outside the domain reads or writes (an unfused instance, the
  analog boundary, a port of the design, a member's record pin);
- `InputStability`: for each boundary input, whether it is **stable within an instant**: every writer
  of the net lands its changes at the instant's first microstep (a commit with a nonzero `after`, the
  analog boundary, a host write) or it has no writer. Any other input, and any doubt, is unstable;
  that costs speed, never exactness. A domain whose boundary inputs are all stable is **closed**;
- `FusedSites`: per statement of the unit's reaction, the member it stands for: instance path, member
  reaction index, member statement index, and for an `emit` the member's record pin (§8.5);
- `FusionReport`: every instance left out and why, whether each domain is closed (and if not, the
  unstable inputs that make it so); later the mode of DP-P6.

It is a side table of the plan. The POM and the authored instance tree are not touched (the
unbreakable rule); the `Ir` is not rewritten either: the netlist places the domain *instead of* its
members.

### 8.3 How it appears to the solver: one device, no new ABI entry

The transpiler prints each domain as one more device type of the library, `DeviceImplementation` like
any other, with:

- one private discrete pin, the **state pin**, whose value is the `FusedState` block. The state lives
  in the solver's store: journal, checkpoint and rewind cover it with no new code (AC 9), and R3
  ("a reaction has no memory") holds;
- one discrete pin per `FusedBoundary` net, bound to the real net; a member's record pin is one of
  them, bound to the member's own record net;
- one private event pin, **`resume`**, fired by the function (below);
- **one reaction**, `on <domain event> or resume`: it reads the state pin and the boundary inputs and
  runs the passes of §8.4, straight-line, member reactions in (instance, reaction) order, each body
  keeping its own commit order. Its commits come in **pass groups**: each group opens with one commit
  of the register block to the state pin, followed by that pass's boundary commits and records;
- **one function**, the definitions in `FusedOrder` and the members' event functions, straight-line
  over the state: it reads the state pin and boundary inputs, writes the derived part, the pass flags
  and the boundary outputs, and fires `resume` when a member trigger fired at this microstep and the
  state's `ahead` flag is clear.

So one clock edge of a domain of 10 000 flops is two device calls and one commit, where the event
engine makes 10 000 calls and 10 000 commits. The two-phase rule of AC 2 is the engine's own: the
reaction reads the snapshot, the commit lands at the next microstep, the function runs after it.

### 8.4 Passes, convergence, the bound (OQ1)

The user's answer: inside one fused unit the passes are re-runs of the whole order **in one call**,
until nothing changes or the bound, as Verilator does, for cache locality; between units and devices
the microsteps stay as today; the bound counts against `maxmicro`.

**A pass.** Pass k of a domain triggered at microstep n is what the event engine does for its members
at microstep n + k - 1: the member reactions whose triggers fired there, on that microstep's snapshot,
two-phase. Pass 1 reads the store, on which the engine has just run the unit's function for microstep
n. Pass k + 1 reads the snapshot the event engine would have at n + k: pass k's register values, the
definitions run again in `FusedOrder` over them, and the boundary inputs; a member trigger, and a
`changed()` flag, is computed from what pass k changed (a stable input changes only at the instant's
first microstep, so after it its `changed()` is false).

**The loop in one call.** The reaction runs pass 1, then, while the domain is closed, pass 2, 3, …
over a private copy of the state, re-running the whole order each time. It stops when

1. no member trigger fires (converged: a single-clock synchronous domain stops after pass 1);
2. the domain is not closed (after pass 1): a later pass reads a net another unit or device may change
   within the instant, so it runs at its own microstep through the engine ("entre módulos, pode
   continuar do jeito que está");
3. the next pass would fault, or would make a `sim` record that finishes the run: that pass is
   discarded, records included, and runs again at its own microstep through the engine, where the
   fault names its member's instance path, or the finish is seen, exactly as unfused;
4. the passes reach `maxmicro` (an instance parameter set at bind from `RequestOptions::maxmicro`).

Each group but the last sets `ahead` in the state block it commits; the last clears it. When the
loop stopped for reason 2 or 3, the member triggers still fire in the state the last group leaves, and
the function fires `resume` at that microstep: the engine calls the reaction there, which runs the
pass on the store and may loop again from it. When `ahead` is set, the next pass is already committed
and `resume` does not fire. So every pass runs exactly once, in a call or at its microstep.

**Landing at the right microstep.** The engine knows a fused unit from the plan (its state pin and its
`FusedSites`). It makes pass group k of a call made at microstep n due at (t, n + k), and holds the
group's records and their observation for microstep n + k - 1, where the member made them
(`PassStamps`, `HeldObservations`: kept with the queue and its journal, so a rewound instant forgets
them). `CommitCheck` accepts one state commit per group. This is a rule of the solver over a side table
of the plan, not an ABI entry (Q2(a)): the raw layout, the reaction entry and its commit callback do
not change.

**Why it is exact.**

- What a pass reads has the value it has unfused: pass 1 is the engine's own call on the same
  snapshot; a later in-call pass reads the domain's state, which nothing outside writes, and stable
  inputs, unchanged since the instant's first microstep.
- What a pass changes lands at the microstep where it lands unfused, so every other device, unit and
  host waiter sees each change at the same microstep, and the sink receives the same observations in
  the same order: the watched slices of the state are compared when group k lands at n + k (§8.5),
  the derived ones when the function runs there. The sink sees the tick and the order of delivery,
  not the microstep (`adapters.rs:376-395`, `sink.rs:73-86`); both are the event engine's.
- The engine walks the same microsteps, so `maxmicro` is reached at the same microstep with the same
  commits due, and `E0501` names the same nets: the members' carriers of the due group, by
  `FusedSites`. No design that runs today fails fused (Part V I7), and no separate bound exists.

The differential test of §8.5 holds all of this byte for byte, including a domain with a derived clock,
a `changed()` chain inside one instant, a non-closed domain, a pass that faults, a finishing `sim`
record in a later pass, and a domain that hits `maxmicro`.

### 8.5 Byte-identity and the oracle

- **Names.** A net that became a slice of the state pin keeps its name: the plan carries
  `FusedState` to the solver as `NetSlice` entries (name → state net, offset, length). A host read of
  such a net (`net`, `net_bytes`) reads the slice.
- **Observations.** For each *watched* slice (the `WatchSet` of §6.4) the engine compares the slice
  before and after a write of the state pin and reports a change under the net's own name, in name
  order, exactly as the unfused run reports it. Unwatched slices report nothing (AC 10). The watch set
  is a run-time fact: probing another net needs no recompile.
- **Records (OQ4).** Today a record is a commit to a `RECORD` net, observed where it is made with
  stream `{instance path}.{pin}` and site `(reaction, statement)` (`run.rs:711-713`, `:951-953`),
  ordered in its microstep by `(3, stream)` with a stable sort (`observe.rs:60-68`, `:91-94`); the
  host decodes it through `ir.record_at(path, reaction, statement)`, which finds the member's `emit`
  and its text fields (`piperine-api/src/record.rs:226-229`). A fused unit keeps the three:
  - *identity*: the unit commits the record bytes to the member's record net, through a statement whose
    `FusedSites` entry names the member's path, reaction, statement and pin; the engine builds the
    `Record` observation from the entry, so the host decodes it unchanged;
  - *order*: one stream belongs to one instance, so its records of one microstep come in (reaction,
    body order); the unit inlines member reactions in (instance, reaction) order with each body's
    commit order, and the stable sort by stream (by rank, with `NameRanks`) gives today's sequence;
    each record is observed at the microstep its pass stands for (§8.4);
  - *once*: a pass runs once (`ahead`, §8.4); the `HORIZON` fixed point never calls the unit again (it
    reads no `HORIZON`, and only the latest call's commits are queued, `run.rs:839-876`); a discarded
    pass drops its records with its commits, as a faulting body commits nothing today (SA §5.3);
  - *finish*: a member's `sim` record with `finish` makes the reaction return `DeviceFlow::Finish`
    (`print/record.rs:221-224`, `run.rs:918-921`); only pass 1 may return it (§8.4, stop 3);
  - *cost*: one record buffer and one commit per `emit` made, as unfused; nothing for a record not
    emitted.
- **Commit observations** of member instances cannot be reproduced without undoing the fusion. A sink
  that reads commits (`SinkInterest::Everything`) turns fusion off for the run, by name in the fusion
  report. This is OQ2(a).
- **Fusion off** is a run option beside `maxmicro` (`RequestOptions::fusion`, carried by
  `PlanNetlist` to the netlist's choice of placing domains or members). Off is the oracle (AC 8). The
  library holds both forms; the choice is at bind.
- **The differential target** (`crates/piperine-parity`, with the other differential work): every
  design of the digital corpus, every bench case and the buck, run with fusion on and off through
  `Session`, records and errors compared byte for byte, in order. The corpus gains the cases of §8.4's
  last paragraph and a monitor written inside its logic's own reaction (`AckWithin` of
  `std/monitor.msl:8-17` is one). The interpreter backend does not fuse: it is the reference, and the
  existing twin targets then hold fused transpiled code to it as well.

### 8.6 Risks

1. **The state pin is journaled whole.** A mark saves the net's prior bytes once per instant (SA §3):
   one copy of the block per edge in a mixed run, and in a digital-only look-ahead (the sub-mark).
   For 100 000 flops that is a 12.5 kB copy per edge, small beside the work; for a wide datapath it
   may not be. If the bench shows it, the look-ahead takes no sub-mark for an instant it can prove is
   not a landing.
2. **Coverage.** The oscillator of every bench case commits with `after`, so it stays an event-engine
   instance: about four calls per cycle of fixed cost remain. It is a constant per cycle, so it moves
   the printed constant factor and not the trend gates; the out-of-scope row "a cycle-based clock"
   forbids removing it.
3. **Closed domains.** The in-call loop runs only for a closed domain. A domain with an unstable input
   runs its passes after the first through the engine, one call per pass: exact, and as fast as the
   unit's straight-line order, but without the in-call loop. It matters only for domains that take
   more than one pass; the fusion report names them. If real designs show many, the extension is a
   stability test per pass (the inputs the next pass reads) instead of per domain.
4. **Records at the host.** A fused monitor costs its `emit`s, and the host decodes each record
   (`Streams::decode`) as today. `pipeline100_require` prints that cost beside `pipeline100`; host
   decoding is not this feature's to remove.
5. **Compile time.** One function of 10 000 flops is a large Rust function at `opt-level=2`. The
   printer splits the straight-line body into methods of bounded size. The series at 100 000 make it
   larger still (§3).
6. **A rule the ABI does not state.** Stamping pass groups is the solver reading the plan's side
   table; a foreign device never gets it (it is never fused). The rule lives in one type
   (`PassStamps`) with the unit's `FusedSites`, never in the raw layout.

Measured: `SERIES` and `GATE DP-P5.11 <series> ratio(N)/ratio(100) <= 1.5` per series and size;
`PRINT DP-P5.12 <case> ratio_to_verilator (aim 2..3)` for every case; `GATE DP-P5.14 <case> fused
<instance>` for `Dpwm` and `Never` in `dpwm` and the buck, and each stage of `pipeline100_require`; all
`SKIPPED (no verilator)` where they need it and it is missing; the fusion report per case (domains,
closed or not, instances fused, instances left and why).

## 9. DP-P6 - the mode of a domain

Two printed forms of the domain's function: **full** (the straight-line order) and **tracked** (each
definition, or each level, guarded by "an input of mine changed in this pass", flags in a scratch part
of the state). The rule of Q4(a) is static: the share of the domain's registers that some reaction
writes unconditionally on every trigger; above a threshold the domain is full, below it tracked. The
threshold is set once from the bench (`fsm`, `pipeline100`, `flops1000` in both forced modes) and
printed with the choice in the `FusionReport`. The override is a run option
(`RequestOptions::fusion_mode`: chosen, full, tracked). Both forms are in the library; the choice is
at bind, like fusion itself.

Measured: `GATE DP-P6.4 <case> chosen ns/cycle <= 1.1 * min(full, tracked)`; the three-mode
differential run of §8.5.

## 10. What the feature does not change

The raw ABI layout and the reaction entry; the `Ir`; the POM; the spec's semantics (no amendment: under
OQ1 the passes are microsteps of the instant and the bound is `maxmicro`); the analog side; every
tolerance. `GAPS.md` gains owners for what fusion leaves out (partial instances, instances with an
analog part, `after`, `HORIZON`, resolved nets, non-closed domains' in-call loop), each named in the
fusion report, never silently slow without saying so. Records are fused (OQ4).
