# Digital Performance Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/digital-performance/design.md`
**Status**: Approved
**Approved**: user, 2026-12-07 (D1 to D7 answered; "topo suas decisões") and 2026-12-08 (T70, the two-file destination; stop after T37 for the fusion decision); amended 2026-12-08 by the user after the T29 profile (T71 and T72 added; Phase 6 runs T35, T34, T36, T71, T72, then T30 to T33, then T37); T73 added 2026-12-08 during the AFK run, after T72's profile (Phase 6 runs T73 after T72); T74 added 2026-12-08 by the user during the AFK run (a review by Fable after T69); T75 and T76 added 2026-12-08 during the AFK run, after T37 (Phase 6 runs them after T37, before fusion)
**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-repository-guards --test suite`
**Run boundaries**: `cargo test -p piperine-repository-guards --test boundaries`
**Run suite**: `cargo test -p piperine-repository-guards --test suite`
**Run engine**: `cargo test -p piperine-digital-solver`
**Run solver**: `cargo test -p piperine-solver`
**Run api**: `cargo test -p piperine-api`
**Run thunks**: `cargo test -p piperine-abi --test thunks`
**Run callpath**: `cargo test -p piperine-transpile --test call_path`
**Run transpile**: `cargo test -p piperine-transpile`
**Run plan**: `cargo test -p piperine-plan`
**Run fusion**: `cargo test -p piperine-parity --test fusion`
**Run buckdpwm**: `cargo test -p piperine-parity --test buck_dpwm`
**Run bench**: `DIGITAL_BENCH_GATE=1 cargo test --release -p piperine-api --test digital_bench -- --nocapture` (alone on the machine, with `verilator` on `PATH`)
**Run benchheavy**: `DIGITAL_BENCH_GATE=1 DIGITAL_BENCH_HEAVY=1 DIGITAL_BENCH=flops100000,pipeline100000,chain100000 cargo test --release -p piperine-api --test digital_bench -- --nocapture` (heavy: alone, nothing else running)
**Run benchlong**: `DIGITAL_BENCH_GATE=1 DIGITAL_BENCH_LONG=1 DIGITAL_BENCH=counter64 cargo test --release -p piperine-api --test digital_bench -- --nocapture`
**Run benchheap**: `DIGITAL_BENCH_GATE=1 DIGITAL_BENCH_LONG=1 cargo test --release -p piperine-api --test digital_bench_heap -- --nocapture`
**Run benchnoverilator**: `PATH=/usr/bin:/bin DIGITAL_BENCH=chain10,chain100 cargo test --release -p piperine-api --test digital_bench -- --nocapture` (run with a `PATH` that holds `cargo` and no `verilator`; T1 writes the exact `PATH`)

**Phase 1 executes before `device-abi-simplification` merges to `main`; Phase 2 on executes after it** (user, 2026-12-07: do not wait for the ABI). Every path, type and test target below names the tree as that branch leaves it (read at `5bd563c86`). T1 re-takes them on the merged `main` and corrects this file before any code is written. **Merged 2026-12-08** (`main` at `87f131f42`, the device ABI in): every path and named item below that exists was re-checked against the merged tree; the ABI's names (`RawShape`, `DeviceImplementation`, `DeviceFactory`, `caller::DeviceHandle`, the lenses, `docs/abi/`) are the ones this file already uses, `piperine-solver/src/abi.rs` is now `device_authoring.rs` (not cited here), and what is not found is a file or type a later task of this feature creates. The `Run` lines and the expected lines of the proofs name tests and bench lines this feature writes; each expected line is replaced by the line a real run prints, in the task that makes it print.

**Nothing was built or run to write this file.** Every figure a gate is held to comes from spec.md; no figure of a result is stated.

**Questions D1 to D7** (design.md §14). Answered by the user on 2026-12-07: D2 (a) fusion off and the forced mode are host fields of `RequestOptions`; D3 (a) the exclusions are accepted; D4 (a) the pass-group rule is written in `ARCHITECTURE.md` and `.specs/STATE.md` only; D5 (a) the `flops` twin is kept and its factor printed; D6 (a) a per-case budget of 600 s, above it `SKIPPED (budget)`; D7: no `CircuitExtension` and no temporary seam, so T8 and T9 are removed and the bench case `flops10000_horizon` with its gate `DP-P2.9` moves to `device-plugins` (`GAPS.md` L-row). **D1 is closed**: (a), one kernel per module body plus per-instance schedule tables (user, 2026-12-07: "aceito a recomendação dado que nosso target não é a velocidade 100% e sim fator constante do verilator"). Possible follow-up for DP-P6, only if the constant factor calls for it: a hybrid where small domains are inlined and large ones use kernel and table.

**Removed tasks.** T8 and T9 are removed and their numbers are not reused: the numbering of every other task stays, so the user's references hold. Their entries below say so; `validate_tasks.py` reads them as removed.

Executors: Sonnet, except the tasks marked **Opus** (T20, T23, T24, T25, T28, T29, T71, T72, T73, T75, T76, T38, T39, T40, T41, T42, T43, T44, T45, T46, T47, T48, T49, T53, T54, T55, T62, T63): the order of observations, the call objects and the lock, the lenses, the call plans, the indexed queue, the locality of the engine's state, the bound call, no allocation per call, idle logic, the fusion plan, every piece of generated fused code, the landing of the passes, the mode rule. T74 is a review by Fable, which the orchestrator follows with fixes it makes or dispatches. Opus verifies the feature; an author never verifies their own work. A second round of fixes is Opus's, by an agent that is not the Verifier.

**One lane.** The machine has 7.5 GB and no swap: one worker at a time, one worktree, phases in order.

Rules every task follows (repeated so a worker needs no other file):

- **Environment.** Before any cargo command, in the same command: `CARGO_TARGET_DIR=/var/tmp/piperine-target-digperf TMPDIR=/var/tmp/piperine-tmp-digperf CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`, and the command wrapped as `/var/tmp/piperine-lowmem.sh 2500M <command>`. Commands run in the foreground, one at a time; never `git stash`; never `cargo clean`; never `pkill` by pattern. If `df /var/tmp` or `df /home` passes 90 %, stop and report.
- **Gate policy.** Per task: the `**Build**` line, `cargo test -p <crate>` for each crate the task touched, and what its `Gate` names. The full suite runs once, in T69.
- **Heavy runs.** A bench run is never made beside another job. The 100 000 cases run only under `DIGITAL_BENCH_HEAVY=1`, in a run of their own (`Run benchheavy`), after `free -m` shows at least 5 GB available. A case that is killed for memory is reported with its size; it is never dropped from a series and never counted as passed.
- **A gate is never moved.** No bound of spec.md, no tolerance and no threshold of a gate is edited to make a line print `PASS`. `crates/piperine-parity/src/contract.rs` is not edited. A `FAIL` is fixed in the task that owns its cause, or reported to the user with the figures.
- **Nothing a run computes changes.** Every record, observation, error code, twin golden, parity target, buck target and Book value stays as it is. The only goldens that may move are the transpile goldens: by the runtime's text (T26) and by gaining fused units, additions only (T49). A task that would move anything else stops and reports.
- **An optimization task edits no assertion.** Its proof is the touched crates' existing tests, unedited, plus the tests it adds. A test is edited only where it names a renamed item.
- **The event engine is the oracle.** From T37 on, the engine with fusion off is what a fused run is held to. A difference between the two is a defect of the fused path.
- **Fail loud.** What fusion does not cover stays on the event engine with a named reason and a `GAPS.md` owner. No silent fallback: a run that is not fused says why in its fusion report.
- **Dependency arrows.** The sub-solvers depend on `piperine-abi` alone; `unsafe` appears only in `raw.rs`, `thunk.rs`, `caller.rs`. The raw layout, `MAJOR`, `MINOR` and `piperine_abi_1` do not move. `AbiSource::FILES` follows every file added to `crates/piperine-abi/src`.
- **Code rules.** No free function, tests included (the language's exceptions: `#[test]`, `extern "C"`); one purpose per type; full words; a `///` on every new item; no `#[allow]` and no file-scope lint attribute; no macro; qualified enum variants; no `unwrap()`/`expect()` on a path user input reaches; about 40 lines and 5 parameters is what a method holds before it is split or takes a parameter object. No row is added to `allowances/`.
- **Guards.** A task that adds a test target registers it (`data/target_plan.tsv`; for a `test = false` target also `ON_DEMAND_TARGETS` and a `--no-run` line of `examples/buck/README.md`). A task that adds a guard test or lines to the guards crate re-pins the census of `.specs/features/code-clarity/suite-report.md` exactly, in its own commit. New words and owners go into `data/glossary.tsv`, `dictionary.txt` and `owners.tsv` where the guards ask.
- **Diagnostic counters.** A counter a test reads (`visited_by_last_push`, scans, steps visited) is a documented method of the type it measures, as `Queue::journal_len` is; it is never behind `#[cfg(test)]` in a crate whose tests are integration targets.
- One atomic commit per task, message as given, ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. No push and no publication without the user's go-ahead.

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec - confirm before Execute. Guidelines found: `CLAUDE.md` ("Build and test", "Tests", "Code rules"), the guards crate (`suite_hygiene`, the ratchets of `code-clarity`), `examples/buck/README.md` (the on-demand targets), `.specs/STATE.md` MD-60 to MD-63 and MD-90.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| A value type of a crate (`CommitBytes`, `PendingChanges`, `HeapCounter`, `InlineCommit`) | unit | every branch of its storage rule (inline and heap, on a grid and without) | inline in the type's file | `cargo test -p <crate>` |
| The digital engine (`piperine-digital-solver`) | integration | each replaced structure: the order of calls and observations against the structure it replaces; a diagnostic counter for each complexity claim; every existing target unedited | `crates/piperine-digital-solver/tests/{engine,plan,boundary}/**` | `cargo test -p piperine-digital-solver` |
| The owner protocol and the adapters (`piperine-solver`) | integration | delivery per instant, the mark with and without unknowns, the sink's interest, slices by name | `crates/piperine-solver/tests/**` | `cargo test -p piperine-solver` |
| The call path (`piperine-abi`, the generated runtime) | integration | call objects against the slice calls for every fixture device; lengths refused; the lock count; zero allocations on the device side | `crates/piperine-abi/tests/thunks/**`, `crates/piperine-transpile/tests/call_path.rs` | `cargo test -p piperine-abi`; `cargo test -p piperine-transpile --test call_path` |
| The fusion plan (`piperine-plan/src/fusion`) | integration | every exclusion by its reason; each grouping rule; layouts; the static order against the engine's; determinism | `crates/piperine-plan/tests/**` on IRs built from source | `cargo test -p piperine-plan` |
| Generated fused code (`piperine-transpile/src/print/fused`) | integration | each kernel against its body's own function or reaction on the same bytes; a unit compiled in process for each rule of a pass; the goldens | `crates/piperine-transpile/tests/**` | `cargo test -p piperine-transpile` |
| Fused against unfused, end to end | integration | every design of the digital corpus and the fusion corpus, every bench case at small sizes, the buck's DPWM: records, observations, table, microstep counts and errors byte for byte; the three modes | `crates/piperine-parity/tests/fusion/**` | `cargo test -p piperine-parity --test fusion` |
| The host library (`piperine-api`) | integration | the interest of a run; the fusion decision and its reasons; the report | `crates/piperine-api/tests/{records,session}/**` | `cargo test -p piperine-api` |
| The bench (`digital_bench`, `digital_bench_heap`) | integration | the report's own rules (a gate, a skip, the exit code, the trend); every gate of spec.md as a printed line | `crates/piperine-api/tests/digital_bench*/**` | the `Run bench*` lines |
| Repository guards | integration | one test per guard, with a unit test of a violating input | `crates/piperine-repository-guards/tests/**` | `cargo test -p piperine-repository-guards` |
| Tracking files (`baseline.md`, `baseline.tsv`, `diagnosis.md`, `proofs.md`), measurement runs | none | - (the lines printed are the result) | - | build gate, or the bench run named |

## Gate Check Commands

