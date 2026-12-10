# Digital Performance - Static Analysis of the Hot Path

Read 2026-12-07. **No code was built or run**: every statement below is a reading of source, and every
number is the 2026-11-22 measurement of `diagnosis.md`, cited as "measured 2026-11-22, to re-measure".

Two trees were read:

- **main** at `d3fcf7220` (this worktree's base `3e0a9248e` adds only this feature's files). Paths without
  a prefix are on main.
- **the ABI branch** `feature/device-abi-simplification` at `0d894a025` (in `~/Git/piperine-abi`, not
  merged; merge-base with main `54d421842`). Paths on it are written `abi:<path>:<line>`. `design.md` is
  written against this tree, because the feature starts after it merges.

The user's hypothesis, "the core changed little, so the same problems remain", is **confirmed for five of
the six code-bearing levers**. `code-clarity` renamed and split the types (`run_functions` is now
`FunctionRun`, `run_reactions` is `ReactionRun`, `Digital` is `EngineDigital`, `Obs` is
`ObserveObservation`, `Delivery` is `SinkDelivery`) and left every algorithm in place. `explicit-unknowns`
removed one cost (the per-commit canonical check). The ABI branch removes one more (the shape walks per
call) and adds a little marshalling of its own.

## 1. Verdict per lever

| Lever | Verdict | Main evidence |
| --- | --- | --- |
| L1 unbounded memory of a digital-only run | **Still there**, plus one new holder in the host (N1) | `protocol/transient.rs:470` (`None => stop_tick`), `:374`/`:418` (one checkpoint around the whole run), `journal.rs:41-46` (a log empties only at depth 0) |
| L2 quadratic paths | **Three of four still there, one gone, one new** | `run.rs:613-621` + `:866-891` (`HORIZON`), `queue.rs:106-124` (transport), `adapters.rs:381` (name scan, moved); `check_canonical` is gone; new: `engine/instant.rs:90` (N2) |
| L3 per-call marshalling and allocation | **Still there on main; partly moved on the ABI branch** | main `run.rs:408-444`, `:895-927`; ABI branch: lengths once at `create` (`abi:crates/piperine-abi/src/caller.rs:261`), the rest in place (`abi:crates/piperine-digital-solver/src/run.rs:407-442`, `:907-939`) |
| L4 per-microstep walks of the design | **Still there**, plus two per-instant ones (N3) | `run.rs:383`, `run.rs:548` (twice per look-ahead microstep), `engine/instant.rs:271`, `engine.rs:480-492` |
| L5 fused static evaluation | **Nothing exists** | one device type per body, one instance per placement (`abi:crates/piperine-transpile/src/print/library.rs:1-12`); the order is computed at bind (`dag.rs:38`), not at compile time |
| L6 per-domain mode | Nothing exists (follows L5) | - |
| L7 parallel partitions | Out of scope, reasoning unchanged | a call still costs what L3 says |

## 2. The path of one clock edge today

A digital-only transient, compiled backend, one register `on clk.rise() { q <- q + 1; }` and its
oscillator. Names are today's.

1. `Protocol::transient_loop` (`crates/piperine-solver/src/protocol/transient.rs:367`) takes one
   checkpoint (`:374`), finds no unknown (`:376`) and plans one step to the stop (`plan_step`, `:470`).
2. `plan_step` calls `DiscreteSide::advance(stop_tick)` once (`:474`), which is
   `EngineDigital::advance` (`crates/piperine-digital-solver/src/engine/advance.rs:33`): a loop over every
   due instant of the run, each under a sub-mark (`:39`) released at `:44`.
3. Each instant is `EngineDigital::microsteps` (`engine/instant.rs:142`) with `lookahead = true`. Per
   microstep: `begin_microstep` applies the due commits (`apply_due`, `:83`), `FunctionRun::run` walks the
   order (`run.rs:359`, `walk` `:380`), `scan_nets` reads every net (`instant.rs:271`),
   `landing_after_functions` lists the firing reactions (`:252`), `ReactionRun::run` lists them again and
   calls them (`run.rs:827`), `ObservationBuffer::flush` sorts the microstep's observations
   (`observe.rs:91`).
4. Each call goes through `Handle::eval` / `Handle::react` (main) or `DeviceHandle::evaluate` /
   `DeviceHandle::react` (ABI branch) to the library's thunk, then to the generated function over a lens.