> Generated from codebase - confirm before Execute. Every command runs under the environment rule above, one at a time.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| quick | every task that changes Rust | the `**Build**` line; `cargo test -p <crate>` for each crate whose `src/` or `tests/` the task changed; the commands its `Done when` names |
| engine | a task in a solver crate or in the ABI's call path | quick over `piperine-abi`, `piperine-digital-solver`, `piperine-analog-solver`, `piperine-solver` and `piperine-device-fixtures`; `cargo test -p piperine --test integrated` |
| golden | a task on the path from MSL source to generated bytes (plan, transpile, runtime, the ABI's lenses) | quick; `cargo test -p piperine-transpile --test golden`; `cargo test -p piperine-cli --test twins`; `cargo test -p piperine --test integrated` |
| bench | a task that adds to the bench or measures a story | quick; the `Run bench` line with the `DIGITAL_BENCH` selection the task names, alone on the machine; the heap target where named |
| bench-heavy | T10, T22, T61, T67 | bench; then `Run benchheavy`, alone, after `free -m` shows 5 GB available; a 100 000 case may take minutes to compile |
| build | a task that changes no Rust | the `**Build**` line |
| final | T69 only | `cargo test --workspace`; `cargo test -p piperine-parity -- --nocapture` with ngspice; the buck targets of `examples/buck/README.md`, one at a time; every `Run bench*` line; `check_proofs.py digital-performance`; `check_proofs.py <feature>` for every feature with `## Checks` |

---


## Execution Plan

Phases are ordered and run in sequence; tasks within a phase execute in order. One worker at a time: the machine holds one heavy job.

### Phase 1: Ground: the bench of record and the baseline (step 0)

Everything later tasks stand on. Phase 1 runs on this branch as `main` leaves it **before** `device-abi-simplification` merges (user, 2026-12-07); a second baseline is taken after that merge. T10 is a heavy run, alone.

```
T1 → T2 → T3 → T4 → T5 → T6 → T7 → T10
```

### Phase 2: DP-P1: bounded memory and streaming

A digital-only run releases its journals and delivers per instant; the recorder folds.

```
T11 → T12 → T13 → T14 → T70 → T15
```

### Phase 3: DP-P2: the quadratic paths

The engine works in net ids and positions. T22 runs the 100 000 case: heavy, alone.

```
T16 → T17 → T18 → T19 → T20 → T21 → T22
```

### Phase 4: DP-P3: the call path, the ABI side

`piperine-abi` and the generated runtime. Lane-free: one worker, in order.

```
T23 → T24 → T25 → T26
```

### Phase 5: DP-P3: the call path, the solver side

`piperine-digital-solver`: the call plans. T30 to T33 moved to Phase 6 (amendment of 2026-12-08).

```
T27 → T28 → T29
```

### Phase 6: DP-P4: work proportional to activity, then the observations of DP-P3

Worklists in place of walks, the indexed queue and the locality of the engine's state; then the observations of DP-P3 and the two measurements. The event engine after this phase is the oracle of fusion.

**Amended 2026-12-08 by the user after the T29 profile** (diagnosis.md, "Profile after T29" and "Slopes at T29": the slopes are above 1 and the cost per element jumps from 1 000 to 10 000, where the state passes the L3). T35 leads because `fired_into` grows fastest (35x for 10x the flops); T35 does not depend on T34 (the firing list reads the store's fired stamps, the dirty set holds functions: neither reads the other), so the order is free. T71 (the queue) and T72 (locality) are new; T73 (the bound call) was added during the AFK run, after T72's profile. T30 to T33 (the observations of DP-P3 and its measurement) follow, then T37. T75 (no allocation per call) and T76 (idle logic) were added 2026-12-08 during the AFK run, after T37, and run before fusion.

```
T35 → T34 → T36 → T71 → T72 → T73 → T30 → T31 → T32 → T33 → T37 → T75 → T76
```

### Phase 7: DP-P5: the fusion plan

`piperine-plan`. Nothing is printed or placed yet: the plan is tested on IRs built from source.

```
T38 → T39 → T40 → T41 → T42 → T43
```

### Phase 8: DP-P5: the generated unit

`piperine-transpile`. A unit is printed, compiled and checked against its plan; the netlist does not place it yet.

```
T44 → T45 → T46 → T47 → T48 → T49
```

### Phase 9: DP-P5: the solver's side

The engine lands pass groups, observes slices and records; the netlist places units; the host chooses.

```
T50 → T51 → T52 → T53 → T54 → T55 → T56
```

### Phase 10: DP-P5: the oracle and the gates

The differential run, the report, the trend gates. T61 runs the 100 000 series: heavy, alone.

```
T57 → T58 → T59 → T60 → T61
```

### Phase 11: DP-P6: the mode of a domain

Full or tracked, by a static rule, forced by a host option.

```
T62 → T63 → T64 → T65 → T66
```

### Phase 12: Close

The run of record, the project's documents, the final verification, then the review by a second model (T74, added 2026-12-08 by the user during the AFK run). T67 and T69 are heavy, alone.

```
T67 → T68 → T69 → T74
```

---

## Task Breakdown

### Phase 1: Ground: the bench of record and the baseline (step 0)

#### T1: The baseline on the merged `main`

**What**: **Phase 1 runs before the ABI merge** (user, 2026-12-07): the baseline is taken on this branch as it is, which is `main` without `device-abi-simplification`; `baseline.md` records that, and that a **second baseline is taken after the ABI merges** (a task of the rebase, before T11) so the ABI's own effect on the figures is visible. Names that belong to the ABI branch are inventoried on the tree of the day and re-taken after the merge. When the ABI is on `main`: rebase this branch on `main`, tag the base `digital-performance-base`, and write `baseline.md`: every path, type, method, test target and guard this file and design.md name, as the tree has it (the ABI branch was read at `5bd563c86`); the line numbers `static-analysis.md` cites, re-taken; the host's way to stop a run before its stop time, or that there is none; how `Session` learns of a host waiter before it binds; whether the Python host surface lists `time_point_rule`; how the naming and ownership guards read `data/glossary.tsv`, `dictionary.txt` and `owners.tsv`; whether `piperine-transpile` exports its `runtime` to its integration tests; any Book sentence that a fused evaluation would make false. Correct the `Where`, `Run` and `Proof` lines of this file and the names of design.md to match, in this commit. Confirm `verilator --version` and `gdb --version` and write them down.
**Where**: `.specs/features/digital-performance/baseline.md`
**Depends on**: None
**Reuses**: design.md "Code Reuse Analysis"; `static-analysis.md`
**Requirement**: DP-04
**Executor**: Sonnet

**Done when**:

- [ ] `baseline.md` holds each inventory with the command that produced it
- [ ] the tag `digital-performance-base` exists at the rebased base (after the ABI merge; until then `baseline.md` names the pre-ABI commit it measured)
- [ ] every `Run` line of this file selects at least one test at the base, or names a target a later task creates
- [ ] a Book sentence found false, or a name that no longer exists and has no successor, is on the Handoff for the user, not worked around
- [ ] Gate check passes: Build

**Tests**: none
**Gate**: build

**Commit**: `docs(specs): digital-performance baseline on the merged main`

---

#### T2: The decision record

**What**: Append the next free `MD-n` to `.specs/STATE.md`: the user's words of 2026-11-22 (Q1 to Q5) and of 2026-12-07 (OQ1 to OQ4, DP-P3 AC 5), and the four rules of design.md "Project-level decision" (a fused unit is a device under the ABI; the engine lands its pass groups by a side table of the plan; a sink states what it reads; fusion is off by name where it cannot hold a result), with the user's answers to questions D1 to D7 as they were given (D2 to D7 of 2026-12-07 as listed above, D1 when it is answered; D4 is written in `.specs/STATE.md` and `ARCHITECTURE.md` only, not in `docs/abi`). Add the guard `state_records_the_digital_performance_decision` to `boundaries`, with a unit test of a planted `STATE.md` without the record.
**Where**: `.specs/STATE.md`
**Depends on**: T1
**Reuses**: `state_records_the_device_abi_decision`; design.md §13, §14
**Requirement**: DP-01, DP-25
**Executor**: Sonnet

**Done when**:

- [ ] the record quotes "reavalia até convergir ou limite de passos" and "O importante aqui é o resultado assintotico (trend)"
- [ ] the guard passes and fails on the planted file
- [ ] Gate check passes: Quick (`cargo test -p piperine-repository-guards --test boundaries`)

**Tests**: integration
**Gate**: quick

**Commit**: `docs(specs): record the digital-performance decisions`

---

#### T3: `HeapCounter` counts allocations

**What**: Add an allocation counter to `HeapCounter` beside its byte counters: `allocations_since(mark)` and a `mark` that reads it. Relaxed atomics for the count. The two targets that install it today keep their figures.
**Where**: `crates/piperine-heap-fixtures/src/lib.rs`
**Depends on**: T2
**Reuses**: `HeapCounter::begin`, `peak_since`
**Requirement**: DP-15
**Executor**: Sonnet

**Done when**:

- [ ] inline tests: `a_boxed_value_is_one_allocation`, `a_reused_vector_is_none`, `the_peak_of_live_bytes_is_unchanged_by_the_count`
- [ ] `cargo test -p piperine-api --test memory` passes unedited
- [ ] Gate check passes: Quick (`cargo test -p piperine-heap-fixtures`)

**Tests**: unit
**Gate**: quick

**Commit**: `feat(fixtures): the heap counter counts allocations`

---

#### T4: The bench target: its cases

**What**: Create the on-demand target `digital_bench` (`test = false`) with `BenchCase`, `BenchSeries`, `BenchCases`, `BenchRun` and `BenchMeasurement` as design.md §3 gives them: `counter64`, `fsm` (without `known_or`), `dpwm`, `sparse10000`, `pipeline100_require`, and the series `flops`, `pipeline`, `chain` at 100, 1 000, 10 000 and 100 000 (and 10 for `pipeline` and `chain`). `DIGITAL_BENCH`, `DIGITAL_BENCH_CYCLES`, `DIGITAL_BENCH_HEAVY`. One `#[test]` prints one `CASE` line per selected case and asserts each probe. Register the target in `ON_DEMAND_TARGETS`, `data/target_plan.tsv` and a `--no-run` line of `examples/buck/README.md`. No free function; the modules live under `tests/digital_bench/`.
**Where**: `crates/piperine-api/tests/digital_bench.rs`
**Depends on**: T3
**Reuses**: `git show 44ec126a7:crates/piperine-api/tests/digital_bench.rs`; `Session`, `RequestOverrides`, `TableCell`
**Requirement**: DP-04
**Executor**: Sonnet

**Done when**:

- [ ] a second `#[test]`, `every_case_names_its_probe_and_its_calls_per_cycle`, holds the table (no case without a probe, sizes of a series ascending, the heavy sizes flagged)
- [ ] `DIGITAL_BENCH=counter64` prints `CASE counter64 cycles=200000 ... probe=200000`
- [ ] the suite guards pass with the target registered
- [ ] Gate check passes: Quick, then Bench with `DIGITAL_BENCH=counter64`

**Tests**: integration
**Gate**: bench

**Commit**: `test(bench): the digital bench of record, its cases`

---

#### T5: The bench: gates, budget, baseline and report

**What**: Add `BenchGate`, `BenchVerdict`, `BenchBudget`, `BenchBaseline` and `BenchReport`: the `GATE` and `PRINT` lines of design.md §3, `SKIPPED (budget: estimated <n> s)` from a one-cycle probe run against `DIGITAL_BENCH_BUDGET_S` (default 600), the `baseline_ns/cycle` and `factor` columns read from `baseline.tsv` (`n/a` when the baseline has no row), and the exit code under `DIGITAL_BENCH_GATE=1`. `BenchCappedRun` re-runs the target's own executable under `sh -c 'ulimit -v 2097152; exec ...'` for `counter64` at 20 000 000 cycles when `DIGITAL_BENCH_LONG=1` and prints `GATE DP-P1.1`. Every gate of spec.md is declared here with its criterion and bound, printing `FAIL` or `SKIPPED` until its story lands.
**Where**: `crates/piperine-api/tests/digital_bench/report.rs`
**Depends on**: T4
**Reuses**: T4
**Requirement**: DP-04, DP-06
**Executor**: Sonnet

**Done when**:

- [ ] tests in the target: `a_report_prints_each_figure_its_gate_and_its_verdict`, `a_failed_gate_exits_non_zero_only_under_the_gate_variable`, `a_case_over_budget_is_skipped_and_not_passed`, `a_printed_figure_never_reaches_the_exit_code`
- [ ] the bench prints one `GATE` line per gated criterion of spec.md (DP-P1.1 to .3, DP-P2.1 to .3, DP-P3.3, DP-P4.1, DP-P5.11, DP-P5.14, DP-P6.4) and one `PRINT` line per printed one (DP-P3.1, DP-P3.2, DP-P5.12)
- [ ] Gate check passes: Quick, then Bench with `DIGITAL_BENCH=counter64`

**Tests**: integration
**Gate**: bench

**Commit**: `test(bench): gates, budget, baseline and the printed report`

---

#### T6: The Verilator twins and the trend

**What**: Extend `verilator/gen.py` with the series sizes up to 100 000 and `pipeline100_require` (its `require` an assertion-free flag, as the DPWM's `Never`), and `verilator/run.sh` with a case selector. Add `VerilatorTwins` (finds `verilator`, runs `run.sh` once per session into a scratch directory, parses its table) and `BenchTrend` (ratio per size, the log-log slope of each side by least squares, `SERIES` and `GATE DP-P5.11` lines). Without `verilator` every line that needs it prints `SKIPPED (no verilator)`.
**Where**: `crates/piperine-api/tests/digital_bench/verilator.rs`
**Depends on**: T5
**Reuses**: `verilator/gen.py`, `run.sh`; diagnosis §4 (the flags)
**Requirement**: DP-05, DP-28
**Executor**: Sonnet

**Done when**:

- [ ] tests in the target: `without_verilator_the_trend_lines_are_skipped_and_not_passed`, `the_slope_of_a_linear_series_is_one`, `a_ratio_past_one_and_a_half_times_the_ratio_at_100_fails`
- [ ] `DIGITAL_BENCH=chain` prints `SERIES chain slope_ours=... slope_verilator=...` and a `ratio=` on each `CASE` line
- [ ] Gate check passes: Quick, then Bench with `DIGITAL_BENCH=chain10`

**Tests**: integration
**Gate**: bench

**Commit**: `test(bench): the Verilator twins and the trend of a series`

---

#### T7: The heap target

**What**: Create the on-demand target `digital_bench_heap` with `HeapCounter` as its allocator, sharing the cases: `GATE DP-P1.2` (`counter64`, peak live bytes at 2 000 000 and 20 000 000 cycles), `GATE DP-P1.3` (`flops1000` at 1 000 and 10 000 cycles), `GATE DP-P3.3` (`counter64` and `dpwm`: allocations per device call over 10 000 cycles after 1 000 warm-up cycles, with a sink that drops records). The long runs are behind `DIGITAL_BENCH_LONG=1`. Register it in `ON_DEMAND_TARGETS`, `target_plan.tsv` and the README's `--no-run` line.
**Where**: `crates/piperine-api/tests/digital_bench_heap.rs`
**Depends on**: T6
**Reuses**: T3, T4, T5; `crates/piperine-api/tests/memory/main.rs`
**Requirement**: DP-07, DP-15
**Executor**: Sonnet

**Done when**:

- [ ] the target prints the three gates (`FAIL` today) with their figures
- [ ] the suite guards pass with the target registered
- [ ] Gate check passes: Quick, then `cargo test --release -p piperine-api --test digital_bench_heap -- --nocapture`, alone

**Tests**: integration
**Gate**: bench

**Commit**: `test(bench): the heap target, peak bytes and allocations per call`

---

#### T8: REMOVED (user decision D7, 2026-12-07)

**What**: Removed. The user declined `CircuitExtension` and any temporary seam that puts a hand-written device beside an MSL design: linking external modules is done properly in `device-plugins`. Nothing is written, and no number is reused.
**Where**: none
**Depends on**: None
**Reuses**: none
**Requirement**: DP-35
**Executor**: Sonnet

**Done when**:

- [ ] nothing: the task is removed
- [ ] Gate check passes: Build

**Tests**: none
**Gate**: build

**Commit**: none (removed)

---

#### T9: REMOVED (user decision D7, 2026-12-07)

**What**: Removed with T8. The bench case `flops10000_horizon` and its gate `DP-P2.9` move to `device-plugins` (`GAPS.md` L-row, owner `device-plugins`). DP-P2 AC 9's optimization stays as T16 and is held by a solver-level test with fixture devices (`only_the_reactions_that_read_horizon_are_called_again`).
**Where**: none
**Depends on**: None
**Reuses**: none
**Requirement**: DP-35
**Executor**: Sonnet

**Done when**:

- [ ] nothing: the task is removed
- [ ] Gate check passes: Build

**Tests**: none
**Gate**: build

**Commit**: none (removed)

---

#### T10: The baseline run (heavy)

**What**: Taken **before the ABI merge** (the second baseline, after it, is a task of the rebase). OQ3, "um run antes". On the machine of the day, alone: the timed bench with the Verilator twins of the same session, then `DIGITAL_BENCH_HEAVY=1`, then the heap target and `DIGITAL_BENCH_LONG=1`, each a run of its own. Write `baseline.tsv` (case, ns/cycle, ns/call) and a dated section of `diagnosis.md`: the machine (`/proc/cpuinfo`, the load), the versions, the full table, every `GATE` and `PRINT` line, the cases `SKIPPED (budget)`, the compile time of each 100 000 case or the error it ends with. Run `profile/prof.sh` on `counter64` and `flops1000` and add the ten heaviest inclusive frames of each.
**Where**: `.specs/features/digital-performance/baseline.tsv`
**Depends on**: T7
**Reuses**: T4 to T7; `profile/`
**Requirement**: DP-04, DP-14
**Executor**: Sonnet

**Done when**:

- [ ] `baseline.tsv` has a row for every case that ran; a case that did not compile or was over budget is named in `diagnosis.md` and on the Handoff for the user
- [ ] the section is dated and says "baseline, before the feature's work"
- [ ] no gate is expected to pass here; the lines are recorded as printed
- [ ] Gate check passes: Bench, Bench-heavy and the heap target, one at a time

**Tests**: none
**Gate**: bench-heavy

**Commit**: `docs(specs): the digital bench baseline on the machine of record`

---

### Phase 2: DP-P1: bounded memory and streaming

#### T11: No outer mark without an unknown

**What**: `Protocol::transient_loop` takes the discrete mark of its checkpoint only when the analog side has unknowns: `Checkpoint::discrete` becomes an `Option`. `release` and `restore` follow; a `restore` with `None` is the solver's error naming the defect.
**Where**: `crates/piperine-solver/src/protocol/transient.rs`
**Depends on**: T10
**Reuses**: `Journal::close`; SA §3
**Requirement**: DP-09
**Executor**: Sonnet

**Done when**:

- [ ] new tests: `a_digital_only_instant_leaves_no_journal_entry` (`journaled_nets` and `Queue::journal_len` are 0 after every instant), `a_mixed_run_keeps_its_checkpoint_and_rewind`
- [ ] the existing transient and retake tests pass unedited
- [ ] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `fix(solver): a digital-only step takes no mark it can never restore`

---

#### T12: `advance_instant`: the look-ahead one instant at a time

**What**: Add `AdvanceStep` and `EngineDigital::advance_instant(to)`: one iteration of today's loop (`Ran(tick)`, `Reached`, `Landing`, `Final`). `advance` is the loop over it and keeps its result.
**Where**: `crates/piperine-digital-solver/src/engine/advance.rs`
**Depends on**: T11
**Reuses**: `EngineDigital::advance`
**Requirement**: DP-08
**Executor**: Sonnet

**Done when**:

- [ ] new engine tests: `the_instants_of_an_advance_are_the_steps_of_advance_instant`, `a_landing_instant_is_rewound_and_reported_once`
- [ ] `tests/engine/advance.rs` passes unedited
- [ ] Gate check passes: Quick (`cargo test -p piperine-digital-solver`)

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(digital): the look-ahead advances one instant at a time`

---

#### T13: `InstantDelivery`: records reach the sink per instant

**What**: Add the trait `InstantDelivery` and give `DigitalSide::advance` a delivery. `DigitalSolverAdapter` loops over `advance_instant` and calls it after each instant that ran; `SinkDelivery` implements it: with no unknown it collects and flushes up to the instant's time, with unknowns it only collects. The horizon cap stays the step's end.
**Where**: `crates/piperine-solver/src/protocol/sides.rs`
**Depends on**: T12
**Reuses**: T12; `SinkDelivery::collect`, `flush`
**Requirement**: DP-08, DP-09
**Executor**: Sonnet

**Done when**:

- [ ] new tests: `a_digital_only_run_delivers_each_instant_before_the_next` (a sink that counts the instants finished and undelivered at each observation: at most one), `the_sequence_at_the_sink_is_the_sequence_of_one_flush` (pinned list), `the_instants_before_a_landing_are_delivered_when_it_runs`, `a_stopped_digital_only_run_has_delivered_every_finished_instant` (by the stop path T1 named), `a_horizon_reader_in_a_digital_only_run_reads_the_steps_end`
- [ ] every implementation of `DigitalSide` in the tree builds; no assertion of an existing test is edited
- [ ] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `feat(solver): a digital-only run delivers each instant as it finishes`

---

#### T14: `PendingChanges`: the recorder folds

**What**: Replace `Recorder::changes` with `PendingChanges`: per column the latest change at or before each grid row still to be made, a grid row written as soon as a change arrives past it; with no grid the latest change per column. `apply` and `settle` read it.
**Where**: `crates/piperine-api/src/recorder.rs`
**Depends on**: T13
**Reuses**: `Recorder::apply`, `on_grid`, `settle`
**Requirement**: DP-31
**Executor**: Sonnet

**Done when**:

- [ ] inline tests: `the_recorder_holds_one_change_per_column_and_pending_row`, `a_net_that_changes_many_times_between_rows_prints_the_rows_of_today` (on a grid and without one)
- [ ] `cargo test -p piperine-api --test records` passes unedited
- [ ] Gate check passes: Quick (`cargo test -p piperine-api`)

**Tests**: unit
**Gate**: quick

**Commit**: `fix(api): the table recorder keeps one change per column and row`

---

#### T70: A table file and a record file, written as the run goes

**What**: Two optional host fields of `RequestOptions`, `table_file` (the grid rows as CSV, the header and number format of the CLI's `--csv`, each row appended as made) and `record_file` (the records as JSON Lines, the `JsonRecord` form, each appended as delivered). One writer per format, in `piperine-api` (`CsvTable`, `JsonRecord`, `RenderNumber`, `TableFile`, `RecordFile`); the CLI uses them and `--csv` streams with the same bytes. The Python host takes both as keywords. A table with a composite column is written whole at the run's end (its header is derived from the rows): `GAPS.md`.
**Where**: `crates/piperine-api/src/`, `crates/piperine-cli/src/`, `crates/piperine-python/`
**Depends on**: T14
**Reuses**: `Recorder`, `JsonRecord`, the CLI's writers
**Requirement**: DP-38
**Executor**: Sonnet

**Done when**:

- [ ] a session test: each file equals, byte for byte, what the writers make of the same run
- [ ] a session test: with both files named the recorder's in-memory table stays empty
- [ ] `cargo test -p piperine-cli` passes unedited
- [ ] `host_surface.tsv`, the keywords and the facade carry the two fields
- [ ] Gate check passes: Quick (`cargo test -p piperine-api`, `-p piperine-cli`)

**Tests**: integration
**Gate**: quick

**Commit**: `feat(api): a run writes its table and its records to files as it goes`

---

#### T15: DP-P1 measured

**What**: Run the heap target with `DIGITAL_BENCH_LONG=1` and the timed target with `DIGITAL_BENCH_LONG=1 DIGITAL_BENCH=counter64`, each alone. Paste the gate lines into `diagnosis.md` under "DP-P1". Replace the expected lines of C1 to C3 with the lines printed.
**Where**: `.specs/features/digital-performance/diagnosis.md`
**Depends on**: T70
**Reuses**: T5, T7
**Requirement**: DP-06, DP-07
**Executor**: Sonnet

**Done when**:

- [x] `GATE DP-P1.1 counter64 ... PASS` (20 000 000 cycles under 2 GiB, the probe equal to the cycles; PASS again after the judge's fix of 2026-12-08)
- [ ] `GATE DP-P1.2 counter64 ... <= 16 MiB PASS` and `GATE DP-P1.3 flops1000 ... <= 16 MiB PASS`
- [ ] `counter64` at 20 000 000 cycles with both files named: the peak stays flat against 2 000 000 cycles, and a gain line against the post-ABI baseline is printed
- [ ] a `FAIL` is fixed in the task that owns the cause, or reported; the bound is never changed
- [ ] Gate check passes: Bench (the two long runs, one at a time)

**Tests**: none
**Gate**: bench

**Commit**: `docs(specs): DP-P1 measured, a 20 M-cycle run in bounded memory`

---

### Phase 3: DP-P2: the quadratic paths

#### T16: The `HORIZON` fixed point over its readers only

**What**: `ReactionReading::reads_horizon`, set at bind from the reaction's reads. `cut_horizon` iterates over the reversible jobs that read `HORIZON`; with none it does not run. `EarliestDues` (the two earliest due ticks of the microstep and the job of the earliest) replaces `LatestCalls::earliest_other`.
**Where**: `crates/piperine-digital-solver/src/run.rs`
**Depends on**: T15
**Reuses**: `ReactionRun::call_all`, `cut_horizon`; SA §4.1
**Requirement**: DP-11, DP-35
**Executor**: Sonnet

**Done when**:

- [x] new engine tests with scripted fixtures: `only_the_reactions_that_read_horizon_are_called_again` (J reactions, no reader: J calls; one reader: J plus its re-calls; the reader and the J reactions are fixture devices of `piperine-device-fixtures`, bound by the solver test; this is the whole proof of DP-P2 AC 9, the bench case having moved to `device-plugins`), `a_reader_reads_the_cap_the_scan_gave`
- [x] the existing `HORIZON` and `IRREVERSIBLE` tests pass unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): the HORIZON fixed point re-calls only its readers`

---

#### T17: `PendingByTarget`: transport per target

**What**: Index the pending commits by `(net, element)`. `Queue::push` and `cancel` visit the due lists of their own target only; `take_due` moves the list into its `Undo::Taken` entry instead of cloning it. `Queue::visited_by_last_push` is a diagnostic, as `journal_len` is.
**Where**: `crates/piperine-digital-solver/src/queue.rs`
**Depends on**: T16
**Reuses**: `Pending::removed_by`; SA §4.2
**Requirement**: DP-12
**Executor**: Sonnet

**Done when**:

- [x] new tests: `a_push_visits_only_the_pending_commits_of_its_target`, `a_rewind_restores_the_index_with_the_lists`
- [x] `tests/engine/queue.rs` and `checkpoint.rs` pass unedited
- [x] Gate check passes: Quick (`cargo test -p piperine-digital-solver`)

**Tests**: integration
**Gate**: quick

**Commit**: `perf(digital): transport visits the pending commits of one target`

---

#### T18: `SettleSlots`: the due commits settle in O(K)

**What**: `EngineDigital::apply_due` finds the slot of a due commit through `SettleSlots` (indexed by net id, stamped per microstep; a small map by element for an array net). The order of the settled nets stays the order of each net's first commit.
**Where**: `crates/piperine-digital-solver/src/engine/instant.rs`
**Depends on**: T17
**Reuses**: `apply_due`; SA §4.5
**Requirement**: DP-32
**Executor**: Sonnet

**Done when**:

- [x] new test: `the_commits_due_at_a_microstep_settle_with_one_lookup_each` (a diagnostic counter)
- [x] the settle and array tests pass unedited
- [x] Gate check passes: Quick (`cargo test -p piperine-digital-solver`)

**Tests**: integration
**Gate**: quick

**Commit**: `perf(digital): the commits due at a microstep settle in linear time`

---

#### T19: `ObservedEvent`: observations by id

**What**: The engine's buffer holds `ObservedEvent` (net ids, instance positions, a record's stream net). `ObserveObservation` stays the public, named form, built by `drain` and `observations()`. A second drain, `drain_events`, hands the adapter ids, and `DigitalSolverAdapter::drain` reads the crossing flag by id. The sort inside a microstep still compares the names, taken from the plan (T20 replaces it).
**Where**: `crates/piperine-digital-solver/src/observe.rs`
**Depends on**: T18
**Reuses**: `ObservationBuffer`; SA §4.4, §5.4
**Requirement**: DP-13
**Executor**: Sonnet

**Done when**:

- [x] new test: `an_observation_is_named_only_when_it_is_drained`
- [x] every existing test that reads `observations()` passes unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): observations carry ids and are named at the edge`

---

#### T20: `NameRanks`: the sort of a microstep by rank (Opus)

**What**: Compute `NameRanks` once at bind (the rank of every net name, instance path and record stream path in today's text order) and sort a microstep's observations by `ObservationOrder` (`(kind, rank, statement)`). An element change compares by its text `name[element]`, built for the comparison only.
**Where**: `crates/piperine-digital-solver/src/plan.rs`
**Depends on**: T19
**Reuses**: T19; `ObserveObservation::key`
**Requirement**: DP-13
**Executor**: Opus

**Done when**:

- [x] new test: `the_order_by_rank_is_the_order_by_name` over names that interleave under text order (`a`, `a[10]`, `a[2]`, `aB`, `a_b`, an instance path equal to a net name)
- [x] every existing order test passes unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): a microstep's observations sort by rank`

---

#### T21: `NetNames` and `NetLayouts`: a host write without a scan

**What**: Build a name index and a layout per net at bind; `DigitalPlan::net_layout` and the name lookup of `BindBound::net_bytes` and of a host write use them.
**Where**: `crates/piperine-digital-solver/src/plan.rs`
**Depends on**: T20
**Reuses**: SA §4.3
**Requirement**: DP-13
**Executor**: Sonnet

**Done when**:

- [x] new plan test: `a_host_write_finds_its_net_and_layout_without_a_scan` (a diagnostic counter of scans stays 0)
- [x] `cargo test -p piperine-solver` passes unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): a host write finds its net and layout by index`

---

#### T22: DP-P2 measured (heavy)

**What**: Run the timed bench for `flops` and `pipeline`, then `DIGITAL_BENCH_HEAVY=1 DIGITAL_BENCH=flops100000` alone. Paste the lines into `diagnosis.md` under "DP-P2"; replace the expected lines of C8 to C10.
**Where**: `.specs/features/digital-performance/diagnosis.md`
**Depends on**: T21
**Reuses**: T5
**Requirement**: DP-10
**Executor**: Sonnet

**Done when**:

- [ ] (FAIL 2.42x, reported) `GATE DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 PASS`, `GATE DP-P2.2 pipeline1000 ns/stage <= 1.5 * pipeline100 PASS`
- [ ] (SKIPPED: front end of the 100 000 case, reported) heavy, alone: `GATE DP-P2.3 flops100000 ns/flop <= 1.5 * flops100 PASS`, or the case's failure to compile reported to the user
- [ ] Gate check passes: Bench, then Bench-heavy

**Tests**: none
**Gate**: bench-heavy

**Commit**: `docs(specs): DP-P2 measured, a flat cost per flop`

---

### Phase 4: DP-P3: the call path, the ABI side

#### T23: `FunctionCall` and `ReactionCall` (Opus)

**What**: `CallBuffers` replaces `EvaluateBuffers`: reused pointer lists for functions and reactions and the failure message, of which only `code` and `length` are reset per call. `DeviceHandle::function_call` and `reaction_call` return `FunctionCall<'h, 'b>` and `ReactionCall<'h, 'b>` (`read`, `write`, `run`), which check each buffer's length against `FrameLengths`. `evaluate`, `evaluate_packed` and `react` are written over the same buffers.
**Where**: `crates/piperine-abi/src/caller.rs`
**Depends on**: T22
**Reuses**: `evaluate_packed`; `FrameLengths`; design.md §6.1
**Requirement**: DP-15, DP-16
**Executor**: Opus

**Done when**:

- [x] new `thunks` tests: `a_call_object_gives_the_results_of_the_slice_call` for every fixture device, `a_buffer_of_the_wrong_length_is_refused_as_before`, `a_reaction_call_reuses_its_pointer_list`
- [x] the raw layout, `MAJOR`, `MINOR` and the symbol are unchanged; `contract` passes unedited
- [x] `unsafe` appears in `raw.rs`, `thunk.rs` and `caller.rs` only
- [x] Gate check passes: Quick (`cargo test -p piperine-abi`), then Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(abi): call objects that reuse their buffers`

---

#### T24: No lock on an unshared handle (Opus)

**What**: Move `CallBuffers` behind an `Arc::get_mut` fast path: a handle nobody shares reaches its buffers through `&mut self` with no lock. A shared handle keeps its `Mutex`; `DeviceHandle::hold` returns a guard the caller keeps for an instant, so the lock is taken at most once per instant.
**Where**: `crates/piperine-abi/src/caller.rs`
**Depends on**: T23
**Reuses**: T23; `DeviceHandle::share`
**Requirement**: DP-16
**Executor**: Opus

**Done when**:

- [x] new `thunks` test: `an_unshared_handle_takes_no_lock_and_a_shared_one_one_per_instant` (a lock counter in the test build)
- [x] the analog side's call sites build and pass unedited
- [x] Gate check passes: Quick (`cargo test -p piperine-abi`), then Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(abi): an unshared device handle takes no lock`

---

#### T25: `FrameWindow`: lenses that own no vector (Opus)

**What**: `FrameWindow` holds the raw frame's pointer lists and the `FrameLengths` row of the entry. `FunctionFrameLens` and `ReactionFrameLens` hold one and cut a slice per access; `Thunk::cut`, `cut_mut` and the lenses' vectors are removed. The unwind guard per entry stays.
**Where**: `crates/piperine-abi/src/thunk.rs`
**Depends on**: T24
**Reuses**: `Thunk::guarded`; `lens.rs`
**Requirement**: DP-33
**Executor**: Opus

**Done when**:

- [x] the `contract` and `thunks` targets pass unedited, `a_value_is_read_and_written_through_an_unaligned_pointer` included
- [x] new test: `a_position_past_the_frame_is_the_fault_of_before`
- [x] `AbiSource::FILES` and the transpile goldens follow if a printed identifier moved; no golden value changes
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `perf(abi): the lenses cut a frame per access`

---

#### T26: `InlineCommit`: the runtime's commit list on the stack

**What**: `runtime::Commits` holds `InlineCommit` entries (bytes inline up to 16, heap beyond) in a fixed run of eight with a spill beyond it. `Carried::pin` writes into the entry. Add the target `call_path` with `HeapCounter` as its allocator: a device type made with `DeviceImplementation`, in process, called through `DeviceHandle`.
**Where**: `crates/piperine-transpile/src/runtime/commits.rs`
**Depends on**: T25
**Reuses**: T3, T23, T25; `Commits::flush`
**Requirement**: DP-33
**Executor**: Sonnet

**Done when**:

- [x] new target test: `a_function_and_a_reaction_with_one_small_commit_allocate_nothing`
- [x] inline tests: `the_ninth_commit_spills_and_keeps_its_order`, `a_commit_of_seventeen_bytes_goes_to_the_heap`, `a_body_that_faults_commits_nothing`
- [x] `data/target_plan.tsv` lists `call_path`; the goldens move by the runtime's text only
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `perf(transpile): a reaction's commits are held inline`

---

### Phase 5: DP-P3: the call path, the solver side

#### T27: `CommitBytes`: a commit's bytes inline

**What**: `CommitBytes` (inline up to 16 bytes, heap beyond) holds the bytes of `Planned` and `Pending`.
**Where**: `crates/piperine-digital-solver/src/commit_bytes.rs`
**Depends on**: T26
**Reuses**: `Pending`, `Planned`
**Requirement**: DP-15
**Executor**: Sonnet

**Done when**:

- [x] inline tests: `sixteen_bytes_are_inline`, `seventeen_are_on_the_heap`, `equal_bytes_are_equal_whatever_their_storage`
- [x] the queue and checkpoint tests pass unedited
- [x] Gate check passes: Quick (`cargo test -p piperine-digital-solver`)

**Tests**: unit
**Gate**: quick

**Commit**: `perf(digital): a pending commit holds its bytes inline`

---

#### T28: `CallPlan`: a function call that allocates nothing (Opus)

**What**: Build a `CallPlan` per function at bind (`ReadPlace`, `WritePlace`) and one `CallScratch` per engine. `FunctionRun::call_function` fills the scratch, hands store reads to `FunctionCall::read` as the store's own slices, runs, and writes each changed buffer through `write_net`. `Vec<Out>`, the `Aligned` buffers of a call and the per-call vectors are removed. The relax passes use the same path.
**Where**: `crates/piperine-digital-solver/src/call_plan.rs`
**Depends on**: T27
**Reuses**: T23; `InstanceReading`; `CellReader`; design.md §6.4
**Requirement**: DP-15, DP-16
**Executor**: Opus

**Done when**:

- [x] new engine tests: `the_call_plan_is_built_once_at_bind` (a diagnostic counter of shape readings stays at its bind value over a run), `a_function_that_reads_the_net_it_writes_reads_the_value_before_the_call`, `a_function_call_allocates_nothing` (the engine's scratch capacities are unchanged over 1 000 calls)
- [x] `tests/engine/functions.rs`, `relax.rs` and `tests/plan/array_nets.rs` pass unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): a function call reads the store in place`

---

#### T29: The reaction call and its commits from the `CallPlan` (Opus)

**What**: `ReactionRun::call_reaction` borrows the instance's reading and bindings; `CommitCheck` reads statements, pin names, element counts and record streams from the `CallPlan` by reference; `MicrostepScratch` reuses the job list, the firing list, the horizons and the latest calls. No clone of a path, a pin table or a statement list per call; no `format!` per record.
**Where**: `crates/piperine-digital-solver/src/run.rs`
**Depends on**: T28
**Reuses**: T23, T27, T28; `CommitCheck`; SA §5.1
**Requirement**: DP-15, DP-16
**Executor**: Opus

**Done when**:

- [x] new engine tests: `a_reaction_call_clones_nothing_of_its_instance` (scratch capacities unchanged over 1 000 calls), `every_refusal_of_a_commit_has_the_text_of_before` (one case per refusal of `CommitCheck`)
- [x] `tests/engine/reactions.rs`, `instant.rs`, `round1.rs` pass unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): a reaction call borrows its plan`

---

### Phase 6: DP-P4: work proportional to activity, then the observations of DP-P3

#### T35: `EventReaders` and `FiredNets`

**What**: `PlanAnalysis` lists per event net the `(instance, reaction)` pairs it triggers. The engine keeps the event nets fired in the microstep; the firing list is their readers, sorted and deduplicated, computed once per microstep and shared by the landing test and the run.
**Where**: `crates/piperine-digital-solver/src/plan.rs`
**Depends on**: T29
**Reuses**: `Firing::fired_in`; `LandingTest`
**Requirement**: DP-19
**Executor**: Sonnet

**Done when**:

- [x] new engine tests: `the_reactions_of_a_microstep_come_from_the_fired_nets`, `a_reaction_on_two_events_that_both_fire_runs_once`, `the_settle_phase_lists_its_reactions_the_same_way`, and `every_reader_of_every_fired_net_runs_in_instance_order` (the order of the scan it replaces)
- [x] `reactions.rs`, `instant.rs`, `advance.rs` pass unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): the firing reactions come from the nets that fired`

---

#### T34: `DirtyOrder` replaces `DirtySet`

**What**: Dirty steps are positions of the order in a min-heap with a membership bit per step and a count. `FunctionRun::walk` pops in order; `is_empty` is O(1); `Mark` and `EngineCheckpoint` save the content. A relax step is one position.
**Where**: `crates/piperine-digital-solver/src/run.rs`
**Depends on**: T35
**Reuses**: `DirtySet`; `Dag::order`; SA §6
**Requirement**: DP-19, DP-34
**Executor**: Sonnet

**Done when**:

- [x] new engine tests: `the_functions_of_a_microstep_come_from_the_dirty_order` (a diagnostic counter of steps visited equals the steps run), `a_mark_and_a_due_test_cost_what_is_dirty`, `the_calls_of_a_seeded_design_are_those_of_the_full_walk` (the sequence recorded before the change, pinned)
- [x] `functions.rs`, `relax.rs`, `checkpoint.rs` pass unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): the dirty functions are a worklist in order`

---

#### T36: `ChangedNets`

**What**: `Store::write`, `write_element` and `fire` append the net to the microstep's change list (a stamp keeps it unique; a rewind truncates it). `scan_nets` and `settle_phase` read the list, sorted by id.
**Where**: `crates/piperine-digital-solver/src/store.rs`
**Depends on**: T34
**Reuses**: `scan_nets`; `Reached`
**Requirement**: DP-19
**Executor**: Sonnet

**Done when**:

- [x] new engine tests: `the_changes_of_a_microstep_come_from_the_changed_nets`, `a_rewound_microstep_leaves_no_changed_net`; fix after T71's heap run: `a_released_mark_leaves_only_the_current_microstep_listed` (the lists of T35 and T36 grew under a run that marks every step)
- [x] `tests/boundary/store.rs`, `tests/engine/instant.rs` pass unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): fired and boundary changes come from a change list`

---

#### T71: The indexed queue (Opus)

**What**: Replace the queue's maps with dense structures and stop allocating per push. The commits live in a slab of slots with a free list; `PendingByTarget` is a list per net id (a vector indexed by `DigitalNetId`; the targets of array elements keep an ordered map, they are rare), not a SipHash `HashMap`; the commits due at one instant are a list of slot ids in push order, and the instants pending are a sorted vector, not a `BTreeMap` of `BTreeMap`s. A list emptied by `take_due` goes back to a pool; `take_due` fills a vector the engine keeps (`take_due_into`). Same order semantics: C2 within an instant, C3 transport over the commits of the target alone, `rewind` undoes each operation in place. Journaling under a mark may allocate, as today.
**Where**: `crates/piperine-digital-solver/src/queue.rs`, its call sites in `engine/instant.rs` and `engine.rs`
**Depends on**: T36
**Reuses**: T17 (`PendingByTarget`); `Journal`; design.md §7
**Requirement**: DP-12, DP-15
**Executor**: Opus

**Done when**:

- [x] new engine test: `a_push_allocates_nothing_once_the_queue_has_grown` (the queue's capacities are unchanged over 1 000 edges of a flop design)
- [x] `tests/engine/queue.rs` and `tests/engine/checkpoint.rs` pass unedited, every assertion kept
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): the queue is indexed by target and slot`

---

#### T72: Locality of the engine's state (Opus)

**What**: First measure: `perf stat -e cache-misses,cache-references,LLC-load-misses,LLC-loads,instructions,cycles` on the release bench binary, one case at a time, `flops1000` against `flops10000` and `chain1000` against `chain10000`. If the jump in cost per element from 1 000 to 10 000 tracks the LLC misses, lay out the per-instance state the engine touches per call (frames, reads and cells: what the profile shows in `call_function`, `call_reaction`, `CellReader` and `FrameBuffers::bytes`) contiguously, in instance order, in one arena, then measure again. If the misses do not explain the jump, write down what does, with the evidence, and stop at the measurement. The figures go into `diagnosis.md` under "Locality (T72)".
**Where**: `.specs/features/digital-performance/diagnosis.md`; when the layout is made, `crates/piperine-digital-solver/src/call_plan.rs`, `run.rs` and `store.rs`
**Depends on**: T71
**Reuses**: T28 (`CallPlan`, `CallScratch`); T29; design.md §7
**Requirement**: DP-10, DP-28
**Executor**: Opus

**Done when**:

- [x] the `perf stat` counters of the four cases are in `diagnosis.md`, with misses per element and cycles per element at 1 000 and 10 000
- [x] either the layout is made and measured again, or the cause of the jump is written down with its evidence
- [x] with a layout: every existing engine test passes unedited
- [x] Gate check passes: Engine (with a layout), Build (measurement only)

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): the state an instance call touches is laid out together` (with a layout) or `docs(specs): locality measured after T71` (measurement only)

---

#### T73: The bound call (Opus)

Added 2026-12-08 during the AFK run, after T72's profile (diagnosis.md, "Locality (T72)": 75 % of `call_function`'s L3 misses are in `DeviceHandle`).

**What**: The per-call state of a `DeviceHandle` is resolved once, at bind, and kept with the call plans. `piperine-abi`'s caller gains `BoundFrames`: `bind_function` and `bind_reaction` take a frame's call site and buffer lengths from the shape once (a shape the view cannot read, a missing function or reaction, or a shape share is the refusal, at bind), and `function_call` and `reaction_call` build a call from the frame with no read of the handle's `FrameLengths` and no `Arc` deref, the lengths read from the frames' table and the pointer lists from one set of `CallBuffers` beside it. A share gets a role: `Caller`, `Sole` (`calling_alone`, when no other share calls; a share of it is a shape share) and `Shape` (`share_shape`; every call through it is refused). Bind gives the analog side a shape share of an instance with no analog function; the engine takes the calling share of each instance into its call scratch and leaves a shape share in `DigitalInstancePlan::handle`; a sensitivity evaluation goes through `DigitalPlan::evaluate`. A call of a `Sole` share takes no lock (DP-P3 AC 5, first half); a call of a `Caller` share takes the instance's lock per call: a hold across the instant is a guard on the instance that would live in the engine while the engine is borrowed for the instant, and the analog side may evaluate the instance between two microsteps of that instant, so the lock stays per call for an instance both sides call.
**Where**: `crates/piperine-abi/src/caller.rs`; `crates/piperine-solver/src/circuit/bind.rs`, `analyses/sensitivity.rs`; `crates/piperine-digital-solver/src/call_plan.rs`, `plan.rs`, `run.rs`
**Depends on**: T72
**Reuses**: T28 (`CallPlan`, `CallScratch`); T72 (the call-plan tables); design.md §7
**Requirement**: DP-10, DP-16, DP-28
**Executor**: Opus

**Done when**:

- [x] no call through a bound frame reads `FrameLengths` or takes the lock of an instance the digital side calls alone: new `piperine-abi` tests `a_bound_frame_of_a_share_that_calls_alone_gives_the_results_of_a_call_and_takes_no_lock` and `a_bound_frame_of_an_instance_another_share_calls_takes_its_lock_for_each_call`
- [x] `tests/thunks` of `piperine-abi`, every engine test and every solver test pass unedited
- [x] the gain line, pinned, with the L3 misses per element of flops10000 and chain10000 against T72
- [x] Gate check passes: Engine, Build

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): a call reaches its instance through a frame bound once`

---

#### T30: `WatchSet` and `ObservationBytes`

**What**: `WatchSet` (a flag per net, per record net, and `commits`) is set through `EngineDigital::watch`; by default everything is watched. `write_net`, `write_element`, `fire_net` and `queue_commit` build an `ObservedEvent` only when the flag is set; the bytes of changes and records go into `ObservationBytes`, one arena per microstep.
**Where**: `crates/piperine-digital-solver/src/observe.rs`
**Depends on**: T73
**Reuses**: T19, T20
**Requirement**: DP-17
**Executor**: Sonnet

**Done when**:

- [x] new engine tests: `an_unwatched_net_builds_no_observation`, `the_watched_sequence_is_the_subsequence_of_the_whole`, `the_analog_boundary_and_a_host_waiter_are_always_seen`
- [x] with the default set every existing test passes unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): only a watched net is observed`

---

#### T31: `SinkInterest`: a sink states what it reads

**What**: Add `SinkInterest` (`Everything`, `Selected { nets, streams, traces }`) and `Sink::interest`, default `Everything`. `Protocol::set_sink` passes it to `DigitalSide::watch`, and the adapter to `EngineDigital::watch` by net id.
**Where**: `crates/piperine-solver/src/protocol/sink.rs`
**Depends on**: T30
**Reuses**: T30; OQ2(a)
**Requirement**: DP-17, DP-01
**Executor**: Sonnet

**Done when**:

- [x] new tests: `a_sink_that_states_nothing_reads_everything`, `a_sink_that_selects_reads_its_nets_and_streams_in_the_order_of_the_whole`
- [x] every existing sink of the tree keeps the default and its tests pass unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `feat(solver): a sink states what it reads`

---

#### T32: The host library states its interest

**What**: `RecordDelivery::interest` answers `Selected` with the run's printed nets, the streams it keeps and `traces`.
**Where**: `crates/piperine-api/src/record.rs`
**Depends on**: T31
**Reuses**: T31; `Recorder::by_path`; `Streams`
**Requirement**: DP-17, DP-01
**Executor**: Sonnet

**Done when**:

- [x] new `records` tests: `a_run_reads_its_printed_nets_and_its_streams`, `the_table_and_the_records_of_a_run_are_those_of_a_sink_that_reads_everything` (over the digital corpus of `records`)
- [x] `cargo test -p piperine-api` passes unedited
- [x] Gate check passes: Quick (`cargo test -p piperine-api`), then `cargo test -p piperine --test integrated`

**Tests**: integration
**Gate**: quick

**Commit**: `perf(api): a run observes only what it prints and records`

---

#### T33: DP-P3 measured

**What**: Run the timed bench (every case but the heavy ones) and the heap target, each alone. Paste the lines into `diagnosis.md` under "DP-P3"; replace the expected lines of C17 to C19.
**Where**: `.specs/features/digital-performance/diagnosis.md`
**Depends on**: T32
**Reuses**: T5, T7
**Requirement**: DP-14, DP-15
**Executor**: Sonnet

**Done when**:

- [x] `PRINT DP-P3.1 <case> ns/call=... baseline=... factor=...` for every case, and `PRINT DP-P3.2 dpwm ns/call=... commits/edge=...`
- [ ] `GATE DP-P3.3 counter64 allocations/call < 0.01 PASS` and `GATE DP-P3.3 dpwm allocations/call < 0.01 PASS`
- [x] a factor under 1 against the baseline on any case is reported to the user with the profile of that case
- [ ] Gate check passes: Bench, then the heap target

**Tests**: none
**Gate**: bench

**Commit**: `docs(specs): DP-P3 measured, a call path that allocates nothing`

---

#### T37: DP-P4 measured

**What**: Run the timed bench for `counter64` and `sparse10000`. Paste the lines into `diagnosis.md` under "DP-P4"; replace the expected line of C24. This is the event engine that DP-P5 is held to: record the commit hash as the oracle's.
**Where**: `.specs/features/digital-performance/diagnosis.md`
**Depends on**: T33
**Reuses**: T5
**Requirement**: DP-18
**Executor**: Sonnet

**Done when**:

- [ ] `GATE DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 PASS`
- [x] `cargo test -p piperine --test integrated` passes
- [ ] Gate check passes: Bench

**Tests**: none
**Gate**: bench

**Commit**: `docs(specs): DP-P4 measured, idle logic costs nothing`

---

#### T75: No allocation per call (Opus)

Added 2026-12-08 during the AFK run, after T37 (diagnosis.md, "DP-P3 measured": 2.43 and 3.92 allocations per call left, by site; "T37: where DP-P3 and DP-P4 leave us": every target missed).

**What**: Every site of "DP-P3 measured" stops allocating per call once the run has grown: each reuses a buffer owned by its type, cleared and not freed, or a dense indexed set like T71's. The sites: `EngineDigital::microsteps` (the `BTreeSet`s of `Reached`, `analog_values`, `list_firings`), `apply_due` (the `Vec<Settled>` per microstep and the `to_vec` of each written net's bytes), the owner's `mark` per accepted step (`dirty.content`, `passing.clone`, `settle_commits.clone`: an undo log or generation counters where the checkpoint semantics allow, a reused buffer where they do not), `SinkDelivery::flush` (its `stream`), and the host's record decode (`Streams::record`, `Statements::of`, the `format!` of the stream path, `RecordDelivery::observe`). Same semantics everywhere. A site that cannot reach zero (a stream the user keeps, which grows) is named with the reason; the bound is not moved.
**Where**: `crates/piperine-digital-solver/src/engine/instant.rs`, `engine.rs`, `run.rs`, `plan.rs`; `crates/piperine-solver/src/protocol/sink.rs`, `analyses/transient.rs`, `analyses/adapters.rs`; `crates/piperine-api/src/record.rs`
**Depends on**: T37
**Reuses**: T71 (dense indexed structures, `take_due_into`); T28 (`CallScratch`); design.md §7
**Requirement**: DP-15
**Executor**: Opus

**Done when**:

- [x] `GATE DP-P3.3 counter64 allocations/call = <n> < 0.01 PASS` and the same for `dpwm` (the heap target, short mode), or the site that cannot reach zero named with its reason
- [x] every engine, checkpoint, solver and record test passes unedited, every assertion kept
- [x] the gain line, pinned, against T37 and Verilator
- [x] Gate check passes: Engine, then the heap target

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): a call allocates nothing once the run has grown`

---

#### T76: Idle logic costs nothing per cycle (Opus)

Added 2026-12-08 during the AFK run, after T37 (diagnosis.md, "DP-P4 measured": sparse10000 is 14.2x counter64, bound 1.2x).

**What**: Profile `sparse10000` against `counter64`, pinned (`perf record -g`, call graph). Find what still scales with the design's size when almost nothing is active, and remove it, so the work per cycle follows the activity; measure again. If what remains is only the fixed per-instance bind state touched once per cycle and fusion is the only fix, write that down with the evidence and stop at the measurement. The figures go into `diagnosis.md` under "Idle logic (T76)".
**Where**: `.specs/features/digital-performance/diagnosis.md`; with a fix, the engine files the profile names (`crates/piperine-digital-solver/src/`)
**Depends on**: T75
**Reuses**: T34 to T36 (the worklists); T71; design.md §7
**Requirement**: DP-18, DP-34
**Executor**: Opus

**Done when**:

- [x] the profile of both cases is in `diagnosis.md`, with what scales with the design's size
- [x] either `GATE DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 PASS`, or what remains written down with its evidence (diagnosis.md, "Idle logic (T76)": the per-cycle cost follows the activity; a per-run fixed cost of about 50 ms is left)
- [x] with a fix: every engine test passes unedited (no fix: measurement only)
- [x] Gate check passes: Engine (with a fix), Build (measurement only)

**After T76** (2026-12-09, the coordinator's decision while the user was AFK): DP-P4 bounds the cost per cycle, so the bench times the cycle window only, for every case alike (from the start's step to the last step); the setup and the teardown print apart (`PRINT run <case> setup_ms= teardown_ms=`). Commit `test(bench): time the cycle window; ...`. Under it `GATE DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 PASS` (1 812 against 1 652, 1.10x; bound not moved). The fixed cost is the GAPS row of T68.

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): idle logic costs nothing per cycle` (with a fix) or `docs(specs): idle logic measured after T75` (measurement only)

---

### Phase 7: DP-P5: the fusion plan

#### T38: `FusionExclusion`: which instances may be fused (Opus)

**What**: Create `fusion/` in `piperine-plan` with `FusionExclusion` and `FusionCandidates::of(&Ir, plans)`: for each placed instance, fusable or the first exclusion of design.md §8.1 that holds for its body (`AnalogPart`, `DelayedCommit`, `ReadsHorizon`, `ResolvedNet`, `TimerOrSettle`, `ArrayCarrier`, `SessionParameter`), each with the text the report prints. An `emit` is no exclusion.
**Where**: `crates/piperine-plan/src/fusion/exclusion.rs`
**Depends on**: T76
**Reuses**: `BodyPlan`; `Body::events`, `drives`, `carriers`
**Requirement**: DP-24, DP-25
**Executor**: Opus

**Done when**:

- [x] tests of `piperine-plan` on IRs built from source: `every_exclusion_leaves_its_instance_out_with_its_reason` (one design per variant), `a_reaction_that_emits_is_fused`, `the_oscillator_is_left_out_for_its_delay`
- [x] Gate check passes: Quick (`cargo test -p piperine-plan`)

**Tests**: integration
**Gate**: quick

**Commit**: `feat(plan): which instances a fused domain may hold`

---

#### T39: `DomainGrouping`: the domains (Opus)

**What**: Group the candidates (design.md §8.1 step 2): union-find by watched nets, combinational instances, then `SharedWriter`, `FalseLoop` and `JoinsTwoDomains`, repeated until it holds. Yields `FusedDomain`s (members in instance order, the outside trigger nets).
**Where**: `crates/piperine-plan/src/fusion/grouping.rs`
**Depends on**: T38
**Reuses**: T38; `InstanceHandle::net`
**Requirement**: DP-20, DP-24
**Executor**: Opus

**Done when**:

- [x] tests: `two_clocks_are_two_domains`, `a_register_that_triggers_a_member_joins_its_domain`, `a_chain_of_definitions_joins_the_domain_that_feeds_it`, `a_commit_shared_with_an_outside_writer_leaves_its_instance_out`, `fusing_never_closes_a_loop_through_an_unfused_definition`, `the_dpwm_and_its_monitor_are_one_domain`, `a_design_with_no_fusable_logic_has_no_domain`
- [x] Gate check passes: Quick (`cargo test -p piperine-plan`)

**Tests**: integration
**Gate**: quick

**Commit**: `feat(plan): fusable instances grouped into domains`

---

#### T40: `FusedState` and `FusedBoundary` (Opus)

**What**: Per domain: the internal nets and the boundary nets; the layout of `registers` (a slot per committed internal net at its alignment, previous slots, the commit mask) and of `derived` (definition slots in order, `changed` bytes, trigger bytes); each slot's name, initial value and writer kind.
**Where**: `crates/piperine-plan/src/fusion/state.rs`
**Depends on**: T39
**Reuses**: T39; `PinLayout`, `CarrierLayout`
**Requirement**: DP-21
**Executor**: Opus

**Done when**:

- [x] tests: `an_internal_net_is_a_slot_and_a_net_read_outside_is_a_boundary_pin`, `every_slot_is_aligned_and_none_overlap`, `a_register_whose_previous_is_read_has_a_previous_slot`, `the_initial_block_holds_each_members_initial_value`, `a_members_param_is_a_boundary_input`
- [x] Gate check passes: Quick (`cargo test -p piperine-plan`)

**Tests**: integration
**Gate**: quick

**Commit**: `feat(plan): the flat state of a fused domain`

---

#### T41: `FusedOrder`, `FusedSchedule`, `FusedSites` (Opus)

**What**: The domain's definitions in topological order by the rule of `Dag::build` (components, ties by smallest member); the schedule as runs of one kernel over consecutive members; the event heads and reactions in `(instance, reaction)` order; `FusedSites` (per statement of the unit's reaction: member path, reaction, statement, record pin).
**Where**: `crates/piperine-plan/src/fusion/order.rs`
**Depends on**: T40
**Reuses**: T40; `crates/piperine-digital-solver/src/dag.rs`
**Requirement**: DP-20, DP-36
**Executor**: Opus

**Done when**:

- [x] tests: `the_static_order_of_a_domain_is_stored_in_its_plan`, `the_static_order_is_the_order_the_engine_walks` (compared with the bound unfused `Dag` of the same design), `consecutive_members_of_one_body_are_one_run`, `each_emit_has_a_site_naming_its_member`
- [x] Gate check passes: Quick (`cargo test -p piperine-plan`), then `cargo test -p piperine-digital-solver --test plan`

**Tests**: integration
**Gate**: quick

**Commit**: `feat(plan): the static order and the sites of a fused domain`

---

#### T42: `InputStability`, `FusionReport`, `FusionPlan::of` (Opus)

**What**: `InputStability` per boundary input (stable: every writer lands at an instant's first microstep, or none; a delay that is no literal greater than 0 is unstable). `FusionReport` (domains, closed or the unstable inputs, instances left and why; `text`). `FusionPlan::of(&Ir, plans)` assembles T38 to T41 and is deterministic.
**Where**: `crates/piperine-plan/src/fusion.rs`
**Depends on**: T41
**Reuses**: T41; `StatementPlan::min_after`
**Requirement**: DP-22, DP-24
**Executor**: Opus

**Done when**:

- [x] tests: `a_domain_behind_a_literal_delay_is_closed`, `a_domain_behind_an_expression_delay_is_not_and_names_the_input`, `the_report_lists_each_instance_left_out_with_its_reason`, `two_plans_of_one_design_are_equal`
- [x] Gate check passes: Quick (`cargo test -p piperine-plan`)

**Tests**: integration
**Gate**: quick

**Commit**: `feat(plan): the fusion plan of a design and its report`

---

#### T43: `FusedUnitPlan`: the unit's shape (Opus)

**What**: The ABI shape of a domain's unit (design.md §8.2): the pins in a fixed order, the functions `evaluate` and `events` and the reaction `react` (two functions: ABI §7.3 condition 1, design.md §8.8) with their reads, writes and statements, the parameter `pass_limit`; and the binding of each pin (a real net, or private). The shape passes the ABI's validator.
**Where**: `crates/piperine-plan/src/fusion/unit.rs`
**Depends on**: T42
**Reuses**: T42; `PlanShape`; `ShapeBuilder`
**Requirement**: DP-25
**Executor**: Opus

**Done when**:

- [x] tests: `the_shape_of_a_unit_is_valid`, `a_unit_has_its_definitions_its_event_heads_and_one_reaction`, `statement_zero_is_the_registers_and_each_emit_a_record_pin`, `a_combinational_domain_has_no_reaction`
- [x] Gate check passes: Quick (`cargo test -p piperine-plan`)

**Tests**: integration
**Gate**: quick

**Commit**: `feat(plan): a fused domain as one device shape`

---

### Phase 8: DP-P5: the generated unit

#### T44: `SlotAccess` and the kernels of definitions and event heads (Opus)

**What**: Create `print/fused/`. `SlotAccess` is the read binding of a member's code over its slot row (beside `FrameAccess`). `KernelPrinter` prints, once per member body, one kernel per undelayed drive and per event head, the body's own expressions through `ExpressionPrinter`. A form it does not print is `TranspileError::Unsupported`, which the plan turns into `FusionExclusion::UnprintedForm`.
**Where**: `crates/piperine-transpile/src/print/fused/kernel.rs`
**Depends on**: T43
**Reuses**: `DigitalPrinter::drive`, `bind`; `FrameAccess`
**Requirement**: DP-21, DP-03
**Executor**: Opus

**Done when**:

- [x] tests of `piperine-transpile`: `a_definition_kernel_computes_what_its_function_computes` and `an_event_kernel_fires_when_its_function_fires` (the kernel and the body's own function run on the same bytes, for every definition and event head of the bench cases and of `Dpwm`): a kernel has no ABI entry of its own, so both run through the compiled unit and landed with T46 (design.md §8.8, AFK decision 2026-12-09)
- [x] `the_generated_digital_code_has_no_hidden_known_flag`
- [x] Gate check passes: Golden (build; `piperine-plan`; `piperine-transpile` target by target, `golden` among them: the printers' text is unchanged)

**Tests**: integration
**Gate**: golden

**Commit**: `feat(transpile): member kernels over a flat state`

---

#### T45: The kernels of reactions (Opus)

**What**: `KernelPrinter` prints one kernel per member reaction: it reads the snapshot, writes its commits into `next`, sets its mask bits, fills its previous slots, and hands boundary commits and records to `PassGroups` with their statement of the unit. Two member statements on one slot apply in `(member statement index, instance, reaction)` order.
**Where**: `crates/piperine-transpile/src/print/fused/kernel.rs`
**Depends on**: T44
**Reuses**: T44; `DigitalPrinter::reaction`; `runtime::Commits`
**Requirement**: DP-21, DP-36
**Executor**: Opus

**Done when**:

- [x] tests: `a_reaction_kernel_commits_what_its_reaction_commits` (kernel against the body's reaction, same bytes, for the bench cases, `Dpwm` and `Never`): run through the compiled unit, it landed with T47 (design.md §8.8, AFK decision 2026-12-09)
- [x] tests: `a_fused_pass_reads_the_snapshot_then_applies_every_commit`, `two_statements_on_one_slot_apply_in_the_engines_order` (unit tests of `runtime::MemberCommits`), and every member reaction of the bench cases prints as a kernel (`the_generated_digital_code_has_no_hidden_known_flag`)
- [x] Gate check passes: Golden (build; `piperine-transpile` `--lib`, `digital`, `golden`)

**Tests**: integration
**Gate**: golden

**Commit**: `feat(transpile): member reactions as two-phase kernels`

---

#### T46: The schedule tables and `evaluate` (Opus)

**What**: `SchedulePrinter` prints the `FusedSchedule` as static tables. `FusedUnitPrinter` prints the unit's `evaluate` in the four steps of design.md §8.3 (register `changed` bytes with the initial-write rule, definitions in order, trigger bytes, boundary outputs and `trigger`).
**Where**: `crates/piperine-transpile/src/print/fused/unit.rs`
**Depends on**: T45
**Reuses**: T45; `ShapePrinter`
**Requirement**: DP-20, DP-21
**Executor**: Opus

**Done when**:

- [x] tests on a unit compiled in process: `evaluate_gives_each_internal_net_the_value_the_members_give`, `the_initial_write_marks_every_slot_that_has_an_initial_value`, `a_slot_changed_is_a_slot_whose_bytes_moved_in_this_microstep`, `the_tables_of_a_thousand_members_are_one_run` (and T44's two kernel tests, `fused_units.rs`); `a_member_reading_the_previous_of_a_definition_of_its_domain_stays_on_the_engine` (`piperine-plan`, the exclusion of design.md §8.8 T46)
- [x] Gate check passes: Golden (build; `piperine-plan`; `piperine-transpile` target by target)

**Tests**: integration
**Gate**: golden

**Commit**: `feat(transpile): a fused unit's function in a static order`