5. When `advance` returns at the stop, `Protocol::collect` (`transient.rs:380`) drains the engine's
   observations into `SinkDelivery::pending`; `delivery.flush(t_c)` (`:414`) hands them to the sink; the
   checkpoint is released (`:418`).

## 3. L1 - what a digital-only run retains

**Verdict: still there.** Nothing in this path changed but names.

| Holder | Where | Grows per | Released |
| --- | --- | --- | --- |
| Store journal: one `Saved` entry and the net's `value` + `previous` bytes | `store.rs:214-222` (`journal_net`); the epoch is bumped by every mark (`store.rs:173`), so a net is saved again in every instant that writes it | net written, per instant | `store.rs:200-206`, only when the outermost mark closes |
| Queue journal: `Undo::Inserted` per push, `Undo::Taken` with a clone of the whole due list per take, `Undo::Removed` with clones per transport | `queue.rs:125`, `:204`, `:114-120` | commit | `queue.rs:161` → `journal.rs:41-46`, at depth 0 only |
| Engine observations `ObservationBuffer::done` (a `String` name and a `Vec<u8>` per change, a `String` path per commit) | `observe.rs:93`; pushed at `run.rs:331`, `:343`, `:352`, `:949`, `:952` | change, firing, commit, record | `observe.rs:115` (`drain`), called from `transient.rs:380`, after the whole `advance` |
| Owner's buffer `SinkDelivery::pending` (a `SideObservation` with a `String` path each) | `protocol/sink.rs:51-54`; built in `adapters.rs:376-400` | observation, when a sink exists | `sink.rs:73-86` (`flush`), at the accepted time `t_c`, which is the stop |
| **N1 (new)** the host's `Recorder::changes` (one `(column, time, TableCell)` per change of a printed net) | `crates/piperine-api/src/recorder.rs:89-110`, pushed at `:104` | change of a printed net | `:192-194` (`settle`), once per accepted step; a digital-only run has one step |

Why the outer mark is dead weight when there is no unknown: `Protocol::restore` is called only in the
`Retake` arm (`transient.rs:388`), which is inside `if unknowns` (`:384`); the jump retake reads the
analog mark only under `unknowns` (`:589`). With no unknown nothing rewinds past an instant that
`advance` finished. `advance` itself rewinds only its own sub-mark, when the instant is a landing or
finishes the run (`advance.rs:41-43`).

Why the journals still hold everything: `Journal::close` (`journal.rs:41`) clears the entries only when
the depth returns to 0. The sub-mark of each instant closes at depth 2 → 1, so its entries stay under the
protocol's mark until `transient.rs:418`.

The host sees nothing before the stop for the same reason: one `collect` and one `flush` per accepted step.

**N1 matters for the acceptance criteria.** Streaming the observations per instant moves the changes of a
printed net from `SinkDelivery::pending` into `Recorder::changes`, which empties only at a step. The
bench prints the probe `q` of `counter64`, which changes every cycle: the recorder would still hold one
entry per cycle for the whole run. Without a bounded recorder, DP-P1 AC 2 (16 MiB between 2 M and 20 M
cycles) cannot pass. A print grid needs only the last change of a net before each grid row
(`Recorder::apply`, `recorder.rs:179-187`; `on_grid`, `:232-268`); a run with no grid needs only the last change before the step.

Complexity: O(1) work per entry; **retention O(run)** in five places.

## 4. L2 - quadratic paths

### 4.1 The `HORIZON` fixed point - still there

`ReactionRun::call_all` (`run.rs:839`) calls every reversible job once (`:848-850`), then `cut_horizon`
(`:866`):

- `LatestCalls::earliest_other(j)` (`:613-621`) scans every other job's planned commits. `cut_horizon`
  calls it for every reversible job in every pass (`:870-871`): **O(J · C) per pass** for J jobs and C
  commits, so O(J²) for one commit each.
- A job is called again whenever another job's commit is due before its horizon (`:873-875`). The test
  does not ask whether the reaction reads `HORIZON`.
- Up to `reversible.len() + 1` passes (`:868`).

At a clock edge with J registers every register commits at the next microstep, due `(at.0, at.1 + 1)`
(`:721`), so `earliest_other` is the current tick and the cap is `at.0` (`:872`). Every job whose base
horizon lay later is called a second time. The second pass finds nothing to cut. So the cost of an edge
is 2 J calls and 2 J² comparisons, as measured (40.9 % of `flops1000` inclusive, measured 2026-11-22, to
re-measure).