---

#### T47: `react`: pass 1, `PassGroups` and `FusedGuard` (Opus)

**What**: Print the unit's `react` for one pass: the reaction runs whose trigger bytes are set, then the group (the `registers` commit, or the zero-length marker when no mask bit is set; boundary commits; records). `runtime::PassGroups` holds groups inline as `Commits` does. `runtime::FusedGuard` keeps the ordinal of the running member and, on a fault or a panic, commits it through the `fault` statement and returns the member's fault unchanged. A `sim` record that finishes returns `ReactionOutcome::Finish`.
**Where**: `crates/piperine-transpile/src/print/fused/unit.rs`
**Depends on**: T46
**Reuses**: T46; `runtime::Commits`, `InlineCommit`
**Requirement**: DP-21, DP-36, DP-23
**Executor**: Opus

**Done when**:

- [x] tests on a unit compiled in process: `a_pass_that_commits_no_register_opens_its_group_with_the_marker`, `a_fault_in_a_member_names_its_ordinal_and_keeps_its_text`, `a_record_is_committed_once_through_its_site`, `one_edge_of_a_thousand_flops_is_one_registers_commit` (and T45's `a_reaction_kernel_commits_what_its_reaction_commits`, `fused_reactions.rs`)
- [x] Gate check passes: Golden (build; `piperine-transpile` `--lib`, `digital`, `golden`)

**Tests**: integration
**Gate**: golden

**Commit**: `feat(transpile): a fused unit's reaction, one pass`

---

#### T48: The pass loop in one call (Opus)

**What**: For a closed domain, `react` re-runs steps 1 to 3 of `evaluate` over `next` (a boundary input's `CHANGED` false) and the reaction runs, one group per pass, until no trigger byte is set, a pass faults or finishes (discarded with its records), or `pass_limit`. A domain that is not closed prints pass 1 only.
**Where**: `crates/piperine-transpile/src/print/fused/unit.rs`
**Depends on**: T47
**Reuses**: T47; design.md §8.4
**Requirement**: DP-22, DP-23
**Executor**: Opus

**Done when**:

- [x] tests on units compiled in process: `a_ripple_counter_returns_one_group_per_stage`, `a_single_clock_domain_returns_one_group`, `a_later_pass_that_faults_is_dropped_with_its_records`, `a_later_pass_that_finishes_is_dropped`, `the_loop_stops_at_the_pass_limit`, `a_domain_that_is_not_closed_returns_one_group`, and `a_later_pass_reads_the_definitions_of_its_own_microstep` (`fused_passes.rs`)
- [x] Gate check passes: Golden (build; `piperine-transpile` `--lib`, `digital`, `golden`)

**Tests**: integration
**Gate**: golden

**Commit**: `feat(transpile): a closed domain re-runs its order in one call`

---

#### T49: The library holds the units (Opus)

**What**: `LibraryPrinter::design` takes the `FusionPlan` and prints one module per domain after the bodies' own; `Compiled` implements `Modules::fused`; `shape_check` compares each unit's default shape with its `FusedUnitPlan`; the cache key covers the printed units. `Modules::fused` has a default that answers `None`. The transpile goldens gain the units of the designs that have domains; no existing module's text changes.
**Where**: `crates/piperine-transpile/src/print/library.rs`
**Depends on**: T48
**Reuses**: T43, T48; `shape_check.rs`; `cache.rs`
**Requirement**: DP-25
**Executor**: Opus

**Done when**:

- [x] tests: `every_compiled_unit_has_the_shape_of_its_plan`, `a_design_with_no_domain_prints_the_library_of_before` (byte-identical text), `the_interpreter_has_no_unit` (`fused_library.rs`)
- [x] a golden that gains a unit is re-pinned exactly, in this commit, and the diff holds additions only (none gains one: the five goldens are analog, design.md §8.8)
- [x] Gate check passes: Golden (build; `piperine-transpile` every target)

**Tests**: integration
**Gate**: golden

**Commit**: `feat(transpile): fused units in the device library`

---

### Phase 9: DP-P5: the solver's side

#### T50: `FusedUnit` and `NetSlice`: the engine's table

**What**: Add `fused.rs`: `FusedUnit` (its state, `fault` and `trigger` nets, `slots: Vec<NetSlice>`, `sites`, `members`), carried by `DigitalInstancePlan::fused`. `DigitalPlan::bind` checks it against the instance's shape and refuses a table that does not fit, by name. `EngineDigital::wait` on a plan that holds a unit is refused by name.
**Where**: `crates/piperine-digital-solver/src/fused.rs`
**Depends on**: T49
**Reuses**: `DigitalInstancePlan`; `NameRanks`
**Requirement**: DP-25
**Executor**: Sonnet

**Done when**:

- [x] `tests/plan` tests: `a_unit_table_that_does_not_fit_its_shape_is_refused`, `a_slot_past_its_state_net_is_refused`, `a_host_waiter_on_a_fused_plan_is_refused_by_name`
- [x] a plan with no unit binds and runs as before; every existing test passes unedited (the table is a bind argument, `DigitalPlan::bind_fused`, design.md §8.8)
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `feat(digital): the side table of a fused unit`

---

#### T51: `FusedDevice`: slices under their own names

**What**: `CircuitBuilder::fused_device` takes a `FusedDevice` (slots, sites, member paths) beside the module and ports and hands the engine its `FusedUnit`. `CircuitNet` resolves a member net's name to its slice: a host read and a probe read the slice; a host write of a register slot is a host commit at the slot's offset; of a derived slot it is refused with the error of a net a function drives.
**Where**: `crates/piperine-solver/src/circuit/builder.rs`
**Depends on**: T50
**Reuses**: T50; `BindBound::net_bytes`; `CircuitNet`
**Requirement**: DP-26, DP-27
**Executor**: Sonnet

**Done when**:

- [x] new solver tests with a hand-written two-slot unit fixture: `a_slice_is_read_by_its_members_name`, `a_host_write_of_a_register_slot_lands_on_its_bytes`, `a_host_write_of_a_derived_slot_is_refused_as_before`
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `feat(solver): a member net of a fused unit keeps its name`

---

#### T52: `SliceWatch`: a watched slice is observed

**What**: On a write of a state net the engine compares each watched slice before and after and observes a `Change` under the member net's rank; on the net's initial write, every watched slice that has an initial value. Unwatched slices cost nothing.
**Where**: `crates/piperine-digital-solver/src/observe.rs`
**Depends on**: T51
**Reuses**: T30, T50
**Requirement**: DP-17, DP-26
**Executor**: Sonnet

**Done when**:

- [x] engine tests with the unit fixture: `a_watched_slice_is_observed_under_its_own_name`, `an_unwatched_slice_builds_no_observation`, `the_initial_write_reports_each_watched_slice_with_an_initial_value`
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `feat(digital): changes of a fused slice are observed by name`

---

#### T53: `PassStamps` and `HeldObservations`: each pass at its microstep (Opus)

**What**: `CommitCheck` counts the groups of a unit's call by its statement-0 commits (a zero-length one is never queued). Group g of a call made at microstep n is due at (t, n + g); its records are observed at microstep n + g - 1 (`HeldObservations`); the call covers microsteps n + 1 to n + G - 1, where the unit's reaction is not listed (`PassStamps`). Both live with the queue's journal: a rewound instant forgets them. A device that is no unit keeps today's rule.
**Where**: `crates/piperine-digital-solver/src/fused.rs`
**Depends on**: T52
**Reuses**: T29, T50; `ReactionRun::queue_commit`; `Job::list`; design.md §8.4
**Requirement**: DP-22, DP-23, DP-27
**Executor**: Opus

**Done when**:

- [x] engine tests with a scripted unit fixture that returns chosen groups: `group_g_of_a_call_at_n_lands_at_n_plus_g`, `a_record_of_group_g_is_observed_at_n_plus_g_minus_one` (the `(tick, microstep)` of each observation equals the unfused fixture's), `a_covered_microstep_does_not_call_the_unit_again`, `after_its_last_group_a_unit_whose_trigger_fires_is_called`, `a_rewound_instant_forgets_its_groups_and_held_records`, `a_pass_of_records_only_keeps_no_microstep_alive`, `a_unit_still_live_at_the_bound_is_e0501_at_the_engines_microstep`
- [x] every existing engine test passes unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `feat(digital): the passes of a fused unit land at their microsteps`

---

#### T54: Sites: records, faults and `E0501` by member (Opus)

**What**: A record commit of a unit is observed with the stream net and the `(reaction, statement)` of its `FusedSite`. A failed call whose last commit went through the `fault` statement is reported with `members[ordinal]` as its instance. `not_quiet` names, for a due `registers` commit, the member nets of the mask bits set in it.
**Where**: `crates/piperine-digital-solver/src/fused.rs`
**Depends on**: T53
**Reuses**: T53; `EngineDigital::not_quiet`; `DigitalError::device_fault`
**Requirement**: DP-23, DP-36
**Executor**: Opus

**Done when**:

- [x] engine tests with the unit fixture: `a_fused_record_names_its_members_stream_and_site`, `a_fault_of_a_member_is_reported_under_its_path`, `e0501_names_the_member_nets_due_at_the_bound`
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `feat(digital): a fused unit's records and errors name its members`

---

#### T55: The netlist places units (Opus)

**What**: `FusionChoice` (`Members`, `Units(mode)`) and `PlanNetlist::with_fusion`. With `Units`, each domain whose module `Modules::fused` supplies is placed through `fused_device` with its bindings, its `FusedDevice` and `pass_limit` set to the session's microstep bound; its members are not placed; a domain with no module is placed as members. With `Members` the circuit is today's.
**Where**: `crates/piperine-plan/src/netlist.rs`
**Depends on**: T54
**Reuses**: T43, T49, T51
**Requirement**: DP-25, DP-26
**Executor**: Opus

**Done when**:

- [x] `piperine-plan` circuit tests: `with_fusion_off_every_device_is_a_member`, `a_unit_is_one_device_and_a_foreign_device_is_never_fused`, `a_domain_with_no_module_is_placed_as_its_members`, `the_pass_limit_is_the_microstep_bound`
- [x] Gate check passes: Golden, then Engine

**Tests**: integration
**Gate**: golden

**Commit**: `feat(plan): the netlist places a domain as one device`

---

### Phase 10: DP-P5: the oracle and the gates

The differential run, the report, the trend gates. T61 runs the 100 000 series: heavy, alone.

```
T57 → T58 → T59 → T60 → T61
```

### Phase 11: DP-P6: the mode of a domain

Full or tracked, by a static rule, forced by a host option.

```
T62 → T63 → T64 → T65 → T66
```

### Phase 12: Close

The run of record, the project's documents, the final verification, then the review by a second model (T74, added 2026-12-08 by the user during the AFK run). T67 and T69 are heavy, alone.

```
T67 → T68 → T69 → T74
```

---

## Task Breakdown

### Phase 1: Ground: the bench of record and the baseline (step 0)

#### T1: The baseline on the merged `main`

**What**: **Phase 1 runs before the ABI merge** (user, 2026-12-07): the baseline is taken on this branch as it is, which is `main` without `device-abi-simplification`; `baseline.md` records that, and that a **second baseline is taken after the ABI merges** (a task of the rebase, before T11) so the ABI's own effect on the figures is visible. Names that belong to the ABI branch are inventoried on the tree of the day and re-taken after the merge. When the ABI is on `main`: rebase this branch on `main`, tag the base `digital-performance-base`, and write `baseline.md`: every path, type, method, test target and guard this file and design.md name, as the tree has it (the ABI branch was read at `5bd563c86`); the line numbers `static-analysis.md` cites, re-taken; the host's way to stop a run before its stop time, or that there is none; how `Session` learns of a host waiter before it binds; whether the Python host surface lists `time_point_rule`; how the naming and ownership guards read `data/glossary.tsv`, `dictionary.txt` and `owners.tsv`; whether `piperine-transpile` exports its `runtime` to its integration tests; any Book sentence that a fused evaluation would make false. Correct the `Where`, `Run` and `Proof` lines of this file and the names of design.md to match, in this commit. Confirm `verilator --version` and `gdb --version` and write them down.
**Where**: `.specs/features/digital-performance/baseline.md`
**Depends on**: None
**Reuses**: design.md "Code Reuse Analysis"; `static-analysis.md`
**Requirement**: DP-04
**Executor**: Sonnet

**Done when**:

- [ ] `baseline.md` holds each inventory with the command that produced it
- [ ] the tag `digital-performance-base` exists at the rebased base (after the ABI merge; until then `baseline.md` names the pre-ABI commit it measured)
- [ ] every `Run` line of this file selects at least one test at the base, or names a target a later task creates
- [ ] a Book sentence found false, or a name that no longer exists and has no successor, is on the Handoff for the user, not worked around
- [ ] Gate check passes: Build

**Tests**: none
**Gate**: build

**Commit**: `docs(specs): digital-performance baseline on the merged main`

---

#### T2: The decision record

**What**: Append the next free `MD-n` to `.specs/STATE.md`: the user's words of 2026-11-22 (Q1 to Q5) and of 2026-12-07 (OQ1 to OQ4, DP-P3 AC 5), and the four rules of design.md "Project-level decision" (a fused unit is a device under the ABI; the engine lands its pass groups by a side table of the plan; a sink states what it reads; fusion is off by name where it cannot hold a result), with the user's answers to questions D1 to D7 as they were given (D2 to D7 of 2026-12-07 as listed above, D1 when it is answered; D4 is written in `.specs/STATE.md` and `ARCHITECTURE.md` only, not in `docs/abi`). Add the guard `state_records_the_digital_performance_decision` to `boundaries`, with a unit test of a planted `STATE.md` without the record.
**Where**: `.specs/STATE.md`
**Depends on**: T1
**Reuses**: `state_records_the_device_abi_decision`; design.md §13, §14
**Requirement**: DP-01, DP-25
**Executor**: Sonnet

**Done when**:

- [ ] the record quotes "reavalia até convergir ou limite de passos" and "O importante aqui é o resultado assintotico (trend)"
- [ ] the guard passes and fails on the planted file
- [ ] Gate check passes: Quick (`cargo test -p piperine-repository-guards --test boundaries`)

**Tests**: integration
**Gate**: quick

**Commit**: `docs(specs): record the digital-performance decisions`

---

#### T3: `HeapCounter` counts allocations

**What**: Add an allocation counter to `HeapCounter` beside its byte counters: `allocations_since(mark)` and a `mark` that reads it. Relaxed atomics for the count. The two targets that install it today keep their figures.
**Where**: `crates/piperine-heap-fixtures/src/lib.rs`
**Depends on**: T2
**Reuses**: `HeapCounter::begin`, `peak_since`
**Requirement**: DP-15
**Executor**: Sonnet

**Done when**:

- [ ] inline tests: `a_boxed_value_is_one_allocation`, `a_reused_vector_is_none`, `the_peak_of_live_bytes_is_unchanged_by_the_count`
- [ ] `cargo test -p piperine-api --test memory` passes unedited
- [ ] Gate check passes: Quick (`cargo test -p piperine-heap-fixtures`)

**Tests**: unit
**Gate**: quick

**Commit**: `feat(fixtures): the heap counter counts allocations`

---

#### T4: The bench target: its cases

**What**: Create the on-demand target `digital_bench` (`test = false`) with `BenchCase`, `BenchSeries`, `BenchCases`, `BenchRun` and `BenchMeasurement` as design.md §3 gives them: `counter64`, `fsm` (without `known_or`), `dpwm`, `sparse10000`, `pipeline100_require`, and the series `flops`, `pipeline`, `chain` at 100, 1 000, 10 000 and 100 000 (and 10 for `pipeline` and `chain`). `DIGITAL_BENCH`, `DIGITAL_BENCH_CYCLES`, `DIGITAL_BENCH_HEAVY`. One `#[test]` prints one `CASE` line per selected case and asserts each probe. Register the target in `ON_DEMAND_TARGETS`, `data/target_plan.tsv` and a `--no-run` line of `examples/buck/README.md`. No free function; the modules live under `tests/digital_bench/`.
**Where**: `crates/piperine-api/tests/digital_bench.rs`
**Depends on**: T3
**Reuses**: `git show 44ec126a7:crates/piperine-api/tests/digital_bench.rs`; `Session`, `RequestOverrides`, `TableCell`
**Requirement**: DP-04
**Executor**: Sonnet

**Done when**:

- [ ] a second `#[test]`, `every_case_names_its_probe_and_its_calls_per_cycle`, holds the table (no case without a probe, sizes of a series ascending, the heavy sizes flagged)
- [ ] `DIGITAL_BENCH=counter64` prints `CASE counter64 cycles=200000 ... probe=200000`
- [ ] the suite guards pass with the target registered
- [ ] Gate check passes: Quick, then Bench with `DIGITAL_BENCH=counter64`

**Tests**: integration
**Gate**: bench

**Commit**: `test(bench): the digital bench of record, its cases`

---

#### T5: The bench: gates, budget, baseline and report

**What**: Add `BenchGate`, `BenchVerdict`, `BenchBudget`, `BenchBaseline` and `BenchReport`: the `GATE` and `PRINT` lines of design.md §3, `SKIPPED (budget: estimated <n> s)` from a one-cycle probe run against `DIGITAL_BENCH_BUDGET_S` (default 600), the `baseline_ns/cycle` and `factor` columns read from `baseline.tsv` (`n/a` when the baseline has no row), and the exit code under `DIGITAL_BENCH_GATE=1`. `BenchCappedRun` re-runs the target's own executable under `sh -c 'ulimit -v 2097152; exec ...'` for `counter64` at 20 000 000 cycles when `DIGITAL_BENCH_LONG=1` and prints `GATE DP-P1.1`. Every gate of spec.md is declared here with its criterion and bound, printing `FAIL` or `SKIPPED` until its story lands.
**Where**: `crates/piperine-api/tests/digital_bench/report.rs`
**Depends on**: T4
**Reuses**: T4
**Requirement**: DP-04, DP-06
**Executor**: Sonnet

**Done when**:

- [ ] tests in the target: `a_report_prints_each_figure_its_gate_and_its_verdict`, `a_failed_gate_exits_non_zero_only_under_the_gate_variable`, `a_case_over_budget_is_skipped_and_not_passed`, `a_printed_figure_never_reaches_the_exit_code`
- [ ] the bench prints one `GATE` line per gated criterion of spec.md (DP-P1.1 to .3, DP-P2.1 to .3, DP-P3.3, DP-P4.1, DP-P5.11, DP-P5.14, DP-P6.4) and one `PRINT` line per printed one (DP-P3.1, DP-P3.2, DP-P5.12)
- [ ] Gate check passes: Quick, then Bench with `DIGITAL_BENCH=counter64`

**Tests**: integration
**Gate**: bench

**Commit**: `test(bench): gates, budget, baseline and the printed report`

---

#### T6: The Verilator twins and the trend

**What**: Extend `verilator/gen.py` with the series sizes up to 100 000 and `pipeline100_require` (its `require` an assertion-free flag, as the DPWM's `Never`), and `verilator/run.sh` with a case selector. Add `VerilatorTwins` (finds `verilator`, runs `run.sh` once per session into a scratch directory, parses its table) and `BenchTrend` (ratio per size, the log-log slope of each side by least squares, `SERIES` and `GATE DP-P5.11` lines). Without `verilator` every line that needs it prints `SKIPPED (no verilator)`.
**Where**: `crates/piperine-api/tests/digital_bench/verilator.rs`
**Depends on**: T5
**Reuses**: `verilator/gen.py`, `run.sh`; diagnosis §4 (the flags)
**Requirement**: DP-05, DP-28
**Executor**: Sonnet

**Done when**:

- [ ] tests in the target: `without_verilator_the_trend_lines_are_skipped_and_not_passed`, `the_slope_of_a_linear_series_is_one`, `a_ratio_past_one_and_a_half_times_the_ratio_at_100_fails`
- [ ] `DIGITAL_BENCH=chain` prints `SERIES chain slope_ours=... slope_verilator=...` and a `ratio=` on each `CASE` line
- [ ] Gate check passes: Quick, then Bench with `DIGITAL_BENCH=chain10`

**Tests**: integration
**Gate**: bench

**Commit**: `test(bench): the Verilator twins and the trend of a series`

---

#### T7: The heap target

**What**: Create the on-demand target `digital_bench_heap` with `HeapCounter` as its allocator, sharing the cases: `GATE DP-P1.2` (`counter64`, peak live bytes at 2 000 000 and 20 000 000 cycles), `GATE DP-P1.3` (`flops1000` at 1 000 and 10 000 cycles), `GATE DP-P3.3` (`counter64` and `dpwm`: allocations per device call over 10 000 cycles after 1 000 warm-up cycles, with a sink that drops records). The long runs are behind `DIGITAL_BENCH_LONG=1`. Register it in `ON_DEMAND_TARGETS`, `target_plan.tsv` and the README's `--no-run` line.
**Where**: `crates/piperine-api/tests/digital_bench_heap.rs`
**Depends on**: T6
**Reuses**: T3, T4, T5; `crates/piperine-api/tests/memory/main.rs`
**Requirement**: DP-07, DP-15
**Executor**: Sonnet

**Done when**:

- [ ] the target prints the three gates (`FAIL` today) with their figures
- [ ] the suite guards pass with the target registered
- [ ] Gate check passes: Quick, then `cargo test --release -p piperine-api --test digital_bench_heap -- --nocapture`, alone

**Tests**: integration
**Gate**: bench

**Commit**: `test(bench): the heap target, peak bytes and allocations per call`

---

#### T8: REMOVED (user decision D7, 2026-12-07)

**What**: Removed. The user declined `CircuitExtension` and any temporary seam that puts a hand-written device beside an MSL design: linking external modules is done properly in `device-plugins`. Nothing is written, and no number is reused.
**Where**: none
**Depends on**: None
**Reuses**: none
**Requirement**: DP-35
**Executor**: Sonnet

**Done when**:

- [ ] nothing: the task is removed
- [ ] Gate check passes: Build

**Tests**: none
**Gate**: build

**Commit**: none (removed)

---

#### T9: REMOVED (user decision D7, 2026-12-07)

**What**: Removed with T8. The bench case `flops10000_horizon` and its gate `DP-P2.9` move to `device-plugins` (`GAPS.md` L-row, owner `device-plugins`). DP-P2 AC 9's optimization stays as T16 and is held by a solver-level test with fixture devices (`only_the_reactions_that_read_horizon_are_called_again`).
**Where**: none
**Depends on**: None
**Reuses**: none
**Requirement**: DP-35
**Executor**: Sonnet

**Done when**:

- [ ] nothing: the task is removed
- [ ] Gate check passes: Build

**Tests**: none
**Gate**: build

**Commit**: none (removed)

---

#### T10: The baseline run (heavy)

**What**: Taken **before the ABI merge** (the second baseline, after it, is a task of the rebase). OQ3, "um run antes". On the machine of the day, alone: the timed bench with the Verilator twins of the same session, then `DIGITAL_BENCH_HEAVY=1`, then the heap target and `DIGITAL_BENCH_LONG=1`, each a run of its own. Write `baseline.tsv` (case, ns/cycle, ns/call) and a dated section of `diagnosis.md`: the machine (`/proc/cpuinfo`, the load), the versions, the full table, every `GATE` and `PRINT` line, the cases `SKIPPED (budget)`, the compile time of each 100 000 case or the error it ends with. Run `profile/prof.sh` on `counter64` and `flops1000` and add the ten heaviest inclusive frames of each.
**Where**: `.specs/features/digital-performance/baseline.tsv`
**Depends on**: T7
**Reuses**: T4 to T7; `profile/`
**Requirement**: DP-04, DP-14
**Executor**: Sonnet

**Done when**:

- [ ] `baseline.tsv` has a row for every case that ran; a case that did not compile or was over budget is named in `diagnosis.md` and on the Handoff for the user
- [ ] the section is dated and says "baseline, before the feature's work"
- [ ] no gate is expected to pass here; the lines are recorded as printed
- [ ] Gate check passes: Bench, Bench-heavy and the heap target, one at a time

**Tests**: none
**Gate**: bench-heavy

**Commit**: `docs(specs): the digital bench baseline on the machine of record`

---

### Phase 2: DP-P1: bounded memory and streaming

#### T11: No outer mark without an unknown

**What**: `Protocol::transient_loop` takes the discrete mark of its checkpoint only when the analog side has unknowns: `Checkpoint::discrete` becomes an `Option`. `release` and `restore` follow; a `restore` with `None` is the solver's error naming the defect.
**Where**: `crates/piperine-solver/src/protocol/transient.rs`
**Depends on**: T10
**Reuses**: `Journal::close`; SA §3
**Requirement**: DP-09
**Executor**: Sonnet

**Done when**:

- [ ] new tests: `a_digital_only_instant_leaves_no_journal_entry` (`journaled_nets` and `Queue::journal_len` are 0 after every instant), `a_mixed_run_keeps_its_checkpoint_and_rewind`
- [ ] the existing transient and retake tests pass unedited
- [ ] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `fix(solver): a digital-only step takes no mark it can never restore`

---

#### T12: `advance_instant`: the look-ahead one instant at a time

**What**: Add `AdvanceStep` and `EngineDigital::advance_instant(to)`: one iteration of today's loop (`Ran(tick)`, `Reached`, `Landing`, `Final`). `advance` is the loop over it and keeps its result.
**Where**: `crates/piperine-digital-solver/src/engine/advance.rs`
**Depends on**: T11
**Reuses**: `EngineDigital::advance`
**Requirement**: DP-08
**Executor**: Sonnet

**Done when**:

- [ ] new engine tests: `the_instants_of_an_advance_are_the_steps_of_advance_instant`, `a_landing_instant_is_rewound_and_reported_once`
- [ ] `tests/engine/advance.rs` passes unedited
- [ ] Gate check passes: Quick (`cargo test -p piperine-digital-solver`)

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(digital): the look-ahead advances one instant at a time`

---

#### T13: `InstantDelivery`: records reach the sink per instant

**What**: Add the trait `InstantDelivery` and give `DigitalSide::advance` a delivery. `DigitalSolverAdapter` loops over `advance_instant` and calls it after each instant that ran; `SinkDelivery` implements it: with no unknown it collects and flushes up to the instant's time, with unknowns it only collects. The horizon cap stays the step's end.
**Where**: `crates/piperine-solver/src/protocol/sides.rs`
**Depends on**: T12
**Reuses**: T12; `SinkDelivery::collect`, `flush`
**Requirement**: DP-08, DP-09
**Executor**: Sonnet

**Done when**:

- [ ] new tests: `a_digital_only_run_delivers_each_instant_before_the_next` (a sink that counts the instants finished and undelivered at each observation: at most one), `the_sequence_at_the_sink_is_the_sequence_of_one_flush` (pinned list), `the_instants_before_a_landing_are_delivered_when_it_runs`, `a_stopped_digital_only_run_has_delivered_every_finished_instant` (by the stop path T1 named), `a_horizon_reader_in_a_digital_only_run_reads_the_steps_end`
- [ ] every implementation of `DigitalSide` in the tree builds; no assertion of an existing test is edited
- [ ] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `feat(solver): a digital-only run delivers each instant as it finishes`

---

#### T14: `PendingChanges`: the recorder folds

**What**: Replace `Recorder::changes` with `PendingChanges`: per column the latest change at or before each grid row still to be made, a grid row written as soon as a change arrives past it; with no grid the latest change per column. `apply` and `settle` read it.
**Where**: `crates/piperine-api/src/recorder.rs`
**Depends on**: T13
**Reuses**: `Recorder::apply`, `on_grid`, `settle`
**Requirement**: DP-31
**Executor**: Sonnet

**Done when**:

- [ ] inline tests: `the_recorder_holds_one_change_per_column_and_pending_row`, `a_net_that_changes_many_times_between_rows_prints_the_rows_of_today` (on a grid and without one)
- [ ] `cargo test -p piperine-api --test records` passes unedited
- [ ] Gate check passes: Quick (`cargo test -p piperine-api`)

**Tests**: unit
**Gate**: quick

**Commit**: `fix(api): the table recorder keeps one change per column and row`

---

#### T70: A table file and a record file, written as the run goes

**What**: Two optional host fields of `RequestOptions`, `table_file` (the grid rows as CSV, the header and number format of the CLI's `--csv`, each row appended as made) and `record_file` (the records as JSON Lines, the `JsonRecord` form, each appended as delivered). One writer per format, in `piperine-api` (`CsvTable`, `JsonRecord`, `RenderNumber`, `TableFile`, `RecordFile`); the CLI uses them and `--csv` streams with the same bytes. The Python host takes both as keywords. A table with a composite column is written whole at the run's end (its header is derived from the rows): `GAPS.md`.
**Where**: `crates/piperine-api/src/`, `crates/piperine-cli/src/`, `crates/piperine-python/`
**Depends on**: T14
**Reuses**: `Recorder`, `JsonRecord`, the CLI's writers
**Requirement**: DP-38
**Executor**: Sonnet

**Done when**:

- [ ] a session test: each file equals, byte for byte, what the writers make of the same run
- [ ] a session test: with both files named the recorder's in-memory table stays empty
- [ ] `cargo test -p piperine-cli` passes unedited
- [ ] `host_surface.tsv`, the keywords and the facade carry the two fields
- [ ] Gate check passes: Quick (`cargo test -p piperine-api`, `-p piperine-cli`)

**Tests**: integration
**Gate**: quick

**Commit**: `feat(api): a run writes its table and its records to files as it goes`

---

#### T15: DP-P1 measured

**What**: Run the heap target with `DIGITAL_BENCH_LONG=1` and the timed target with `DIGITAL_BENCH_LONG=1 DIGITAL_BENCH=counter64`, each alone. Paste the gate lines into `diagnosis.md` under "DP-P1". Replace the expected lines of C1 to C3 with the lines printed.
**Where**: `.specs/features/digital-performance/diagnosis.md`
**Depends on**: T70
**Reuses**: T5, T7
**Requirement**: DP-06, DP-07
**Executor**: Sonnet

**Done when**:

- [x] `GATE DP-P1.1 counter64 ... PASS` (20 000 000 cycles under 2 GiB, the probe equal to the cycles; PASS again after the judge's fix of 2026-12-08)
- [ ] `GATE DP-P1.2 counter64 ... <= 16 MiB PASS` and `GATE DP-P1.3 flops1000 ... <= 16 MiB PASS`
- [ ] `counter64` at 20 000 000 cycles with both files named: the peak stays flat against 2 000 000 cycles, and a gain line against the post-ABI baseline is printed
- [ ] a `FAIL` is fixed in the task that owns the cause, or reported; the bound is never changed
- [ ] Gate check passes: Bench (the two long runs, one at a time)

**Tests**: none
**Gate**: bench

**Commit**: `docs(specs): DP-P1 measured, a 20 M-cycle run in bounded memory`

---

### Phase 3: DP-P2: the quadratic paths

#### T16: The `HORIZON` fixed point over its readers only

**What**: `ReactionReading::reads_horizon`, set at bind from the reaction's reads. `cut_horizon` iterates over the reversible jobs that read `HORIZON`; with none it does not run. `EarliestDues` (the two earliest due ticks of the microstep and the job of the earliest) replaces `LatestCalls::earliest_other`.
**Where**: `crates/piperine-digital-solver/src/run.rs`
**Depends on**: T15
**Reuses**: `ReactionRun::call_all`, `cut_horizon`; SA §4.1
**Requirement**: DP-11, DP-35
**Executor**: Sonnet

**Done when**:

- [x] new engine tests with scripted fixtures: `only_the_reactions_that_read_horizon_are_called_again` (J reactions, no reader: J calls; one reader: J plus its re-calls; the reader and the J reactions are fixture devices of `piperine-device-fixtures`, bound by the solver test; this is the whole proof of DP-P2 AC 9, the bench case having moved to `device-plugins`), `a_reader_reads_the_cap_the_scan_gave`
- [x] the existing `HORIZON` and `IRREVERSIBLE` tests pass unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): the HORIZON fixed point re-calls only its readers`

---

#### T17: `PendingByTarget`: transport per target

**What**: Index the pending commits by `(net, element)`. `Queue::push` and `cancel` visit the due lists of their own target only; `take_due` moves the list into its `Undo::Taken` entry instead of cloning it. `Queue::visited_by_last_push` is a diagnostic, as `journal_len` is.
**Where**: `crates/piperine-digital-solver/src/queue.rs`
**Depends on**: T16
**Reuses**: `Pending::removed_by`; SA §4.2
**Requirement**: DP-12
**Executor**: Sonnet

**Done when**:

- [x] new tests: `a_push_visits_only_the_pending_commits_of_its_target`, `a_rewind_restores_the_index_with_the_lists`
- [x] `tests/engine/queue.rs` and `checkpoint.rs` pass unedited
- [x] Gate check passes: Quick (`cargo test -p piperine-digital-solver`)

**Tests**: integration
**Gate**: quick

**Commit**: `perf(digital): transport visits the pending commits of one target`

---

#### T18: `SettleSlots`: the due commits settle in O(K)

**What**: `EngineDigital::apply_due` finds the slot of a due commit through `SettleSlots` (indexed by net id, stamped per microstep; a small map by element for an array net). The order of the settled nets stays the order of each net's first commit.
**Where**: `crates/piperine-digital-solver/src/engine/instant.rs`
**Depends on**: T17
**Reuses**: `apply_due`; SA §4.5
**Requirement**: DP-32
**Executor**: Sonnet

**Done when**:

- [x] new test: `the_commits_due_at_a_microstep_settle_with_one_lookup_each` (a diagnostic counter)
- [x] the settle and array tests pass unedited
- [x] Gate check passes: Quick (`cargo test -p piperine-digital-solver`)

**Tests**: integration
**Gate**: quick

**Commit**: `perf(digital): the commits due at a microstep settle in linear time`

---

#### T19: `ObservedEvent`: observations by id

**What**: The engine's buffer holds `ObservedEvent` (net ids, instance positions, a record's stream net). `ObserveObservation` stays the public, named form, built by `drain` and `observations()`. A second drain, `drain_events`, hands the adapter ids, and `DigitalSolverAdapter::drain` reads the crossing flag by id. The sort inside a microstep still compares the names, taken from the plan (T20 replaces it).
**Where**: `crates/piperine-digital-solver/src/observe.rs`
**Depends on**: T18
**Reuses**: `ObservationBuffer`; SA §4.4, §5.4
**Requirement**: DP-13
**Executor**: Sonnet

**Done when**:

- [x] new test: `an_observation_is_named_only_when_it_is_drained`
- [x] every existing test that reads `observations()` passes unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): observations carry ids and are named at the edge`

---

#### T20: `NameRanks`: the sort of a microstep by rank (Opus)

**What**: Compute `NameRanks` once at bind (the rank of every net name, instance path and record stream path in today's text order) and sort a microstep's observations by `ObservationOrder` (`(kind, rank, statement)`). An element change compares by its text `name[element]`, built for the comparison only.
**Where**: `crates/piperine-digital-solver/src/plan.rs`
**Depends on**: T19
**Reuses**: T19; `ObserveObservation::key`
**Requirement**: DP-13
**Executor**: Opus

**Done when**:

- [x] new test: `the_order_by_rank_is_the_order_by_name` over names that interleave under text order (`a`, `a[10]`, `a[2]`, `aB`, `a_b`, an instance path equal to a net name)
- [x] every existing order test passes unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): a microstep's observations sort by rank`

---

#### T21: `NetNames` and `NetLayouts`: a host write without a scan

**What**: Build a name index and a layout per net at bind; `DigitalPlan::net_layout` and the name lookup of `BindBound::net_bytes` and of a host write use them.
**Where**: `crates/piperine-digital-solver/src/plan.rs`
**Depends on**: T20
**Reuses**: SA §4.3
**Requirement**: DP-13
**Executor**: Sonnet

**Done when**:

- [x] new plan test: `a_host_write_finds_its_net_and_layout_without_a_scan` (a diagnostic counter of scans stays 0)
- [x] `cargo test -p piperine-solver` passes unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): a host write finds its net and layout by index`

---

#### T22: DP-P2 measured (heavy)

**What**: Run the timed bench for `flops` and `pipeline`, then `DIGITAL_BENCH_HEAVY=1 DIGITAL_BENCH=flops100000` alone. Paste the lines into `diagnosis.md` under "DP-P2"; replace the expected lines of C8 to C10.
**Where**: `.specs/features/digital-performance/diagnosis.md`
**Depends on**: T21
**Reuses**: T5
**Requirement**: DP-10
**Executor**: Sonnet

**Done when**:

- [ ] (FAIL 2.42x, reported) `GATE DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 PASS`, `GATE DP-P2.2 pipeline1000 ns/stage <= 1.5 * pipeline100 PASS`
- [ ] (SKIPPED: front end of the 100 000 case, reported) heavy, alone: `GATE DP-P2.3 flops100000 ns/flop <= 1.5 * flops100 PASS`, or the case's failure to compile reported to the user
- [ ] Gate check passes: Bench, then Bench-heavy

**Tests**: none
**Gate**: bench-heavy

**Commit**: `docs(specs): DP-P2 measured, a flat cost per flop`

---

### Phase 4: DP-P3: the call path, the ABI side

#### T23: `FunctionCall` and `ReactionCall` (Opus)

**What**: `CallBuffers` replaces `EvaluateBuffers`: reused pointer lists for functions and reactions and the failure message, of which only `code` and `length` are reset per call. `DeviceHandle::function_call` and `reaction_call` return `FunctionCall<'h, 'b>` and `ReactionCall<'h, 'b>` (`read`, `write`, `run`), which check each buffer's length against `FrameLengths`. `evaluate`, `evaluate_packed` and `react` are written over the same buffers.
**Where**: `crates/piperine-abi/src/caller.rs`
**Depends on**: T22
**Reuses**: `evaluate_packed`; `FrameLengths`; design.md §6.1
**Requirement**: DP-15, DP-16
**Executor**: Opus

**Done when**:

- [x] new `thunks` tests: `a_call_object_gives_the_results_of_the_slice_call` for every fixture device, `a_buffer_of_the_wrong_length_is_refused_as_before`, `a_reaction_call_reuses_its_pointer_list`
- [x] the raw layout, `MAJOR`, `MINOR` and the symbol are unchanged; `contract` passes unedited
- [x] `unsafe` appears in `raw.rs`, `thunk.rs` and `caller.rs` only
- [x] Gate check passes: Quick (`cargo test -p piperine-abi`), then Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(abi): call objects that reuse their buffers`

---

#### T24: No lock on an unshared handle (Opus)

**What**: Move `CallBuffers` behind an `Arc::get_mut` fast path: a handle nobody shares reaches its buffers through `&mut self` with no lock. A shared handle keeps its `Mutex`; `DeviceHandle::hold` returns a guard the caller keeps for an instant, so the lock is taken at most once per instant.
**Where**: `crates/piperine-abi/src/caller.rs`
**Depends on**: T23
**Reuses**: T23; `DeviceHandle::share`
**Requirement**: DP-16
**Executor**: Opus

**Done when**:

- [x] new `thunks` test: `an_unshared_handle_takes_no_lock_and_a_shared_one_one_per_instant` (a lock counter in the test build)
- [x] the analog side's call sites build and pass unedited
- [x] Gate check passes: Quick (`cargo test -p piperine-abi`), then Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(abi): an unshared device handle takes no lock`

---

#### T25: `FrameWindow`: lenses that own no vector (Opus)

**What**: `FrameWindow` holds the raw frame's pointer lists and the `FrameLengths` row of the entry. `FunctionFrameLens` and `ReactionFrameLens` hold one and cut a slice per access; `Thunk::cut`, `cut_mut` and the lenses' vectors are removed. The unwind guard per entry stays.
**Where**: `crates/piperine-abi/src/thunk.rs`
**Depends on**: T24
**Reuses**: `Thunk::guarded`; `lens.rs`
**Requirement**: DP-33
**Executor**: Opus

**Done when**:

- [x] the `contract` and `thunks` targets pass unedited, `a_value_is_read_and_written_through_an_unaligned_pointer` included
- [x] new test: `a_position_past_the_frame_is_the_fault_of_before`
- [x] `AbiSource::FILES` and the transpile goldens follow if a printed identifier moved; no golden value changes
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `perf(abi): the lenses cut a frame per access`

---

#### T26: `InlineCommit`: the runtime's commit list on the stack

**What**: `runtime::Commits` holds `InlineCommit` entries (bytes inline up to 16, heap beyond) in a fixed run of eight with a spill beyond it. `Carried::pin` writes into the entry. Add the target `call_path` with `HeapCounter` as its allocator: a device type made with `DeviceImplementation`, in process, called through `DeviceHandle`.
**Where**: `crates/piperine-transpile/src/runtime/commits.rs`
**Depends on**: T25
**Reuses**: T3, T23, T25; `Commits::flush`
**Requirement**: DP-33
**Executor**: Sonnet

**Done when**:

- [x] new target test: `a_function_and_a_reaction_with_one_small_commit_allocate_nothing`
- [x] inline tests: `the_ninth_commit_spills_and_keeps_its_order`, `a_commit_of_seventeen_bytes_goes_to_the_heap`, `a_body_that_faults_commits_nothing`
- [x] `data/target_plan.tsv` lists `call_path`; the goldens move by the runtime's text only
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `perf(transpile): a reaction's commits are held inline`

---

### Phase 5: DP-P3: the call path, the solver side

#### T27: `CommitBytes`: a commit's bytes inline

**What**: `CommitBytes` (inline up to 16 bytes, heap beyond) holds the bytes of `Planned` and `Pending`.
**Where**: `crates/piperine-digital-solver/src/commit_bytes.rs`
**Depends on**: T26
**Reuses**: `Pending`, `Planned`
**Requirement**: DP-15
**Executor**: Sonnet

**Done when**:

- [x] inline tests: `sixteen_bytes_are_inline`, `seventeen_are_on_the_heap`, `equal_bytes_are_equal_whatever_their_storage`
- [x] the queue and checkpoint tests pass unedited
- [x] Gate check passes: Quick (`cargo test -p piperine-digital-solver`)

**Tests**: unit
**Gate**: quick

**Commit**: `perf(digital): a pending commit holds its bytes inline`

---

#### T28: `CallPlan`: a function call that allocates nothing (Opus)

**What**: Build a `CallPlan` per function at bind (`ReadPlace`, `WritePlace`) and one `CallScratch` per engine. `FunctionRun::call_function` fills the scratch, hands store reads to `FunctionCall::read` as the store's own slices, runs, and writes each changed buffer through `write_net`. `Vec<Out>`, the `Aligned` buffers of a call and the per-call vectors are removed. The relax passes use the same path.
**Where**: `crates/piperine-digital-solver/src/call_plan.rs`
**Depends on**: T27
**Reuses**: T23; `InstanceReading`; `CellReader`; design.md §6.4
**Requirement**: DP-15, DP-16
**Executor**: Opus

**Done when**:

- [x] new engine tests: `the_call_plan_is_built_once_at_bind` (a diagnostic counter of shape readings stays at its bind value over a run), `a_function_that_reads_the_net_it_writes_reads_the_value_before_the_call`, `a_function_call_allocates_nothing` (the engine's scratch capacities are unchanged over 1 000 calls)
- [x] `tests/engine/functions.rs`, `relax.rs` and `tests/plan/array_nets.rs` pass unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): a function call reads the store in place`

---

#### T29: The reaction call and its commits from the `CallPlan` (Opus)

**What**: `ReactionRun::call_reaction` borrows the instance's reading and bindings; `CommitCheck` reads statements, pin names, element counts and record streams from the `CallPlan` by reference; `MicrostepScratch` reuses the job list, the firing list, the horizons and the latest calls. No clone of a path, a pin table or a statement list per call; no `format!` per record.
**Where**: `crates/piperine-digital-solver/src/run.rs`
**Depends on**: T28
**Reuses**: T23, T27, T28; `CommitCheck`; SA §5.1
**Requirement**: DP-15, DP-16
**Executor**: Opus

**Done when**:

- [x] new engine tests: `a_reaction_call_clones_nothing_of_its_instance` (scratch capacities unchanged over 1 000 calls), `every_refusal_of_a_commit_has_the_text_of_before` (one case per refusal of `CommitCheck`)
- [x] `tests/engine/reactions.rs`, `instant.rs`, `round1.rs` pass unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): a reaction call borrows its plan`

---

### Phase 6: DP-P4: work proportional to activity, then the observations of DP-P3

#### T35: `EventReaders` and `FiredNets`

**What**: `PlanAnalysis` lists per event net the `(instance, reaction)` pairs it triggers. The engine keeps the event nets fired in the microstep; the firing list is their readers, sorted and deduplicated, computed once per microstep and shared by the landing test and the run.
**Where**: `crates/piperine-digital-solver/src/plan.rs`
**Depends on**: T29
**Reuses**: `Firing::fired_in`; `LandingTest`
**Requirement**: DP-19
**Executor**: Sonnet

**Done when**:

- [x] new engine tests: `the_reactions_of_a_microstep_come_from_the_fired_nets`, `a_reaction_on_two_events_that_both_fire_runs_once`, `the_settle_phase_lists_its_reactions_the_same_way`, and `every_reader_of_every_fired_net_runs_in_instance_order` (the order of the scan it replaces)
- [x] `reactions.rs`, `instant.rs`, `advance.rs` pass unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): the firing reactions come from the nets that fired`

---

#### T34: `DirtyOrder` replaces `DirtySet`

**What**: Dirty steps are positions of the order in a min-heap with a membership bit per step and a count. `FunctionRun::walk` pops in order; `is_empty` is O(1); `Mark` and `EngineCheckpoint` save the content. A relax step is one position.
**Where**: `crates/piperine-digital-solver/src/run.rs`
**Depends on**: T35
**Reuses**: `DirtySet`; `Dag::order`; SA §6
**Requirement**: DP-19, DP-34
**Executor**: Sonnet

**Done when**:

- [x] new engine tests: `the_functions_of_a_microstep_come_from_the_dirty_order` (a diagnostic counter of steps visited equals the steps run), `a_mark_and_a_due_test_cost_what_is_dirty`, `the_calls_of_a_seeded_design_are_those_of_the_full_walk` (the sequence recorded before the change, pinned)
- [x] `functions.rs`, `relax.rs`, `checkpoint.rs` pass unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): the dirty functions are a worklist in order`