**New fact: no MSL-compiled reaction reads `HORIZON`.** `piperine-plan` has no `PlanSource` for it (the
ambient sources it places are `Time`, `Static`, `Gmin`, `SourceScale`, `Temperature`, `Frequency`,
`Analysis`: `crates/piperine-plan/src/plan.rs:841` and the `PlanSource` arms in
`crates/piperine-transpile/src/print/digital.rs`). The only readers in the tree are hand-written fixture
devices (`crates/piperine-device-fixtures/src/scripted.rs`, `digital.rs`). A reaction has no memory
(abi.md R3, the comment at `run.rs:821-825`), so calling one that does not read `HORIZON` again returns
the same commits. For every MSL design the whole fixed point is overhead, and skipping it is exact.

No MSL-compiled reaction is `IRREVERSIBLE` either (`piperine-plan` never sets the flag), so the
`irreversible` branch (`run.rs:852-860`) is also fixture and foreign-device territory.

### 4.2 Transport (C3) in the queue - still there

`Queue::push` (`queue.rs:106`) walks every list of `by_due` and every pending commit in it with
`retain` (`:109-118`), then walks the map again (`:123`): **O(pending) per push**, whatever the commit.
`Queue::cancel` (`:172`) does the same. With J commits pushed at one edge that is O(J²) per edge
(`Queue::push` 14.5 % of `flops1000`, measured 2026-11-22, to re-measure). `take_due` clones the list
under a journal (`:204`) and sorts it (`:206`): O(K log K) per microstep, and the clone is L1's.

### 4.3 The net layout per applied commit - gone

The diagnosis named `check_canonical` → `DigitalPlan::net_layout`. `check_canonical` no longer exists
(no hit in `crates/piperine-digital-solver` or `crates/piperine-solver`); `explicit-unknowns` removed the
known flag it checked. `DigitalPlan::net_layout` (`plan.rs:451`) is still a linear search over every
instance's pins, but its callers are host writes only (`crates/piperine-solver/src/circuit/bind.rs:392`,
`:402`, `:453`): once per host `set` or scheduled write, never per commit. `BindBound::net_bytes`
(`bind.rs:398-400`) also finds the net by a scan of names. Both are O(design) **per host write**.

### 4.4 Observations named by a scan - still there, moved

`DigitalSide::drain` (`crates/piperine-solver/src/analyses/adapters.rs:376`) decides whether a firing is
a crossing with `plan().nets.iter().any(|n| n.name == net && n.crossing)` (`:381`): **O(nets) string
compares per fired event**. The diagnosis cited `adapters.rs:273`; the code moved, the scan did not.
`ObservationBuffer::flush` sorts each microstep's observations by `(kind, name text, statement)`
(`observe.rs:60-68`, `:92`): O(K log K) string compares for K observations of one microstep.

### 4.5 N2 (new) - settling the due commits is quadratic

`EngineDigital::apply_due` (`engine/instant.rs:83`) finds the slot of each due commit with
`settled.iter().position(|s| s.net == p.net && s.element == p.element)` (`:90`). For K commits to K
different nets at one microstep that is **K²/2 comparisons**: 5·10⁷ per edge of `flops10000`. The
diagnosis counted `apply_due` under "commits applied" (11.4 % of `flops1000`) without naming the scan.
Each new slot also copies the net's bytes into a `Vec` (`:93-97`).

### 4.6 Smaller scans, per relaxing cycle only

`RelaxGroup::new` uses `written.contains` (`run.rs:276`) and `hold_pass` uses `fires.contains`
(`:511`); both are quadratic in the size of one cycle through `RELAX` nets, per pass. They concern
resolved nets, which the bench does not have.

## 5. L3 - the call path

### 5.1 Solver side

A discrete function call, `FunctionRun::call_function`.

| Cost per call | main (`run.rs`) | ABI branch (`abi:crates/piperine-digital-solver/src/run.rs`) |
| --- | --- | --- |
| Shape walk for the read and write lengths | two (`:413`, `:414`), a `Vec` each | **gone**: `func.read_lengths`, `func.write_lengths` of `InstanceReading`, read once at bind (`abi:…/reading.rs:160-175`, `:255-267`) |
| `Vec<WindowView>`, `Vec<ViewHandle>` | `:416-417` | `:413-414` |
| One 16-byte-aligned `Vec` per read (`Aligned::zeroed`, `store.rs:27`) and a copy of the bytes | `:419` → `CellReader::inputs` `:228`, `bytes` `:190` | `:416` |
| One aligned `Vec` per write, filled with the net's value | `:420` | `:417` |
| `Vec<&[u8]>`, `Vec<&mut [u8]>` | `:421-422` | `:418-419` |
| Seed and jac `Vec` (empty for a discrete function) | `:424-425` | `:421-422` |
| `Vec<Out>` and a `to_vec` of every written value | `:432-441` | `:429-440` |
| Per changed net: a clone of the net's name and a `to_vec` of its value for the observation | `:331` (`write_net`) | same method |

A reaction call, `ReactionRun::call_reaction`.

| Cost per call | main (`run.rs`) | ABI branch |
| --- | --- | --- |
| Clone of the instance path | `:900` | `:913` |
| Clone of the pin table | `:901` (one `Vec`) | `:914` (`PinTables`, three `Vec`s) |
| Copy of the statements | `:910` | `:921` |
| A `String` per pin of the instance | `:911` | `:922` (`reading.pins.map(|p| p.name.clone())`) |
| The element count of every pin | - | `:923` (three more `Vec`s) |
| Shape walk for the read lengths | `:907` | **gone** (`reaction.read_lengths`) |
| Aligned `Vec` per read, `Vec<&[u8]>` | `:912`, `:915` | `:924`, `:927` |
| Per commit: `Planned` with `bytes.to_vec()` | `:726` | `:731` |
| Per commit to a record pin: a `format!` of the stream's name | `:711-713` | `:716-718` |
| Per commit: `ObserveObservation::Commit` with a `String` of the instance path | `:949` | `:961` |
| Per commit: `Pending` (its `Vec<u8>`), a `BTreeMap` entry and a `Vec` push | `:955-973`, `queue.rs:126` | `:967-985` |

Per microstep with reactions: `Vec<Firing>` (twice in a look-ahead), `Vec<Job>`, `reversible`,
`irreversible`, `horizon`, `LatestCalls` (`run.rs:828`, `:841-847`).

### 5.2 The caller (`piperine-abi`)

| Cost per call | main (`crates/piperine-abi/src/caller.rs`) | ABI branch (`abi:crates/piperine-abi/src/caller.rs`) |
| --- | --- | --- |
| Frame lengths | precomputed per function (`:143-144`, `:246`); walked per `react` (`:381`) | `FrameLengths` once at `create` for functions and reactions (`:261`; `abi:…/shape/frame_lengths.rs:31`) |
| Buffer check | per call | per call, one length compare per buffer (`:316-317`, `:403`, `:435-445`): no walk, no allocation |
| Lock | `Mutex` per `eval` (`:292`) and per `react` (`:399`) | same (`:318`, `:416`) |
| Pointer lists | reused for `eval`; a `Vec` per `react` (`:385`) | reused for `evaluate` (`EvaluateBuffers`, `:194-199`, `:319-322`); **a `Vec<*const u8>` per `react`** (`:404`) |
| Failure message | - | a 256-byte `RawFailureMessage::EMPTY` written per call (`:371`, `:407`; `abi:…/raw/library.rs:184-198`) |
| Status rule | - | a `StatusRule` built and one slice search per call (`:383-386`, `:424`): no allocation |
| Unwind guard | `catch_unwind` per commit (`:200`) | `catch_unwind` per commit (`:234`) |

`DeviceHandle::evaluate_packed` (`:329`) already calls with nothing allocated once the handle has made a
call; the analog side uses that form. The digital side does not.

The lock exists because one instance may be shared by the two sub-solvers (`DeviceHandle::share`,
`:288`; the comment at `:168-172`). An instance the digital side alone holds needs none.

### 5.3 The thunk and the generated code (inside the device library)