---

#### T36: `ChangedNets`

**What**: `Store::write`, `write_element` and `fire` append the net to the microstep's change list (a stamp keeps it unique; a rewind truncates it). `scan_nets` and `settle_phase` read the list, sorted by id.
**Where**: `crates/piperine-digital-solver/src/store.rs`
**Depends on**: T34
**Reuses**: `scan_nets`; `Reached`
**Requirement**: DP-19
**Executor**: Sonnet

**Done when**:

- [x] new engine tests: `the_changes_of_a_microstep_come_from_the_changed_nets`, `a_rewound_microstep_leaves_no_changed_net`; fix after T71's heap run: `a_released_mark_leaves_only_the_current_microstep_listed` (the lists of T35 and T36 grew under a run that marks every step)
- [x] `tests/boundary/store.rs`, `tests/engine/instant.rs` pass unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): fired and boundary changes come from a change list`

---

#### T71: The indexed queue (Opus)

**What**: Replace the queue's maps with dense structures and stop allocating per push. The commits live in a slab of slots with a free list; `PendingByTarget` is a list per net id (a vector indexed by `DigitalNetId`; the targets of array elements keep an ordered map, they are rare), not a SipHash `HashMap`; the commits due at one instant are a list of slot ids in push order, and the instants pending are a sorted vector, not a `BTreeMap` of `BTreeMap`s. A list emptied by `take_due` goes back to a pool; `take_due` fills a vector the engine keeps (`take_due_into`). Same order semantics: C2 within an instant, C3 transport over the commits of the target alone, `rewind` undoes each operation in place. Journaling under a mark may allocate, as today.
**Where**: `crates/piperine-digital-solver/src/queue.rs`, its call sites in `engine/instant.rs` and `engine.rs`
**Depends on**: T36
**Reuses**: T17 (`PendingByTarget`); `Journal`; design.md §7
**Requirement**: DP-12, DP-15
**Executor**: Opus

**Done when**:

- [x] new engine test: `a_push_allocates_nothing_once_the_queue_has_grown` (the queue's capacities are unchanged over 1 000 edges of a flop design)
- [x] `tests/engine/queue.rs` and `tests/engine/checkpoint.rs` pass unedited, every assertion kept
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): the queue is indexed by target and slot`