| Cost per call | Where (ABI branch) |
| --- | --- |
| `catch_unwind` around every entry | `abi:crates/piperine-abi/src/thunk.rs:159-167` (`guarded`). ABI §15 requires it: no call unwinds across the boundary (`thunk.rs:1-5`) |
| A `Vec<&[u8]>` for the reads and a `Vec<&mut [u8]>` for the writes | `thunk.rs:174-192` (`cut`), `:200-218` (`cut_mut`), called at `:337` and `:378`; main walks the shape here too (`crates/piperine-abi/src/thunk.rs:326-327`, `:371`), the branch does not |
| The lens owns those vectors | `abi:crates/piperine-abi/src/lens.rs:16`, `:53` |
| Reads are copied out unaligned | `lens.rs:21-25` (`copy_from_bytes`); the test `a_value_is_read_and_written_through_an_unaligned_pointer` (`:326`) |
| Reaction commits: a `Vec<CommitEntry>` per call, a `Vec<u8>` per commit (`value.pin()`), flushed after the body | `abi:crates/piperine-transpile/src/runtime/commits.rs:34-49`, `:107-121` |

Two consequences for the design:

1. **The lenses read unaligned, so a read may point straight into the store.** The 16-byte `Aligned`
   buffers (`store.rs:14-42`) exist because the old lens refused a misaligned buffer (`store.rs:4-6`).
   On the ABI branch that reason is gone. The frame is one pointer per read (`abi:…/raw/frames.rs:12-25`).
2. **The device library has its own allocator.** It is a `cdylib` built by `rustc`
   (`abi:crates/piperine-transpile/src/rustc.rs:128`), with its own copy of `std`. A counting allocator
   installed in the bench process (`piperine-heap-fixtures`) does not see what the thunk and the
   generated runtime allocate. DP-P3 AC 3 as written measures the host side only.

The generated code is one unit struct per body with no state (`abi:…/print/library.rs:7-12`); every value
lives in the solver's store. That is what makes a checkpoint call no device (`engine.rs:97-98`).

### 5.4 Observations

`ObserveObservation` names nets and instances by text (`observe.rs:11-56`), by design: "two builds of one
design in different insertion orders report the same sequence" (`observe.rs:3-5`). Every change, firing
and commit builds one, whether or not anything reads it. Who reads them in the product:

- `RecordDelivery::observe` (`crates/piperine-api/src/record.rs:285-303`): a `Change` with bytes for a
  printed net (`Recorder::change` drops any other path, `recorder.rs:90`), a `Record`, a `Trace`.