---

#### T72: Locality of the engine's state (Opus)

**What**: First measure: `perf stat -e cache-misses,cache-references,LLC-load-misses,LLC-loads,instructions,cycles` on the release bench binary, one case at a time, `flops1000` against `flops10000` and `chain1000` against `chain10000`. If the jump in cost per element from 1 000 to 10 000 tracks the LLC misses, lay out the per-instance state the engine touches per call (frames, reads and cells: what the profile shows in `call_function`, `call_reaction`, `CellReader` and `FrameBuffers::bytes`) contiguously, in instance order, in one arena, then measure again. If the misses do not explain the jump, write down what does, with the evidence, and stop at the measurement. The figures go into `diagnosis.md` under "Locality (T72)".
**Where**: `.specs/features/digital-performance/diagnosis.md`; when the layout is made, `crates/piperine-digital-solver/src/call_plan.rs`, `run.rs` and `store.rs`
**Depends on**: T71
**Reuses**: T28 (`CallPlan`, `CallScratch`); T29; design.md §7
**Requirement**: DP-10, DP-28
**Executor**: Opus

**Done when**:

- [x] the `perf stat` counters of the four cases are in `diagnosis.md`, with misses per element and cycles per element at 1 000 and 10 000
- [x] either the layout is made and measured again, or the cause of the jump is written down with its evidence
- [x] with a layout: every existing engine test passes unedited
- [x] Gate check passes: Engine (with a layout), Build (measurement only)

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): the state an instance call touches is laid out together` (with a layout) or `docs(specs): locality measured after T71` (measurement only)

---

#### T73: The bound call (Opus)

Added 2026-12-08 during the AFK run, after T72's profile (diagnosis.md, "Locality (T72)": 75 % of `call_function`'s L3 misses are in `DeviceHandle`).

**What**: The per-call state of a `DeviceHandle` is resolved once, at bind, and kept with the call plans. `piperine-abi`'s caller gains `BoundFrames`: `bind_function` and `bind_reaction` take a frame's call site and buffer lengths from the shape once (a shape the view cannot read, a missing function or reaction, or a shape share is the refusal, at bind), and `function_call` and `reaction_call` build a call from the frame with no read of the handle's `FrameLengths` and no `Arc` deref, the lengths read from the frames' table and the pointer lists from one set of `CallBuffers` beside it. A share gets a role: `Caller`, `Sole` (`calling_alone`, when no other share calls; a share of it is a shape share) and `Shape` (`share_shape`; every call through it is refused). Bind gives the analog side a shape share of an instance with no analog function; the engine takes the calling share of each instance into its call scratch and leaves a shape share in `DigitalInstancePlan::handle`; a sensitivity evaluation goes through `DigitalPlan::evaluate`. A call of a `Sole` share takes no lock (DP-P3 AC 5, first half); a call of a `Caller` share takes the instance's lock per call: a hold across the instant is a guard on the instance that would live in the engine while the engine is borrowed for the instant, and the analog side may evaluate the instance between two microsteps of that instant, so the lock stays per call for an instance both sides call.
**Where**: `crates/piperine-abi/src/caller.rs`; `crates/piperine-solver/src/circuit/bind.rs`, `analyses/sensitivity.rs`; `crates/piperine-digital-solver/src/call_plan.rs`, `plan.rs`, `run.rs`
**Depends on**: T72
**Reuses**: T28 (`CallPlan`, `CallScratch`); T72 (the call-plan tables); design.md §7
**Requirement**: DP-10, DP-16, DP-28
**Executor**: Opus

**Done when**:

- [x] no call through a bound frame reads `FrameLengths` or takes the lock of an instance the digital side calls alone: new `piperine-abi` tests `a_bound_frame_of_a_share_that_calls_alone_gives_the_results_of_a_call_and_takes_no_lock` and `a_bound_frame_of_an_instance_another_share_calls_takes_its_lock_for_each_call`
- [x] `tests/thunks` of `piperine-abi`, every engine test and every solver test pass unedited
- [x] the gain line, pinned, with the L3 misses per element of flops10000 and chain10000 against T72
- [x] Gate check passes: Engine, Build

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): a call reaches its instance through a frame bound once`

---

#### T30: `WatchSet` and `ObservationBytes`

**What**: `WatchSet` (a flag per net, per record net, and `commits`) is set through `EngineDigital::watch`; by default everything is watched. `write_net`, `write_element`, `fire_net` and `queue_commit` build an `ObservedEvent` only when the flag is set; the bytes of changes and records go into `ObservationBytes`, one arena per microstep.
**Where**: `crates/piperine-digital-solver/src/observe.rs`
**Depends on**: T73
**Reuses**: T19, T20
**Requirement**: DP-17
**Executor**: Sonnet

**Done when**:

- [x] new engine tests: `an_unwatched_net_builds_no_observation`, `the_watched_sequence_is_the_subsequence_of_the_whole`, `the_analog_boundary_and_a_host_waiter_are_always_seen`
- [x] with the default set every existing test passes unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): only a watched net is observed`

---

#### T31: `SinkInterest`: a sink states what it reads

**What**: Add `SinkInterest` (`Everything`, `Selected { nets, streams, traces }`) and `Sink::interest`, default `Everything`. `Protocol::set_sink` passes it to `DigitalSide::watch`, and the adapter to `EngineDigital::watch` by net id.
**Where**: `crates/piperine-solver/src/protocol/sink.rs`
**Depends on**: T30
**Reuses**: T30; OQ2(a)
**Requirement**: DP-17, DP-01
**Executor**: Sonnet

**Done when**:

- [x] new tests: `a_sink_that_states_nothing_reads_everything`, `a_sink_that_selects_reads_its_nets_and_streams_in_the_order_of_the_whole`
- [x] every existing sink of the tree keeps the default and its tests pass unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `feat(solver): a sink states what it reads`

---

#### T32: The host library states its interest

**What**: `RecordDelivery::interest` answers `Selected` with the run's printed nets, the streams it keeps and `traces`.
**Where**: `crates/piperine-api/src/record.rs`
**Depends on**: T31
**Reuses**: T31; `Recorder::by_path`; `Streams`
**Requirement**: DP-17, DP-01
**Executor**: Sonnet

**Done when**:

- [x] new `records` tests: `a_run_reads_its_printed_nets_and_its_streams`, `the_table_and_the_records_of_a_run_are_those_of_a_sink_that_reads_everything` (over the digital corpus of `records`)
- [x] `cargo test -p piperine-api` passes unedited
- [x] Gate check passes: Quick (`cargo test -p piperine-api`), then `cargo test -p piperine --test integrated`

**Tests**: integration
**Gate**: quick

**Commit**: `perf(api): a run observes only what it prints and records`

---

#### T33: DP-P3 measured

**What**: Run the timed bench (every case but the heavy ones) and the heap target, each alone. Paste the lines into `diagnosis.md` under "DP-P3"; replace the expected lines of C17 to C19.
**Where**: `.specs/features/digital-performance/diagnosis.md`
**Depends on**: T32
**Reuses**: T5, T7
**Requirement**: DP-14, DP-15
**Executor**: Sonnet

**Done when**:

- [x] `PRINT DP-P3.1 <case> ns/call=... baseline=... factor=...` for every case, and `PRINT DP-P3.2 dpwm ns/call=... commits/edge=...`
- [ ] `GATE DP-P3.3 counter64 allocations/call < 0.01 PASS` and `GATE DP-P3.3 dpwm allocations/call < 0.01 PASS`
- [x] a factor under 1 against the baseline on any case is reported to the user with the profile of that case
- [ ] Gate check passes: Bench, then the heap target

**Tests**: none
**Gate**: bench

**Commit**: `docs(specs): DP-P3 measured, a call path that allocates nothing`

---

#### T37: DP-P4 measured

**What**: Run the timed bench for `counter64` and `sparse10000`. Paste the lines into `diagnosis.md` under "DP-P4"; replace the expected line of C24. This is the event engine that DP-P5 is held to: record the commit hash as the oracle's.
**Where**: `.specs/features/digital-performance/diagnosis.md`
**Depends on**: T33
**Reuses**: T5
**Requirement**: DP-18
**Executor**: Sonnet

**Done when**:

- [ ] `GATE DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 PASS`
- [x] `cargo test -p piperine --test integrated` passes
- [ ] Gate check passes: Bench

**Tests**: none
**Gate**: bench

**Commit**: `docs(specs): DP-P4 measured, idle logic costs nothing`

---

#### T75: No allocation per call (Opus)

Added 2026-12-08 during the AFK run, after T37 (diagnosis.md, "DP-P3 measured": 2.43 and 3.92 allocations per call left, by site; "T37: where DP-P3 and DP-P4 leave us": every target missed).

**What**: Every site of "DP-P3 measured" stops allocating per call once the run has grown: each reuses a buffer owned by its type, cleared and not freed, or a dense indexed set like T71's. The sites: `EngineDigital::microsteps` (the `BTreeSet`s of `Reached`, `analog_values`, `list_firings`), `apply_due` (the `Vec<Settled>` per microstep and the `to_vec` of each written net's bytes), the owner's `mark` per accepted step (`dirty.content`, `passing.clone`, `settle_commits.clone`: an undo log or generation counters where the checkpoint semantics allow, a reused buffer where they do not), `SinkDelivery::flush` (its `stream`), and the host's record decode (`Streams::record`, `Statements::of`, the `format!` of the stream path, `RecordDelivery::observe`). Same semantics everywhere. A site that cannot reach zero (a stream the user keeps, which grows) is named with the reason; the bound is not moved.
**Where**: `crates/piperine-digital-solver/src/engine/instant.rs`, `engine.rs`, `run.rs`, `plan.rs`; `crates/piperine-solver/src/protocol/sink.rs`, `analyses/transient.rs`, `analyses/adapters.rs`; `crates/piperine-api/src/record.rs`
**Depends on**: T37
**Reuses**: T71 (dense indexed structures, `take_due_into`); T28 (`CallScratch`); design.md §7
**Requirement**: DP-15
**Executor**: Opus

**Done when**:

- [x] `GATE DP-P3.3 counter64 allocations/call = <n> < 0.01 PASS` and the same for `dpwm` (the heap target, short mode), or the site that cannot reach zero named with its reason
- [x] every engine, checkpoint, solver and record test passes unedited, every assertion kept
- [x] the gain line, pinned, against T37 and Verilator
- [x] Gate check passes: Engine, then the heap target

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): a call allocates nothing once the run has grown`

---

#### T76: Idle logic costs nothing per cycle (Opus)

Added 2026-12-08 during the AFK run, after T37 (diagnosis.md, "DP-P4 measured": sparse10000 is 14.2x counter64, bound 1.2x).

**What**: Profile `sparse10000` against `counter64`, pinned (`perf record -g`, call graph). Find what still scales with the design's size when almost nothing is active, and remove it, so the work per cycle follows the activity; measure again. If what remains is only the fixed per-instance bind state touched once per cycle and fusion is the only fix, write that down with the evidence and stop at the measurement. The figures go into `diagnosis.md` under "Idle logic (T76)".
**Where**: `.specs/features/digital-performance/diagnosis.md`; with a fix, the engine files the profile names (`crates/piperine-digital-solver/src/`)
**Depends on**: T75
**Reuses**: T34 to T36 (the worklists); T71; design.md §7
**Requirement**: DP-18, DP-34
**Executor**: Opus

**Done when**:

- [x] the profile of both cases is in `diagnosis.md`, with what scales with the design's size
- [x] either `GATE DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 PASS`, or what remains written down with its evidence (diagnosis.md, "Idle logic (T76)": the per-cycle cost follows the activity; a per-run fixed cost of about 50 ms is left)
- [x] with a fix: every engine test passes unedited (no fix: measurement only)
- [x] Gate check passes: Engine (with a fix), Build (measurement only)

**After T76** (2026-12-09, the coordinator's decision while the user was AFK): DP-P4 bounds the cost per cycle, so the bench times the cycle window only, for every case alike (from the start's step to the last step); the setup and the teardown print apart (`PRINT run <case> setup_ms= teardown_ms=`). Commit `test(bench): time the cycle window; ...`. Under it `GATE DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 PASS` (1 812 against 1 652, 1.10x; bound not moved). The fixed cost is the GAPS row of T68.

**Tests**: integration
**Gate**: engine

**Commit**: `perf(digital): idle logic costs nothing per cycle` (with a fix) or `docs(specs): idle logic measured after T75` (measurement only)

---

### Phase 7: DP-P5: the fusion plan

#### T38: `FusionExclusion`: which instances may be fused (Opus)

**What**: Create `fusion/` in `piperine-plan` with `FusionExclusion` and `FusionCandidates::of(&Ir, plans)`: for each placed instance, fusable or the first exclusion of design.md §8.1 that holds for its body (`AnalogPart`, `DelayedCommit`, `ReadsHorizon`, `ResolvedNet`, `TimerOrSettle`, `ArrayCarrier`, `SessionParameter`), each with the text the report prints. An `emit` is no exclusion.
**Where**: `crates/piperine-plan/src/fusion/exclusion.rs`
**Depends on**: T76
**Reuses**: `BodyPlan`; `Body::events`, `drives`, `carriers`
**Requirement**: DP-24, DP-25
**Executor**: Opus

**Done when**:

- [x] tests of `piperine-plan` on IRs built from source: `every_exclusion_leaves_its_instance_out_with_its_reason` (one design per variant), `a_reaction_that_emits_is_fused`, `the_oscillator_is_left_out_for_its_delay`
- [x] Gate check passes: Quick (`cargo test -p piperine-plan`)

**Tests**: integration
**Gate**: quick

**Commit**: `feat(plan): which instances a fused domain may hold`

---

#### T39: `DomainGrouping`: the domains (Opus)

**What**: Group the candidates (design.md §8.1 step 2): union-find by watched nets, combinational instances, then `SharedWriter`, `FalseLoop` and `JoinsTwoDomains`, repeated until it holds. Yields `FusedDomain`s (members in instance order, the outside trigger nets).
**Where**: `crates/piperine-plan/src/fusion/grouping.rs`
**Depends on**: T38
**Reuses**: T38; `InstanceHandle::net`
**Requirement**: DP-20, DP-24
**Executor**: Opus

**Done when**:

- [x] tests: `two_clocks_are_two_domains`, `a_register_that_triggers_a_member_joins_its_domain`, `a_chain_of_definitions_joins_the_domain_that_feeds_it`, `a_commit_shared_with_an_outside_writer_leaves_its_instance_out`, `fusing_never_closes_a_loop_through_an_unfused_definition`, `the_dpwm_and_its_monitor_are_one_domain`, `a_design_with_no_fusable_logic_has_no_domain`
- [x] Gate check passes: Quick (`cargo test -p piperine-plan`)

**Tests**: integration
**Gate**: quick

**Commit**: `feat(plan): fusable instances grouped into domains`

---

#### T40: `FusedState` and `FusedBoundary` (Opus)

**What**: Per domain: the internal nets and the boundary nets; the layout of `registers` (a slot per committed internal net at its alignment, previous slots, the commit mask) and of `derived` (definition slots in order, `changed` bytes, trigger bytes); each slot's name, initial value and writer kind.
**Where**: `crates/piperine-plan/src/fusion/state.rs`
**Depends on**: T39
**Reuses**: T39; `PinLayout`, `CarrierLayout`
**Requirement**: DP-21
**Executor**: Opus

**Done when**:

- [x] tests: `an_internal_net_is_a_slot_and_a_net_read_outside_is_a_boundary_pin`, `every_slot_is_aligned_and_none_overlap`, `a_register_whose_previous_is_read_has_a_previous_slot`, `the_initial_block_holds_each_members_initial_value`, `a_members_param_is_a_boundary_input`
- [x] Gate check passes: Quick (`cargo test -p piperine-plan`)

**Tests**: integration
**Gate**: quick

**Commit**: `feat(plan): the flat state of a fused domain`

---

#### T41: `FusedOrder`, `FusedSchedule`, `FusedSites` (Opus)

**What**: The domain's definitions in topological order by the rule of `Dag::build` (components, ties by smallest member); the schedule as runs of one kernel over consecutive members; the event heads and reactions in `(instance, reaction)` order; `FusedSites` (per statement of the unit's reaction: member path, reaction, statement, record pin).
**Where**: `crates/piperine-plan/src/fusion/order.rs`
**Depends on**: T40
**Reuses**: T40; `crates/piperine-digital-solver/src/dag.rs`
**Requirement**: DP-20, DP-36
**Executor**: Opus

**Done when**:

- [x] tests: `the_static_order_of_a_domain_is_stored_in_its_plan`, `the_static_order_is_the_order_the_engine_walks` (compared with the bound unfused `Dag` of the same design), `consecutive_members_of_one_body_are_one_run`, `each_emit_has_a_site_naming_its_member`
- [x] Gate check passes: Quick (`cargo test -p piperine-plan`), then `cargo test -p piperine-digital-solver --test plan`

**Tests**: integration
**Gate**: quick

**Commit**: `feat(plan): the static order and the sites of a fused domain`

---

#### T42: `InputStability`, `FusionReport`, `FusionPlan::of` (Opus)

**What**: `InputStability` per boundary input (stable: every writer lands at an instant's first microstep, or none; a delay that is no literal greater than 0 is unstable). `FusionReport` (domains, closed or the unstable inputs, instances left and why; `text`). `FusionPlan::of(&Ir, plans)` assembles T38 to T41 and is deterministic.
**Where**: `crates/piperine-plan/src/fusion.rs`
**Depends on**: T41
**Reuses**: T41; `StatementPlan::min_after`
**Requirement**: DP-22, DP-24
**Executor**: Opus

**Done when**:

- [x] tests: `a_domain_behind_a_literal_delay_is_closed`, `a_domain_behind_an_expression_delay_is_not_and_names_the_input`, `the_report_lists_each_instance_left_out_with_its_reason`, `two_plans_of_one_design_are_equal`
- [x] Gate check passes: Quick (`cargo test -p piperine-plan`)

**Tests**: integration
**Gate**: quick

**Commit**: `feat(plan): the fusion plan of a design and its report`

---

#### T43: `FusedUnitPlan`: the unit's shape (Opus)

**What**: The ABI shape of a domain's unit (design.md §8.2): the pins in a fixed order, the functions `evaluate` and `events` and the reaction `react` (two functions: ABI §7.3 condition 1, design.md §8.8) with their reads, writes and statements, the parameter `pass_limit`; and the binding of each pin (a real net, or private). The shape passes the ABI's validator.
**Where**: `crates/piperine-plan/src/fusion/unit.rs`
**Depends on**: T42
**Reuses**: T42; `PlanShape`; `ShapeBuilder`
**Requirement**: DP-25
**Executor**: Opus

**Done when**:

- [x] tests: `the_shape_of_a_unit_is_valid`, `a_unit_has_its_definitions_its_event_heads_and_one_reaction`, `statement_zero_is_the_registers_and_each_emit_a_record_pin`, `a_combinational_domain_has_no_reaction`
- [x] Gate check passes: Quick (`cargo test -p piperine-plan`)

**Tests**: integration
**Gate**: quick

**Commit**: `feat(plan): a fused domain as one device shape`

---

### Phase 8: DP-P5: the generated unit

#### T44: `SlotAccess` and the kernels of definitions and event heads (Opus)

**What**: Create `print/fused/`. `SlotAccess` is the read binding of a member's code over its slot row (beside `FrameAccess`). `KernelPrinter` prints, once per member body, one kernel per undelayed drive and per event head, the body's own expressions through `ExpressionPrinter`. A form it does not print is `TranspileError::Unsupported`, which the plan turns into `FusionExclusion::UnprintedForm`.
**Where**: `crates/piperine-transpile/src/print/fused/kernel.rs`
**Depends on**: T43
**Reuses**: `DigitalPrinter::drive`, `bind`; `FrameAccess`
**Requirement**: DP-21, DP-03
**Executor**: Opus

**Done when**:

- [x] tests of `piperine-transpile`: `a_definition_kernel_computes_what_its_function_computes` and `an_event_kernel_fires_when_its_function_fires` (the kernel and the body's own function run on the same bytes, for every definition and event head of the bench cases and of `Dpwm`): a kernel has no ABI entry of its own, so both run through the compiled unit and landed with T46 (design.md §8.8, AFK decision 2026-12-09)
- [x] `the_generated_digital_code_has_no_hidden_known_flag`
- [x] Gate check passes: Golden (build; `piperine-plan`; `piperine-transpile` target by target, `golden` among them: the printers' text is unchanged)

**Tests**: integration
**Gate**: golden

**Commit**: `feat(transpile): member kernels over a flat state`

---

#### T45: The kernels of reactions (Opus)

**What**: `KernelPrinter` prints one kernel per member reaction: it reads the snapshot, writes its commits into `next`, sets its mask bits, fills its previous slots, and hands boundary commits and records to `PassGroups` with their statement of the unit. Two member statements on one slot apply in `(member statement index, instance, reaction)` order.
**Where**: `crates/piperine-transpile/src/print/fused/kernel.rs`
**Depends on**: T44
**Reuses**: T44; `DigitalPrinter::reaction`; `runtime::Commits`
**Requirement**: DP-21, DP-36
**Executor**: Opus

**Done when**:

- [x] tests: `a_reaction_kernel_commits_what_its_reaction_commits` (kernel against the body's reaction, same bytes, for the bench cases, `Dpwm` and `Never`): run through the compiled unit, it landed with T47 (design.md §8.8, AFK decision 2026-12-09)
- [x] tests: `a_fused_pass_reads_the_snapshot_then_applies_every_commit`, `two_statements_on_one_slot_apply_in_the_engines_order` (unit tests of `runtime::MemberCommits`), and every member reaction of the bench cases prints as a kernel (`the_generated_digital_code_has_no_hidden_known_flag`)
- [x] Gate check passes: Golden (build; `piperine-transpile` `--lib`, `digital`, `golden`)

**Tests**: integration
**Gate**: golden

**Commit**: `feat(transpile): member reactions as two-phase kernels`

---

#### T46: The schedule tables and `evaluate` (Opus)

**What**: `SchedulePrinter` prints the `FusedSchedule` as static tables. `FusedUnitPrinter` prints the unit's `evaluate` in the four steps of design.md §8.3 (register `changed` bytes with the initial-write rule, definitions in order, trigger bytes, boundary outputs and `trigger`).
**Where**: `crates/piperine-transpile/src/print/fused/unit.rs`
**Depends on**: T45
**Reuses**: T45; `ShapePrinter`
**Requirement**: DP-20, DP-21
**Executor**: Opus

**Done when**:

- [x] tests on a unit compiled in process: `evaluate_gives_each_internal_net_the_value_the_members_give`, `the_initial_write_marks_every_slot_that_has_an_initial_value`, `a_slot_changed_is_a_slot_whose_bytes_moved_in_this_microstep`, `the_tables_of_a_thousand_members_are_one_run` (and T44's two kernel tests, `fused_units.rs`); `a_member_reading_the_previous_of_a_definition_of_its_domain_stays_on_the_engine` (`piperine-plan`, the exclusion of design.md §8.8 T46)
- [x] Gate check passes: Golden (build; `piperine-plan`; `piperine-transpile` target by target)

**Tests**: integration
**Gate**: golden

**Commit**: `feat(transpile): a fused unit's function in a static order`

---

#### T47: `react`: pass 1, `PassGroups` and `FusedGuard` (Opus)

**What**: Print the unit's `react` for one pass: the reaction runs whose trigger bytes are set, then the group (the `registers` commit, or the zero-length marker when no mask bit is set; boundary commits; records). `runtime::PassGroups` holds groups inline as `Commits` does. `runtime::FusedGuard` keeps the ordinal of the running member and, on a fault or a panic, commits it through the `fault` statement and returns the member's fault unchanged. A `sim` record that finishes returns `ReactionOutcome::Finish`.
**Where**: `crates/piperine-transpile/src/print/fused/unit.rs`
**Depends on**: T46
**Reuses**: T46; `runtime::Commits`, `InlineCommit`
**Requirement**: DP-21, DP-36, DP-23
**Executor**: Opus

**Done when**:

- [x] tests on a unit compiled in process: `a_pass_that_commits_no_register_opens_its_group_with_the_marker`, `a_fault_in_a_member_names_its_ordinal_and_keeps_its_text`, `a_record_is_committed_once_through_its_site`, `one_edge_of_a_thousand_flops_is_one_registers_commit` (and T45's `a_reaction_kernel_commits_what_its_reaction_commits`, `fused_reactions.rs`)
- [x] Gate check passes: Golden (build; `piperine-transpile` `--lib`, `digital`, `golden`)

**Tests**: integration
**Gate**: golden

**Commit**: `feat(transpile): a fused unit's reaction, one pass`

---

#### T48: The pass loop in one call (Opus)

**What**: For a closed domain, `react` re-runs steps 1 to 3 of `evaluate` over `next` (a boundary input's `CHANGED` false) and the reaction runs, one group per pass, until no trigger byte is set, a pass faults or finishes (discarded with its records), or `pass_limit`. A domain that is not closed prints pass 1 only.
**Where**: `crates/piperine-transpile/src/print/fused/unit.rs`
**Depends on**: T47
**Reuses**: T47; design.md §8.4
**Requirement**: DP-22, DP-23
**Executor**: Opus

**Done when**:

- [x] tests on units compiled in process: `a_ripple_counter_returns_one_group_per_stage`, `a_single_clock_domain_returns_one_group`, `a_later_pass_that_faults_is_dropped_with_its_records`, `a_later_pass_that_finishes_is_dropped`, `the_loop_stops_at_the_pass_limit`, `a_domain_that_is_not_closed_returns_one_group`, and `a_later_pass_reads_the_definitions_of_its_own_microstep` (`fused_passes.rs`)
- [x] Gate check passes: Golden (build; `piperine-transpile` `--lib`, `digital`, `golden`)

**Tests**: integration
**Gate**: golden

**Commit**: `feat(transpile): a closed domain re-runs its order in one call`

---

#### T49: The library holds the units (Opus)

**What**: `LibraryPrinter::design` takes the `FusionPlan` and prints one module per domain after the bodies' own; `Compiled` implements `Modules::fused`; `shape_check` compares each unit's default shape with its `FusedUnitPlan`; the cache key covers the printed units. `Modules::fused` has a default that answers `None`. The transpile goldens gain the units of the designs that have domains; no existing module's text changes.
**Where**: `crates/piperine-transpile/src/print/library.rs`
**Depends on**: T48
**Reuses**: T43, T48; `shape_check.rs`; `cache.rs`
**Requirement**: DP-25
**Executor**: Opus

**Done when**:

- [x] tests: `every_compiled_unit_has_the_shape_of_its_plan`, `a_design_with_no_domain_prints_the_library_of_before` (byte-identical text), `the_interpreter_has_no_unit` (`fused_library.rs`)
- [x] a golden that gains a unit is re-pinned exactly, in this commit, and the diff holds additions only (none gains one: the five goldens are analog, design.md §8.8)
- [x] Gate check passes: Golden (build; `piperine-transpile` every target)

**Tests**: integration
**Gate**: golden

**Commit**: `feat(transpile): fused units in the device library`

---

### Phase 9: DP-P5: the solver's side

#### T50: `FusedUnit` and `NetSlice`: the engine's table

**What**: Add `fused.rs`: `FusedUnit` (its state, `fault` and `trigger` nets, `slots: Vec<NetSlice>`, `sites`, `members`), carried by `DigitalInstancePlan::fused`. `DigitalPlan::bind` checks it against the instance's shape and refuses a table that does not fit, by name. `EngineDigital::wait` on a plan that holds a unit is refused by name.
**Where**: `crates/piperine-digital-solver/src/fused.rs`
**Depends on**: T49
**Reuses**: `DigitalInstancePlan`; `NameRanks`
**Requirement**: DP-25
**Executor**: Sonnet

**Done when**:

- [x] `tests/plan` tests: `a_unit_table_that_does_not_fit_its_shape_is_refused`, `a_slot_past_its_state_net_is_refused`, `a_host_waiter_on_a_fused_plan_is_refused_by_name`
- [x] a plan with no unit binds and runs as before; every existing test passes unedited (the table is a bind argument, `DigitalPlan::bind_fused`, design.md §8.8)
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `feat(digital): the side table of a fused unit`

---

#### T51: `FusedDevice`: slices under their own names

**What**: `CircuitBuilder::fused_device` takes a `FusedDevice` (slots, sites, member paths) beside the module and ports and hands the engine its `FusedUnit`. `CircuitNet` resolves a member net's name to its slice: a host read and a probe read the slice; a host write of a register slot is a host commit at the slot's offset; of a derived slot it is refused with the error of a net a function drives.
**Where**: `crates/piperine-solver/src/circuit/builder.rs`
**Depends on**: T50
**Reuses**: T50; `BindBound::net_bytes`; `CircuitNet`
**Requirement**: DP-26, DP-27
**Executor**: Sonnet

**Done when**:

- [x] new solver tests with a hand-written two-slot unit fixture: `a_slice_is_read_by_its_members_name`, `a_host_write_of_a_register_slot_lands_on_its_bytes`, `a_host_write_of_a_derived_slot_is_refused_as_before`
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `feat(solver): a member net of a fused unit keeps its name`

---

#### T52: `SliceWatch`: a watched slice is observed

**What**: On a write of a state net the engine compares each watched slice before and after and observes a `Change` under the member net's rank; on the net's initial write, every watched slice that has an initial value. Unwatched slices cost nothing.
**Where**: `crates/piperine-digital-solver/src/observe.rs`
**Depends on**: T51
**Reuses**: T30, T50
**Requirement**: DP-17, DP-26
**Executor**: Sonnet

**Done when**:

- [x] engine tests with the unit fixture: `a_watched_slice_is_observed_under_its_own_name`, `an_unwatched_slice_builds_no_observation`, `the_initial_write_reports_each_watched_slice_with_an_initial_value`
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `feat(digital): changes of a fused slice are observed by name`

---

#### T53: `PassStamps` and `HeldObservations`: each pass at its microstep (Opus)

**What**: `CommitCheck` counts the groups of a unit's call by its statement-0 commits (a zero-length one is never queued). Group g of a call made at microstep n is due at (t, n + g); its records are observed at microstep n + g - 1 (`HeldObservations`); the call covers microsteps n + 1 to n + G - 1, where the unit's reaction is not listed (`PassStamps`). Both live with the queue's journal: a rewound instant forgets them. A device that is no unit keeps today's rule.
**Where**: `crates/piperine-digital-solver/src/fused.rs`
**Depends on**: T52
**Reuses**: T29, T50; `ReactionRun::queue_commit`; `Job::list`; design.md §8.4
**Requirement**: DP-22, DP-23, DP-27
**Executor**: Opus

**Done when**:

- [x] engine tests with a scripted unit fixture that returns chosen groups: `group_g_of_a_call_at_n_lands_at_n_plus_g`, `a_record_of_group_g_is_observed_at_n_plus_g_minus_one` (the `(tick, microstep)` of each observation equals the unfused fixture's), `a_covered_microstep_does_not_call_the_unit_again`, `after_its_last_group_a_unit_whose_trigger_fires_is_called`, `a_rewound_instant_forgets_its_groups_and_held_records`, `a_pass_of_records_only_keeps_no_microstep_alive`, `a_unit_still_live_at_the_bound_is_e0501_at_the_engines_microstep`
- [x] every existing engine test passes unedited
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `feat(digital): the passes of a fused unit land at their microsteps`

---

#### T54: Sites: records, faults and `E0501` by member (Opus)

**What**: A record commit of a unit is observed with the stream net and the `(reaction, statement)` of its `FusedSite`. A failed call whose last commit went through the `fault` statement is reported with `members[ordinal]` as its instance. `not_quiet` names, for a due `registers` commit, the member nets of the mask bits set in it.
**Where**: `crates/piperine-digital-solver/src/fused.rs`
**Depends on**: T53
**Reuses**: T53; `EngineDigital::not_quiet`; `DigitalError::device_fault`
**Requirement**: DP-23, DP-36
**Executor**: Opus

**Done when**:

- [x] engine tests with the unit fixture: `a_fused_record_names_its_members_stream_and_site`, `a_fault_of_a_member_is_reported_under_its_path`, `e0501_names_the_member_nets_due_at_the_bound`
- [x] Gate check passes: Engine

**Tests**: integration
**Gate**: engine

**Commit**: `feat(digital): a fused unit's records and errors name its members`

---

#### T55: The netlist places units (Opus)

**What**: `FusionChoice` (`Members`, `Units(mode)`) and `PlanNetlist::with_fusion`. With `Units`, each domain whose module `Modules::fused` supplies is placed through `fused_device` with its bindings, its `FusedDevice` and `pass_limit` set to the session's microstep bound; its members are not placed; a domain with no module is placed as members. With `Members` the circuit is today's.
**Where**: `crates/piperine-plan/src/netlist.rs`
**Depends on**: T54
**Reuses**: T43, T49, T51
**Requirement**: DP-25, DP-26
**Executor**: Opus

**Done when**:

- [x] `piperine-plan` circuit tests: `with_fusion_off_every_device_is_a_member`, `a_unit_is_one_device_and_a_foreign_device_is_never_fused`, `a_domain_with_no_module_is_placed_as_its_members`, `the_pass_limit_is_the_microstep_bound`
- [x] Gate check passes: Golden, then Engine

**Tests**: integration
**Gate**: golden

**Commit**: `feat(plan): the netlist places a domain as one device`

---

#### T56: The host chooses, and reads the report

**What**: `RequestOptions::fusion` (a host field with no run key and no flag, as `time_point_rule`). `FusionDecision` in `piperine-api`: `Units` unless the option says off, the sink's interest is `Everything`, the time-point rule in force is `Declared` (asked, a `settle` pin, or a host waiter of the session), or the backend is the interpreter; each reason is a named line. `Session::fusion_report()` returns the plan's report with the decision. (Question D2: a run key and a flag instead are a spec amendment and a row of the Python host surface; then this task grows by both.)
**Where**: `crates/piperine-api/src/session.rs`
**Depends on**: T55
**Reuses**: T55; `RequestOptions::time_point_rule`
**Requirement**: DP-26, DP-24
**Executor**: Sonnet

**Done when**:

- [ ] `session` tests: `a_run_is_fused_by_default_and_says_so`, `each_reason_a_run_is_not_fused_is_named` (one case per reason), `the_report_of_a_design_lists_its_domains_and_what_was_left_out`
- [ ] the host surface guard (`host_surface.tsv`) passes; a row it asks for is reported to the user before it is added
- [ ] Gate check passes: Quick (`cargo test -p piperine-api`), then `cargo test -p piperine --test integrated`

**Tests**: integration
**Gate**: quick

**Commit**: `feat(api): a run is fused unless a named reason turns it off`

---

### Phase 10: DP-P5: the oracle and the gates

#### T57: The fusion corpus

**What**: Add the MSL designs of design.md §8.7 under `tests/fusion/`: a derived clock, a ripple counter, an `on q.changed()` chain, a closed domain (literal-delay clock) and a non-closed one, a fault in pass 1 and in a later pass, a finishing `sim` record in a later pass, a domain that reaches `maxmicro`, two clock domains, no fusable logic, a monitor inside its logic's reaction, one design per `FusionExclusion`, initial values with and without `changed()` readers, a register read through `previous`. Each states in a comment what it holds.
**Where**: `crates/piperine-parity/tests/fusion/`
**Depends on**: T56
**Reuses**: `tests/digital/*.msl`, `tests/events/*.msl`
**Requirement**: DP-26
**Executor**: Sonnet

**Done when**:

- [ ] every design elaborates and runs unfused through `Session` (a test of the target lists them and runs each with `FusionChoice::Members`)
- [ ] Gate check passes: Quick (`cargo test -p piperine-parity --test fusion`)

**Tests**: integration
**Gate**: quick

**Commit**: `test(parity): the corpus of fused evaluation`

---

#### T58: The differential target

**What**: The target `fusion`: every design of the digital corpus and of T57 and every bench case at its small sizes, run through `Session` with `Units` and with `Members` under a sink that states the host's interest; records, observations read, the table, the microstep count of each instant and the error compared byte for byte, in order.
**Where**: `crates/piperine-parity/tests/fusion/main.rs`
**Depends on**: T57
**Reuses**: T56, T57; `crates/piperine-parity/src/{source,sinks,host}.rs`
**Requirement**: DP-26, DP-22, DP-23, DP-36, DP-01
**Executor**: Sonnet

**Done when**:

- [ ] tests: `every_design_runs_the_same_fused_and_unfused`, `a_derived_clock_runs_the_same_fused_and_unfused`, `a_closed_domain_runs_its_passes_in_one_call_and_lands_each_at_its_microstep`, `a_fused_domain_at_the_bound_fails_as_the_event_engine`, `a_fault_or_a_finish_in_a_later_pass_comes_at_its_microstep`, `a_domain_with_an_unstable_input_runs_later_passes_through_the_engine`, `a_fused_record_keeps_its_stream_site_instant_and_order_once`, `a_design_with_no_fusable_logic_runs_on_the_event_engine_and_says_so`
- [ ] a difference is a defect of the task that owns its cause: it is fixed there or reported; no comparison is loosened and no design is dropped
- [ ] `data/target_plan.tsv` lists the target
- [ ] Gate check passes: Quick (`cargo test -p piperine-parity --test fusion`), then `cargo test -p piperine --test integrated`

**Tests**: integration
**Gate**: quick

**Commit**: `test(parity): fused and unfused runs are byte-identical`

---

#### T59: The fused state under a rejected step, and the buck's DPWM

**What**: In the `fusion` target: a mixed design (an analog unknown beside a fused domain whose output the analog side reads) run so that steps are rejected and retaken, compared with its unfused run. In `buck_dpwm`: the same comparison of the DPWM block fused and unfused.
**Where**: `crates/piperine-parity/tests/fusion/mixed.rs`
**Depends on**: T58
**Reuses**: T58; `crates/piperine-parity/src/mixed_design.rs`; `tests/buck_dpwm.rs`
**Requirement**: DP-27, DP-37, DP-02
**Executor**: Sonnet

**Done when**:

- [ ] tests: `a_rejected_step_rewinds_the_fused_state` (the run rejects at least one step, asserted), `a_landing_on_a_fused_output_lands_where_the_unfused_run_lands`
- [ ] `cargo test -p piperine-parity --test buck_dpwm` passes with `the_dpwm_runs_the_same_fused_and_unfused`; no pinned value of the target changes
- [ ] Gate check passes: Quick, then `cargo test -p piperine-parity --test buck_dpwm`, alone

**Tests**: integration
**Gate**: quick

**Commit**: `test(parity): a fused domain under rewind, and the buck's DPWM`

---

#### T60: The report's claims and the gaps

**What**: Tests of the report: the `Dpwm` instance and its `Never` monitor of the bench's `dpwm` and of the buck, and every stage of `pipeline100_require`, are listed as fused. Add one `GAPS.md` row per first-cut `FusionExclusion`, for the in-call loop of a domain that is not closed, for the run conditions that turn fusion off, and for the host write a fused run refuses (a member net of `derived`, or a register slot whose `PREVIOUS` the unit keeps: the per-instance run takes it; the workaround is the host's unfused choice, `RequestOptions::fusion`, T56; design.md §8.8 T51), each with an owner; the bench prints `FUSION` and `LEFT` lines and `GATE DP-P5.14`.
**Where**: `GAPS.md`
**Depends on**: T59
**Reuses**: T56, T58; design.md §8.1, §10
**Requirement**: DP-24, DP-37
**Executor**: Sonnet

**Done when**:

- [ ] `fusion` test: `the_buck_fuses_its_dpwm_and_its_monitor`, `every_stage_of_the_monitor_case_is_fused`
- [ ] a `worklists` or `documentation` guard that reads `GAPS.md` passes; each new row names an owner
- [ ] Gate check passes: Quick (`cargo test -p piperine-parity --test fusion`; `cargo test -p piperine-repository-guards`)

**Tests**: integration
**Gate**: quick

**Commit**: `docs(gaps): what the first cut of fusion leaves on the event engine`

---

#### T61: DP-P5 measured (heavy)

**What**: Run the timed bench with the Verilator twins, then `DIGITAL_BENCH_HEAVY=1` for the three series at 100 000, alone. Paste the lines into `diagnosis.md` under "DP-P5"; replace the expected lines of C39, C40 and C42.
**Where**: `.specs/features/digital-performance/diagnosis.md`
**Depends on**: T60
**Reuses**: T6, T60
**Requirement**: DP-28, DP-37
**Executor**: Sonnet

**Done when**:

- [x] `SERIES flops slope_ours=0.820 slope_verilator=0.827`, `SERIES pipeline slope_ours=0.652 slope_verilator=0.614`, `SERIES chain slope_ours=0.486 slope_verilator=0.788` (group runs); `GATE DP-P5.11 flops1000 ratio(N)/ratio(100) = 0.90 <= 1.5 PASS`, `GATE DP-P5.11 flops10000 ratio(N)/ratio(100) = 0.30 <= 1.5 PASS`, `GATE DP-P5.11 pipeline1000 ratio(N)/ratio(100) = 0.80 <= 1.5 PASS`, `GATE DP-P5.11 pipeline10000 ratio(N)/ratio(100) = 0.31 <= 1.5 PASS`, `GATE DP-P5.11 chain1000 ratio(N)/ratio(100) = 0.30 <= 1.5 PASS`, `GATE DP-P5.11 chain10000 ratio(N)/ratio(100) = 0.27 <= 1.5 PASS`
- [x] heavy: not run by instruction (2026-12-09): `GATE DP-P5.11 flops100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (flops100000 not selected)`, and the same for `pipeline100000` and `chain100000`; they run in T67
- [x] `PRINT DP-P5.12 counter64 ratio_to_verilator=68.00 (aim 2..3)` and one for every case; `GATE DP-P5.14 dpwm fused Dpwm, Never PASS`; `GATE DP-P5.14 pipeline100_require fused 100/100 PASS` with `PRINT DP-P5.14 pipeline100_require ns/cycle=167681 pipeline100_ns/cycle=20291 (aim: not gated)` (single-process run; group runs 41 279 and 5 377)
- [x] no gate fails; no bound changed
- [x] Gate check passes: Bench (one group per process, pinned, `diagnosis.md` "DP-P5 measured"); Bench-heavy not run (instruction)

**Tests**: none
**Gate**: bench-heavy

**Commit**: `docs(specs): DP-P5 measured, the trend against Verilator`

---

### Phase 11: DP-P6: the mode of a domain

#### T62: `FusionMode` and `ModeRule` (Opus)

**What**: `FusionMode` (`Full`, `Tracked`) and `ModeRule`: the share of a domain's register slots that some member reaction commits unconditionally on every trigger, against one threshold constant (0.5 until T66 sets it). The `FusionReport` prints the mode, the share and the threshold.
**Where**: `crates/piperine-plan/src/fusion/mode.rs`
**Depends on**: T61
**Reuses**: T42; `Body::reaction_statements`
**Requirement**: DP-29
**Executor**: Opus

**Done when**:

- [x] tests: `the_mode_of_a_domain_follows_the_rule_and_is_reported`, `a_commit_under_an_if_is_not_unconditional`, `a_domain_of_flops_is_full_and_a_sequencer_is_tracked`
- [x] Gate check passes: Quick (`cargo test -p piperine-plan`)

**Tests**: integration
**Gate**: quick

**Commit**: `feat(plan): the mode of a fused domain by a static rule`

---

#### T63: The tracked form of a unit (Opus)

**What**: Print a second unit type per domain whose `evaluate` and in-call passes guard each schedule run of definitions with `ChangeFlags` (a byte per slot, set when the slot changed in this pass). `Modules::fused(domain, mode)` supplies either.
**Where**: `crates/piperine-transpile/src/print/fused/unit.rs`
**Depends on**: T62
**Reuses**: T48, T49, T62
**Requirement**: DP-29
**Executor**: Opus

**Done when**:

- [x] tests on units compiled in process: `the_tracked_unit_gives_the_values_of_the_full_one` over the bench cases and the fusion corpus, `a_run_whose_inputs_did_not_change_is_not_evaluated` (a counter in the test build of the unit) — the counter is `ChangeMemo::evaluated`, driven directly (design §8.9, Phase 11): `test result: ok. 2 passed` (fused_tracked, 26.22s)
- [x] Gate check passes: Golden — transpile `golden` 7 passed, cli `twins` 6 passed, `piperine --test integrated` 42 passed, `piperine-transpile` all targets ok

**Tests**: integration
**Gate**: golden

**Commit**: `feat(transpile): a fused unit that evaluates only what changed`

---

#### T64: The forced mode

**What**: `RequestOptions::fusion_mode` (`Chosen`, `Full`, `Tracked`; a host field, as `fusion`). The netlist places each domain in the forced mode, or in its rule's.
**Where**: `crates/piperine-api/src/request/options.rs`
**Depends on**: T63
**Reuses**: T55, T56, T63
**Requirement**: DP-29
**Executor**: Sonnet

**Done when**:

- [x] `session` tests: `a_forced_mode_is_the_mode_every_domain_runs`, `the_chosen_mode_is_the_rules` — `test result: ok. 77 passed` (session)
- [x] Gate check passes: Quick (`cargo test -p piperine-api`) — every target ok (95, 32, 62, 2, 39, 32, 77)

**Tests**: integration
**Gate**: quick

**Commit**: `feat(api): a host forces the mode of every fused domain`

---

#### T65: The three-mode differential

**What**: The `fusion` target runs every design in `Chosen`, `Full` and `Tracked` and compares the three, as T58 compares two.
**Where**: `crates/piperine-parity/tests/fusion/modes.rs`
**Depends on**: T64
**Reuses**: T58, T64
**Requirement**: DP-29, DP-01
**Executor**: Sonnet

**Done when**:

- [x] test: `every_design_runs_the_same_in_the_three_modes` — `test modes::every_design_runs_the_same_in_the_three_modes ... ok`
- [x] Gate check passes: Quick (`cargo test -p piperine-parity --test fusion`) — `test result: ok. 18 passed; 0 failed; ... finished in 902.99s`

**Tests**: integration
**Gate**: quick

**Commit**: `test(parity): the three modes of a domain are byte-identical`

---

#### T66: DP-P6 measured, and the threshold

**What**: The bench runs `fsm`, `pipeline100` and `flops1000` in both forced modes and in the chosen one and prints `GATE DP-P6.4`. Set the threshold of `ModeRule` once, from these lines, to a value under which every case's chosen mode is its faster one; write the lines and the value into `diagnosis.md` under "DP-P6"; replace the expected lines of C46.
**Where**: `crates/piperine-plan/src/fusion/mode.rs`
**Depends on**: T65
**Reuses**: T62, T65
**Requirement**: DP-30
**Executor**: Sonnet

**Done when**:

- [x] `GATE DP-P6.4 fsm chosen ns/cycle <= 1.1 * min(full, tracked) PASS`, and the same for `pipeline100` and `flops1000` — printed: `GATE DP-P6.4 fsm chosen ns/cycle <= 1.1 * min(full, tracked) PASS`, `GATE DP-P6.4 pipeline100 chosen ns/cycle <= 1.1 * min(full, tracked) PASS`, `GATE DP-P6.4 flops1000 chosen ns/cycle <= 1.1 * min(full, tracked) PASS` (threshold 0.5, diagnosis.md "DP-P6 measured")
- [x] if no threshold passes the three, the three lines are reported to the user; the bound is never changed — a threshold passes (any up to 0.67); the bound 1.1 is unchanged
- [x] Gate check passes: Quick (`cargo test -p piperine-plan`), then Bench

**Tests**: integration
**Gate**: bench

**Commit**: `perf(plan): the threshold of a domain's mode, from the bench`

---

### Phase 12: Close

#### T67: The run of record (heavy)

**What**: OQ3, "um run depois". On the machine of the baseline, alone, with Verilator: the timed bench, `DIGITAL_BENCH_HEAVY=1`, the heap target, `DIGITAL_BENCH_LONG=1`, each a run of its own, all under `DIGITAL_BENCH_GATE=1`. Write the full table into `diagnosis.md` beside the baseline's, with the factor per case and the constant factor against Verilator beside its aim.
**Where**: `.specs/features/digital-performance/diagnosis.md`
**Depends on**: T66
**Reuses**: T10
**Requirement**: DP-04, DP-14, DP-28
**Executor**: Sonnet

**Done when**:

- [ ] every `GATE` line is `PASS`, or is on the Handoff for the user with its figures; none is `SKIPPED` for want of Verilator
- [ ] the two tables stand side by side, each dated, with the machine and the load
- [ ] Gate check passes: Bench, Bench-heavy and the heap target, one at a time

**Tests**: none
**Gate**: bench-heavy

**Commit**: `docs(specs): the digital bench run of record`

---

#### T68: The project's documents

**What**: `ROADMAP.md` (the row of this feature), `ARCHITECTURE.md` (the fused unit on the path, the rule of pass groups, per the answer to question D4), `CLAUDE.md` (the pipeline line, the two on-demand targets), `README.md` of `examples/buck` where it lists on-demand targets, and spec.md's traceability (each requirement with its tasks and status). And one `GAPS.md` row (added 2026-12-09 during the AFK run, after T76): a run's fixed setup and teardown cost, about 50 ms at 10 000 instances (about 5 us per instance), of which the drop of the bound solver is 61 %; the bench times the cycle window and prints the two apart (`PRINT run <case> setup_ms= teardown_ms=`, `diagnosis.md` "The cycle window"); the owner is a later feature. `ROADMAP.md`'s v1 order: item 5 is `spice-models` phase 0 (`alias`) and phase 9 (`convolve`), then item 6 is `front-end-scaling`: the quadratic compile time of the front end (`Design::impls_of`; 35 s at 10 000 instances, over 72 min at 100 000), so designs up to about 1 million digital elements compile (user, 2026-12-10); the items after it shift by one. `GAPS.md` holds the matching row (V19), its owner `front-end-scaling`. And (user, 2026-12-10) a Fable agent (model `fable`) refines the next feature, `front-end-scaling`, with the tlc-spec-driven workflow (Specify, Design, Tasks) against the current code, into `.specs/features/front-end-scaling/` (spec.md, design.md, tasks.md): its goal is the front end's quadratic compile time (`Design::impls_of` and whatever else the profile finds; 35 s at 10 000 instances, over 72 min at 100 000), so designs up to about 1 million digital elements compile; `spice-models` phases 0 (the `alias` amendment) and 9 (`convolve`) land before it and touch the language front end, so the refinement reads `~/Git/piperine-spice` (branch `feature/spice-models`, its feature folder) and accounts for them.
**Where**: `ARCHITECTURE.md`, `GAPS.md`, `.specs/features/front-end-scaling/`
**Depends on**: T67
**Reuses**: `the_architecture_document_names_every_step_and_owner`, `instructions_list_the_kept_crates`
**Requirement**: DP-01, DP-25
**Executor**: Sonnet

**Done when**:

- [ ] both guards pass
- [ ] no sentence names a figure that `diagnosis.md` does not hold
- [ ] `GAPS.md` holds the row of a run's fixed setup and teardown cost, its owner a later feature
- [ ] `.specs/features/front-end-scaling/` holds spec.md, design.md and tasks.md, written by a Fable agent, and `validate_tasks.py` passes on its tasks.md; the user approves the three before the feature runs
- [ ] Gate check passes: Quick (`cargo test -p piperine-repository-guards`)

**Tests**: integration
**Gate**: quick

**Commit**: `docs: fused digital evaluation in the project's documents`

---

#### T69: Final verification (heavy)

**What**: The Final gate, once, one job at a time: `cargo test --workspace`; `cargo test -p piperine-parity -- --nocapture` with ngspice; the buck targets by name, the four lines of `examples/buck/README.md`; `check_proofs.py digital-performance`; `check_proofs.py` of every feature with a `## Checks`. Then the Verifier (Opus, not an author of any task).
**Where**: `.specs/features/digital-performance/proofs.md`
**Depends on**: T68
**Reuses**: the skill's `check_proofs.py`
**Requirement**: DP-01, DP-02
**Executor**: Sonnet

**Done when**:

- [ ] every proof is green at `HEAD`
- [ ] no expected value, tolerance or frozen fixture differs from `digital-performance-base` beyond the transpile goldens that gained a unit (additions only)
- [ ] the guards' allowance files hold no row this feature added
- [ ] Gate check passes: Final

**Tests**: none
**Gate**: final

**Commit**: `docs(specs): digital-performance final verification`

---

#### T74: Review of the feature by a second model (Fable)

Added 2026-12-08 by the user during the AFK run: the feature's last task, after the final verification and before the merge.

**What**: A Fable agent (model `fable`), which is not an author of any task, reviews the whole feature diff, from `digital-performance-base` to `HEAD`. It looks for bugs the feature introduced and checks that the algorithms are correct: the indexed queue (C2 order, C3 transport, rewind), the dirty order (deferral at or behind the cursor, marks and restores), the fired and changed net lists (the microstep tails, rewind, release), the layout of T72, the bound call and its share roles (T73), and the fusion (plan, generated units, landing). Everything it points out is fixed, one commit per fix (by the orchestrator or a dispatched fixer, never by the reviewer), and only the targets each fix touched are run again.
**Where**: the review's findings in `.specs/features/digital-performance/review.md`; each fix in the files it names
**Depends on**: T69
**Reuses**: the Final gate's results of T69
**Requirement**: DP-01
**Executor**: Fable review, the orchestrator fixes or dispatches fixes

**Done when**:

- [ ] the review covers the diff from `digital-performance-base` to `HEAD` and lists its findings, each with its file and line
- [ ] every finding is fixed in a commit of its own, or answered with the evidence that it is not a defect
- [ ] the targets each fix touched pass again; no assertion, tolerance or golden is weakened
- [ ] Gate check passes: the gates of the targets the fixes touched

**Tests**: none
**Gate**: the touched targets

**Commit**: `docs(specs): the review of digital-performance` (the findings), then one `fix(...)` commit per fix

---

## Checks

One check per acceptance criterion of spec.md, in its order (DP-P1, DP-P2, DP-P3, DP-P4, DP-P5, DP-P6, DP-NN). An expected bench line is replaced by the line a real run prints, in the task that measures it.

**C1** - `counter64` runs 20 000 000 cycles under 2 GiB of address space and its probe equals the cycle count. (DP-06, DP-P1 AC 1)
Proof: run benchlong | GATE DP-P1.1 counter64 20000000 cycles under ulimit -v 2 GiB completes with probe = cycles PASS

**C2** - The peak memory of `counter64` grows by at most 16 MiB between 2 000 000 and 20 000 000 cycles. (DP-07, DP-P1 AC 2)
Proof: run benchheap | GATE DP-P1.2 counter64 peak(20000000)-peak(2000000) = 0.0 MiB <= 16 MiB PASS

**C3** - The peak memory of `flops1000` grows by at most 16 MiB between 1 000 and 10 000 cycles. (DP-07, DP-P1 AC 3)
Proof: run benchheap | GATE DP-P1.3 flops1000 peak(10000)-peak(1000) = 0.0 MiB <= 16 MiB PASS

**C4** - A digital-only run delivers the records of each instant to the sink before the next instant starts. (DP-08, DP-P1 AC 4)
Proof: run solver | test a_digital_only_run_delivers_each_instant_before_the_next ... ok

**C5** - A finished digital-only instant leaves no store or queue journal entry and no observation behind. (DP-09, DP-P1 AC 5)
Proof: run solver | test a_digital_only_instant_leaves_no_journal_entry ... ok

**C6** - With an analog unknown the protocol's checkpoint and rewind are today's. (DP-09, DP-P1 AC 6)
Proof: run solver | test a_mixed_run_keeps_its_checkpoint_and_rewind ... ok

**C7** - The table recorder holds at most one change per column and pending grid row. (DP-31, DP-P1 AC 7)
Proof: run api | test the_recorder_holds_one_change_per_column_and_pending_row ... ok

**C8** - The cost per flop update of `flops10000` is at most 1.5 times that of `flops100`. (DP-10, DP-P2 AC 1)
Proof: run bench | GATE DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 FAIL (3358 ns/flop against 1388 at flops100: 2.42x, bound 1.5x; measured at a3c72db98, T22)

**C9** - The cost per stage of `pipeline1000` is at most 1.5 times that of `pipeline100`. (DP-10, DP-P2 AC 2)
Proof: run bench | GATE DP-P2.2 pipeline1000 ns/stage <= 1.5 * pipeline100 PASS (2513 ns/stage against 1884 at pipeline100: 1.33x; measured at a3c72db98, T22)

**C10** - The cost per flop update of `flops100000` is at most 1.5 times that of `flops100`. (DP-10, DP-P2 AC 3)
Proof: run benchheavy | GATE DP-P2.3 flops100000 ns/flop <= 1.5 * flops100 SKIPPED (front end: no first cycle after 72 min, stopped by the coordinator; see diagnosis.md, DP-P2 measured)

**C11** - Only the reactions that read `HORIZON` are called again with a capped horizon. (DP-11, DP-P2 AC 4)
Proof: run engine | test only_the_reactions_that_read_horizon_are_called_again ... ok

**C12** - Transport of a new commit visits only the pending commits of its own target. (DP-12, DP-P2 AC 5)
Proof: run engine | test a_push_visits_only_the_pending_commits_of_its_target ... ok

**C13** - A host write finds its net and the net's layout without a scan. (DP-13, DP-P2 AC 6)
Proof: run engine | test a_host_write_finds_its_net_and_layout_without_a_scan ... ok

**C14** - An observation carries ids at run time and is named only when it is drained, in the order the names give. (DP-13, DP-P2 AC 7)
Proof: run engine | test an_observation_is_named_only_when_it_is_drained ... ok
Proof: run engine | test the_order_by_rank_is_the_order_by_name ... ok

**C15** - The K commits due at one microstep settle with one lookup each. (DP-32, DP-P2 AC 8)
Proof: run engine | test the_commits_due_at_a_microstep_settle_with_one_lookup_each ... ok

**C16** - With one `HORIZON` reader among J reactions, the fixed point re-calls only that reader; the bench case and its gate `DP-P2.9` moved to `device-plugins` (D7). (DP-35, DP-P2 AC 9)
Proof: run engine | test only_the_reactions_that_read_horizon_are_called_again ... ok

**C17** - The bench prints every case's cost per call and per cycle beside the baseline and the factor between them. (DP-14, DP-P3 AC 1)
Proof: run bench | PRINT DP-P3.1 counter64 ns/call=271 ns/cycle=1895 baseline_ns/cycle=5822 factor=3.07 (aim: not gated)

**C18** - The bench prints `dpwm`'s cost per call and its commits per edge beside the baseline. (DP-14, DP-P3 AC 2)
Proof: run bench | PRINT DP-P3.2 dpwm ns/call=386 (aim: not gated)

**C19** - `counter64` and `dpwm` make fewer than 0.01 heap allocations per device call. (DP-15, DP-P3 AC 3)
Proof: run benchheap | GATE DP-P3.3 counter64 allocations/call = 0.0000 < 0.01 PASS
Proof: run benchheap | GATE DP-P3.3 dpwm allocations/call = 0.0000 < 0.01 PASS

**C20** - The lengths and offsets of every cell are computed once at bind; no call reads a shape. (DP-16, DP-P3 AC 4)
Proof: run engine | test the_call_plan_is_built_once_at_bind ... ok

**C21** - A call of an unshared instance takes no lock; a shared one takes one per instant. (DP-16, DP-P3 AC 5)
Proof: run thunks | test an_unshared_handle_takes_no_lock_and_a_shared_one_one_per_instant ... ok

**C22** - A change of a net nobody watches builds no observation. (DP-17, DP-P3 AC 6)
Proof: run engine | test an_unwatched_net_builds_no_observation ... ok

**C23** - On the device side, a function and a reaction with one commit of at most 16 bytes allocate nothing. (DP-33, DP-P3 AC 7)
Proof: run callpath | test a_function_and_a_reaction_with_one_small_commit_allocate_nothing ... ok

**C24** - `sparse10000` costs at most 1.2 times `counter64` per cycle. (DP-18, DP-P4 AC 1)
Proof: run bench | GATE DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 FAIL

**C25** - The functions of a microstep come from a worklist of dirty functions in order. (DP-19, DP-P4 AC 2)
Proof: run engine | test the_functions_of_a_microstep_come_from_the_dirty_order ... ok

**C26** - The reactions of a microstep come from the readers of the nets that fired. (DP-19, DP-P4 AC 3)
Proof: run engine | test the_reactions_of_a_microstep_come_from_the_fired_nets ... ok

**C27** - The fired and boundary changes of a microstep come from a list of changed nets. (DP-19, DP-P4 AC 4)
Proof: run engine | test the_changes_of_a_microstep_come_from_the_changed_nets ... ok

**C28** - A mark and the "is an instant due" test cost what is dirty, not the design's size. (DP-34, DP-P4 AC 5)
Proof: run engine | test a_mark_and_a_due_test_cost_what_is_dirty ... ok

**C29** - The static topological order of a domain is computed at compile time and stored in its plan. (DP-20, DP-P5 AC 1)
Proof: run plan | test the_static_order_of_a_domain_is_stored_in_its_plan ... ok

**C30** - A fused pass reads the registered state, then applies every commit, then the definitions in order, over one flat state. (DP-21, DP-P5 AC 2)
Proof: run transpile | test a_fused_pass_reads_the_snapshot_then_applies_every_commit ... ok

**C31** - A closed domain runs its passes in one call, and the effects of pass k land at the microstep the event engine lands them. (DP-22, DP-P5 AC 3)
Proof: run fusion | test a_closed_domain_runs_its_passes_in_one_call_and_lands_each_at_its_microstep ... ok
Proof: run engine | test group_g_of_a_call_at_n_lands_at_n_plus_g ... ok

**C32** - A fused domain that still changes at the microstep bound fails with the event engine's `E0501`, same microstep, same nets. (DP-23, DP-P5 AC 4)
Proof: run fusion | test a_fused_domain_at_the_bound_fails_as_the_event_engine ... ok

**C33** - Every unfusable instance stays on the event engine with its reason in the report; a reaction that emits a record is fused. (DP-24, DP-P5 AC 5)
Proof: run plan | test every_exclusion_leaves_its_instance_out_with_its_reason ... ok
Proof: run plan | test a_reaction_that_emits_is_fused ... ok

**C34** - A fused unit is one device under the ABI, and a foreign device is never fused. (DP-25, DP-P5 AC 6)
Proof: run transpile | test every_compiled_unit_has_the_shape_of_its_plan ... ok
Proof: run plan | test a_unit_is_one_device_and_a_foreign_device_is_never_fused ... ok

**C35** - Every design of the corpus, every bench case and the buck's DPWM run byte-identical fused and unfused. (DP-26, DP-P5 AC 7)
Proof: run fusion | test every_design_runs_the_same_fused_and_unfused ... ok
Proof: run buckdpwm | test the_dpwm_runs_the_same_fused_and_unfused ... ok

**C36** - With fusion off every device runs on the event engine. (DP-26, DP-P5 AC 8)
Proof: run plan | test with_fusion_off_every_device_is_a_member ... ok

**C37** - A rejected step of a mixed transient rewinds the whole fused state. (DP-27, DP-P5 AC 9)
Proof: run fusion | test a_rejected_step_rewinds_the_fused_state ... ok

**C38** - An unwatched net of a fused domain builds no observation. (DP-17, DP-P5 AC 10)
Proof: run engine | test an_unwatched_slice_builds_no_observation ... ok

**C39** - For `flops`, `pipeline` and `chain`, the ratio to Verilator at 1 000, 10 000 and 100 000 elements is at most 1.5 times the ratio at 100. (DP-28, DP-P5 AC 11)
Proof: run bench | GATE DP-P5.11 flops10000 ratio(N)/ratio(100) = 0.30 <= 1.5 PASS
Proof: run bench | GATE DP-P5.11 pipeline10000 ratio(N)/ratio(100) = 0.31 <= 1.5 PASS
Proof: run bench | GATE DP-P5.11 chain10000 ratio(N)/ratio(100) = 0.27 <= 1.5 PASS
Proof: run benchheavy | GATE DP-P5.11 flops100000 ratio(N)/ratio(100) <= 1.5 PASS
Proof: run benchheavy | GATE DP-P5.11 pipeline100000 ratio(N)/ratio(100) <= 1.5 PASS
Proof: run benchheavy | GATE DP-P5.11 chain100000 ratio(N)/ratio(100) <= 1.5 PASS

**C40** - The bench prints every case's ratio to Verilator beside the aim of 2x to 3x, not gated. (DP-28, DP-P5 AC 12)
Proof: run bench | PRINT DP-P5.12 counter64 ratio_to_verilator=68.00 (aim 2..3)

**C41** - A record of a fused member keeps its stream, its site, its instant and its order, and is delivered once. (DP-36, DP-P5 AC 13)
Proof: run fusion | test a_fused_record_keeps_its_stream_site_instant_and_order_once ... ok
Proof: run engine | test a_record_of_group_g_is_observed_at_n_plus_g_minus_one ... ok

**C42** - The `Dpwm`, its `Never` monitor and every stage of `pipeline100_require` are fused, and the monitor case's cost is printed beside `pipeline100`'s. (DP-37, DP-P5 AC 14)
Proof: run fusion | test the_buck_fuses_its_dpwm_and_its_monitor ... ok
Proof: run bench | GATE DP-P5.14 pipeline100_require fused 100/100 PASS

**C43** - The mode of a domain follows the static rule and is printed with its reason. (DP-29, DP-P6 AC 1)
Proof: run plan | test the_mode_of_a_domain_follows_the_rule_and_is_reported ... ok

**C44** - A forced mode is the mode every domain runs. (DP-29, DP-P6 AC 2)
Proof: run api | test a_forced_mode_is_the_mode_every_domain_runs ... ok

**C45** - Every design runs byte-identical in the two forced modes and the chosen one. (DP-29, DP-P6 AC 3)
Proof: run fusion | test every_design_runs_the_same_in_the_three_modes ... ok

**C46** - The chosen mode of `fsm`, `pipeline100` and `flops1000` costs at most 1.1 times the faster forced mode. (DP-30, DP-P6 AC 4)
Proof: run bench | GATE DP-P6.4 fsm chosen ns/cycle <= 1.1 * min(full, tracked) PASS
Proof: run bench | GATE DP-P6.4 pipeline100 chosen ns/cycle <= 1.1 * min(full, tracked) PASS
Proof: run bench | GATE DP-P6.4 flops1000 chosen ns/cycle <= 1.1 * min(full, tracked) PASS

**C47** - Every record, observation and error code of every existing design is unchanged. (DP-01, DP-NN AC 1)
Proof: `cargo test --workspace`
Proof: run boundaries | test state_records_the_digital_performance_decision ... ok

**C48** - The parity targets, the twins and the buck are unchanged, with no tolerance changed; the transpile goldens gain fused units and nothing else. (DP-02, DP-NN AC 2)
Proof: `test -z "$(git diff --name-only digital-performance-base HEAD -- crates/piperine-parity/src/contract.rs crates/piperine-cli/tests/twins.rs tests/e2e)"`
Proof: `cargo test -p piperine-parity -- --nocapture`
Proof: run suite | test result: ok

**C49** - The generated digital code, fused units included, holds no hidden known flag. (DP-03, DP-NN AC 3)
Proof: run transpile | test the_generated_digital_code_has_no_hidden_known_flag ... ok

**C50** - The bench prints each figure, the gate it is held to and its verdict. (DP-04, DP-NN AC 4)
Proof: run bench | test a_report_prints_each_figure_its_gate_and_its_verdict ... ok

**C51** - Under `DIGITAL_BENCH_GATE=1` a failed gate makes the bench exit non-zero. (DP-04, DP-NN AC 5)
Proof: run bench | test a_failed_gate_exits_non_zero_only_under_the_gate_variable ... ok

**C52** - Without `verilator` the trend and ratio lines are `SKIPPED (no verilator)` and not counted as passed. (DP-05, DP-NN AC 6)
Proof: run benchnoverilator | GATE DP-P5.11 SKIPPED (no verilator)
Proof: run bench | test without_verilator_the_trend_lines_are_skipped_and_not_passed ... ok

---

## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled before Execute:**
- Nothing is approved yet. D2 to D7 are answered (2026-12-07) and applied; D1 is closed (a), T44 to T49 stand as written.
- D7: T8 and T9 are removed; `flops10000_horizon` and `GATE DP-P2.9` belong to `device-plugins` (`GAPS.md` L-row).
- Phase 1 runs before the ABI merge; a second baseline follows the merge.
- The census pin of `.specs/features/code-clarity/suite-report.md` taxes every task that adds a guard test: re-pinned exactly in that task's commit.
- GAPS L58: `AckWithin` is refused today, so `pipeline100_require` uses a hand-written `require` in each stage's own reaction; T1 confirms the form compiles before T4 writes the case.
- The 100 000 cases may not compile on this machine (the front end, `Dag::build`'s recursion, rustc). T10 is the first task to learn it; a failure goes to the user, not around the case.

**For the user:** (filled during Execute: a Book sentence fusion makes false, a name with no successor, a gate that fails with its figures, a case that does not compile)

**Dispatched:** none
**Walked:** none

---

## Phase Execution Map

```
Wave 0:   Phase 1   (ground, bench, baseline)        heavy run at its end
Wave 1:   Phase 2   (DP-P1)
Wave 2:   Phase 3   (DP-P2)                          heavy run at its end
Wave 3:   Phase 4   (DP-P3, ABI side)
Wave 4:   Phase 5   (DP-P3, solver side: the call plans)
Wave 5:   Phase 6   (DP-P4, queue, locality; DP-P3 observations)  the oracle is fixed here
Wave 6:   Phase 7   (DP-P5, plan)
Wave 7:   Phase 8   (DP-P5, generated unit)
Wave 8:   Phase 9   (DP-P5, solver side)
Wave 9:   Phase 10  (DP-P5, oracle and gates)        heavy run at its end
Wave 10:  Phase 11  (DP-P6)
Wave 11:  Phase 12  (close)                          heavy runs, final verification
```

Execution is strictly sequential: one lane, one worker, one heavy job at a time. Batches are whole phases. Each phase ends with its story measured (a `docs(specs)` commit holding the printed lines), so the user can stop after any wave with a result in hand: after Wave 5 the event engine is as fast as this feature makes it, with no fused code in the tree.

---

## Task Granularity Check

| Task | Scope | Status |
| ---- | ----- | ------ |
| T1: The baseline on the merged `main` | one inventory document and the corrections it implies | ⚠️ kept whole, with the reason |
| T13: `InstantDelivery` | the trait, the adapter and the sink delivery in one commit: the trait's signature changes for all three | ⚠️ kept whole, with the reason |
| T19: `ObservedEvent` | the buffer and the adapter's drain in one commit: one type crosses them | ⚠️ kept whole, with the reason |
| T28, T29: the call plans | `call_plan.rs` and the call site in `run.rs` in one commit each: a plan nobody calls is dead code under the suite guard | ⚠️ kept whole, with the reason |
| T49: The library holds the units | the printer, `Compiled` and the shape check in one commit: the loader compares the printed unit with its plan | ⚠️ kept whole, with the reason |
| T68: The project's documents | the project's documents, text only | ⚠️ kept whole, with the reason |
| T10, T15, T22, T33, T37, T61, T67 | one measurement run and its record | ✅ Granular |
| T72: locality | one measurement, then one layout only if the measurement calls for it, measured again | ⚠️ kept whole, with the reason: the layout is conditional on its own measurement |
| T75: no allocation per call | the remaining allocation sites of "DP-P3 measured", engine, owner and host | ⚠️ kept whole, with the reason: the gate is one count over all of them, and no site alone moves it to 0.01 |
| T76: idle logic | one profile, then one fix only if the profile names one, measured again | ⚠️ kept whole, with the reason: the fix is conditional on its own profile |
| T73: the bound call | the bound frames, the share roles and the engine's use of them | ⚠️ kept whole, with the reason: a frame bound without the engine calling through it, or a role without the bind that gives it, is no gain and no test |
| every other task | one type with its call site, one kernel family, one rule of the engine, one test target or one corpus | ✅ Granular |

## Diagram-Definition Cross-Check

Every task depends on the task before it in its phase, and the first task of a phase on the last task of the phase before. `validate_tasks.py` checks the arrows against the `Depends on` fields.

| Phase | First task depends on | Chain |
| ----- | --------------------- | ----- |
| 1 | None | T1 to T7 then T10, each on the one before (T8 and T9 removed, D7) |
| 2 | T10 | T11 to T14, then T70, then T15, each on the one before |
| 3 | T15 | T16 to T22, each on the one before |
| 4 | T22 | T23 to T26, each on the one before |
| 5 | T26 | T27 to T29, each on the one before |
| 6 | T29 | T35, T34, T36, T71, T72, T73, T30, T31, T32, T33, T37, T75, T76, each on the one before (amended 2026-12-08) |
| 7 | T76 | T38 to T43, each on the one before |
| 8 | T43 | T44 to T49, each on the one before |
| 9 | T49 | T50 to T56, each on the one before |
| 10 | T56 | T57 to T61, each on the one before |
| 11 | T61 | T62 to T66, each on the one before |
| 12 | T66 | T67 to T69, then T74, each on the one before |

## Test Co-location Validation

| Tasks | Code Layer | Matrix Requires | Task Says | Status |
| ----- | ---------- | --------------- | --------- | ------ |
| T3, T14, T27 | a value type of a crate | unit | unit | ✅ OK |
| T2, T4, T5, T6, T7, T11, T70, T12, T13, T16, T17, T18, T19, T20, T21, T23, T24, T25, T26, T28, T29, T30, T31, T32, T34, T35, T36, T71, T72, T73, T75, T76, T38, T39, T40, T41, T42, T43, T44, T45, T46, T47, T48, T49, T50, T51, T52, T53, T54, T55, T56, T57, T58, T59, T60, T62, T63, T64, T65, T66, T68 | the engine, the protocol, the call path, the fusion plan, generated fused code, fused against unfused, the host library, the bench, guards | integration | integration | ✅ OK |
| T1, T8, T9, T10, T15, T22, T33, T37, T61, T67, T69, T74 | tracking files and measurement runs | none | none | ✅ OK |

No task defers its tests: a structure's order test lands with the structure, a refusal's test with the refusal, and a guard's registration with the target it registers. The measurement tasks write no code; their result is the printed line the check reads.