- Nothing in `crates/*/src` reads `ObservationKind::Commit` or a `Change` of a net that is not printed.
  Tests do (`crates/piperine-parity/src/mixed_design.rs:84`, the engine's own tests).

`SinkDelivery::collect` drops everything when no sink is installed (`sink.rs:47-50`), after the engine
built it.

Complexity of L3: O(reads + writes) per call with **about 15 heap allocations per function call and 20
or more per reaction call on main**, counted from the tables above for a call with two reads and one
write or commit that changes its net (measured 2026-11-22: 36 to 47 % of
samples end in the allocator; to re-measure). On the ABI branch the solver side keeps all of them but the
length vectors, and adds six per reaction call.

## 6. L4 - per-microstep and per-instant walks

| Walk | Where | Cost |
| --- | --- | --- |
| Every step of the order, testing one flag | `FunctionRun::walk`, `run.rs:383-403` | O(functions) per microstep |
| Every reaction of every instance, for the firing ones | `Firing::fired`, `run.rs:548-566`; called by `landing_after_functions` (`instant.rs:252`) in a look-ahead **and** by `Job::list` (`run.rs:637`) | O(instances · reactions · triggers) per microstep, twice in a look-ahead |
| Every net, for fired events and changed boundary nets | `scan_nets`, `instant.rs:271-288`; again in `settle_phase`, `:322-330` | O(nets) per microstep |
| **N3** every dirty flag, to ask "anything to run?" | `DirtySet::any`, `run.rs:81`; called by `next_due` (`engine.rs:295`) once per instant of `advance` (`advance.rs:35`) and by `is_idle_at` (`:309`) | O(functions) per instant |
| **N3** a copy of the whole dirty set, the passing values and the settle commits | `EngineDigital::mark`, `engine.rs:480-492`; taken per instant by `advance` (`advance.rs:39`) | O(functions) and three allocations per instant |
| `BTreeSet` inserts for the fired and boundary nets | `Reached`, `instant.rs:50-55`, `:276`, `:279` | an allocation per first insert of an instant |

All are cheap per item and paid whether one net or every net moved. In a digital-only run every instant
is a look-ahead (`advance.rs:40`, `lookahead = true`), so the firing scan always runs twice.

## 7. L5 and L6 - what the compiled unit is today

- The library holds one device type per **body** (`abi:crates/piperine-transpile/src/print/library.rs:1-12`);
  the netlist places one device instance per **placement** of a body
  (`crates/piperine-plan/src/netlist.rs:65-87`). 10 000 flops are 10 000 instances, each with one
  reaction and its event function.
- A body's digital shape: one discrete pin per carrier, one event pin and one event function per `on`
  head, one function per undelayed drive, one reaction per `on` block
  (`crates/piperine-plan/src/digital.rs:1-64`).
- The order of the functions is computed at bind, from the shapes and the bindings
  (`Dag::build`, `dag.rs:38`), and walked per microstep. Reactions have no order: all read one snapshot
  (`run.rs:820-826`).
- `docs/spec/appendix_c_implementation.md:68` states the model: "two-phase delta cycle: combinational
  cells in topological order, then sequential evaluation over one snapshot; [...] at most 1000 microsteps
  per instant". The default bound is `DigitalLimits::max_delta_cycles = 1000` (`limits.rs:16`), set per
  run by `RequestOptions::maxmicro` (`crates/piperine-api/src/request/options.rs:24`) through
  `PlanNetlist::with_microsteps` and `CircuitBuilder::microsteps`
  (`crates/piperine-solver/src/circuit/builder.rs:159`).
- There is no type named `SolverConfig` in the tree (the name survives only in old specs). Run options
  reach the engine through `RequestOptions` → `PlanNetlist` → `CircuitBuilder` → `DigitalLimits`.
- `MERGE` has no code: `explicit-unknowns` removed it ("runs no merge, writes no `maybe`",
  `docs/spec/appendix_g_scope.md:419`). `known_or` is gone from `std` too, and the old bench's FSM case
  used it.

## 8. Other findings

| # | Finding | Where | Consequence |
| --- | --- | --- | --- |
| N4 | The bench harness does not compile against main | `git show 44ec126a7:crates/piperine-api/tests/digital_bench.rs` | It uses `Project`, `Overrides`, `Cell` (now `ApiProject`, `RequestOverrides`, `TableCell`), three free functions (`peak_rss_mib`, `settings`, `measure`; code rule 3 binds tests) and `known_or` in the FSM. It must be rewritten as the feature's first task. It lacks `sparse10000` and the 100 000-flop case the spec's gates name |
| N5 | An on-demand target must be registered twice | `crates/piperine-repository-guards/tests/suite/suite_hygiene.rs:433` (`ON_DEMAND_TARGETS`), `examples/buck/README.md:153-159` (the `--no-run` lines) | The bench target (`test = false`) fails two guards until both name it |
| N6 | `HeapCounter` counts live bytes and their peak, not allocations | `crates/piperine-heap-fixtures/src/lib.rs:14-52` | DP-P3 AC 3 needs an allocation count. It also costs two `SeqCst` atomics per allocation, which would distort the timed figures of today's code if always on |
| N7 | The reference machine is gone | `/proc/cpuinfo` on 2026-12-07: Intel Core i5-13420H; the diagnosis machine was an AMD Ryzen 5 4600H. `verilator` and `gdb` are not on `PATH` | Every absolute gate (300 ns per call) was set on the old machine. The ratio gates print `SKIPPED` until Verilator is installed |
| N8 | A full copy of the engine and of every net's bytes per accepted step of a mixed run | `DigitalSide::mark`, `adapters.rs:319-328` (when a re-entry state is recorded) | O(nets) per analog step. Not this feature's path (a digital-only run takes one step); recorded for `transient-performance` |

## 9. Complexity summary

J: reactions firing in a microstep. K: commits due at a microstep. P: commits pending in the queue.
F: functions. N: nets. I: instances. R: reads plus writes of a call.

| Unit | Work today | Allocations today |
| --- | --- | --- |
| Function call | O(R) copies | about 15 (main), 13 (ABI branch), plus 2 in the thunk |
| Reaction call | O(R + pins of the instance) | 20 or more, plus 1 in the thunk and 1 + commits in the runtime |
| Commit | O(P) transport + O(K) settle scan | `Planned`, `Pending`, path `String`, journal entries |
| Microstep | O(F + N + 2·I) + O(J²) horizon + O(K²) settle + O(K log K) sorts | job lists, observation buffer growth |
| Instant | O(F) (`any`, `Mark`) | 3 for the mark |
| Run (digital-only) | - | **O(run) retained**: two journals, two observation buffers, the recorder |
